use rusqlite::Connection;

pub fn init_schema(conn: &Connection) -> anyhow::Result<()> {
    // Resilience against power cuts & concurrent blue/green swaps in production: WAL + 15s busy timeout.
    // In tests (`#[cfg(test)]`), disable fsync (`synchronous = OFF`) + memory temp store so temporary
    // PRoot/disk test databases run fast while preserving WAL concurrency & exact SQL semantics.
    #[cfg(not(test))]
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA busy_timeout = 15000;",
    )?;
    #[cfg(test)]
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = OFF;
         PRAGMA temp_store = MEMORY;
         PRAGMA busy_timeout = 15000;",
    )?;

    // Initialize tables
    conn.execute(
        "CREATE TABLE IF NOT EXISTS chats (
            chat_jid TEXT PRIMARY KEY,
            conversation_uuid TEXT NOT NULL,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            turn_count INTEGER NOT NULL DEFAULT 1
        )",
        [],
    )?;

    // Backward-compatible schema migration: ensure 'turn_count' exists on chats
    let has_turn_count_col: bool = conn
        .prepare("PRAGMA table_info(chats)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(|r| r.ok())
        .any(|name| name == "turn_count");

    if !has_turn_count_col {
        let _ = conn.execute(
            "ALTER TABLE chats ADD COLUMN turn_count INTEGER NOT NULL DEFAULT 1",
            [],
        );
    }

    conn.execute(
        "CREATE TABLE IF NOT EXISTS message_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            chat_jid TEXT NOT NULL,
            sender_jid TEXT NOT NULL,
            text TEXT NOT NULL,
            is_from_me BOOLEAN NOT NULL,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_msg_history_chat 
         ON message_history(chat_jid, id DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_msg_history_sender 
         ON message_history(sender_jid, id DESC)",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS user_profiles (
            sender_jid TEXT PRIMARY KEY,
            name TEXT,
            preferred_callsign TEXT,
            role TEXT,
            authority_level TEXT NOT NULL DEFAULT 'guest',
            notes TEXT,
            granted_by TEXT,
            granted_at INTEGER,
            role_hierarchy TEXT DEFAULT 'guest',
            communication_prefs TEXT DEFAULT '{}',
            active_projects TEXT DEFAULT '[]',
            durable_constraints TEXT DEFAULT '[]',
            confidence_score REAL DEFAULT 1.0,
            verification_status TEXT DEFAULT 'UNCONFIRMED',
            claimed_name TEXT,
            claimed_role TEXT,
            claimed_at_epoch INTEGER,
            verified_at_epoch INTEGER,
            verified_by TEXT,
            verification_notes TEXT,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        [],
    )?;

    // Ensure columns exist on legacy databases for progressive trust & delegation
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN granted_by TEXT", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN granted_at INTEGER", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN role_hierarchy TEXT DEFAULT 'guest'", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN communication_prefs TEXT DEFAULT '{}'", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN active_projects TEXT DEFAULT '[]'", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN durable_constraints TEXT DEFAULT '[]'", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN confidence_score REAL DEFAULT 1.0", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN verification_status TEXT DEFAULT 'UNCONFIRMED'", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN claimed_name TEXT", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN claimed_role TEXT", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN claimed_at_epoch INTEGER", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN verified_at_epoch INTEGER", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN verified_by TEXT", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN verification_notes TEXT", []);
    let _ = conn.execute("ALTER TABLE user_profiles ADD COLUMN preferred_callsign TEXT", []);

    // Canonical identity alias table: bridges WhatsApp @lid (group) and @s.whatsapp.net (DM) JIDs
    // onto a single canonical user_profiles row so callsign, role, and authority never drift.
    conn.execute(
        "CREATE TABLE IF NOT EXISTS user_jid_aliases (
            alias_jid TEXT PRIMARY KEY,
            canonical_jid TEXT NOT NULL,
            source TEXT NOT NULL DEFAULT 'auto',
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        )",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_user_jid_aliases_canonical
         ON user_jid_aliases(canonical_jid)",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS scheduled_tasks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            task_type TEXT NOT NULL,
            target_jid TEXT NOT NULL,
            payload TEXT NOT NULL,
            schedule_type TEXT NOT NULL,
            schedule_expr TEXT NOT NULL,
            next_run_epoch INTEGER NOT NULL,
            last_run_epoch INTEGER,
            is_active BOOLEAN NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL,
            last_status TEXT,
            last_error TEXT,
            last_duration_secs REAL,
            slug TEXT,
            category TEXT DEFAULT 'custom',
            source TEXT DEFAULT 'custom',
            metadata TEXT
        )",
        [],
    )?;

    // Ensure columns exist on legacy databases
    let _ = conn.execute("ALTER TABLE scheduled_tasks ADD COLUMN last_status TEXT", []);
    let _ = conn.execute("ALTER TABLE scheduled_tasks ADD COLUMN last_error TEXT", []);
    let _ = conn.execute("ALTER TABLE scheduled_tasks ADD COLUMN last_duration_secs REAL", []);
    let _ = conn.execute("ALTER TABLE scheduled_tasks ADD COLUMN slug TEXT", []);
    let _ = conn.execute("ALTER TABLE scheduled_tasks ADD COLUMN category TEXT DEFAULT 'custom'", []);
    let _ = conn.execute("ALTER TABLE scheduled_tasks ADD COLUMN source TEXT DEFAULT 'custom'", []);
    let _ = conn.execute("ALTER TABLE scheduled_tasks ADD COLUMN metadata TEXT", []);

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_scheduled_tasks_next_run 
         ON scheduled_tasks(is_active, next_run_epoch)",
        [],
    )?;

    conn.execute(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_scheduled_tasks_slug 
         ON scheduled_tasks(slug) WHERE slug IS NOT NULL",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS scheduled_task_runs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            task_id INTEGER NOT NULL,
            task_title TEXT NOT NULL,
            target_jid TEXT NOT NULL,
            status TEXT NOT NULL,
            duration_secs REAL NOT NULL,
            error_message TEXT,
            output_preview TEXT,
            executed_at_epoch INTEGER NOT NULL
        )",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_task_runs_task_id 
         ON scheduled_task_runs(task_id, executed_at_epoch DESC)",
        [],
    )?;

    // WhatsApp Action Audits Table & Indexes
    conn.execute(
        "CREATE TABLE IF NOT EXISTS whatsapp_action_audits (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            message_id TEXT NOT NULL,
            chat_jid TEXT NOT NULL,
            chat_type TEXT NOT NULL,
            sender_jid TEXT NOT NULL,
            sender_name TEXT,
            decision TEXT NOT NULL,
            decision_reason TEXT NOT NULL,
            conversation_id TEXT,
            status TEXT NOT NULL,
            input_text TEXT NOT NULL,
            has_media BOOLEAN NOT NULL DEFAULT 0,
            media_path TEXT,
            response_text TEXT,
            error_message TEXT,
            duration_seconds REAL,
            tools_invoked TEXT NOT NULL DEFAULT '[]',
            usecase TEXT NOT NULL DEFAULT 'casual_and_consultation',
            created_at_epoch INTEGER NOT NULL,
            completed_at_epoch INTEGER
        )",
        [],
    )?;

    // Backward-compatible schema migration for existing databases: ensure 'usecase' exists
    let has_usecase_col: bool = conn
        .prepare("PRAGMA table_info(whatsapp_action_audits)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(|r| r.ok())
        .any(|name| name == "usecase");

    if !has_usecase_col {
        let _ = conn.execute(
            "ALTER TABLE whatsapp_action_audits ADD COLUMN usecase TEXT NOT NULL DEFAULT 'casual_and_consultation'",
            [],
        );
    }

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_action_audits_chat 
         ON whatsapp_action_audits(chat_jid, created_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_action_audits_sender 
         ON whatsapp_action_audits(sender_jid, created_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_action_audits_status 
         ON whatsapp_action_audits(status, created_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_action_audits_usecase 
         ON whatsapp_action_audits(usecase, created_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_action_audits_msg_id 
         ON whatsapp_action_audits(message_id)",
        [],
    )?;

    // Metacognitive Predictions Table & Indexes (Syarat 1 & 2 Definisi D)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS metacognitive_predictions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            prediction_id TEXT NOT NULL UNIQUE,
            action_audit_id INTEGER,
            task_description TEXT NOT NULL,
            domain_type TEXT NOT NULL,
            predicted_probability REAL NOT NULL,
            complexity_tier TEXT NOT NULL,
            identified_risks TEXT NOT NULL DEFAULT '[]',
            fallback_strategy TEXT,
            actual_outcome REAL,
            brier_score REAL,
            execution_duration_secs REAL,
            error_detail TEXT,
            created_at_epoch INTEGER NOT NULL,
            resolved_at_epoch INTEGER
        )",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_metacog_domain 
         ON metacognitive_predictions(domain_type, created_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_metacog_created 
         ON metacognitive_predictions(created_at_epoch DESC)",
        [],
    )?;

    // Group Memberships Table (Cross-channel Group to DM Identity Bridge)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS group_memberships (
            group_jid TEXT NOT NULL,
            user_jid TEXT NOT NULL,
            user_name TEXT,
            role_in_group TEXT NOT NULL DEFAULT 'member',
            is_group_trusted BOOLEAN NOT NULL DEFAULT 0,
            authorized_by TEXT,
            authorized_at INTEGER,
            last_synced_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (group_jid, user_jid)
        )",
        [],
    )?;

    // Ensure columns exist on legacy databases for group delegation
    let _ = conn.execute("ALTER TABLE group_memberships ADD COLUMN is_group_trusted BOOLEAN NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE group_memberships ADD COLUMN authorized_by TEXT", []);
    let _ = conn.execute("ALTER TABLE group_memberships ADD COLUMN authorized_at INTEGER", []);

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_group_memberships_user 
         ON group_memberships(user_jid)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_group_memberships_group 
         ON group_memberships(group_jid)",
        [],
    )?;

    // Short-lived turn capabilities: the only proof the agent may present for a
    // privileged action. Minted by the core for the verified sender of a turn.
    conn.execute(
        "CREATE TABLE IF NOT EXISTS turn_capabilities (
            token TEXT PRIMARY KEY,
            principal_jid TEXT NOT NULL,
            authority TEXT NOT NULL,
            chat_jid TEXT NOT NULL,
            chat_type TEXT NOT NULL,
            message_id TEXT NOT NULL,
            issued_at INTEGER NOT NULL,
            expires_at INTEGER NOT NULL,
            explicit_targets TEXT NOT NULL DEFAULT '[]'
        )",
        [],
    )?;

    // Backward-compatible migration for existing SQLite databases (Phase 20)
    let _ = conn.execute(
        "ALTER TABLE turn_capabilities ADD COLUMN explicit_targets TEXT NOT NULL DEFAULT '[]'",
        [],
    );

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_turn_capabilities_expiry
         ON turn_capabilities(expires_at)",
        [],
    )?;

    // Active turn progress sessions & SQLite outbox for human-like, rate-limited
    // in-flight updates (`aina progress`) mediated by the daemon without exposing
    // WhatsApp API secrets to least-privilege agent subprocesses.
    conn.execute(
        "CREATE TABLE IF NOT EXISTS turn_progress_sessions (
            turn_token TEXT PRIMARY KEY,
            chat_jid TEXT NOT NULL,
            chat_type TEXT NOT NULL,
            message_id TEXT NOT NULL,
            started_at_epoch INTEGER NOT NULL,
            last_progress_at_epoch INTEGER,
            last_progress_text TEXT,
            progress_count INTEGER NOT NULL DEFAULT 0,
            is_active BOOLEAN NOT NULL DEFAULT 1
        )",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_turn_progress_chat_active
         ON turn_progress_sessions(chat_jid, is_active, started_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS turn_progress_outbox (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            turn_token TEXT NOT NULL,
            text TEXT NOT NULL,
            created_at_epoch INTEGER NOT NULL,
            delivered BOOLEAN NOT NULL DEFAULT 0
        )",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_turn_progress_outbox_pending
         ON turn_progress_outbox(turn_token, delivered, id ASC)",
        [],
    )?;

    // Experience Records Table (Harness² Experience Reflection format: cue, lesson, evidence)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS experience_records (
            id TEXT PRIMARY KEY,
            domain TEXT NOT NULL,
            cue TEXT NOT NULL,
            lesson TEXT NOT NULL,
            evidence TEXT NOT NULL,
            confidence REAL NOT NULL DEFAULT 1.0,
            task_id TEXT,
            created_at_epoch INTEGER NOT NULL,
            reuse_count INTEGER NOT NULL DEFAULT 1,
            composed_from_json TEXT NOT NULL DEFAULT '[]',
            consolidated_into TEXT
        )",
        [],
    )?;

    {
        let mut stmt = conn.prepare("PRAGMA table_info(experience_records)")?;
        let existing_cols: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(Result::ok)
            .collect();
        if !existing_cols.iter().any(|c| c == "reuse_count") {
            conn.execute(
                "ALTER TABLE experience_records ADD COLUMN reuse_count INTEGER NOT NULL DEFAULT 1",
                [],
            )?;
        }
        if !existing_cols.iter().any(|c| c == "composed_from_json") {
            conn.execute(
                "ALTER TABLE experience_records ADD COLUMN composed_from_json TEXT NOT NULL DEFAULT '[]'",
                [],
            )?;
        }
        if !existing_cols.iter().any(|c| c == "consolidated_into") {
            conn.execute(
                "ALTER TABLE experience_records ADD COLUMN consolidated_into TEXT",
                [],
            )?;
        }
    }

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_experience_domain 
         ON experience_records(domain, created_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_experience_created 
         ON experience_records(created_at_epoch DESC)",
        [],
    )?;

    // Agent Tool Executions Table (NIST AU-10 & ISO 42001 Tamper-Evident Hash-Chained Audit Trail)
    conn.execute(
        "CREATE TABLE IF NOT EXISTS agent_tool_executions (
            id                 INTEGER PRIMARY KEY AUTOINCREMENT,
            action_audit_id    INTEGER NOT NULL,
            turn_token_prefix  TEXT NOT NULL,
            sender_jid         TEXT NOT NULL,
            sender_authority   TEXT NOT NULL,
            tool_name          TEXT NOT NULL,
            command_payload    TEXT NOT NULL,
            execution_status   TEXT NOT NULL,
            exit_code          INTEGER,
            duration_ms        INTEGER NOT NULL,
            prev_hash          TEXT NOT NULL,
            record_hash        TEXT NOT NULL,
            created_at_epoch   INTEGER NOT NULL
        )",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_tool_exec_sender 
         ON agent_tool_executions(sender_jid, created_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_tool_exec_name 
         ON agent_tool_executions(tool_name, created_at_epoch DESC)",
        [],
    )?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_tool_exec_hash 
         ON agent_tool_executions(record_hash)",
        [],
    )?;

    Ok(())
}
