//! Agnostic Pluggable Knowledge Base Repository Engine.
//!
//! Decouples the runtime scratch workspace (`AGENT_WORKSPACE`) from an external
//! Git-backed Knowledge Base repository so users can mount their own KB repo
//! (along with its domain guidelines and skills) without cross-contamination.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tracing::info;

const KB_MOUNT_FILENAME: &str = "kb_mount.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KbMountState {
    pub kb_dir: String,
    #[serde(default)]
    pub git_remote: Option<String>,
    pub plugged_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KbSkillEntry {
    pub name: String,
    pub description: String,
    pub skill_md_path: String,
    pub source_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KbPlugStatus {
    pub is_plugged: bool,
    pub effective_kb_dir: String,
    pub workspace_dir: String,
    pub git_remote: Option<String>,
    pub connected_skills: Vec<String>,
    pub has_knowledge_dir: bool,
    pub has_index_md: bool,
    pub has_guidelines_md: bool,
    pub duplicate_workspace_kb: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompositionProbeFinding {
    pub scale: String,    // "micro" | "meso" | "macro"
    pub code: String,     // deterministic rule code
    pub severity: String, // "WARN" | "INFO"
    pub target: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompositionProbeReport {
    pub is_clean: bool,
    pub warnings_count: usize,
    pub skills_checked: usize,
    pub findings: Vec<CompositionProbeFinding>,
}

pub struct KbPlugEngine;

impl KbPlugEngine {
    /// Resolves candidate paths where `kb_mount.json` may live across daemon and CLI invocations.
    fn mount_state_candidates(workspace_dir: &Path, data_dir_hint: Option<&Path>) -> Vec<PathBuf> {
        let mut cands = Vec::new();
        cands.push(workspace_dir.join(".agents").join(KB_MOUNT_FILENAME));
        if let Some(d) = data_dir_hint {
            cands.push(d.join(KB_MOUNT_FILENAME));
        }
        if let Ok(db_path) = std::env::var("DATABASE_PATH") {
            if let Some(parent) = Path::new(db_path.trim()).parent() {
                if !parent.as_os_str().is_empty() {
                    cands.push(parent.join(KB_MOUNT_FILENAME));
                }
            }
        }
        let app_data = PathBuf::from("/app/data");
        if app_data.is_dir() {
            cands.push(app_data.join(KB_MOUNT_FILENAME));
        }
        if let Some(rel_data) = workspace_dir.parent().and_then(|p| p.parent()).map(|r| r.join("data")) {
            if rel_data.is_dir() {
                cands.push(rel_data.join(KB_MOUNT_FILENAME));
            }
        }
        cands
    }

    /// Reads the active `KbMountState` descriptor if present and valid.
    pub fn read_mount_state(workspace_dir: &Path, data_dir_hint: Option<&Path>) -> Option<KbMountState> {
        for cand in Self::mount_state_candidates(workspace_dir, data_dir_hint) {
            if let Ok(raw) = std::fs::read_to_string(&cand) {
                if let Ok(state) = serde_json::from_str::<KbMountState>(&raw) {
                    let kb_path = Path::new(&state.kb_dir);
                    if kb_path.is_dir() {
                        return Some(state);
                    }
                }
            }
        }
        None
    }

    /// Resolves the authoritative Knowledge Base directory.
    ///
    /// Priority:
    /// 1. `AINA_KB_DIR` / `KNOWLEDGE_BASE_DIR` env vars
    /// 2. Persisted `kb_mount.json` (workspace `.agents/` or runtime `data/`)
    /// 3. Symlinked `<workspace>/knowledge` pointing to an external repository
    /// 4. Auto-cloned `/app/data/knowledge-base` when present
    /// 5. Fallback to `<workspace>` itself (standalone mode)
    pub fn resolve_effective_kb_dir(workspace_dir: &Path, data_dir_hint: Option<&Path>) -> PathBuf {
        for key in ["AINA_KB_DIR", "KNOWLEDGE_BASE_DIR", "AGENT_KB_DIR"] {
            if let Ok(val) = std::env::var(key) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    let p = PathBuf::from(trimmed);
                    if p.is_dir() {
                        return std::fs::canonicalize(&p).unwrap_or(p);
                    }
                }
            }
        }

        if let Some(state) = Self::read_mount_state(workspace_dir, data_dir_hint) {
            let p = PathBuf::from(&state.kb_dir);
            if p.is_dir() {
                return std::fs::canonicalize(&p).unwrap_or(p);
            }
        }

        let ws_kb = workspace_dir.join("knowledge");
        if ws_kb
            .symlink_metadata()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
        {
            if let Ok(canon_kb) = std::fs::canonicalize(&ws_kb) {
                let canon_ws = std::fs::canonicalize(workspace_dir)
                    .unwrap_or_else(|_| workspace_dir.to_path_buf());
                if !canon_kb.starts_with(&canon_ws) {
                    if canon_kb.file_name().and_then(|n| n.to_str()) == Some("knowledge") {
                        if let Some(parent) = canon_kb.parent() {
                            return parent.to_path_buf();
                        }
                    }
                    return canon_kb;
                }
            }
        }

        let default_cloned = Path::new("/app/data/knowledge-base");
        if default_cloned.join(".git").exists() || default_cloned.join("knowledge").is_dir() {
            return std::fs::canonicalize(default_cloned).unwrap_or_else(|_| default_cloned.to_path_buf());
        }

        std::fs::canonicalize(workspace_dir).unwrap_or_else(|_| workspace_dir.to_path_buf())
    }

    pub fn is_external_kb_plugged(workspace_dir: &Path, kb_dir: &Path) -> bool {
        let canon_ws = std::fs::canonicalize(workspace_dir)
            .unwrap_or_else(|_| workspace_dir.to_path_buf());
        let canon_kb = std::fs::canonicalize(kb_dir).unwrap_or_else(|_| kb_dir.to_path_buf());
        canon_ws != canon_kb
    }

    fn is_git_url(input: &str) -> bool {
        let t = input.trim();
        t.starts_with("https://")
            || t.starts_with("http://")
            || t.starts_with("ssh://")
            || t.starts_with("git@")
    }

    fn default_clone_target(workspace_dir: &Path, data_dir_hint: Option<&Path>, git_url: &str) -> PathBuf {
        if let Some(d) = data_dir_hint {
            return d.join("knowledge-base");
        }
        if Path::new("/app/data").is_dir() {
            return PathBuf::from("/app/data/knowledge-base");
        }
        let slug = git_url
            .trim_end_matches('/')
            .trim_end_matches(".git")
            .split(['/', ':'])
            .last()
            .filter(|s| !s.is_empty())
            .unwrap_or("knowledge-base");
        workspace_dir
            .parent()
            .unwrap_or_else(|| Path::new("workspaces"))
            .join(slug)
    }

    fn resolve_local_candidate(workspace_dir: &Path, input: &str) -> PathBuf {
        let raw = PathBuf::from(input.trim());
        if raw.is_dir() {
            return raw;
        }
        let rel_ws = workspace_dir.join(input.trim());
        if rel_ws.is_dir() {
            return rel_ws;
        }
        if let Ok(root_env) = std::env::var("AINA_WORKSPACES_DIR") {
            let cand = Path::new(&root_env).join(input.trim());
            if cand.is_dir() {
                return cand;
            }
        }
        if let Some(parent) = workspace_dir.parent() {
            let sibling = parent.join(input.trim());
            if sibling.is_dir() {
                return sibling;
            }
        }
        raw
    }

    /// Reads YAML frontmatter `description` (supports single-line & multiline `>-` / `|`) from a `SKILL.md`.
    pub fn extract_skill_description(skill_md: &Path) -> String {
        if let Ok(content) = std::fs::read_to_string(skill_md) {
            let mut lines = content.lines();
            while let Some(line) = lines.next() {
                let trimmed = line.trim();
                if trimmed.starts_with("description:") {
                    let after_prefix = trimmed.trim_start_matches("description:").trim();
                    let after_block = after_prefix
                        .trim_start_matches(">-")
                        .trim_start_matches('>')
                        .trim_start_matches('|')
                        .trim();
                    if !after_block.is_empty() {
                        return after_block.to_string();
                    }
                    if let Some(next_line) = lines.next() {
                        let next_trimmed = next_line.trim();
                        if !next_trimmed.is_empty() {
                            return next_trimmed.to_string();
                        }
                    }
                }
            }
        }
        "Skill terpasang".to_string()
    }

    /// Scans a skill root directory (`<root>/<skill_name>/SKILL.md`) into structured entries.
    pub fn scan_skills_directory(dir: &Path) -> Vec<KbSkillEntry> {
        let mut entries_out = Vec::new();
        let Ok(read_dir) = std::fs::read_dir(dir) else {
            return entries_out;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let skill_md = path.join("SKILL.md");
                if skill_md.is_file() {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let description = Self::extract_skill_description(&skill_md);
                    entries_out.push(KbSkillEntry {
                        name,
                        description,
                        skill_md_path: skill_md.to_string_lossy().to_string(),
                        source_dir: path.to_string_lossy().to_string(),
                    });
                }
            }
        }
        entries_out.sort_by(|a, b| a.name.cmp(&b.name));
        entries_out
    }

    /// Scans both `<kb_dir>/.agents/skills` and `<kb_dir>/skills` for domain skills bundled inside a KB repo.
    pub fn scan_kb_skills(kb_dir: &Path) -> Vec<KbSkillEntry> {
        let mut seen = BTreeSet::new();
        let mut combined = Vec::new();
        for sub in [kb_dir.join(".agents").join("skills"), kb_dir.join("skills")] {
            if sub.is_dir() {
                for item in Self::scan_skills_directory(&sub) {
                    if seen.insert(item.name.clone()) {
                        combined.push(item);
                    }
                }
            }
        }
        combined
    }

    /// Extracts a concise heading TOC and file pointer from `<kb_dir>/GEMINI.md` or `<kb_dir>/knowledge/guidelines.md`.
    pub fn load_kb_guidelines_summary(kb_dir: &Path) -> Option<(String, String)> {
        let candidates = [
            kb_dir.join("GEMINI.md"),
            kb_dir.join("knowledge").join("guidelines.md"),
        ];
        for path in candidates {
            if path.is_file() {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let headings: Vec<String> = content
                        .lines()
                        .filter_map(|l| {
                            let t = l.trim();
                            if t.starts_with("# ") || t.starts_with("## ") {
                                Some(format!("• {}", t.trim_start_matches('#').trim()))
                            } else {
                                None
                            }
                        })
                        .take(18)
                        .collect();
                    let summary = if headings.is_empty() {
                        content.chars().take(600).collect()
                    } else {
                        headings.join("\n")
                    };
                    return Some((path.to_string_lossy().to_string(), summary));
                }
            }
        }
        None
    }

    fn default_global_agy_config_dir() -> Option<PathBuf> {
        if let Ok(override_dir) = std::env::var("AINA_GLOBAL_AGY_CONFIG_DIR") {
            let trimmed = override_dir.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed));
            }
        }
        if cfg!(test) {
            return None;
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        Some(PathBuf::from(home).join(".gemini").join("config"))
    }

    /// Writes workspace-contained `.agents/skills.json` (strictly respecting `agy >= 1.5.27`
    /// workspace-root containment) and optionally updates global `~/.gemini/config/skills.json`
    /// with out-of-workspace absolute skill roots (core, persistent custom skills, plugged KB).
    pub fn write_skills_manifests(
        workspace_dir: &Path,
        kb_dir: Option<&Path>,
        global_config_dir: Option<&Path>,
    ) {
        let ws_canon = std::fs::canonicalize(workspace_dir).unwrap_or_else(|_| workspace_dir.to_path_buf());
        let is_within_ws = |cand: &Path| -> bool {
            let resolved = std::fs::canonicalize(cand).unwrap_or_else(|_| cand.to_path_buf());
            resolved.starts_with(&ws_canon)
        };

        let mut ws_entries: Vec<String> = Vec::new();
        let ws_skills_sub = workspace_dir.join("skills");
        if !ws_skills_sub.exists() || is_within_ws(&ws_skills_sub) {
            ws_entries.push("skills".to_string());
        }

        let mut global_entries: Vec<String> = Vec::new();
        for ext in ["/app/skills", "/app/data/custom-skills"] {
            if Path::new(ext).is_dir() {
                global_entries.push(ext.to_string());
            }
        }

        if let Some(kb) = kb_dir {
            for kb_sub in [kb.join(".agents").join("skills"), kb.join("skills")] {
                if kb_sub.is_dir() {
                    if is_within_ws(&kb_sub) {
                        if let Ok(canon) = std::fs::canonicalize(&kb_sub) {
                            if let Ok(rel) = canon.strip_prefix(&ws_canon) {
                                let rel_str = rel.to_string_lossy().to_string();
                                if !rel_str.is_empty() && !ws_entries.contains(&rel_str) {
                                    ws_entries.push(rel_str);
                                }
                            }
                        }
                    } else {
                        let s = kb_sub.to_string_lossy().to_string();
                        if !global_entries.contains(&s) {
                            global_entries.push(s);
                        }
                    }
                }
            }
        }

        let agents_dir = workspace_dir.join(".agents");
        let _ = std::fs::create_dir_all(&agents_dir);
        let ws_payload = serde_json::json!({
            "entries": ws_entries.into_iter().map(|p| serde_json::json!({ "path": p })).collect::<Vec<_>>()
        });
        if let Ok(pretty) = serde_json::to_string_pretty(&ws_payload) {
            let _ = std::fs::write(agents_dir.join("skills.json"), format!("{}\n", pretty));
        }

        if let Some(gdir) = global_config_dir {
            let _ = std::fs::create_dir_all(gdir);
            let global_payload = serde_json::json!({
                "entries": global_entries.into_iter().map(|p| serde_json::json!({ "path": p })).collect::<Vec<_>>()
            });
            if let Ok(pretty) = serde_json::to_string_pretty(&global_payload) {
                let _ = std::fs::write(gdir.join("skills.json"), format!("{}\n", pretty));
            }
        }
    }

    /// Connects skills found inside `<kb_dir>` into `<workspace>/.agents/skills/` and updates `skills.json`.
    /// Never overwrites real non-symlink built-in skill directories.
    pub fn sync_plugged_kb_skills(workspace_dir: &Path, kb_dir: &Path) -> Vec<String> {
        let skills = Self::scan_kb_skills(kb_dir);
        let ws_skills_dir = workspace_dir.join(".agents").join("skills");
        let _ = std::fs::create_dir_all(&ws_skills_dir);
        let mut linked = Vec::new();

        #[cfg(unix)]
        for sk in &skills {
            let link_path = ws_skills_dir.join(&sk.name);
            let exists_real_dir = link_path
                .symlink_metadata()
                .map(|m| !m.file_type().is_symlink() && m.is_dir())
                .unwrap_or(false);
            if exists_real_dir {
                continue;
            }
            if link_path.symlink_metadata().is_ok() {
                let _ = std::fs::remove_file(&link_path).or_else(|_| std::fs::remove_dir_all(&link_path));
            }
            if std::os::unix::fs::symlink(&sk.source_dir, &link_path).is_ok() {
                linked.push(sk.name.clone());
            }
        }

        let global_dir = Self::default_global_agy_config_dir();
        Self::write_skills_manifests(workspace_dir, Some(kb_dir), global_dir.as_deref());

        linked
    }

    /// Plugs an external local directory or remote Git URL as the active Knowledge Base.
    pub fn plug_kb(
        workspace_dir: &Path,
        data_dir_hint: Option<&Path>,
        target_or_url: &str,
        custom_dest: Option<&Path>,
    ) -> anyhow::Result<KbPlugStatus> {
        let trimmed = target_or_url.trim();
        if trimmed.is_empty() {
            anyhow::bail!("Path direktori atau URL Git repository Knowledge Base wajib diisi.");
        }

        let kb_path = if Self::is_git_url(trimmed) {
            let dest = custom_dest
                .map(PathBuf::from)
                .unwrap_or_else(|| Self::default_clone_target(workspace_dir, data_dir_hint, trimmed));
            if dest.join(".git").exists() {
                info!("Updating existing plugged KB repository at {:?}", dest);
                let _ = std::process::Command::new("git")
                    .current_dir(&dest)
                    .args(["pull", "--rebase", "--autostash"])
                    .output();
            } else {
                if dest.exists() && std::fs::read_dir(&dest).map(|mut d| d.next().is_some()).unwrap_or(false) {
                    anyhow::bail!("Direktori tujuan clone {:?} sudah ada dan tidak kosong.", dest);
                }
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                super::WorkspaceEngine::clone_workspace(trimmed, &dest)?;
            }
            dest
        } else {
            let cand = Self::resolve_local_candidate(workspace_dir, trimmed);
            if !cand.is_dir() {
                anyhow::bail!("Direktori Knowledge Base tidak ditemukan: {:?}", cand);
            }
            cand
        };

        let canon_kb = std::fs::canonicalize(&kb_path).unwrap_or(kb_path);
        let ws_info = super::WorkspaceEngine::get_workspace_info(&canon_kb);

        if canon_kb.join("knowledge").is_dir() && !canon_kb.join("knowledge").join("index.md").is_file() {
            let _ = super::KnowledgeEngine::groom_knowledge_base(&canon_kb);
        }

        let now_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let mount = KbMountState {
            kb_dir: canon_kb.to_string_lossy().to_string(),
            git_remote: ws_info.git_remote.clone(),
            plugged_at: now_epoch,
        };

        let _ = std::fs::create_dir_all(workspace_dir.join(".agents"));
        let raw_json = serde_json::to_string_pretty(&mount)?;
        for cand in Self::mount_state_candidates(workspace_dir, data_dir_hint) {
            if let Some(parent) = cand.parent() {
                if parent.is_dir() || cand.starts_with(workspace_dir) || data_dir_hint.is_some_and(|d| cand.starts_with(d)) {
                    let _ = std::fs::create_dir_all(parent);
                    let _ = std::fs::write(&cand, format!("{}\n", raw_json));
                }
            }
        }

        Self::sync_plugged_kb_skills(workspace_dir, &canon_kb);

        // Non-destructively symlink `<workspace>/knowledge` -> `<kb>/knowledge` when workspace has no real KB dir yet.
        #[cfg(unix)]
        if canon_kb.join("knowledge").is_dir() && Self::is_external_kb_plugged(workspace_dir, &canon_kb) {
            let ws_kb = workspace_dir.join("knowledge");
            let is_symlink = ws_kb
                .symlink_metadata()
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            if !ws_kb.exists() || is_symlink {
                let _ = std::os::unix::fs::symlink(canon_kb.join("knowledge"), &ws_kb);
            }
        }

        Ok(Self::get_status(workspace_dir, data_dir_hint))
    }

    /// Unplugs an external KB mount descriptor and removes only symlinks pointing into it.
    pub fn unplug_kb(workspace_dir: &Path, data_dir_hint: Option<&Path>) -> anyhow::Result<usize> {
        let prev_mount = Self::read_mount_state(workspace_dir, data_dir_hint);
        let mut removed_links = 0usize;

        if let Some(ref state) = prev_mount {
            let prev_kb = std::fs::canonicalize(&state.kb_dir)
                .unwrap_or_else(|_| PathBuf::from(&state.kb_dir));
            let ws_skills_dir = workspace_dir.join(".agents").join("skills");
            if let Ok(entries) = std::fs::read_dir(&ws_skills_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.symlink_metadata().map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                        if let Ok(target) = std::fs::canonicalize(&p) {
                            if target.starts_with(&prev_kb) && std::fs::remove_file(&p).is_ok() {
                                removed_links += 1;
                            }
                        }
                    }
                }
            }

            let ws_kb = workspace_dir.join("knowledge");
            if ws_kb.symlink_metadata().map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                if let Ok(target) = std::fs::canonicalize(&ws_kb) {
                    if target.starts_with(&prev_kb) {
                        let _ = std::fs::remove_file(&ws_kb);
                    }
                }
            }
        }

        for cand in Self::mount_state_candidates(workspace_dir, data_dir_hint) {
            if cand.is_file() {
                let _ = std::fs::remove_file(&cand);
            }
        }

        // Restore default skills manifests without external KB paths
        let global_dir = Self::default_global_agy_config_dir();
        Self::write_skills_manifests(workspace_dir, None, global_dir.as_deref());

        Ok(removed_links)
    }

    /// Returns diagnostic status of the effective Knowledge Base vs runtime workspace.
    pub fn get_status(workspace_dir: &Path, data_dir_hint: Option<&Path>) -> KbPlugStatus {
        let effective_kb = Self::resolve_effective_kb_dir(workspace_dir, data_dir_hint);
        let is_plugged = Self::is_external_kb_plugged(workspace_dir, &effective_kb);
        let ws_info = super::WorkspaceEngine::get_workspace_info(&effective_kb);
        let connected_skills: Vec<String> = Self::scan_kb_skills(&effective_kb)
            .into_iter()
            .map(|s| s.name)
            .collect();

        let ws_kb = workspace_dir.join("knowledge");
        let duplicate_workspace_kb = is_plugged
            && ws_kb
                .symlink_metadata()
                .map(|m| !m.file_type().is_symlink() && m.is_dir())
                .unwrap_or(false);

        KbPlugStatus {
            is_plugged,
            effective_kb_dir: effective_kb.to_string_lossy().to_string(),
            workspace_dir: workspace_dir.to_string_lossy().to_string(),
            git_remote: ws_info.git_remote,
            connected_skills,
            has_knowledge_dir: effective_kb.join("knowledge").is_dir(),
            has_index_md: ws_info.has_index,
            has_guidelines_md: Self::load_kb_guidelines_summary(&effective_kb).is_some(),
            duplicate_workspace_kb,
        }
    }

    /// Evaluates cross-scale composition compatibility (micro namespace, meso channel hygiene,
    /// macro catalog coherence) when composing a plugged KB with the runtime harness.
    pub fn probe_composition(workspace_dir: &Path, kb_dir: &Path) -> CompositionProbeReport {
        let mut findings = Vec::new();
        let kb_skills = Self::scan_kb_skills(kb_dir);
        let skills_checked = kb_skills.len();

        // 1. Micro scale: Namespace collisions against real non-symlink runtime skills
        let ws_skills_dir = workspace_dir.join(".agents").join("skills");
        for sk in &kb_skills {
            let ws_target = ws_skills_dir.join(&sk.name);
            let collides_core = ws_target
                .symlink_metadata()
                .map(|m| !m.file_type().is_symlink() && m.is_dir())
                .unwrap_or(false);
            if collides_core {
                findings.push(CompositionProbeFinding {
                    scale: "micro".to_string(),
                    code: "SKILL_NAMESPACE_COLLISION".to_string(),
                    severity: "WARN".to_string(),
                    target: sk.name.clone(),
                    message: format!(
                        "Skill KB `{}` bertabrakan nama dengan direktori skill non-symlink di `{}`; skill lokal tetap diprioritaskan.",
                        sk.name,
                        ws_skills_dir.display()
                    ),
                });
            }
        }

        // 2. Meso scale: Channel & portability hygiene across KB guidelines and KB SKILL.md
        let mut doc_targets: Vec<(String, PathBuf)> = Vec::new();
        for g in ["GEMINI.md", "AGENTS.md", "knowledge/guidelines.md", "guidelines.md"] {
            let p = kb_dir.join(g);
            if p.is_file() {
                doc_targets.push((g.to_string(), p));
            }
        }
        for sk in &kb_skills {
            doc_targets.push((format!("skill:{}", sk.name), PathBuf::from(&sk.skill_md_path)));
        }

        for (label, path) in doc_targets {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let lower = text.to_lowercase();
                if lower.contains("file:///") {
                    findings.push(CompositionProbeFinding {
                        scale: "meso".to_string(),
                        code: "WHATSAPP_FILE_URI_HAZARD".to_string(),
                        severity: "WARN".to_string(),
                        target: label.clone(),
                        message: format!(
                            "Dokumen `{}` menyebut `file:///`; saat dipakai dari WhatsApp wajib melalui adapter pengiriman media, bukan tautan lokal.",
                            label
                        ),
                    });
                }
                if text.contains("/Users/") || text.contains("C:\\Users\\") {
                    findings.push(CompositionProbeFinding {
                        scale: "meso".to_string(),
                        code: "LOCAL_HOST_PATH_COUPLING".to_string(),
                        severity: "INFO".to_string(),
                        target: label,
                        message: "Mengandung path mesin workstation lokal; pertimbangkan path relatif repositori agar portabel di container.".to_string(),
                    });
                }
            }
        }

        // 3. Macro scale: Unmerged workspace/knowledge & catalog indexing reachability
        let is_plugged = Self::is_external_kb_plugged(workspace_dir, kb_dir);
        let ws_kb = workspace_dir.join("knowledge");
        if is_plugged
            && ws_kb
                .symlink_metadata()
                .map(|m| !m.file_type().is_symlink() && m.is_dir())
                .unwrap_or(false)
        {
            findings.push(CompositionProbeFinding {
                scale: "macro".to_string(),
                code: "DUPLICATE_WORKSPACE_KNOWLEDGE".to_string(),
                severity: "WARN".to_string(),
                target: ws_kb.to_string_lossy().to_string(),
                message: "Folder `knowledge/` lokal workspace masih terpisah dari KB terpasang; pertimbangkan konsolidasi atau symlink agar catatan tidak terpecah.".to_string(),
            });
        }

        let has_content_dir = kb_dir.join("knowledge").is_dir() || kb_dir.join("kegiatan").is_dir();
        let has_index = kb_dir.join("knowledge").join("index.md").is_file() || kb_dir.join("README.md").is_file();
        if has_content_dir && !has_index {
            findings.push(CompositionProbeFinding {
                scale: "macro".to_string(),
                code: "CATALOG_INDEX_MISSING".to_string(),
                severity: "WARN".to_string(),
                target: kb_dir.to_string_lossy().to_string(),
                message: "Katalog `index.md` / `README.md` belum tersedia; jalankan `aina kb groom`.".to_string(),
            });
        }

        let warnings_count = findings.iter().filter(|f| f.severity == "WARN").count();
        CompositionProbeReport {
            is_clean: warnings_count == 0,
            warnings_count,
            skills_checked,
            findings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_plug_and_unplug_external_kb_repo_connects_skills_and_protects_local_dir() {
        let base = std::env::temp_dir().join(format!("aina_kb_plug_test_{}", rand::random::<u32>()));
        let ws = base.join("workspaces").join("default");
        let data_dir = base.join("data");
        let ext_kb = base.join("external-team-kb");

        fs::create_dir_all(ws.join(".agents").join("skills").join("core-skill")).unwrap();
        fs::write(
            ws.join(".agents").join("skills").join("core-skill").join("SKILL.md"),
            "---\nname: core-skill\ndescription: Core built-in skill\n---\n",
        )
        .unwrap();
        // Existing non-empty local knowledge dir in workspace must NEVER be overwritten on plug
        fs::create_dir_all(ws.join("knowledge")).unwrap();
        fs::write(ws.join("knowledge").join("facts.md"), "# Old Local Fact").unwrap();

        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(ext_kb.join("knowledge").join("universal")).unwrap();
        fs::write(ext_kb.join("knowledge").join("facts.md"), "# Team KB Fact").unwrap();
        fs::write(ext_kb.join("GEMINI.md"), "# Team Guidelines\n## Workflow SOP\nDetails.\n").unwrap();
        fs::create_dir_all(ext_kb.join(".agents").join("skills").join("domain-helper")).unwrap();
        fs::write(
            ext_kb.join(".agents").join("skills").join("domain-helper").join("SKILL.md"),
            "---\nname: domain-helper\ndescription: Domain report automation helper\n---\n",
        )
        .unwrap();
        // Collision name should not overwrite core-skill real directory
        fs::create_dir_all(ext_kb.join("skills").join("core-skill")).unwrap();
        fs::write(
            ext_kb.join("skills").join("core-skill").join("SKILL.md"),
            "---\nname: core-skill\ndescription: Should not overwrite real core dir\n---\n",
        )
        .unwrap();

        let status = KbPlugEngine::plug_kb(&ws, Some(&data_dir), &ext_kb.to_string_lossy(), None).unwrap();
        assert!(status.is_plugged);
        assert!(status.duplicate_workspace_kb);
        assert!(status.has_index_md);
        assert!(status.has_guidelines_md);
        assert!(status.connected_skills.contains(&"domain-helper".to_string()));
        assert!(ws.join(".agents").join("skills").join("domain-helper").join("SKILL.md").exists());
        assert!(ws.join(".agents").join("skills").join("core-skill").is_dir());
        assert_eq!(
            fs::read_to_string(ws.join("knowledge").join("facts.md")).unwrap(),
            "# Old Local Fact"
        );

        let resolved = KbPlugEngine::resolve_effective_kb_dir(&ws, Some(&data_dir));
        assert_eq!(resolved, fs::canonicalize(&ext_kb).unwrap());

        // Workspace `.agents/skills.json` must NEVER contain paths escaping workspace root (agy >= 1.5.27)
        let ws_skills_json = fs::read_to_string(ws.join(".agents").join("skills.json")).unwrap();
        assert!(ws_skills_json.contains("\"skills\""));
        assert!(!ws_skills_json.contains("/app/skills"));
        assert!(!ws_skills_json.contains("custom-skills"));
        assert!(!ws_skills_json.contains("external-team-kb"));

        // Global manifest receives external KB skill paths cleanly
        let mock_global = base.join("global_cfg");
        KbPlugEngine::write_skills_manifests(&ws, Some(&ext_kb), Some(&mock_global));
        let global_json = fs::read_to_string(mock_global.join("skills.json")).unwrap();
        assert!(global_json.contains("external-team-kb"));

        // Phase 27 Composition Probe should detect core-skill collision + duplicate workspace knowledge
        let probe = KbPlugEngine::probe_composition(&ws, &resolved);
        assert!(!probe.is_clean);
        assert!(probe.findings.iter().any(|f| f.code == "SKILL_NAMESPACE_COLLISION" && f.target == "core-skill"));
        assert!(probe.findings.iter().any(|f| f.code == "DUPLICATE_WORKSPACE_KNOWLEDGE"));

        let unlinked = KbPlugEngine::unplug_kb(&ws, Some(&data_dir)).unwrap();
        assert_eq!(unlinked, 1);
        assert!(!ws.join(".agents").join("skills").join("domain-helper").exists());
        let after_unplug = KbPlugEngine::get_status(&ws, Some(&data_dir));
        assert!(!after_unplug.is_plugged);

        let _ = fs::remove_dir_all(&base);
    }
}
