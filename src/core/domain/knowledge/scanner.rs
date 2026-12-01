use super::parser::FrontmatterParser;
use super::{ActivityMetadata, UniversalDoc};
use std::path::Path;

/// Filesystem Document Discovery & Traversal Engine
pub struct DocumentScanner;

impl DocumentScanner {
    /// Detect if string matches a standard period pattern (e.g. 2026, 2026-09, 2026-Q1)
    pub fn is_period(s: &str) -> bool {
        (s.len() == 4 && s.chars().all(|c| c.is_ascii_digit()))
            || (s.len() == 7
                && s.chars().take(4).all(|c| c.is_ascii_digit())
                && &s[4..5] == "-"
                && s[5..].chars().all(|c| c.is_ascii_digit()))
            || (s.len() == 7 && s.chars().take(4).all(|c| c.is_ascii_digit()) && &s[4..6] == "-Q")
    }

    /// Scan universal documentation in `knowledge/universal/*.md`, root `facts.md`/`procedures.md`/`guidelines.md`,
    /// and optionally `<repo>/docs/*.md` when present in a plugged KB repository.
    pub fn scan_universal<P: AsRef<Path>>(workspace_dir: P) -> Vec<UniversalDoc> {
        let ws = workspace_dir.as_ref();
        let knowledge_dir = ws.join("knowledge");
        let root_docs_dir = ws.join("docs");
        if !knowledge_dir.is_dir() && !root_docs_dir.is_dir() && !ws.join("README.md").is_file() {
            return Vec::new();
        }

        let mut docs = Vec::new();
        let mut candidates = Vec::new();

        // 1. Files in knowledge/universal/ and/or <repo>/docs/
        for dir_cand in [knowledge_dir.join("universal"), root_docs_dir] {
            if dir_cand.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&dir_cand) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("md") {
                            candidates.push(path);
                        }
                    }
                }
            }
        }

        // 2. Standard top-level knowledge files
        if knowledge_dir.is_dir() {
            for fname in &["facts.md", "procedures.md", "guidelines.md"] {
                let p = knowledge_dir.join(fname);
                if p.is_file() {
                    candidates.push(p);
                }
            }
        } else if ws.join("README.md").is_file() {
            candidates.push(ws.join("README.md"));
        }

        for path in candidates {
            let filename = path.file_name().unwrap().to_string_lossy().to_string();
            if let Ok(content) = std::fs::read_to_string(&path) {
                let (fm, body) = FrontmatterParser::parse(&content);

                let title = fm
                    .as_ref()
                    .and_then(|m| m.get("title").or_else(|| m.get("nama")))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| {
                        body.lines()
                            .find(|l| l.starts_with("# "))
                            .map(|l| l[2..].trim().to_string())
                            .unwrap_or_else(|| filename.clone())
                    });

                let summary = fm
                    .as_ref()
                    .and_then(|m| m.get("summary").or_else(|| m.get("deskripsi")))
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| {
                        body.lines()
                            .filter(|l| !l.is_empty() && !l.starts_with('#'))
                            .take(2)
                            .collect::<Vec<_>>()
                            .join(" ")
                    });

                let rel_path = path
                    .strip_prefix(ws)
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|_| format!("knowledge/{}", filename));

                docs.push(UniversalDoc {
                    filename,
                    title,
                    summary,
                    path: rel_path,
                });
            }
        }

        docs.sort_by(|a, b| a.filename.cmp(&b.filename));
        docs
    }

    fn resolve_doc_file(dir: &Path) -> Option<std::path::PathBuf> {
        let readme = dir.join("README.md");
        if readme.is_file() {
            return Some(readme);
        }
        let index = dir.join("index.md");
        if index.is_file() {
            return Some(index);
        }
        None
    }

    fn parse_activity_doc(
        ws: &Path,
        doc_path: &Path,
        slug: &str,
        periode: &str,
    ) -> Option<ActivityMetadata> {
        let content = std::fs::read_to_string(doc_path).ok()?;
        let (fm, _) = FrontmatterParser::parse(&content);
        let rel_path = doc_path
            .strip_prefix(ws)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| doc_path.to_string_lossy().to_string());

        let act = if let Some(m) = fm {
            let deadline_str = m
                .get("deadline")
                .and_then(|v| v.as_str())
                .map(String::from)
                .or_else(|| {
                    m.get("deadlines").and_then(|v| v.as_sequence()).and_then(|seq| {
                        seq.first().and_then(|item| {
                            item.get("tanggal")
                                .or_else(|| item.get("date"))
                                .or_else(|| item.get("deadline"))
                                .and_then(|d| d.as_str())
                                .map(String::from)
                        })
                    })
                });

            ActivityMetadata {
                nama: m
                    .get("nama")
                    .and_then(|v| v.as_str())
                    .unwrap_or(slug)
                    .to_string(),
                periode: m
                    .get("periode")
                    .and_then(|v| v.as_str())
                    .unwrap_or(periode)
                    .to_string(),
                status: m
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("active")
                    .to_string(),
                pic: m
                    .get("pic")
                    .or_else(|| m.get("peran"))
                    .and_then(|v| v.as_str())
                    .map(String::from),
                deadline: deadline_str,
                kategori: m
                    .get("kategori")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                path: Some(rel_path),
            }
        } else {
            ActivityMetadata {
                nama: slug.replace('-', " "),
                periode: periode.to_string(),
                status: "active".to_string(),
                pic: None,
                deadline: None,
                kategori: None,
                path: Some(rel_path),
            }
        };

        Some(act)
    }

    /// Scan activities across `knowledge/kegiatan/`, `knowledge/activities/`,
    /// and root `kegiatan/`/`activities/`/`projects/` layouts (both depth-1 and depth-2),
    /// deduplicating overlapping `(slug, periode)` entries while preserving primary `knowledge/` priority.
    pub fn scan_activities<P: AsRef<Path>>(workspace_dir: P) -> Vec<ActivityMetadata> {
        let ws = workspace_dir.as_ref();
        let mut activities = Vec::new();
        let mut seen_keys = std::collections::HashSet::new();

        let base_dirs = [
            ws.join("knowledge").join("kegiatan"),
            ws.join("knowledge").join("activities"),
            ws.join("kegiatan"),
            ws.join("activities"),
            ws.join("projects"),
        ];

        for base in base_dirs {
            if !base.is_dir() {
                continue;
            }

            if let Ok(entries) = std::fs::read_dir(&base) {
                let mut level1: Vec<_> = entries.flatten().map(|e| e.path()).collect();
                level1.sort();

                for p1 in level1 {
                    if !p1.is_dir()
                        || p1
                            .file_name()
                            .map(|n| n.to_string_lossy().starts_with('.'))
                            .unwrap_or(true)
                    {
                        continue;
                    }

                    let name1 = p1.file_name().unwrap().to_string_lossy().to_string();

                    // Depth-1 layout: `<base>/<slug>/README.md|index.md`
                    if let Some(doc_path) = Self::resolve_doc_file(&p1) {
                        if let Some(act) = Self::parse_activity_doc(ws, &doc_path, &name1, "active") {
                            let dedup_key = format!(
                                "{}::{}",
                                name1.to_lowercase(),
                                act.periode.to_lowercase()
                            );
                            if seen_keys.insert(dedup_key) {
                                activities.push(act);
                            }
                        }
                    }

                    // Depth-2 layout: `<base>/<slug>/<periode>/README.md|index.md`
                    if let Ok(sub_entries) = std::fs::read_dir(&p1) {
                        let mut level2: Vec<_> = sub_entries.flatten().map(|e| e.path()).collect();
                        level2.sort();

                        for p2 in level2 {
                            if !p2.is_dir()
                                || p2
                                    .file_name()
                                    .map(|n| n.to_string_lossy().starts_with('.'))
                                    .unwrap_or(true)
                            {
                                continue;
                            }

                            if let Some(doc_path) = Self::resolve_doc_file(&p2) {
                                let name2 = p2.file_name().unwrap().to_string_lossy().to_string();
                                let (periode, slug) = if Self::is_period(&name2) {
                                    (name2, name1.clone())
                                } else {
                                    (name1.clone(), name2)
                                };

                                if let Some(act) = Self::parse_activity_doc(ws, &doc_path, &slug, &periode) {
                                    let dedup_key = format!(
                                        "{}::{}",
                                        slug.to_lowercase(),
                                        act.periode.to_lowercase()
                                    );
                                    if seen_keys.insert(dedup_key) {
                                        activities.push(act);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        activities.sort_by(|a, b| {
            b.periode
                .cmp(&a.periode)
                .then_with(|| a.nama.cmp(&b.nama))
        });
        activities
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SCANNER_COUNTER: AtomicUsize = AtomicUsize::new(1);

    #[test]
    fn test_scan_activities_multi_root_depth1_depth2_and_dedup() {
        let id = SCANNER_COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("aina_scanner_phase23_{}", id));
        let _ = std::fs::remove_dir_all(&root);

        // Primary knowledge/kegiatan depth-2
        let pri = root.join("knowledge").join("kegiatan").join("annual-audit").join("2026");
        std::fs::create_dir_all(&pri).unwrap();
        std::fs::write(
            pri.join("README.md"),
            "---\nnama: Audit Tahunan Primary\nperiode: 2026\nstatus: active\n---\nPrimary",
        )
        .unwrap();

        // Duplicate in repo-root kegiatan/2026 should be deduplicated in favor of knowledge/kegiatan/
        let dup = root.join("kegiatan").join("annual-audit").join("2026");
        std::fs::create_dir_all(&dup).unwrap();
        std::fs::write(
            dup.join("README.md"),
            "---\nnama: Audit Tahunan Duplikat\nperiode: 2026\nstatus: active\n---\nDup",
        )
        .unwrap();

        // Unique depth-1 activity in repo-root kegiatan/
        let d1 = root.join("kegiatan").join("team-runbook");
        std::fs::create_dir_all(&d1).unwrap();
        std::fs::write(
            d1.join("README.md"),
            "---\nnama: Team Runbook\nperiode: 2026-Q4\nstatus: active\n---\nDepth 1 doc",
        )
        .unwrap();

        let scanned = DocumentScanner::scan_activities(&root);
        assert_eq!(scanned.len(), 2);
        let audit = scanned.iter().find(|a| a.periode == "2026").unwrap();
        assert_eq!(audit.nama, "Audit Tahunan Primary");
        assert!(scanned.iter().any(|a| a.nama == "Team Runbook"));

        let _ = std::fs::remove_dir_all(&root);
    }
}
