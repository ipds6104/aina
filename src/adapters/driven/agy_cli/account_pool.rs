//! Multi-account token pool, email extraction, cooldown tracking, and quota error classification.

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAccountToken {
    pub id: usize,
    pub label: String,
    pub email: Option<String>,
    pub token_json: String,
}

#[derive(Debug, Clone)]
pub struct AccountToken {
    #[allow(dead_code)]
    pub id: usize,
    pub label: String,
    pub email: Option<String>,
    pub token_json: String,
    pub cooldown_until: Arc<RwLock<Option<std::time::Instant>>>,
    pub cooldown_reason: Arc<RwLock<Option<String>>>,
    pub in_flight: Arc<std::sync::atomic::AtomicUsize>,
}

#[derive(Debug)]
pub struct AccountLease {
    pub token: AccountToken,
    in_flight: Arc<std::sync::atomic::AtomicUsize>,
}

impl AccountLease {
    pub fn new(token: AccountToken) -> Self {
        let in_flight = Arc::clone(&token.in_flight);
        in_flight.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Self { token, in_flight }
    }

    pub fn in_flight_count(&self) -> usize {
        self.in_flight.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl Drop for AccountLease {
    fn drop(&mut self) {
        self.in_flight.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl AccountToken {
    pub fn new(id: usize, label: String, email: Option<String>, token_json: String) -> Self {
        Self {
            id,
            label,
            email,
            token_json,
            cooldown_until: Arc::new(RwLock::new(None)),
            cooldown_reason: Arc::new(RwLock::new(None)),
            in_flight: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }

    pub fn masked_email(&self) -> Option<String> {
        self.email.as_deref().map(mask_email)
    }
}

pub fn extract_email_from_token(token_json: &str) -> Option<String> {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(token_json) {
        if let Some(email) = val.get("email").and_then(|e| e.as_str()) {
            return Some(email.to_string());
        }
        if let Some(id_token) = val.get("id_token").and_then(|t| t.as_str()) {
            let parts: Vec<&str> = id_token.split('.').collect();
            if parts.len() >= 2 {
                use base64::Engine;
                let mut b64 = parts[1].to_string();
                while b64.len() % 4 != 0 {
                    b64.push('=');
                }
                if let Ok(decoded_bytes) = base64::engine::general_purpose::STANDARD
                    .decode(&b64)
                    .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(parts[1]))
                {
                    if let Ok(jwt_json) = serde_json::from_slice::<serde_json::Value>(&decoded_bytes) {
                        if let Some(email) = jwt_json.get("email").and_then(|e| e.as_str()) {
                            return Some(email.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

#[allow(dead_code)]
pub fn mask_email(email: &str) -> String {
    if let Some((user, domain)) = email.split_once('@') {
        if user.len() <= 3 {
            format!("{}***@{}", user, domain)
        } else {
            format!("{}***@{}", &user[..3], domain)
        }
    } else {
        email.to_string()
    }
}

/// Intelligently parses Google quota exhaustion and rate limit errors
/// to determine an accurate cooldown period (e.g. extracts "Resets in 65h1m18s" or assigns default buckets).
pub fn extract_quota_cooldown_duration(err: &str) -> Duration {
    let lower = err.to_lowercase();
    if let Some(pos) = lower.find("resets in ") {
        let rest = &lower[pos + "resets in ".len()..];
        let token = rest.split_whitespace().next().unwrap_or("").trim_end_matches('.');
        let mut total_secs = 0u64;
        let mut num = 0u64;
        for ch in token.chars() {
            if ch.is_ascii_digit() {
                num = num * 10 + (ch as u64 - '0' as u64);
            } else if ch == 'h' {
                total_secs += num * 3600;
                num = 0;
            } else if ch == 'm' {
                total_secs += num * 60;
                num = 0;
            } else if ch == 's' {
                total_secs += num;
                num = 0;
            }
        }
        if total_secs > 0 {
            // Cap at 72 hours for safety, minimum 60s
            return Duration::from_secs(total_secs.clamp(60, 72 * 3600));
        }
    }

    // Daily/subscription quota exhausted without explicit duration
    if lower.contains("individual quota reached")
        || lower.contains("please upgrade your subscription")
        || lower.contains("exceeded your current quota")
    {
        return Duration::from_secs(4 * 3600); // 4 hours
    }

    // Transient rate limit (RPM/TPM / 503)
    Duration::from_secs(300) // 5 minutes
}

pub fn is_transient_error(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.contains("subscriber fell behind updates")
        || lower.contains("connection to the agent was interrupted")
        || lower.contains("stream was interrupted")
        || lower.contains("the stream was interrupted")
        || lower.contains("stream interrupted")
        || lower.contains("stalled for")
        || lower.contains("connection reset")
        || lower.contains("broken pipe")
        || lower.contains("stream error")
        || lower.contains("deadline has elapsed")
        || lower.contains("transport error")
        || lower.contains("temporarily unavailable")
        || lower.contains("client network socket disconnected")
        || lower.contains("econnreset")
        || lower.contains("etimedout")
        || lower.contains("timed out")
        || lower.contains("timeout")
}

pub fn is_quota_error(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.contains("503")
        || lower.contains("429")
        || lower.contains("quota")
        || lower.contains("resource has been exhausted")
        || lower.contains("resource_exhausted")
        || lower.contains("rate limit")
        || lower.contains("rate-limit")
        || lower.contains("too many requests")
        || lower.contains("exceeded your current quota")
        || lower.contains("capacity")
}

pub fn is_auth_error(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.contains("eligibility check failed")
        || lower.contains("not eligible for antigravity")
        || lower.contains("verify your account to continue")
        || lower.contains("signin/continue")
        || lower.contains("not logged into antigravity")
        || lower.contains("invalid_grant")
}

/// Detects transient upstream CloudCode / AGY HTTP 404 errors mid-turn
/// (e.g. `NOT_FOUND (code 404): Requested entity was not found.` or
/// `AGY_ERROR: {"status":"NOT_FOUND","error_code":404,...}`).
/// Explicitly excludes local CLI conversation-not-found errors handled separately.
pub fn is_upstream_not_found_error(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    if lower.contains("conversation") && lower.contains("not found") {
        return false;
    }
    lower.contains("requested entity was not found")
        || (lower.contains("not_found") && lower.contains("404"))
        || (lower.contains("\"status\":\"not_found\"") && lower.contains("\"error_code\":404"))
}

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use tracing::{info, warn};

pub struct TokenPoolManager {
    token_pool: Arc<RwLock<Vec<AccountToken>>>,
    round_robin_counter: Arc<AtomicUsize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountConcurrencyStatus {
    pub id: usize,
    pub label: String,
    pub masked_email: Option<String>,
    pub in_flight: usize,
    pub is_cooldown: bool,
    pub cooldown_remaining_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConcurrencyTelemetry {
    pub max_concurrency: usize,
    pub active_in_flight: usize,
    pub accounts: Vec<AccountConcurrencyStatus>,
}

impl TokenPoolManager {
    pub fn new() -> Self {
        let pool = Self::load_initial_token_pool();
        if !pool.is_empty() {
            info!("Initialized Antigravity account pool with {} account(s)", pool.len());
        }
        Self {
            token_pool: Arc::new(RwLock::new(pool)),
            round_robin_counter: Arc::new(AtomicUsize::new(0)),
        }
    }

    #[allow(dead_code)]
    pub fn with_pool(pool: Vec<AccountToken>) -> Self {
        Self {
            token_pool: Arc::new(RwLock::new(pool)),
            round_robin_counter: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn get_persistent_pool_path() -> PathBuf {
        PathBuf::from("data/token_pool.json")
    }

    pub fn get_token_path() -> PathBuf {
        if let Ok(val) = std::env::var("ANTIGRAVITY_TOKEN_PATH") {
            return PathBuf::from(val);
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        PathBuf::from(home).join(".gemini/antigravity-cli/antigravity-oauth-token")
    }

    pub async fn persist(&self) -> anyhow::Result<()> {
        let path = Self::get_persistent_pool_path();
        if let Some(parent) = path.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        let pool = self.token_pool.read().await;
        let stored: Vec<StoredAccountToken> = pool
            .iter()
            .map(|a| StoredAccountToken {
                id: a.id,
                label: a.label.clone(),
                email: a.email.clone(),
                token_json: a.token_json.clone(),
            })
            .collect();
        let json = serde_json::to_string_pretty(&stored)?;
        tokio::fs::write(&path, json).await?;
        Ok(())
    }

    pub fn load_initial_token_pool() -> Vec<AccountToken> {
        let mut pool = Vec::new();

        // 0. Check data/token_pool.json (Persistent Volume - survives container restart/reboot)
        let pool_path = Self::get_persistent_pool_path();
        if pool_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&pool_path) {
                if let Ok(stored) = serde_json::from_str::<Vec<StoredAccountToken>>(&content) {
                    for acc in stored {
                        if !acc.token_json.trim().is_empty() {
                            pool.push(AccountToken::new(
                                acc.id,
                                acc.label,
                                acc.email,
                                acc.token_json,
                            ));
                        }
                    }
                }
            }
        }

        // 1. Check AINA_OAUTH_TOKENS (JSON array of token strings or objects)
        if pool.is_empty() {
            if let Ok(val) = std::env::var("AINA_OAUTH_TOKENS") {
                let trimmed = val.trim();
                if let Ok(parsed_arr) = serde_json::from_str::<Vec<serde_json::Value>>(trimmed) {
                    for (idx, item) in parsed_arr.into_iter().enumerate() {
                        let token_str = if item.is_string() {
                            item.as_str().unwrap().to_string()
                        } else {
                            item.to_string()
                        };
                        if !token_str.trim().is_empty() {
                            let email = extract_email_from_token(&token_str);
                            pool.push(AccountToken::new(
                                idx + 1,
                                format!("Account-{}", idx + 1),
                                email,
                                token_str,
                            ));
                        }
                    }
                }
            }
        }

        // 2. Check individual environment variables AINA_OAUTH_TOKEN_1 ... AINA_OAUTH_TOKEN_20
        if pool.is_empty() {
            for i in 1..=20 {
                if let Ok(val) = std::env::var(format!("AINA_OAUTH_TOKEN_{}", i)) {
                    let trimmed = val.trim().to_string();
                    if !trimmed.is_empty() {
                        let email = extract_email_from_token(&trimmed);
                        pool.push(AccountToken::new(
                            i,
                            format!("Account-{}", i),
                            email,
                            trimmed,
                        ));
                    }
                }
            }
        }

        // 3. Fallback to single environment variable AINA_OAUTH_TOKEN or ANTIGRAVITY_OAUTH_TOKEN
        if pool.is_empty() {
            if let Ok(val) = std::env::var("AINA_OAUTH_TOKEN").or_else(|_| std::env::var("ANTIGRAVITY_OAUTH_TOKEN")) {
                let trimmed = val.trim().to_string();
                if !trimmed.is_empty() {
                    let email = extract_email_from_token(&trimmed);
                    pool.push(AccountToken::new(
                        1,
                        "Account-Primary".to_string(),
                        email,
                        trimmed,
                    ));
                }
            }
        }

        // 4. Fallback to existing token file on disk if available
        if pool.is_empty() {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
            let default_path = PathBuf::from(&home).join(".gemini/antigravity-cli/antigravity-oauth-token");
            let auth_json_path = PathBuf::from(&home).join(".gemini/antigravity-cli/auth.json");
            let target_path = if default_path.exists() {
                Some(default_path)
            } else if auth_json_path.exists() {
                Some(auth_json_path)
            } else {
                None
            };
            if let Some(path) = target_path {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let trimmed = content.trim().to_string();
                    if !trimmed.is_empty() {
                        let email = extract_email_from_token(&trimmed);
                        pool.push(AccountToken::new(
                            1,
                            "Account-Default".to_string(),
                            email,
                            trimmed,
                        ));
                    }
                }
            }
        }

        pool
    }

    pub async fn len(&self) -> usize {
        self.token_pool.read().await.len()
    }

    pub async fn is_authenticated(&self) -> bool {
        let pool = self.token_pool.read().await;
        if !pool.is_empty() {
            return true;
        }
        let token_path = Self::get_token_path();
        if token_path.exists() {
            return true;
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        let auth_json_path = PathBuf::from(home).join(".gemini/antigravity-cli/auth.json");
        auth_json_path.exists()
    }

    pub async fn lease_next_token(&self, attempt: usize) -> Option<AccountLease> {
        let pool = self.token_pool.read().await.clone();
        if pool.is_empty() {
            return None;
        }

        let strategy = std::env::var("AINA_TOKEN_STRATEGY")
            .unwrap_or_else(|_| "round_robin".to_string())
            .to_lowercase();
        let is_round_robin = strategy == "round_robin" || strategy == "rr";

        let rr_start_idx = if is_round_robin {
            self.round_robin_counter.fetch_add(1, Ordering::Relaxed)
        } else {
            0
        };

        let now = std::time::Instant::now();
        let n = pool.len();

        // 1. Filter accounts not in cooldown
        let mut available: Vec<(usize, AccountToken, usize)> = Vec::new();
        for (idx, acc) in pool.iter().enumerate() {
            let cd = acc.cooldown_until.read().await;
            if let Some(until) = *cd {
                if now < until {
                    continue;
                }
            }
            let inf = acc.in_flight.load(Ordering::Relaxed);
            available.push((idx, acc.clone(), inf));
        }

        // 2. Select account with priority to in_flight < 2 (prevents upstream 429 rate limit spike)
        let chosen = if !available.is_empty() {
            let low_in_flight: Vec<&(usize, AccountToken, usize)> =
                available.iter().filter(|(_, _, inf)| *inf < 2).collect();

            if !low_in_flight.is_empty() {
                if is_round_robin {
                    let pick = low_in_flight
                        .iter()
                        .min_by_key(|(idx, _, inf)| (*inf, (n + idx - (rr_start_idx + attempt) % n) % n))
                        .unwrap();
                    pick.1.clone()
                } else {
                    let pick = low_in_flight.iter().min_by_key(|(_, _, inf)| *inf).unwrap();
                    pick.1.clone()
                }
            } else {
                let pick = available.iter().min_by_key(|(_, _, inf)| *inf).unwrap();
                pick.1.clone()
            }
        } else {
            // Fallback: pick account with lowest in_flight and shortest remaining cooldown
            // so a brief transient glitch (e.g. 30s) beats a multi-hour quota or 72h auth cooldown.
            let mut candidates: Vec<(usize, std::time::Instant, usize, AccountToken)> =
                Vec::with_capacity(pool.len());
            for (idx, acc) in pool.iter().enumerate() {
                let inf = acc.in_flight.load(Ordering::Relaxed);
                let until = (*acc.cooldown_until.read().await).unwrap_or(now);
                let rr_offset = (n + idx - (rr_start_idx + attempt) % n) % n;
                candidates.push((inf, until, rr_offset, acc.clone()));
            }
            candidates
                .into_iter()
                .min_by_key(|(inf, until, rr_offset, _)| (*inf, *until, *rr_offset))
                .map(|(_, _, _, acc)| acc)
                .unwrap_or_else(|| pool[(rr_start_idx + attempt) % pool.len()].clone())
        };

        // Write chosen token to disk for agy CLI binary
        let token_path = Self::get_token_path();
        if let Some(parent) = token_path.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        if let Err(e) = tokio::fs::write(&token_path, chosen.token_json.trim()).await {
            warn!("Failed to write active token for {}: {}", chosen.label, e);
        }

        Some(AccountLease::new(chosen))
    }

    pub async fn select_next_token(&self, attempt: usize) -> Option<AccountToken> {
        self.lease_next_token(attempt).await.map(|l| l.token.clone())
    }

    pub async fn get_concurrency_telemetry(&self, max_concurrency: usize) -> ConcurrencyTelemetry {
        let pool = self.token_pool.read().await;
        let now = std::time::Instant::now();
        let mut total_in_flight = 0;
        let mut accounts = Vec::new();

        for acc in pool.iter() {
            let inf = acc.in_flight.load(Ordering::Relaxed);
            total_in_flight += inf;
            let cd = acc.cooldown_until.read().await;
            let (is_cd, rem) = if let Some(until) = *cd {
                if now < until {
                    (true, Some((until - now).as_secs()))
                } else {
                    (false, None)
                }
            } else {
                (false, None)
            };

            accounts.push(AccountConcurrencyStatus {
                id: acc.id,
                label: acc.label.clone(),
                masked_email: acc.masked_email(),
                in_flight: inf,
                is_cooldown: is_cd,
                cooldown_remaining_secs: rem,
            });
        }

        ConcurrencyTelemetry {
            max_concurrency,
            active_in_flight: total_in_flight,
            accounts,
        }
    }

    pub async fn mark_cooldown(&self, account_id: usize, duration: Duration, reason: Option<&str>) {
        let pool = self.token_pool.read().await;
        if let Some(acc) = pool.iter().find(|a| a.id == account_id) {
            let cooldown_time = std::time::Instant::now() + duration;
            *acc.cooldown_until.write().await = Some(cooldown_time);
            *acc.cooldown_reason.write().await = reason.map(|s| s.to_string());
            info!(
                "Account #{} ({}) placed on cooldown for {}s (reason: {:?})",
                acc.id, acc.label, duration.as_secs(), reason
            );
        }
    }

    pub async fn save_auth_token(&self, token_str: &str) -> anyhow::Result<()> {
        let trimmed = token_str.trim();
        if trimmed.is_empty() {
            anyhow::bail!("Token tidak boleh kosong.");
        }

        serde_json::from_str::<serde_json::Value>(trimmed)
            .map_err(|e| anyhow::anyhow!("Format token tidak valid (harus berupa JSON): {}", e))?;

        let path = Self::get_token_path();
        if let Some(parent) = path.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        tokio::fs::write(&path, trimmed).await?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = std::fs::Permissions::from_mode(0o600);
            let _ = tokio::fs::set_permissions(&path, perms).await;
        }

        let new_email = extract_email_from_token(trimmed);

        // Synchronize in-memory token pool with smart deduplication
        {
            let mut pool = self.token_pool.write().await;
            let mut merged = false;

            if let Some(ref email) = new_email {
                if let Some(existing) = pool.iter_mut().find(|a| a.email.as_ref() == Some(email)) {
                    existing.token_json = trimmed.to_string();
                    *existing.cooldown_until.write().await = None;
                    *existing.cooldown_reason.write().await = None;
                    info!("Account {} ({}) updated in pool with refreshed token", existing.label, email);
                    merged = true;
                }
            }

            if !merged {
                if let Some(existing) = pool.iter_mut().find(|a| a.token_json == trimmed) {
                    *existing.cooldown_until.write().await = None;
                    *existing.cooldown_reason.write().await = None;
                    if existing.email.is_none() {
                        existing.email = new_email.clone();
                    }
                    info!("Account {} refreshed in pool", existing.label);
                    merged = true;
                }
            }

            if !merged {
                let next_id = pool.len() + 1;
                pool.push(AccountToken::new(
                    next_id,
                    format!("Account-{}", next_id),
                    new_email.clone(),
                    trimmed.to_string(),
                ));
                info!("New account added to pool: Account-{} (email: {:?})", next_id, new_email);
            }
        }

        self.persist().await?;
        Ok(())
    }

    pub async fn remove_account(&self, account_id: usize) -> anyhow::Result<bool> {
        let removed = {
            let mut pool = self.token_pool.write().await;
            let initial_len = pool.len();
            pool.retain(|a| a.id != account_id);
            let removed = pool.len() < initial_len;
            if removed {
                for (idx, acc) in pool.iter_mut().enumerate() {
                    acc.id = idx + 1;
                    if acc.label.starts_with("Account-") && acc.label != "Account-Default" && acc.label != "Account-Primary" {
                        acc.label = format!("Account-{}", idx + 1);
                    }
                }
            }
            removed
        };

        if removed {
            self.persist().await?;
            info!("Removed account #{} from pool.", account_id);
        }

        Ok(removed)
    }

    pub async fn clear_account_pool(&self) -> anyhow::Result<usize> {
        let count = {
            let mut pool = self.token_pool.write().await;
            let count = pool.len().saturating_sub(1);
            if pool.len() > 1 {
                pool.truncate(1);
            }
            count
        };

        self.persist().await?;
        info!("Cleared {} secondary accounts from pool", count);
        Ok(count)
    }

    pub async fn get_account_pool_status(&self) -> Vec<crate::core::ports::AccountPoolStatus> {
        let pool = self.token_pool.read().await;
        let now = std::time::Instant::now();
        let mut res = Vec::new();
        for acc in pool.iter() {
            let cd = acc.cooldown_until.read().await;
            let (is_cooldown, remaining, reason) = if let Some(until) = *cd {
                if now < until {
                    let r = acc.cooldown_reason.read().await.clone();
                    (true, (until - now).as_secs(), r)
                } else {
                    (false, 0, None)
                }
            } else {
                (false, 0, None)
            };
            res.push(crate::core::ports::AccountPoolStatus {
                id: acc.id,
                label: acc.label.clone(),
                email: acc.email.clone(),
                is_cooldown,
                cooldown_remaining_secs: remaining,
                cooldown_reason: reason,
            });
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn test_token_pool_round_robin_rotation_and_cooldown() {
        let pool = vec![
            AccountToken::new(1, "Account-1".to_string(), None, "tok1".to_string()),
            AccountToken::new(2, "Account-2".to_string(), None, "tok2".to_string()),
            AccountToken::new(3, "Account-3".to_string(), None, "tok3".to_string()),
            AccountToken::new(4, "Account-4".to_string(), None, "tok4".to_string()),
        ];

        let rr_counter = Arc::new(AtomicUsize::new(0));

        // Test normal round-robin
        let mut picked_labels = Vec::new();
        for _ in 0..4 {
            let start = rr_counter.fetch_add(1, Ordering::Relaxed);
            let idx = start % pool.len();
            picked_labels.push(pool[idx].label.clone());
        }
        assert_eq!(
            picked_labels,
            vec!["Account-1", "Account-2", "Account-3", "Account-4"]
        );

        // Account-2 in cooldown
        *pool[1].cooldown_until.write().await = Some(std::time::Instant::now() + std::time::Duration::from_secs(300));

        // When counter points to index 1 (Account-2), it should skip to Account-3
        let start = rr_counter.fetch_add(1, Ordering::Relaxed);
        assert_eq!(pool[start % pool.len()].label, "Account-1");

        let start2 = rr_counter.fetch_add(1, Ordering::Relaxed);
        let now = std::time::Instant::now();
        let mut candidate = None;
        let n = pool.len();
        for i in 0..n {
            let idx = (start2 + i) % n;
            let acc = &pool[idx];
            let cd = acc.cooldown_until.read().await;
            if let Some(until) = *cd {
                if now < until {
                    continue;
                }
            }
            candidate = Some(acc.clone());
            break;
        }
        assert_eq!(candidate.unwrap().label, "Account-3");
    }

    #[test]
    fn test_mask_email() {
        assert_eq!(mask_email("ihzathegodslayer@gmail.com"), "ihz***@gmail.com");
        assert_eq!(mask_email("ab@gmail.com"), "ab***@gmail.com");
        assert_eq!(mask_email("user@domain.co.id"), "use***@domain.co.id");
        assert_eq!(mask_email("plainstring"), "plainstring");
    }

    #[test]
    fn test_extract_email_from_jwt_payload() {
        use base64::Engine;
        let payload_json = r#"{"email":"testuser@example.com"}"#;
        let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload_json);
        let fake_jwt = format!("eyJhbGciOiJSUzI1NiJ9.{}.fakesig", b64);
        let token_json = format!(r#"{{"token":"abc","id_token":"{}"}}"#, fake_jwt);

        let email = extract_email_from_token(&token_json);
        assert_eq!(email, Some("testuser@example.com".to_string()));
    }

    #[test]
    fn test_extract_quota_cooldown_duration() {
        // 1. Explicit resets in 65h1m18s
        let err1 = "RESOURCE_EXHAUSTED (code 429): Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 65h1m18s.";
        let dur1 = extract_quota_cooldown_duration(err1);
        assert_eq!(dur1.as_secs(), 65 * 3600 + 1 * 60 + 18);

        // 2. Explicit resets in 2h30m
        let err2 = "Quota exceeded. Resets in 2h30m.";
        let dur2 = extract_quota_cooldown_duration(err2);
        assert_eq!(dur2.as_secs(), 2 * 3600 + 30 * 60);

        // 3. Subscription/daily limit without explicit time
        let err3 = "Individual quota reached. Please upgrade your subscription.";
        let dur3 = extract_quota_cooldown_duration(err3);
        assert_eq!(dur3.as_secs(), 4 * 3600);

        // 4. Transient rate limit
        let err4 = "Error: 429 Too Many Requests: Rate limit exceeded.";
        let dur4 = extract_quota_cooldown_duration(err4);
        assert_eq!(dur4.as_secs(), 300);
    }

    #[test]
    fn test_error_classification_transient_quota_auth() {
        // 1. Transient stream interruption
        let stream_stall = "Antigravity CLI failed: error: the connection to the agent was interrupted before the response finished: subscriber fell behind updates, stalled for 5s";
        assert!(is_transient_error(stream_stall));
        assert!(!is_quota_error(stream_stall));
        assert!(!is_auth_error(stream_stall));

        // 2. Connection reset & network drops
        assert!(is_transient_error("error: connection reset by peer"));
        assert!(is_transient_error("transport error: stream terminated"));
        assert!(is_transient_error("request timed out after 30s"));

        // 3. Quota errors
        let quota_err = "Error 429: Resource has been exhausted (rate limit exceeded).";
        assert!(is_quota_error(quota_err));
        assert!(!is_transient_error(quota_err));

        // 4. Auth errors
        let auth_err = "Eligibility check failed: Your account is not eligible for Antigravity.";
        assert!(is_auth_error(auth_err));
        assert!(!is_transient_error(auth_err));

        // 5. Upstream CloudCode HTTP 404 (Requested entity was not found)
        let agy_404 = "error: NOT_FOUND (code 404): Requested entity was not found.\nAGY_ERROR: {\"short_error\":\"NOT_FOUND (code 404): Requested entity was not found.\",\"status\":\"NOT_FOUND\",\"error_code\":404,\"code_kind\":\"http\",\"retryable\":false}";
        assert!(is_upstream_not_found_error(agy_404));
        assert!(!is_upstream_not_found_error(
            "error: conversation \"df49484c-a467-4d38-8cbe-b86449a3d6f4\" not found"
        ));
    }

    #[tokio::test]
    async fn test_pool_fallback_prefers_shortest_cooldown_when_all_accounts_cooled_down() {
        let pool = vec![
            AccountToken::new(1, "Account-1".to_string(), Some("quota@example.com".to_string()), "tok1".to_string()),
            AccountToken::new(2, "Account-2".to_string(), Some("transient@example.com".to_string()), "tok2".to_string()),
        ];
        let manager = TokenPoolManager::with_pool(pool);

        // Account 1 has a 1-hour quota cooldown; Account 2 only has a 30-second transient cooldown.
        manager
            .mark_cooldown(1, Duration::from_secs(3600), Some("Quota / Rate Limit Exceeded"))
            .await;
        manager
            .mark_cooldown(2, Duration::from_secs(30), Some("Transient Upstream NOT_FOUND (HTTP 404)"))
            .await;

        let lease = manager.lease_next_token(0).await.unwrap();
        assert_eq!(
            lease.token.id, 2,
            "Fallback when all accounts are cooled down must prefer shortest cooldown over long quota cooldown"
        );
    }

    #[tokio::test]
    async fn test_cooldown_reason_tracking() {
        let pool = vec![
            AccountToken::new(1, "Account-1".to_string(), Some("user1@gmail.com".to_string()), "tok1".to_string()),
            AccountToken::new(2, "Account-2".to_string(), Some("user2@gmail.com".to_string()), "tok2".to_string()),
        ];
        let manager = TokenPoolManager::with_pool(pool);

        // Initially no cooldown
        let status = manager.get_account_pool_status().await;
        assert_eq!(status[0].is_cooldown, false);
        assert_eq!(status[0].cooldown_reason, None);

        // Mark account 2 with auth error cooldown
        manager.mark_cooldown(2, Duration::from_secs(3600), Some("Eligibility Check / Auth Required")).await;
        let status_after = manager.get_account_pool_status().await;
        assert_eq!(status_after[1].is_cooldown, true);
        assert_eq!(status_after[1].cooldown_reason.as_deref(), Some("Eligibility Check / Auth Required"));
    }
}
