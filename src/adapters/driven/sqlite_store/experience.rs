use crate::core::domain::{
    ExperienceConsolidator, ExperienceDistillSummary, ExperienceRecord, NewExperienceRecord,
};
use rusqlite::{params, Connection, Row};

fn map_experience_row(row: &Row<'_>) -> rusqlite::Result<ExperienceRecord> {
    let reuse_raw: i64 = row.get(8).unwrap_or(1);
    let composed_raw: String = row.get(9).unwrap_or_else(|_| "[]".to_string());
    let composed_from: Vec<String> = serde_json::from_str(&composed_raw).unwrap_or_default();
    let consolidated_into: Option<String> = row.get(10).unwrap_or(None);

    Ok(ExperienceRecord {
        id: row.get(0)?,
        domain: row.get(1)?,
        cue: row.get(2)?,
        lesson: row.get(3)?,
        evidence: row.get(4)?,
        confidence: row.get(5)?,
        task_id: row.get(6)?,
        created_at_epoch: row.get(7)?,
        reuse_count: reuse_raw.max(1) as u32,
        composed_from,
        consolidated_into,
    })
}

fn current_epoch_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn generate_experience_id(now: i64) -> String {
    let r = rand::random::<u32>().to_string();
    let suffix_len = 6.min(r.len());
    format!("exp_{}_{}", now, &r[..suffix_len])
}

/// Mencatat pengalaman baru dengan gerbang MDL subsumption:
/// jika pelajaran serupa sudah ada pada domain yang sama (`C ~ 0`),
/// perkuat `reuse_count` & `evidence` record lama alih-alih menumpuk duplikasi IID.
pub fn record_experience(conn: &Connection, exp: &NewExperienceRecord) -> anyhow::Result<String> {
    if let Err(msg) = ExperienceConsolidator::validate_new_record(exp) {
        anyhow::bail!("{}", msg);
    }

    let now = current_epoch_secs();
    let confidence = exp.confidence.unwrap_or(1.0).clamp(0.0, 1.0);

    let active_in_domain = list_experiences(conn, Some(&exp.domain), 200)?;
    if let Some(existing) = ExperienceConsolidator::find_subsuming_record(exp, &active_in_domain) {
        let new_reuse = existing.reuse_count.saturating_add(1);
        let trimmed_ev = exp.evidence.trim();
        let merged_evidence = if trimmed_ev.is_empty() || existing.evidence.contains(trimmed_ev) {
            existing.evidence.clone()
        } else {
            let combined = format!("{} | {}", existing.evidence.trim(), trimmed_ev);
            combined.chars().take(1200).collect()
        };
        let merged_confidence = ((existing.confidence + confidence) / 2.0)
            .max(existing.confidence)
            .clamp(0.0, 1.0);

        conn.execute(
            "UPDATE experience_records
             SET reuse_count = ?1, evidence = ?2, confidence = ?3, created_at_epoch = ?4
             WHERE id = ?5",
            params![
                new_reuse as i64,
                merged_evidence,
                merged_confidence,
                now,
                existing.id,
            ],
        )?;
        return Ok(existing.id.clone());
    }

    let id = generate_experience_id(now);
    conn.execute(
        "INSERT INTO experience_records (
            id, domain, cue, lesson, evidence, confidence, task_id, created_at_epoch, reuse_count, composed_from_json, consolidated_into
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, '[]', NULL)",
        params![
            id,
            exp.domain,
            exp.cue.trim(),
            exp.lesson.trim(),
            exp.evidence.trim(),
            confidence,
            exp.task_id,
            now,
        ],
    )?;

    Ok(id)
}

pub fn get_experience(conn: &Connection, id: &str) -> anyhow::Result<Option<ExperienceRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, domain, cue, lesson, evidence, confidence, task_id, created_at_epoch, reuse_count, composed_from_json, consolidated_into
         FROM experience_records WHERE id = ?1",
    )?;

    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(map_experience_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn search_experiences(
    conn: &Connection,
    query: &str,
    domain: Option<&str>,
    limit: usize,
) -> anyhow::Result<Vec<ExperienceRecord>> {
    let active_records = list_experiences(conn, domain, 250)?;
    let mut ranked = ExperienceConsolidator::rank_relevant_records(query, &active_records, limit);

    // Fallback substring check when query uses short non-alphanumeric phrases or empty stopword-only input
    if ranked.is_empty() && !query.trim().is_empty() {
        let q_lower = query.trim().to_lowercase();
        ranked = active_records
            .into_iter()
            .filter(|r| {
                r.cue.to_lowercase().contains(&q_lower)
                    || r.lesson.to_lowercase().contains(&q_lower)
                    || r.evidence.to_lowercase().contains(&q_lower)
            })
            .take(limit)
            .collect();
    }

    Ok(ranked)
}

pub fn list_experiences(
    conn: &Connection,
    domain: Option<&str>,
    limit: usize,
) -> anyhow::Result<Vec<ExperienceRecord>> {
    let mut records = Vec::new();
    if let Some(dom) = domain {
        let mut stmt = conn.prepare(
            "SELECT id, domain, cue, lesson, evidence, confidence, task_id, created_at_epoch, reuse_count, composed_from_json, consolidated_into
             FROM experience_records
             WHERE domain = ?1 AND consolidated_into IS NULL
             ORDER BY reuse_count DESC, created_at_epoch DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![dom, limit as i64], map_experience_row)?;
        for r in rows {
            records.push(r?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT id, domain, cue, lesson, evidence, confidence, task_id, created_at_epoch, reuse_count, composed_from_json, consolidated_into
             FROM experience_records
             WHERE consolidated_into IS NULL
             ORDER BY reuse_count DESC, created_at_epoch DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], map_experience_row)?;
        for r in rows {
            records.push(r?);
        }
    }
    Ok(records)
}

/// Menjalankan analisis distilasi MDL; jika `apply == true`, mengonsolidasikan klaster
/// menjadi record induk dengan `composed_from` dan menandai record anak `consolidated_into`.
pub fn distill_experiences(
    conn: &Connection,
    apply: bool,
) -> anyhow::Result<ExperienceDistillSummary> {
    let active = list_experiences(conn, None, 500)?;
    let mut summary = ExperienceConsolidator::analyze_distillation(&active);

    if apply && !summary.clusters.is_empty() {
        let now = current_epoch_secs();
        for cluster in &summary.clusters {
            let parent_id = generate_experience_id(now);
            let composed_json = serde_json::to_string(&cluster.source_ids)?;
            conn.execute(
                "INSERT INTO experience_records (
                    id, domain, cue, lesson, evidence, confidence, task_id, created_at_epoch, reuse_count, composed_from_json, consolidated_into
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL)",
                params![
                    parent_id,
                    cluster.domain,
                    cluster.synthesized_cue,
                    cluster.synthesized_lesson,
                    cluster.merged_evidence,
                    cluster.combined_confidence,
                    Some(format!("distill_{}", now)),
                    now,
                    cluster.total_reuse_weight as i64,
                    composed_json,
                ],
            )?;

            for child_id in &cluster.source_ids {
                conn.execute(
                    "UPDATE experience_records SET consolidated_into = ?1 WHERE id = ?2",
                    params![parent_id, child_id],
                )?;
            }
        }
        summary.applied = true;
    }

    Ok(summary)
}
