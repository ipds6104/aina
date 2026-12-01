use std::process::Command;

fn main() {
    let is_release = std::env::var("PROFILE").as_deref() == Ok("release")
        || std::env::var("AINA_RELEASE_METADATA").as_deref() == Ok("1");

    // 1. Git Commit Hash & Branch
    let commit_hash = get_git_commit();
    let git_branch = get_git_branch();

    // 2. Build Timestamp: only compute live timestamp for release/tagged builds so
    // dev/test incremental builds do not invalidate the entire crate after git operations.
    let build_time = if is_release {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| format_timestamp_rfc3339(d.as_secs()))
            .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
    } else {
        "dev-build".to_string()
    };

    println!("cargo:rustc-env=AINA_GIT_COMMIT={}", commit_hash);
    println!("cargo:rustc-env=AINA_GIT_BRANCH={}", git_branch);
    println!("cargo:rustc-env=AINA_BUILD_TIME={}", build_time);

    // Watch HEAD and only the active local branch ref in release mode (never `.git/refs` globally,
    // because `git push` mutates `.git/refs/remotes/*` and would trigger unnecessary full rebuilds).
    println!("cargo:rerun-if-changed=.git/HEAD");
    if is_release {
        if let Ok(head) = std::fs::read_to_string(".git/HEAD") {
            if let Some(ref_path) = head.trim().strip_prefix("ref: ") {
                let target_ref = format!(".git/{}", ref_path);
                if std::path::Path::new(&target_ref).exists() {
                    println!("cargo:rerun-if-changed={}", target_ref);
                }
            }
        }
    }
    println!("cargo:rerun-if-env-changed=AINA_GIT_COMMIT");
    println!("cargo:rerun-if-env-changed=SOURCE_COMMIT");
    println!("cargo:rerun-if-env-changed=AINA_GIT_BRANCH");
    println!("cargo:rerun-if-env-changed=COOLIFY_BRANCH");
    println!("cargo:rerun-if-env-changed=AINA_RELEASE_METADATA");
}

fn format_timestamp_rfc3339(secs: u64) -> String {
    let days = secs / 86400;
    let rem = secs % 86400;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;

    // Simple civil date calculation
    let z = (days as i64) + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let final_y = if m <= 2 { y + 1 } else { y };

    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", final_y, m, d, hh, mm, ss)
}

fn normalize_short_commit(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("unknown") {
        return None;
    }
    let short: String = trimmed.chars().take(7).collect();
    Some(short)
}

fn get_git_commit() -> String {
    // 1. Env vars (GitHub Actions / Docker build-arg / Coolify SOURCE_COMMIT)
    if let Ok(c) = std::env::var("AINA_GIT_COMMIT") {
        if let Some(short) = normalize_short_commit(&c) {
            return short;
        }
    }
    if let Ok(c) = std::env::var("SOURCE_COMMIT") {
        if let Some(short) = normalize_short_commit(&c) {
            return short;
        }
    }

    // 2. Try git CLI
    if let Ok(output) = Command::new("git").args(["rev-parse", "--short", "HEAD"]).output() {
        if output.status.success() {
            if let Ok(s) = String::from_utf8(output.stdout) {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
    }

    // 3. Try reading .git/HEAD directly from disk
    if let Ok(head) = std::fs::read_to_string(".git/HEAD") {
        let head = head.trim();
        if let Some(ref_path) = head.strip_prefix("ref: ") {
            if let Ok(content) = std::fs::read_to_string(format!(".git/{}", ref_path)) {
                let trimmed = content.trim();
                let short_len = trimmed.len().min(7);
                return trimmed[..short_len].to_string();
            }
            if let Ok(packed) = std::fs::read_to_string(".git/packed-refs") {
                for line in packed.lines() {
                    let parts: Vec<&str> = line.trim().split_whitespace().collect();
                    if parts.len() == 2 && parts[1] == ref_path {
                        let short_len = parts[0].len().min(7);
                        return parts[0][..short_len].to_string();
                    }
                }
            }
        } else if !head.is_empty() && head.len() >= 7 {
            let short_len = head.len().min(7);
            return head[..short_len].to_string();
        }
    }

    // 4. Try reading .git/FETCH_HEAD directly
    if let Ok(fetch_head) = std::fs::read_to_string(".git/FETCH_HEAD") {
        if let Some(first_line) = fetch_head.lines().next() {
            let hash = first_line.split_whitespace().next().unwrap_or("");
            if !hash.is_empty() && hash.len() >= 7 {
                let short_len = hash.len().min(7);
                return hash[..short_len].to_string();
            }
        }
    }

    "unknown".to_string()
}

fn get_git_branch() -> String {
    // 1. Env vars
    if let Ok(b) = std::env::var("AINA_GIT_BRANCH") {
        if !b.trim().is_empty() {
            return b.trim().to_string();
        }
    }
    if let Ok(b) = std::env::var("COOLIFY_BRANCH") {
        if !b.trim().is_empty() {
            return b.trim().to_string();
        }
    }

    // 2. Try git CLI
    if let Ok(output) = Command::new("git").args(["rev-parse", "--abbrev-ref", "HEAD"]).output() {
        if output.status.success() {
            if let Ok(s) = String::from_utf8(output.stdout) {
                let trimmed = s.trim();
                if !trimmed.is_empty() && trimmed != "HEAD" {
                    return trimmed.to_string();
                }
            }
        }
    }

    // 3. Try reading .git/HEAD directly
    if let Ok(head) = std::fs::read_to_string(".git/HEAD") {
        let head = head.trim();
        if let Some(ref_path) = head.strip_prefix("ref: refs/heads/") {
            return ref_path.to_string();
        }
    }

    "main".to_string()
}
