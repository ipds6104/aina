//! Experience Reflection domain module inspired by Google Research Harness²
//! and Compositional Structure MDL Compression (arXiv:2610.20922v1).
//!
//! Stores and manages distilled, evidence-backed transferable lessons (`cue`, `lesson`, `evidence`, `confidence`),
//! plus compositional reuse (`reuse_count` / fan-out) and library refactoring lineage (`composed_from` / fan-in).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

fn default_reuse_count() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExperienceRecord {
    pub id: String,
    pub domain: String,
    pub cue: String,
    pub lesson: String,
    pub evidence: String,
    pub confidence: f64,
    pub task_id: Option<String>,
    pub created_at_epoch: i64,
    #[serde(default = "default_reuse_count")]
    pub reuse_count: u32,
    #[serde(default)]
    pub composed_from: Vec<String>,
    #[serde(default)]
    pub consolidated_into: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewExperienceRecord {
    pub domain: String,
    pub cue: String,
    pub lesson: String,
    pub evidence: String,
    pub confidence: Option<f64>,
    pub task_id: Option<String>,
}

impl ExperienceRecord {
    pub fn new(
        id: impl Into<String>,
        domain: impl Into<String>,
        cue: impl Into<String>,
        lesson: impl Into<String>,
        evidence: impl Into<String>,
        confidence: f64,
        task_id: Option<String>,
        created_at_epoch: i64,
    ) -> Self {
        Self {
            id: id.into(),
            domain: domain.into(),
            cue: cue.into(),
            lesson: lesson.into(),
            evidence: evidence.into(),
            confidence: confidence.clamp(0.0, 1.0),
            task_id,
            created_at_epoch,
            reuse_count: 1,
            composed_from: Vec::new(),
            consolidated_into: None,
        }
    }

    #[allow(dead_code)]
    pub fn with_composition(
        mut self,
        reuse_count: u32,
        composed_from: Vec<String>,
        consolidated_into: Option<String>,
    ) -> Self {
        self.reuse_count = reuse_count.max(1);
        self.composed_from = composed_from;
        self.consolidated_into = consolidated_into;
        self
    }

    /// Emits Markdown adhering to Harness² EXPERIENCE.md format.
    pub fn to_markdown(&self) -> String {
        let task_header = self.task_id.as_deref().unwrap_or(&self.id);
        let mut out = format!("# Experience — {}\n\n", task_header);
        out.push_str(&format!("- domain: `{}`\n", self.domain));
        out.push_str(&format!("- id: `{}`\n", self.id));
        out.push_str(&format!("- reuse_count: `{}`\n", self.reuse_count));
        if !self.composed_from.is_empty() {
            out.push_str(&format!("- composed_from: `{}`\n", self.composed_from.join(", ")));
        }
        out.push('\n');
        out.push_str("## Transferable lesson\n");
        out.push_str(&format!("- **cue**: {}\n", self.cue.trim()));
        out.push_str(&format!("- **lesson**: {}\n", self.lesson.trim()));
        out.push_str(&format!("- **evidence**: {}\n", self.evidence.trim()));
        out.push_str(&format!("- **confidence**: {:.2}\n", self.confidence));
        out
    }

    /// Parses Markdown in Harness² EXPERIENCE.md format into an ExperienceRecord.
    pub fn from_markdown(content: &str, id: &str, default_domain: &str) -> Option<Self> {
        let mut cue = None;
        let mut lesson = None;
        let mut evidence = None;
        let mut confidence = 1.0;
        let mut domain = default_domain.to_string();
        let mut task_id = None;
        let mut reuse_count: u32 = 1;
        let mut composed_from = Vec::new();

        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("# Experience — ") {
                let tid = rest.trim();
                if !tid.is_empty() {
                    task_id = Some(tid.to_string());
                }
            } else if let Some(rest) = trimmed.strip_prefix("- domain: `") {
                if let Some(dom) = rest.strip_suffix('`') {
                    domain = dom.to_string();
                }
            } else if let Some(rest) = trimmed.strip_prefix("- reuse_count: `") {
                if let Some(val) = rest.strip_suffix('`') {
                    if let Ok(r) = val.trim().parse::<u32>() {
                        reuse_count = r.max(1);
                    }
                }
            } else if let Some(rest) = trimmed.strip_prefix("- composed_from: `") {
                if let Some(val) = rest.strip_suffix('`') {
                    composed_from = val
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
            } else if let Some(rest) = trimmed.strip_prefix("- **cue**:") {
                cue = Some(rest.trim().to_string());
            } else if let Some(rest) = trimmed.strip_prefix("- **lesson**:") {
                lesson = Some(rest.trim().to_string());
            } else if let Some(rest) = trimmed.strip_prefix("- **evidence**:") {
                evidence = Some(rest.trim().to_string());
            } else if let Some(rest) = trimmed.strip_prefix("- **confidence**:") {
                if let Ok(c) = rest.trim().parse::<f64>() {
                    confidence = c;
                }
            }
        }

        if let (Some(c), Some(l), Some(e)) = (cue, lesson, evidence) {
            Some(Self {
                id: id.to_string(),
                domain,
                cue: c,
                lesson: l,
                evidence: e,
                confidence,
                task_id,
                created_at_epoch: 0,
                reuse_count,
                composed_from,
                consolidated_into: None,
            })
        } else {
            None
        }
    }
}

/// Klaster pengalaman serumpun yang dapat direfaktor menjadi 1 primitif abstraksi bersama (C > 0).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistillationCluster {
    pub domain: String,
    pub source_ids: Vec<String>,
    pub shared_tokens: Vec<String>,
    pub synthesized_cue: String,
    pub synthesized_lesson: String,
    pub merged_evidence: String,
    pub combined_confidence: f64,
    pub total_reuse_weight: u32,
}

/// Ringkasan hasil distilasi & identifikasi kandidat promosi skill dari Experience Library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperienceDistillSummary {
    pub total_active_before: usize,
    pub clusters_found: usize,
    pub consolidated_records_count: usize,
    pub applied: bool,
    pub promotion_candidates: Vec<ExperienceRecord>,
    pub clusters: Vec<DistillationCluster>,
}

/// Engine domain murni untuk kompresi pengalaman berbasis MDL (deduplikasi C ~ 0 & refaktorisasi klaster C > 0).
pub struct ExperienceConsolidator;

impl ExperienceConsolidator {
    const STOPWORDS: &'static [&'static str] = &[
        "yang", "dan", "atau", "untuk", "dari", "dengan", "pada", "dalam", "oleh", "adalah",
        "akan", "sudah", "belum", "tidak", "bukan", "juga", "agar", "supaya", "kalau", "jika",
        "bila", "saat", "ketika", "tolong", "mohon", "bantu", "coba", "aina", "bisa", "dapat",
        "cara", "buat", "cek", "lihat", "ini", "itu", "sini", "situ", "saja", "aja", "dong",
        "sih", "yaa", "mas", "bang", "mbak", "the", "and", "for", "with", "from", "that", "this",
        "when", "then", "into", "only", "must", "use", "using", "not", "are", "was", "were",
    ];

    /// Mendeteksi apakah teks hanya berupa template/placeholder kosong yang tidak layak disimpan
    /// ke Experience Library (mis. `<solusi perbaikan>`, `<solusi>`, `TBD`, `N/A`).
    pub fn is_placeholder_text(text: &str) -> bool {
        let t = text.trim();
        if t.is_empty() {
            return true;
        }
        let lower = t.to_lowercase();
        if (t.starts_with('<') && t.ends_with('>') && t.len() <= 80 && !t.contains('\n'))
            || lower.contains("<solusi")
            || lower.contains("<pelajaran")
            || lower.contains("<pemicu")
            || lower.contains("<isi_")
            || lower.contains("<isi ")
            || lower.contains("<ganti_")
            || lower.contains("<replace_")
            || lower.starts_with("jelaskan_akar_masalah")
            || lower == "isi_solusi_nyata"
        {
            return true;
        }
        matches!(
            lower.as_str(),
            "tbd" | "todo" | "n/a" | "none" | "placeholder" | "..." | "-" | "solusi perbaikan"
        )
    }

    /// Memvalidasi payload pengalaman baru agar placeholder/template tidak masuk ke database.
    pub fn validate_new_record(rec: &NewExperienceRecord) -> Result<(), String> {
        if Self::is_placeholder_text(&rec.cue) {
            return Err(format!(
                "Field `--cue` tidak valid (masih kosong atau placeholder: `{}`). Isi kondisi pemicu masalah yang spesifik.",
                rec.cue.trim()
            ));
        }
        if Self::is_placeholder_text(&rec.lesson) {
            return Err(format!(
                "Field `--lesson` tidak valid (masih kosong atau placeholder: `{}`). Isi akar masalah dan solusi perbaikan nyata, bukan template `<solusi ...>`.",
                rec.lesson.trim()
            ));
        }
        if Self::is_placeholder_text(&rec.evidence) {
            return Err(format!(
                "Field `--evidence` tidak valid (masih kosong atau placeholder: `{}`). Sertakan bukti verifikasi atau ID eksekusi nyata.",
                rec.evidence.trim()
            ));
        }
        Ok(())
    }

    /// Mengekstrak token bermakna (non-stopword, panjang >= 3) dari teks.
    pub fn significant_tokens(text: &str) -> BTreeSet<String> {
        text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .map(|w| w.trim().to_lowercase())
            .filter(|w| w.len() >= 3 && !Self::STOPWORDS.contains(&w.as_str()))
            .collect()
    }

    pub fn jaccard_similarity(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
        if a.is_empty() && b.is_empty() {
            return 1.0;
        }
        if a.is_empty() || b.is_empty() {
            return 0.0;
        }
        let inter = a.intersection(b).count();
        let union = a.union(b).count() as f64;
        let jaccard = (inter as f64) / union;
        if inter >= 3 {
            let min_len = a.len().min(b.len()) as f64;
            let overlap = (inter as f64) / min_len;
            jaccard.max(overlap)
        } else {
            jaccard
        }
    }

    /// Mengukur kesamaan antara `NewExperienceRecord` dan record eksisting di domain yang sama.
    /// Skor >= 0.55 menandakan `x_b` tersubsumsi oleh `x_a` (C ~ 0) sehingga cukup di-reinforce.
    pub fn subsumption_similarity(new_rec: &NewExperienceRecord, existing: &ExperienceRecord) -> f64 {
        let norm = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        if norm(&new_rec.cue) == norm(&existing.cue) || norm(&new_rec.lesson) == norm(&existing.lesson) {
            return 1.0;
        }
        let cue_sim = Self::jaccard_similarity(
            &Self::significant_tokens(&new_rec.cue),
            &Self::significant_tokens(&existing.cue),
        );
        let lesson_sim = Self::jaccard_similarity(
            &Self::significant_tokens(&new_rec.lesson),
            &Self::significant_tokens(&existing.lesson),
        );
        0.45 * cue_sim + 0.55 * lesson_sim
    }

    /// Mencari record aktif di domain sama yang mensubsumsi pengalaman baru.
    pub fn find_subsuming_record<'a>(
        new_rec: &NewExperienceRecord,
        existing: &'a [ExperienceRecord],
    ) -> Option<&'a ExperienceRecord> {
        if Self::is_placeholder_text(&new_rec.cue) || Self::is_placeholder_text(&new_rec.lesson) {
            return None;
        }
        let target_domain = new_rec.domain.trim().to_lowercase();
        let mut best: Option<(&ExperienceRecord, f64)> = None;
        for rec in existing {
            if rec.consolidated_into.is_some()
                || Self::is_placeholder_text(&rec.cue)
                || Self::is_placeholder_text(&rec.lesson)
            {
                continue;
            }
            if rec.domain.trim().to_lowercase() != target_domain {
                continue;
            }
            let score = Self::subsumption_similarity(new_rec, rec);
            if score >= 0.55 {
                if best.map(|(_, b)| score > b).unwrap_or(true) {
                    best = Some((rec, score));
                }
            }
        }
        best.map(|(r, _)| r)
    }

    /// Memeringkat record pengalaman relevan berdasarkan overlap token bermakna + `reuse_count` + `confidence`.
    pub fn rank_relevant_records(
        query: &str,
        records: &[ExperienceRecord],
        limit: usize,
    ) -> Vec<ExperienceRecord> {
        let q_tokens = Self::significant_tokens(query);
        let mut scored: Vec<(f64, &ExperienceRecord)> = records
            .iter()
            .filter(|r| {
                r.consolidated_into.is_none()
                    && !Self::is_placeholder_text(&r.cue)
                    && !Self::is_placeholder_text(&r.lesson)
            })
            .filter_map(|r| {
                let mut r_tokens = Self::significant_tokens(&r.cue);
                r_tokens.extend(Self::significant_tokens(&r.lesson));
                r_tokens.extend(Self::significant_tokens(&r.evidence));
                let overlap = q_tokens.intersection(&r_tokens).count();
                if overlap == 0 {
                    return None;
                }
                let reuse_boost = 1.0 + (1.0 + r.reuse_count as f64).ln();
                let score = (overlap as f64) * r.confidence.max(0.1) * reuse_boost;
                Some((score, r))
            })
            .collect();

        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.1.created_at_epoch.cmp(&a.1.created_at_epoch))
        });

        scored.into_iter().take(limit).map(|(_, r)| r.clone()).collect()
    }

    /// Mengidentifikasi klaster pengalaman aktif yang berbagi struktur bersama sehingga layak direfaktor
    /// menjadi satu primitif induksi komposisional (`composed_from`).
    pub fn analyze_distillation(records: &[ExperienceRecord]) -> ExperienceDistillSummary {
        let active: Vec<&ExperienceRecord> = records
            .iter()
            .filter(|r| {
                r.consolidated_into.is_none()
                    && !Self::is_placeholder_text(&r.cue)
                    && !Self::is_placeholder_text(&r.lesson)
            })
            .collect();

        let mut by_domain: BTreeMap<String, Vec<&ExperienceRecord>> = BTreeMap::new();
        for r in &active {
            by_domain
                .entry(r.domain.trim().to_lowercase())
                .or_default()
                .push(*r);
        }

        let mut clusters = Vec::new();
        let mut consolidated_count = 0usize;

        for (domain, items) in by_domain {
            let mut visited = vec![false; items.len()];
            for i in 0..items.len() {
                if visited[i] {
                    continue;
                }
                let mut group = vec![items[i]];
                visited[i] = true;
                let base_tokens = Self::record_tokens(items[i]);

                for j in (i + 1)..items.len() {
                    if visited[j] {
                        continue;
                    }
                    let other_tokens = Self::record_tokens(items[j]);
                    if base_tokens.intersection(&other_tokens).count() >= 3
                        && Self::jaccard_similarity(&base_tokens, &other_tokens) >= 0.25
                    {
                        visited[j] = true;
                        group.push(items[j]);
                    }
                }

                if group.len() >= 2 {
                    consolidated_count += group.len();
                    let shared: Vec<String> = group
                        .iter()
                        .skip(1)
                        .fold(Self::record_tokens(group[0]), |acc, rec| {
                            acc.intersection(&Self::record_tokens(rec))
                                .cloned()
                                .collect()
                        })
                        .into_iter()
                        .take(8)
                        .collect();

                    let source_ids: Vec<String> = group.iter().map(|r| r.id.clone()).collect();
                    let total_reuse_weight: u32 = group.iter().map(|r| r.reuse_count.max(1)).sum();
                    let combined_confidence = (group.iter().map(|r| r.confidence).sum::<f64>()
                        / group.len() as f64)
                        .min(1.0);

                    let synthesized_cue = format!(
                        "[Abstraksi {}] Pola berulang ({}): {}",
                        domain,
                        if shared.is_empty() {
                            group[0].cue.clone()
                        } else {
                            shared.join(", ")
                        },
                        group[0].cue
                    );

                    let distinct_lessons: Vec<String> = group
                        .iter()
                        .map(|r| r.lesson.trim().to_string())
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    let synthesized_lesson = distinct_lessons.join(" | ");

                    let distinct_evidence: Vec<String> = group
                        .iter()
                        .map(|r| r.evidence.trim().to_string())
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    let merged_evidence = distinct_evidence.join("; ");

                    clusters.push(DistillationCluster {
                        domain: group[0].domain.clone(),
                        source_ids,
                        shared_tokens: shared,
                        synthesized_cue,
                        synthesized_lesson,
                        merged_evidence,
                        combined_confidence,
                        total_reuse_weight,
                    });
                }
            }
        }

        let mut promotion_candidates: Vec<ExperienceRecord> = active
            .iter()
            .copied()
            .filter(|r| r.reuse_count >= 2 || !r.composed_from.is_empty())
            .cloned()
            .collect();
        promotion_candidates.sort_by(|a, b| b.reuse_count.cmp(&a.reuse_count));

        ExperienceDistillSummary {
            total_active_before: active.len(),
            clusters_found: clusters.len(),
            consolidated_records_count: consolidated_count,
            applied: false,
            promotion_candidates,
            clusters,
        }
    }

    fn record_tokens(rec: &ExperienceRecord) -> BTreeSet<String> {
        let mut t = Self::significant_tokens(&rec.cue);
        t.extend(Self::significant_tokens(&rec.lesson));
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_experience_markdown_roundtrip() {
        let record = ExperienceRecord::new(
            "exp_test_01",
            "coding_agent",
            "When executing 3D Blender render in PRoot ARM64 container",
            "Do not call blender directly; generate headless Python script or use generate_image",
            "Verified in task triage, avoiding exit code 127",
            0.95,
            Some("task_blender_01".to_string()),
            1731240000,
        );

        let md = record.to_markdown();
        assert!(md.contains("# Experience — task_blender_01"));
        assert!(md.contains("- **cue**: When executing 3D Blender render"));
        assert!(md.contains("- **confidence**: 0.95"));

        let parsed = ExperienceRecord::from_markdown(&md, "exp_test_01", "coding_agent").expect("Failed to parse");
        assert_eq!(parsed.id, "exp_test_01");
        assert_eq!(parsed.domain, "coding_agent");
        assert_eq!(parsed.task_id, Some("task_blender_01".to_string()));
        assert_eq!(parsed.cue, record.cue);
        assert_eq!(parsed.lesson, record.lesson);
        assert_eq!(parsed.evidence, record.evidence);
        assert!((parsed.confidence - 0.95).abs() < 1e-4);
    }

    #[test]
    fn test_experience_consolidator_subsumption_and_distillation() {
        let rec1 = ExperienceRecord::new(
            "exp_1",
            "whatsapp",
            "User mengirim link file lokal WhatsApp gagal dibaca",
            "Jangan pernah kirim link file:// di WhatsApp, kirim attachment langsung",
            "Audit chat #1",
            0.92,
            None,
            100,
        );
        let rec2 = ExperienceRecord::new(
            "exp_2",
            "whatsapp",
            "Balasan Excel memakai link file:// di WhatsApp tidak bisa dibuka penerima",
            "Hindari link file:// pada chat WhatsApp, unggah berkas Excel langsung",
            "Audit chat #2",
            0.96,
            None,
            200,
        );

        let similar_new = NewExperienceRecord {
            domain: "whatsapp".to_string(),
            cue: "Link file:// lokal di balasan WhatsApp tidak bisa dibuka".to_string(),
            lesson: "Jangan kirim link file:// di WhatsApp, kirim attachment berkas langsung".to_string(),
            evidence: "Audit chat #3".to_string(),
            confidence: Some(0.95),
            task_id: None,
        };

        let existing = vec![rec1.clone(), rec2.clone()];
        let subsumed = ExperienceConsolidator::find_subsuming_record(&similar_new, &existing);
        assert!(subsumed.is_some());

        let summary = ExperienceConsolidator::analyze_distillation(&existing);
        assert_eq!(summary.clusters_found, 1);
        assert_eq!(summary.clusters[0].source_ids.len(), 2);

        let ranked = ExperienceConsolidator::rank_relevant_records(
            "tolong kirimkan excel tanpa file lokal di whatsapp",
            &[rec1.clone().with_composition(5, vec![], None), rec2],
            2,
        );
        assert_eq!(ranked[0].id, "exp_1");
    }

    #[test]
    fn test_experience_consolidator_rejects_and_filters_placeholders() {
        assert!(ExperienceConsolidator::is_placeholder_text("<solusi perbaikan>"));
        assert!(ExperienceConsolidator::is_placeholder_text("<solusi>"));
        assert!(ExperienceConsolidator::is_placeholder_text("  TBD  "));
        assert!(ExperienceConsolidator::is_placeholder_text("JELASKAN_AKAR_MASALAH_DAN_SOLUSI_VERIFIED"));
        assert!(!ExperienceConsolidator::is_placeholder_text(
            "Tambahkan MIME ;type= pada curl upload .xlsx di wa_tool.py"
        ));

        let bad = NewExperienceRecord {
            domain: "system".to_string(),
            cue: "Cron job gagal: exit 1".to_string(),
            lesson: "<solusi perbaikan>".to_string(),
            evidence: "Tercatat di run #685".to_string(),
            confidence: Some(0.9),
            task_id: None,
        };
        assert!(ExperienceConsolidator::validate_new_record(&bad).is_err());

        let dirty1 = ExperienceRecord::new(
            "exp_dirty_1",
            "system",
            "Job A gagal: timeout",
            "<solusi perbaikan>",
            "Run #1",
            0.9,
            None,
            100,
        );
        let dirty2 = ExperienceRecord::new(
            "exp_dirty_2",
            "system",
            "Job B gagal: timeout",
            "<solusi perbaikan>",
            "Run #2",
            0.9,
            None,
            200,
        );
        let clean = ExperienceRecord::new(
            "exp_clean_1",
            "system",
            "Job C timeout saat curl",
            "Set --max-time 25 dan retry 2x pada curl endpoint",
            "Run #3",
            0.95,
            None,
            300,
        );

        let all = vec![dirty1, dirty2, clean];
        assert!(ExperienceConsolidator::find_subsuming_record(&bad, &all).is_none());

        let summary = ExperienceConsolidator::analyze_distillation(&all);
        assert_eq!(summary.total_active_before, 1);
        assert_eq!(summary.clusters_found, 0);

        let ranked = ExperienceConsolidator::rank_relevant_records("Job timeout curl", &all, 5);
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].id, "exp_clean_1");
    }
}
