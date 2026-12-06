use crate::core::ports::UserProfile;
use rusqlite::{params, Connection};

pub fn get_conversation_id(conn: &Connection, chat_jid: &str) -> anyhow::Result<Option<String>> {
    let mut stmt = conn.prepare("SELECT conversation_uuid FROM chats WHERE chat_jid = ?1 LIMIT 1")?;
    let mut rows = stmt.query(params![chat_jid])?;
    if let Some(row) = rows.next()? {
        let uuid: String = row.get(0)?;
        Ok(Some(uuid))
    } else {
        Ok(None)
    }
}

pub fn get_active_conversation_id(
    conn: &Connection,
    chat_jid: &str,
    max_inactivity_secs: u64,
    max_turns: u32,
) -> anyhow::Result<Option<String>> {
    let mut stmt = conn.prepare(
        "SELECT conversation_uuid,
                CAST((strftime('%s', CURRENT_TIMESTAMP) - strftime('%s', updated_at)) AS INTEGER),
                turn_count
         FROM chats WHERE chat_jid = ?1 LIMIT 1"
    )?;
    let mut rows = stmt.query(params![chat_jid])?;
    if let Some(row) = rows.next()? {
        let uuid: String = row.get(0)?;
        let elapsed: Option<i64> = row.get(1)?;
        let turn_count: u32 = row.get(2).unwrap_or(1);
        if turn_count >= max_turns {
            return Ok(None);
        }
        if let Some(secs) = elapsed {
            if secs >= 0 && (secs as u64) <= max_inactivity_secs {
                return Ok(Some(uuid));
            } else {
                return Ok(None);
            }
        }
        Ok(Some(uuid))
    } else {
        Ok(None)
    }
}

pub fn touch_conversation_activity(conn: &Connection, chat_jid: &str) -> anyhow::Result<()> {
    conn.execute(
        "UPDATE chats SET updated_at = CURRENT_TIMESTAMP, turn_count = turn_count + 1 WHERE chat_jid = ?1",
        params![chat_jid],
    )?;
    Ok(())
}


pub fn save_conversation_id(conn: &Connection, chat_jid: &str, conv_uuid: &str) -> anyhow::Result<()> {
    conn.execute(
        "INSERT INTO chats (chat_jid, conversation_uuid, updated_at, turn_count)
         VALUES (?1, ?2, CURRENT_TIMESTAMP, 1)
         ON CONFLICT(chat_jid) DO UPDATE SET
            conversation_uuid = excluded.conversation_uuid,
            updated_at = CURRENT_TIMESTAMP,
            turn_count = 1",
        params![chat_jid, conv_uuid],
    )?;
    Ok(())
}

pub fn delete_conversation_id(conn: &Connection, chat_jid: &str) -> anyhow::Result<()> {
    conn.execute("DELETE FROM chats WHERE chat_jid = ?1", params![chat_jid])?;
    Ok(())
}

pub fn record_message(
    conn: &Connection,
    chat_jid: &str,
    sender_jid: &str,
    text: &str,
    is_from_me: bool,
) -> anyhow::Result<()> {
    conn.execute(
        "INSERT INTO message_history (chat_jid, sender_jid, text, is_from_me)
         VALUES (?1, ?2, ?3, ?4)",
        params![chat_jid, sender_jid, text, is_from_me],
    )?;
    Ok(())
}

fn is_stopword(w: &str) -> bool {
    matches!(
        w,
        "apa"
            | "ya"
            | "yaa"
            | "sih"
            | "soal"
            | "tentang"
            | "yang"
            | "dan"
            | "di"
            | "ke"
            | "dari"
            | "ini"
            | "itu"
            | "ada"
            | "gak"
            | "tidak"
            | "bisa"
            | "tolong"
            | "kah"
            | "dong"
            | "kemarin"
            | "tadi"
            | "kita"
            | "kamu"
            | "saya"
            | "aku"
            | "the"
            | "is"
            | "and"
            | "what"
    )
}

pub fn search_message_history(
    conn: &Connection,
    chat_jid: &str,
    sender_jid: Option<&str>,
    query: &str,
    limit: usize,
) -> anyhow::Result<Vec<crate::core::ports::ChatMessageRecord>> {
    let clean_query = query.trim();
    if clean_query.is_empty() {
        return Ok(Vec::new());
    }

    let keywords: Vec<String> = clean_query
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| w.len() >= 3 && !is_stopword(w))
        .collect();

    let mut list = Vec::new();

    // Determine scope SQL and initial parameters (expanding across JID aliases)
    let (scope_sql, mut params_vec): (String, Vec<Box<dyn rusqlite::ToSql>>) = match sender_jid {
        Some(sender) => {
            let identity_jids = list_identity_jids(conn, sender)?;
            let mut pvec: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(chat_jid.to_string())];
            let mut placeholders = Vec::with_capacity(identity_jids.len());
            for (idx, jid) in identity_jids.into_iter().enumerate() {
                placeholders.push(format!("?{}", idx + 2));
                pvec.push(Box::new(jid));
            }
            let in_list = placeholders.join(", ");
            (
                format!(
                    "(chat_jid = ?1 OR sender_jid IN ({0}) OR chat_jid IN (SELECT DISTINCT chat_jid FROM message_history WHERE sender_jid IN ({0})))",
                    in_list
                ),
                pvec,
            )
        }
        None => (
            "chat_jid = ?1".to_string(),
            vec![Box::new(chat_jid.to_string())],
        ),
    };

    let param_offset = params_vec.len() + 1; // 2 or 3

    if !keywords.is_empty() {
        let mut clauses = Vec::new();
        for i in 0..keywords.len() {
            clauses.push(format!("text LIKE ?{}", param_offset + i));
            params_vec.push(Box::new(format!("%{}%", keywords[i])));
        }
        let sql = format!(
            "SELECT id, chat_jid, sender_jid, text, is_from_me, created_at
             FROM message_history
             WHERE {} AND ({})
             ORDER BY id DESC
             LIMIT {}",
            scope_sql,
            clauses.join(" OR "),
            limit
        );

        let mut stmt = conn.prepare(&sql)?;
        let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();
        let rows = stmt.query_map(&params_slice[..], |row| {
            Ok(crate::core::ports::ChatMessageRecord {
                id: row.get(0)?,
                chat_jid: row.get(1)?,
                sender_jid: row.get(2)?,
                text: row.get(3)?,
                is_from_me: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;

        for r in rows {
            list.push(r?);
        }
    } else {
        let search_pattern = format!("%{}%", clean_query);
        params_vec.push(Box::new(search_pattern));
        let kw_param_idx = params_vec.len();
        params_vec.push(Box::new(limit as i64));
        let limit_param_idx = params_vec.len();

        let sql = format!(
            "SELECT id, chat_jid, sender_jid, text, is_from_me, created_at
             FROM message_history
             WHERE {} AND text LIKE ?{}
             ORDER BY id DESC
             LIMIT ?{}",
            scope_sql,
            kw_param_idx,
            limit_param_idx
        );

        let mut stmt = conn.prepare(&sql)?;
        let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();
        let rows = stmt.query_map(&params_slice[..], |row| {
            Ok(crate::core::ports::ChatMessageRecord {
                id: row.get(0)?,
                chat_jid: row.get(1)?,
                sender_jid: row.get(2)?,
                text: row.get(3)?,
                is_from_me: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;

        for r in rows {
            list.push(r?);
        }
    }

    Ok(list)
}


pub fn get_recent_messages(
    conn: &Connection,
    chat_jid: &str,
    sender_jid: Option<&str>,
    limit: usize,
) -> anyhow::Result<Vec<crate::core::ports::ChatMessageRecord>> {
    let mut list = Vec::new();
    match sender_jid {
        Some(sender) => {
            let identity_jids = list_identity_jids(conn, sender)?;
            let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(chat_jid.to_string())];
            let mut placeholders = Vec::with_capacity(identity_jids.len());
            for (idx, jid) in identity_jids.into_iter().enumerate() {
                placeholders.push(format!("?{}", idx + 2));
                params_vec.push(Box::new(jid));
            }
            let in_list = placeholders.join(", ");
            let limit_idx = params_vec.len() + 1;
            params_vec.push(Box::new(limit as i64));
            let sql = format!(
                "SELECT id, chat_jid, sender_jid, text, is_from_me, created_at
                 FROM message_history
                 WHERE chat_jid = ?1 OR sender_jid IN ({0}) OR chat_jid IN (SELECT DISTINCT chat_jid FROM message_history WHERE sender_jid IN ({0}))
                 ORDER BY id DESC
                 LIMIT ?{1}",
                in_list, limit_idx
            );
            let mut stmt = conn.prepare(&sql)?;
            let params_slice: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();
            let rows = stmt.query_map(&params_slice[..], |row| {
                Ok(crate::core::ports::ChatMessageRecord {
                    id: row.get(0)?,
                    chat_jid: row.get(1)?,
                    sender_jid: row.get(2)?,
                    text: row.get(3)?,
                    is_from_me: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })?;
            for r in rows {
                list.push(r?);
            }
        }
        None => {
            let mut stmt = conn.prepare(
                "SELECT id, chat_jid, sender_jid, text, is_from_me, created_at
                 FROM message_history
                 WHERE chat_jid = ?1
                 ORDER BY id DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![chat_jid, limit as i64], |row| {
                Ok(crate::core::ports::ChatMessageRecord {
                    id: row.get(0)?,
                    chat_jid: row.get(1)?,
                    sender_jid: row.get(2)?,
                    text: row.get(3)?,
                    is_from_me: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })?;
            for r in rows {
                list.push(r?);
            }
        }
    }
    // Reverse so returned list is chronological
    list.reverse();
    Ok(list)
}


/// Resolves an incoming JID (e.g. `@lid`) to its canonical JID (e.g. `@s.whatsapp.net`)
/// via `user_jid_aliases`. Returns the original JID unchanged when no alias exists.
pub fn resolve_canonical_jid(conn: &Connection, jid: &str) -> anyhow::Result<String> {
    let trimmed = jid.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let mut stmt = conn.prepare(
        "SELECT canonical_jid FROM user_jid_aliases WHERE alias_jid = ?1 LIMIT 1",
    )?;
    let mut rows = stmt.query(params![trimmed])?;
    if let Some(row) = rows.next()? {
        let canonical: String = row.get(0)?;
        if !canonical.trim().is_empty() {
            return Ok(canonical);
        }
    }
    Ok(trimmed.to_string())
}

/// Links an alias JID (typically `@lid`) to a canonical JID (typically `@s.whatsapp.net`).
/// Flattens transitive chains so every alias points directly to the root canonical JID.
pub fn link_jid_alias(
    conn: &Connection,
    alias_jid: &str,
    canonical_jid: &str,
    source: &str,
) -> anyhow::Result<()> {
    let alias = alias_jid.trim();
    let canonical = canonical_jid.trim();
    if alias.is_empty() || canonical.is_empty() || alias == canonical {
        return Ok(());
    }
    let root_canonical = resolve_canonical_jid(conn, canonical)?;
    if alias == root_canonical {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO user_jid_aliases (alias_jid, canonical_jid, source, created_at)
         VALUES (?1, ?2, ?3, CURRENT_TIMESTAMP)
         ON CONFLICT(alias_jid) DO UPDATE SET
            canonical_jid = excluded.canonical_jid,
            source = excluded.source",
        params![alias, root_canonical, source],
    )?;
    // Repoint any existing aliases that pointed to `alias` so chains stay flat.
    conn.execute(
        "UPDATE user_jid_aliases SET canonical_jid = ?1 WHERE canonical_jid = ?2 AND alias_jid != ?1",
        params![root_canonical, alias],
    )?;
    Ok(())
}

/// Lists all JIDs (canonical + registered aliases) belonging to the same identity.
pub fn list_identity_jids(conn: &Connection, jid: &str) -> anyhow::Result<Vec<String>> {
    let canonical = resolve_canonical_jid(conn, jid)?;
    let mut jids = vec![canonical.clone()];
    let mut stmt = conn.prepare(
        "SELECT alias_jid FROM user_jid_aliases WHERE canonical_jid = ?1 ORDER BY alias_jid ASC",
    )?;
    let rows = stmt.query_map(params![canonical], |row| row.get::<_, String>(0))?;
    for r in rows {
        let alias = r?;
        if !jids.contains(&alias) {
            jids.push(alias);
        }
    }
    Ok(jids)
}

fn fetch_user_profile_exact(conn: &Connection, jid: &str) -> anyhow::Result<Option<UserProfile>> {
    let mut stmt = conn.prepare(
        "SELECT sender_jid, name, preferred_callsign, role, authority_level, notes, granted_by, granted_at, role_hierarchy,
                communication_prefs, active_projects, durable_constraints, confidence_score,
                verification_status, claimed_name, claimed_role, claimed_at_epoch, verified_at_epoch,
                verified_by, verification_notes
         FROM user_profiles WHERE sender_jid = ?1 LIMIT 1",
    )?;
    let mut rows = stmt.query(params![jid])?;
    if let Some(row) = rows.next()? {
        Ok(Some(UserProfile {
            sender_jid: row.get(0)?,
            name: row.get(1)?,
            preferred_callsign: row.get(2)?,
            role: row.get(3)?,
            authority_level: row.get(4)?,
            notes: row.get(5)?,
            granted_by: row.get(6)?,
            granted_at: row.get(7)?,
            role_hierarchy: row.get(8)?,
            communication_prefs: row.get(9)?,
            active_projects: row.get(10)?,
            durable_constraints: row.get(11)?,
            confidence_score: row.get(12)?,
            verification_status: row
                .get::<_, Option<String>>(13)?
                .unwrap_or_else(|| "UNCONFIRMED".to_string()),
            claimed_name: row.get(14)?,
            claimed_role: row.get(15)?,
            claimed_at_epoch: row.get(16)?,
            verified_at_epoch: row.get(17)?,
            verified_by: row.get(18)?,
            verification_notes: row.get(19)?,
        }))
    } else {
        Ok(None)
    }
}

pub fn get_user_profile(conn: &Connection, sender_jid: &str) -> anyhow::Result<Option<UserProfile>> {
    let canonical = resolve_canonical_jid(conn, sender_jid)?;
    if let Some(profile) = fetch_user_profile_exact(conn, &canonical)? {
        return Ok(Some(profile));
    }
    if canonical != sender_jid {
        return fetch_user_profile_exact(conn, sender_jid);
    }
    Ok(None)
}

pub fn save_user_profile(conn: &Connection, profile: &UserProfile) -> anyhow::Result<()> {
    let canonical_jid = resolve_canonical_jid(conn, &profile.sender_jid)?;
    conn.execute(
        "INSERT INTO user_profiles (
            sender_jid, name, preferred_callsign, role, authority_level, notes, granted_by, granted_at, role_hierarchy,
            communication_prefs, active_projects, durable_constraints, confidence_score,
            verification_status, claimed_name, claimed_role, claimed_at_epoch, verified_at_epoch,
            verified_by, verification_notes, updated_at
         )
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, CURRENT_TIMESTAMP)
         ON CONFLICT(sender_jid) DO UPDATE SET
            name = COALESCE(excluded.name, user_profiles.name),
            preferred_callsign = COALESCE(excluded.preferred_callsign, user_profiles.preferred_callsign),
            role = COALESCE(excluded.role, user_profiles.role),
            authority_level = excluded.authority_level,
            notes = COALESCE(excluded.notes, user_profiles.notes),
            granted_by = COALESCE(excluded.granted_by, user_profiles.granted_by),
            granted_at = COALESCE(excluded.granted_at, user_profiles.granted_at),
            role_hierarchy = COALESCE(excluded.role_hierarchy, user_profiles.role_hierarchy),
            communication_prefs = COALESCE(excluded.communication_prefs, user_profiles.communication_prefs),
            active_projects = COALESCE(excluded.active_projects, user_profiles.active_projects),
            durable_constraints = COALESCE(excluded.durable_constraints, user_profiles.durable_constraints),
            confidence_score = COALESCE(excluded.confidence_score, user_profiles.confidence_score),
            verification_status = excluded.verification_status,
            claimed_name = COALESCE(excluded.claimed_name, user_profiles.claimed_name),
            claimed_role = COALESCE(excluded.claimed_role, user_profiles.claimed_role),
            claimed_at_epoch = COALESCE(excluded.claimed_at_epoch, user_profiles.claimed_at_epoch),
            verified_at_epoch = COALESCE(excluded.verified_at_epoch, user_profiles.verified_at_epoch),
            verified_by = COALESCE(excluded.verified_by, user_profiles.verified_by),
            verification_notes = COALESCE(excluded.verification_notes, user_profiles.verification_notes),
            updated_at = CURRENT_TIMESTAMP",
        params![
            canonical_jid,
            profile.name,
            profile.preferred_callsign,
            profile.role,
            profile.authority_level,
            profile.notes,
            profile.granted_by,
            profile.granted_at,
            profile.role_hierarchy,
            profile.communication_prefs,
            profile.active_projects,
            profile.durable_constraints,
            profile.confidence_score,
            profile.verification_status,
            profile.claimed_name,
            profile.claimed_role,
            profile.claimed_at_epoch,
            profile.verified_at_epoch,
            profile.verified_by,
            profile.verification_notes,
        ],
    )?;
    Ok(())
}

pub fn list_unconfirmed_profiles(conn: &Connection) -> anyhow::Result<Vec<UserProfile>> {
    let mut stmt = conn.prepare(
        "SELECT sender_jid, name, preferred_callsign, role, authority_level, notes, granted_by, granted_at, role_hierarchy,
                communication_prefs, active_projects, durable_constraints, confidence_score,
                verification_status, claimed_name, claimed_role, claimed_at_epoch, verified_at_epoch,
                verified_by, verification_notes
         FROM user_profiles
         WHERE verification_status IN ('UNCONFIRMED', 'TENTATIVE')
         ORDER BY updated_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(UserProfile {
            sender_jid: row.get(0)?,
            name: row.get(1)?,
            preferred_callsign: row.get(2)?,
            role: row.get(3)?,
            authority_level: row.get(4)?,
            notes: row.get(5)?,
            granted_by: row.get(6)?,
            granted_at: row.get(7)?,
            role_hierarchy: row.get(8)?,
            communication_prefs: row.get(9)?,
            active_projects: row.get(10)?,
            durable_constraints: row.get(11)?,
            confidence_score: row.get(12)?,
            verification_status: row
                .get::<_, Option<String>>(13)?
                .unwrap_or_else(|| "UNCONFIRMED".to_string()),
            claimed_name: row.get(14)?,
            claimed_role: row.get(15)?,
            claimed_at_epoch: row.get(16)?,
            verified_at_epoch: row.get(17)?,
            verified_by: row.get(18)?,
            verification_notes: row.get(19)?,
        })
    })?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r?);
    }
    Ok(list)
}

pub fn verify_user_profile(
    conn: &Connection,
    sender_jid: &str,
    verified_name: Option<&str>,
    verified_role: Option<&str>,
    authority_level: &str,
    verified_by: &str,
    notes: Option<&str>,
) -> anyhow::Result<()> {
    let canonical_jid = resolve_canonical_jid(conn, sender_jid)?;
    let now = chrono::Utc::now().timestamp();
    let role_hierarchy = authority_level;
    conn.execute(
        "INSERT INTO user_profiles (
            sender_jid, name, role, authority_level, notes, granted_by, granted_at,
            role_hierarchy, verification_status, verified_at_epoch, verified_by, verification_notes, updated_at
         )
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'VERIFIED', ?7, ?6, ?5, CURRENT_TIMESTAMP)
         ON CONFLICT(sender_jid) DO UPDATE SET
            name = COALESCE(?2, user_profiles.name, user_profiles.claimed_name),
            role = COALESCE(?3, user_profiles.role, user_profiles.claimed_role),
            authority_level = ?4,
            notes = COALESCE(?5, user_profiles.notes),
            granted_by = ?6,
            granted_at = ?7,
            role_hierarchy = ?8,
            verification_status = 'VERIFIED',
            verified_at_epoch = ?7,
            verified_by = ?6,
            verification_notes = COALESCE(?5, user_profiles.verification_notes),
            updated_at = CURRENT_TIMESTAMP",
        params![canonical_jid, verified_name, verified_role, authority_level, notes, verified_by, now, role_hierarchy],
    )?;
    Ok(())
}

pub fn reject_user_claim(
    conn: &Connection,
    sender_jid: &str,
    reason: &str,
    rejected_by: &str,
) -> anyhow::Result<()> {
    let canonical_jid = resolve_canonical_jid(conn, sender_jid)?;
    let _now = chrono::Utc::now().timestamp();
    let notes = format!("REJECTED_CLAIM: {} (oleh {})", reason, rejected_by);
    conn.execute(
        "INSERT INTO user_profiles (
            sender_jid, authority_level, role_hierarchy, verification_status, verification_notes, updated_at
         )
         VALUES (?1, 'guest', 'guest', 'REJECTED', ?2, CURRENT_TIMESTAMP)
         ON CONFLICT(sender_jid) DO UPDATE SET
            authority_level = 'guest',
            role_hierarchy = 'guest',
            verification_status = 'REJECTED',
            claimed_name = NULL,
            claimed_role = NULL,
            verification_notes = ?2,
            updated_at = CURRENT_TIMESTAMP",
        params![canonical_jid, notes],
    )?;
    Ok(())
}

pub fn delete_user_profile(conn: &Connection, sender_jid: &str) -> anyhow::Result<bool> {
    let canonical = resolve_canonical_jid(conn, sender_jid)?;
    let rows = conn.execute(
        "DELETE FROM user_profiles WHERE sender_jid = ?1 OR sender_jid = ?2",
        params![canonical, sender_jid],
    )?;
    let _ = conn.execute(
        "DELETE FROM user_jid_aliases WHERE canonical_jid = ?1 OR alias_jid = ?1 OR alias_jid = ?2",
        params![canonical, sender_jid],
    );
    Ok(rows > 0)
}

pub fn is_group_trusted(conn: &Connection, group_jid: &str) -> anyhow::Result<bool> {
    let mut stmt = conn.prepare(
        "SELECT is_group_trusted FROM group_memberships WHERE group_jid = ?1 AND is_group_trusted = 1 LIMIT 1"
    )?;
    let exists = stmt.exists(params![group_jid])?;
    Ok(exists)
}

pub fn set_group_trusted(
    conn: &Connection,
    group_jid: &str,
    is_trusted: bool,
    authorized_by: Option<&str>,
) -> anyhow::Result<()> {
    let now = chrono::Utc::now().timestamp();
    let updated = conn.execute(
        "UPDATE group_memberships 
         SET is_group_trusted = ?1, authorized_by = ?2, authorized_at = ?3 
         WHERE group_jid = ?4",
        params![is_trusted, authorized_by, now, group_jid],
    )?;

    if updated == 0 {
        // Ensure trust flag is persisted even if group has no prior members recorded yet
        conn.execute(
            "INSERT INTO group_memberships (group_jid, user_jid, user_name, role_in_group, is_group_trusted, authorized_by, authorized_at, last_synced_at)
             VALUES (?1, '__group_status__', 'GROUP_SYSTEM', 'system', ?2, ?3, ?4, CURRENT_TIMESTAMP)
             ON CONFLICT(group_jid, user_jid) DO UPDATE SET
                is_group_trusted = excluded.is_group_trusted,
                authorized_by = excluded.authorized_by,
                authorized_at = excluded.authorized_at,
                last_synced_at = CURRENT_TIMESTAMP",
            params![group_jid, is_trusted, authorized_by, now],
        )?;
    }
    Ok(())
}

pub fn authorize_user(
    conn: &Connection,
    user_jid: &str,
    role: &str,
    authority: &str,
    notes: Option<&str>,
    granted_by: &str,
) -> anyhow::Result<()> {
    let canonical_jid = resolve_canonical_jid(conn, user_jid)?;
    let now = chrono::Utc::now().timestamp();
    conn.execute(
        "INSERT INTO user_profiles (sender_jid, name, role, authority_level, notes, granted_by, granted_at, role_hierarchy, verification_status, verified_at_epoch, verified_by, updated_at)
         VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?6, ?7, 'VERIFIED', ?6, ?5, CURRENT_TIMESTAMP)
         ON CONFLICT(sender_jid) DO UPDATE SET
            role = ?2,
            authority_level = ?3,
            notes = COALESCE(?4, user_profiles.notes),
            granted_by = ?5,
            granted_at = ?6,
            role_hierarchy = ?7,
            verification_status = CASE WHEN ?3 = 'guest' THEN 'UNCONFIRMED' ELSE 'VERIFIED' END,
            verified_at_epoch = ?6,
            verified_by = ?5,
            updated_at = CURRENT_TIMESTAMP",
        params![canonical_jid, role, authority, notes, granted_by, now, authority],
    )?;
    Ok(())
}

pub fn record_group_membership(
    conn: &Connection,
    group_jid: &str,
    user_jid: &str,
    user_name: Option<&str>,
    role_in_group: Option<&str>,
) -> anyhow::Result<()> {
    conn.execute(
        "INSERT INTO group_memberships (group_jid, user_jid, user_name, role_in_group, last_synced_at)
         VALUES (?1, ?2, ?3, COALESCE(?4, 'member'), CURRENT_TIMESTAMP)
         ON CONFLICT(group_jid, user_jid) DO UPDATE SET
            user_name = COALESCE(excluded.user_name, group_memberships.user_name),
            role_in_group = COALESCE(excluded.role_in_group, group_memberships.role_in_group),
            last_synced_at = CURRENT_TIMESTAMP",
        params![group_jid, user_jid, user_name, role_in_group],
    )?;
    Ok(())
}

pub fn get_user_groups(conn: &Connection, user_jid: &str) -> anyhow::Result<Vec<String>> {
    let identity_jids = list_identity_jids(conn, user_jid)?;
    let mut groups = Vec::new();
    let mut stmt = conn.prepare(
        "SELECT group_jid FROM group_memberships WHERE user_jid = ?1 ORDER BY last_synced_at DESC",
    )?;
    for jid in identity_jids {
        let rows = stmt.query_map(params![jid], |row| row.get::<_, String>(0))?;
        for r in rows {
            let g = r?;
            if !groups.contains(&g) {
                groups.push(g);
            }
        }
    }
    Ok(groups)
}

pub fn get_group_members(
    conn: &Connection,
    group_jid: &str,
) -> anyhow::Result<Vec<crate::core::ports::GroupMemberRecord>> {
    let mut stmt = conn.prepare(
        "SELECT group_jid, user_jid, user_name, role_in_group, last_synced_at
         FROM group_memberships
         WHERE group_jid = ?1
         ORDER BY user_name ASC, user_jid ASC"
    )?;
    let rows = stmt.query_map(params![group_jid], |row| {
        Ok(crate::core::ports::GroupMemberRecord {
            group_jid: row.get(0)?,
            user_jid: row.get(1)?,
            user_name: row.get(2)?,
            role_in_group: row.get(3)?,
            last_synced_at: row.get(4)?,
        })
    })?;
    let mut members = Vec::new();
    for r in rows {
        members.push(r?);
    }
    Ok(members)
}

pub fn is_user_in_group(conn: &Connection, user_jid: &str, group_jid: &str) -> anyhow::Result<bool> {
    let identity_jids = list_identity_jids(conn, user_jid)?;
    let mut stmt = conn.prepare(
        "SELECT 1 FROM group_memberships WHERE user_jid = ?1 AND group_jid = ?2 LIMIT 1",
    )?;
    for jid in identity_jids {
        if stmt.exists(params![jid, group_jid])? {
            return Ok(true);
        }
    }
    Ok(false)
}

// ---------------------------------------------------------------------------
// Turn capabilities (agentic-but-deterministic authorization)
// ---------------------------------------------------------------------------

pub fn create_turn_capability(
    conn: &Connection,
    capability: &crate::core::domain::capability::TurnCapability,
) -> anyhow::Result<()> {
    let explicit_targets_json =
        serde_json::to_string(&capability.explicit_targets).unwrap_or_else(|_| "[]".to_string());
    conn.execute(
        "INSERT OR REPLACE INTO turn_capabilities
            (token, principal_jid, authority, chat_jid, chat_type, message_id, issued_at, expires_at, explicit_targets)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            capability.token,
            capability.principal_jid,
            capability.authority.as_str(),
            capability.chat_jid,
            capability.chat_type,
            capability.message_id,
            capability.issued_at,
            capability.expires_at,
            explicit_targets_json,
        ],
    )?;
    Ok(())
}

pub fn get_turn_capability(
    conn: &Connection,
    token: &str,
) -> anyhow::Result<Option<crate::core::domain::capability::TurnCapability>> {
    if token.trim().is_empty() {
        return Ok(None);
    }
    let mut stmt = conn.prepare(
        "SELECT token, principal_jid, authority, chat_jid, chat_type, message_id, issued_at, expires_at, explicit_targets
         FROM turn_capabilities WHERE token = ?1 LIMIT 1",
    )?;
    let mut rows = stmt.query(params![token])?;
    if let Some(row) = rows.next()? {
        let targets_raw: Option<String> = row.get(8).ok();
        let explicit_targets = targets_raw
            .as_deref()
            .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
            .unwrap_or_default();
        Ok(Some(crate::core::domain::capability::TurnCapability {
            token: row.get(0)?,
            principal_jid: row.get(1)?,
            authority: crate::core::domain::capability::Authority::parse(&row.get::<_, String>(2)?),
            chat_jid: row.get(3)?,
            chat_type: row.get(4)?,
            message_id: row.get(5)?,
            issued_at: row.get(6)?,
            expires_at: row.get(7)?,
            explicit_targets,
        }))
    } else {
        Ok(None)
    }
}

pub fn purge_expired_turn_capabilities(conn: &Connection, now: i64) -> anyhow::Result<usize> {
    let removed = conn.execute(
        "DELETE FROM turn_capabilities WHERE expires_at <= ?1",
        params![now],
    )?;
    Ok(removed)
}

// ---------------------------------------------------------------------------
// Turn progress sessions & daemon-mediated outbox (`aina progress`)
// ---------------------------------------------------------------------------

pub fn create_turn_progress_session(
    conn: &Connection,
    session: &crate::core::domain::TurnProgressSession,
) -> anyhow::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO turn_progress_sessions
            (turn_token, chat_jid, chat_type, message_id, started_at_epoch,
             last_progress_at_epoch, last_progress_text, progress_count, is_active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            session.turn_token,
            session.chat_jid,
            session.chat_type,
            session.message_id,
            session.started_at_epoch,
            session.last_progress_at_epoch,
            session.last_progress_text,
            session.progress_count,
            session.is_active,
        ],
    )?;
    // Opportunistic cleanup of old finished sessions (> 24h)
    let cutoff = session.started_at_epoch - 86_400;
    let _ = conn.execute(
        "DELETE FROM turn_progress_outbox WHERE turn_token IN (
            SELECT turn_token FROM turn_progress_sessions WHERE is_active = 0 AND started_at_epoch < ?1
         )",
        params![cutoff],
    );
    let _ = conn.execute(
        "DELETE FROM turn_progress_sessions WHERE is_active = 0 AND started_at_epoch < ?1",
        params![cutoff],
    );
    Ok(())
}

pub fn get_turn_progress_session(
    conn: &Connection,
    turn_token: &str,
) -> anyhow::Result<Option<crate::core::domain::TurnProgressSession>> {
    if turn_token.trim().is_empty() {
        return Ok(None);
    }
    let mut stmt = conn.prepare(
        "SELECT turn_token, chat_jid, chat_type, message_id, started_at_epoch,
                last_progress_at_epoch, last_progress_text, progress_count, is_active
         FROM turn_progress_sessions WHERE turn_token = ?1 LIMIT 1",
    )?;
    let mut rows = stmt.query(params![turn_token])?;
    if let Some(row) = rows.next()? {
        Ok(Some(crate::core::domain::TurnProgressSession {
            turn_token: row.get(0)?,
            chat_jid: row.get(1)?,
            chat_type: row.get(2)?,
            message_id: row.get(3)?,
            started_at_epoch: row.get(4)?,
            last_progress_at_epoch: row.get(5)?,
            last_progress_text: row.get(6)?,
            progress_count: row.get(7)?,
            is_active: row.get(8)?,
        }))
    } else {
        Ok(None)
    }
}

pub fn get_active_turn_progress_for_chat(
    conn: &Connection,
    chat_jid: &str,
) -> anyhow::Result<Option<crate::core::domain::TurnProgressSession>> {
    let mut stmt = conn.prepare(
        "SELECT turn_token, chat_jid, chat_type, message_id, started_at_epoch,
                last_progress_at_epoch, last_progress_text, progress_count, is_active
         FROM turn_progress_sessions
         WHERE chat_jid = ?1 AND is_active = 1
         ORDER BY started_at_epoch DESC LIMIT 1",
    )?;
    let mut rows = stmt.query(params![chat_jid])?;
    if let Some(row) = rows.next()? {
        Ok(Some(crate::core::domain::TurnProgressSession {
            turn_token: row.get(0)?,
            chat_jid: row.get(1)?,
            chat_type: row.get(2)?,
            message_id: row.get(3)?,
            started_at_epoch: row.get(4)?,
            last_progress_at_epoch: row.get(5)?,
            last_progress_text: row.get(6)?,
            progress_count: row.get(7)?,
            is_active: row.get(8)?,
        }))
    } else {
        Ok(None)
    }
}

/// Atomically evaluates `ProgressPolicy` and enqueues an approved progress update into the
/// outbox inside a `BEGIN IMMEDIATE` transaction so concurrent tool calls cannot bypass cooldowns.
pub fn try_enqueue_turn_progress_update(
    conn: &Connection,
    turn_token: &str,
    raw_text: &str,
    policy: &crate::core::domain::ProgressPolicy,
    now_epoch: i64,
) -> anyhow::Result<Option<(crate::core::domain::ProgressDecision, crate::core::domain::TurnProgressSession)>> {
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let outcome = (|| -> anyhow::Result<Option<(crate::core::domain::ProgressDecision, crate::core::domain::TurnProgressSession)>> {
        let Some(mut session) = get_turn_progress_session(conn, turn_token)? else {
            return Ok(None);
        };
        let decision = policy.evaluate_update(&session, raw_text, now_epoch);
        if let crate::core::domain::ProgressDecision::Allow { ref sanitized_text, .. } = decision {
            session.progress_count += 1;
            session.last_progress_at_epoch = Some(now_epoch);
            session.last_progress_text = Some(sanitized_text.clone());

            conn.execute(
                "UPDATE turn_progress_sessions
                 SET last_progress_at_epoch = ?1, last_progress_text = ?2, progress_count = ?3
                 WHERE turn_token = ?4",
                params![now_epoch, sanitized_text, session.progress_count, turn_token],
            )?;
            conn.execute(
                "INSERT INTO turn_progress_outbox (turn_token, text, created_at_epoch, delivered)
                 VALUES (?1, ?2, ?3, 0)",
                params![turn_token, sanitized_text, now_epoch],
            )?;
        }
        Ok(Some((decision, session)))
    })();

    match outcome {
        Ok(val) => {
            conn.execute_batch("COMMIT")?;
            Ok(val)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

pub fn take_pending_progress_messages(
    conn: &Connection,
    turn_token: &str,
) -> anyhow::Result<Vec<crate::core::domain::PendingProgressMessage>> {
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let outcome = (|| -> anyhow::Result<Vec<crate::core::domain::PendingProgressMessage>> {
        let mut stmt = conn.prepare(
            "SELECT id, turn_token, text, created_at_epoch
             FROM turn_progress_outbox
             WHERE turn_token = ?1 AND delivered = 0
             ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![turn_token], |row| {
            Ok(crate::core::domain::PendingProgressMessage {
                id: row.get(0)?,
                turn_token: row.get(1)?,
                text: row.get(2)?,
                created_at_epoch: row.get(3)?,
            })
        })?;
        let mut items = Vec::new();
        for r in rows {
            items.push(r?);
        }
        drop(stmt);

        if !items.is_empty() {
            conn.execute(
                "UPDATE turn_progress_outbox SET delivered = 1
                 WHERE turn_token = ?1 AND delivered = 0",
                params![turn_token],
            )?;
        }
        Ok(items)
    })();

    match outcome {
        Ok(items) => {
            conn.execute_batch("COMMIT")?;
            Ok(items)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

pub fn complete_turn_progress_session(conn: &Connection, turn_token: &str) -> anyhow::Result<()> {
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let res = (|| -> anyhow::Result<()> {
        conn.execute(
            "UPDATE turn_progress_sessions SET is_active = 0 WHERE turn_token = ?1",
            params![turn_token],
        )?;
        // Discard any undelivered progress messages so they never race past the final response
        conn.execute(
            "DELETE FROM turn_progress_outbox WHERE turn_token = ?1 AND delivered = 0",
            params![turn_token],
        )?;
        Ok(())
    })();
    match res {
        Ok(()) => {
            conn.execute_batch("COMMIT")?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

pub fn complete_active_turn_progress_for_chat(conn: &Connection, chat_jid: &str) -> anyhow::Result<()> {
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let res = (|| -> anyhow::Result<()> {
        conn.execute(
            "DELETE FROM turn_progress_outbox
             WHERE delivered = 0 AND turn_token IN (
                SELECT turn_token FROM turn_progress_sessions WHERE chat_jid = ?1 AND is_active = 1
             )",
            params![chat_jid],
        )?;
        conn.execute(
            "UPDATE turn_progress_sessions SET is_active = 0
             WHERE chat_jid = ?1 AND is_active = 1",
            params![chat_jid],
        )?;
        Ok(())
    })();
    match res {
        Ok(()) => {
            conn.execute_batch("COMMIT")?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}
