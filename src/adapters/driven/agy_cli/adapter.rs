//! Antigravity CLI Process Runner and AgentEnginePort adapter implementation.

use crate::core::domain::capability::Authority;
use crate::core::ports::{AgentEnginePort, AgentResponse};
use crate::core::usecases::scheduled_tick::{run_command_with_pgroup_timeout, SubprocessOutcome};
use async_trait::async_trait;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::RwLock;
use tracing::{error, warn};

use super::account_pool::{
    extract_email_from_token, extract_quota_cooldown_duration, is_auth_error, is_quota_error,
    is_transient_error, is_upstream_not_found_error, AccountToken, TokenPoolManager,
};
use super::models::{
    effort_tier_for_model, fetch_models_from_agy_cli_with_binary, is_effort_unsupported_error,
    is_unsupported_model_error, resolve_model_name, select_compatible_model, AUTO_MODEL_ALIAS,
    CLI_DEFAULT_MODEL, DEFAULT_MODEL, ModelSource,
};
use super::oauth;
use super::sanitizer::sanitize_agent_response;

#[derive(Debug, Deserialize)]
struct AgyJsonOutput {
    pub conversation_id: String,
    pub status: String,
    #[serde(default)]
    pub response: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub duration_seconds: f64,
}

pub struct AntigravityCliAdapter {
    binary_path: PathBuf,
    model: Arc<RwLock<String>>,
    workspace_dir: PathBuf,
    timeout_duration: Duration,
    whatsmeow_base_url: String,
    whatsmeow_api_key: String,
    companion_base_url: Option<String>,
    companion_api_key: Option<String>,
    pool_manager: Arc<TokenPoolManager>,
    concurrency_semaphore: Arc<tokio::sync::Semaphore>,
    max_concurrency: usize,
}

impl AntigravityCliAdapter {
    #[allow(dead_code)]
    pub fn new(
        binary_path: impl Into<PathBuf>,
        model: impl Into<String>,
        workspace_dir: impl Into<PathBuf>,
        timeout_seconds: u64,
        whatsmeow_base_url: impl Into<String>,
        whatsmeow_api_key: impl Into<String>,
    ) -> Self {
        Self::with_companion(
            binary_path,
            model,
            workspace_dir,
            timeout_seconds,
            whatsmeow_base_url,
            whatsmeow_api_key,
            None,
            None,
        )
    }

    pub fn with_companion(
        binary_path: impl Into<PathBuf>,
        model: impl Into<String>,
        workspace_dir: impl Into<PathBuf>,
        timeout_seconds: u64,
        whatsmeow_base_url: impl Into<String>,
        whatsmeow_api_key: impl Into<String>,
        companion_base_url: Option<String>,
        companion_api_key: Option<String>,
    ) -> Self {
        let raw_model = model.into();
        let initial_model = resolve_model_name(&raw_model).unwrap_or(raw_model);
        let max_concurrency = std::env::var("AINA_MAX_CONCURRENT_AGENTS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(8);
        Self {
            binary_path: binary_path.into(),
            model: Arc::new(RwLock::new(initial_model)),
            workspace_dir: workspace_dir.into(),
            timeout_duration: Duration::from_secs(timeout_seconds),
            whatsmeow_base_url: whatsmeow_base_url.into(),
            whatsmeow_api_key: whatsmeow_api_key.into(),
            companion_base_url,
            companion_api_key,
            pool_manager: Arc::new(TokenPoolManager::new()),
            concurrency_semaphore: Arc::new(tokio::sync::Semaphore::new(max_concurrency)),
            max_concurrency,
        }
    }

    #[allow(dead_code)]
    pub fn with_pool_manager(
        binary_path: impl Into<PathBuf>,
        model: impl Into<String>,
        workspace_dir: impl Into<PathBuf>,
        timeout_seconds: u64,
        whatsmeow_base_url: impl Into<String>,
        whatsmeow_api_key: impl Into<String>,
        pool_manager: Arc<TokenPoolManager>,
    ) -> Self {
        let raw_model = model.into();
        let initial_model = resolve_model_name(&raw_model).unwrap_or(raw_model);
        let max_concurrency = std::env::var("AINA_MAX_CONCURRENT_AGENTS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(8);
        Self {
            binary_path: binary_path.into(),
            model: Arc::new(RwLock::new(initial_model)),
            workspace_dir: workspace_dir.into(),
            timeout_duration: Duration::from_secs(timeout_seconds),
            whatsmeow_base_url: whatsmeow_base_url.into(),
            whatsmeow_api_key: whatsmeow_api_key.into(),
            companion_base_url: None,
            companion_api_key: None,
            pool_manager,
            concurrency_semaphore: Arc::new(tokio::sync::Semaphore::new(max_concurrency)),
            max_concurrency,
        }
    }

    /// Intelligently resolves the Antigravity CLI binary across Linux, Termux, Docker, and macOS
    pub fn resolve_binary(&self) -> PathBuf {
        // 1. If explicit binary path exists and is an executable file
        if self.binary_path.exists() && self.binary_path.is_file() {
            return self.binary_path.clone();
        }

        // 2. Check override environment variable
        if let Ok(val) = std::env::var("AGY_BINARY_PATH") {
            let p = PathBuf::from(val);
            if p.exists() && p.is_file() {
                return p;
            }
        }

        // 3. Search standard Antigravity CLI installation paths
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        let candidates = [
            PathBuf::from("/usr/local/bin/agy"),
            PathBuf::from("/root/.local/bin/agy"),
            PathBuf::from(&home).join(".local/bin/agy"),
            PathBuf::from("/data/data/com.termux/files/usr/bin/agy"),
        ];

        for cand in &candidates {
            if cand.exists() && cand.is_file() {
                return cand.clone();
            }
        }

        // 4. Fallback to system PATH lookup
        if let Some(file_name) = self.binary_path.file_name() {
            PathBuf::from(file_name)
        } else {
            PathBuf::from("agy")
        }
    }

    /// Obtains real-time concurrency metrics, token leases, and in-flight counters.
    pub async fn get_concurrency_telemetry(&self) -> crate::adapters::driven::agy_cli::account_pool::ConcurrencyTelemetry {
        self.pool_manager.get_concurrency_telemetry(self.max_concurrency).await
    }

    #[cfg(test)]
    pub fn with_test_pool(mut self, pool_manager: Arc<TokenPoolManager>) -> Self {
        self.pool_manager = pool_manager;
        self
    }
}

const MAX_UPSTREAM_NOT_FOUND_RETRIES: usize = 2;

#[derive(Default)]
struct ModelRecoveryState {
    model_recovery_used: bool,
    effort_bypass_used: bool,
    skip_effort: bool,
    omit_model_flag_used: bool,
    omit_model_flag: bool,
    dropped_stale_conversation: bool,
    upstream_not_found_retries: usize,
}

fn is_stale_conversation_error(err: &str) -> bool {
    let lower = err.to_lowercase();
    (lower.contains("conversation") && lower.contains("not found"))
        || lower.contains("unknown conversation")
        || lower.contains("session not found")
}

impl AntigravityCliAdapter {
    /// Attempts 3-tier recovery from an unsupported/retired model error:
    /// 1) Switch to the highest-ranking compatible model from live `agy models`.
    /// 2) Drop `--effort` if the CLI rejects the effort tier for a valid model.
    /// 3) Omit `--model` and `--effort` completely so `agy` uses its server default.
    async fn attempt_model_recovery(
        &self,
        bin_path: &std::path::Path,
        active_model: &mut String,
        model_override: Option<&str>,
        err_msg: &str,
        state: &mut ModelRecoveryState,
    ) -> bool {
        if !is_unsupported_model_error(err_msg) {
            return false;
        }

        if !state.model_recovery_used {
            state.model_recovery_used = true;
            let discovery =
                fetch_models_from_agy_cli_with_binary(&bin_path.to_string_lossy()).await;
            if discovery.source == ModelSource::Dynamic {
                let target_hint = if active_model.eq_ignore_ascii_case(CLI_DEFAULT_MODEL) {
                    AUTO_MODEL_ALIAS
                } else {
                    active_model.as_str()
                };
                if let Some(replacement) = select_compatible_model(&discovery.models, target_hint) {
                    if !replacement.eq_ignore_ascii_case(active_model) {
                        warn!(
                            "Active model '{}' rejected by AGY CLI; auto-switching to compatible live model '{}'",
                            active_model, replacement
                        );
                        *active_model = replacement.clone();
                        if model_override.is_none() {
                            *self.model.write().await = replacement;
                        }
                        state.skip_effort = false;
                        state.omit_model_flag = false;
                        return true;
                    }
                }
            }
        }

        if is_effort_unsupported_error(err_msg) && !state.effort_bypass_used && !state.omit_model_flag {
            state.effort_bypass_used = true;
            state.skip_effort = true;
            warn!(
                "AGY CLI rejected --effort for model '{}'; retrying without --effort flag",
                active_model
            );
            return true;
        }

        if !state.omit_model_flag_used && !active_model.eq_ignore_ascii_case(CLI_DEFAULT_MODEL) {
            state.omit_model_flag_used = true;
            state.omit_model_flag = true;
            state.skip_effort = true;
            warn!(
                "Model '{}' unavailable and live discovery did not resolve an alternative; falling back to AGY CLI built-in default",
                active_model
            );
            return true;
        }

        false
    }

    /// Unified error-recovery dispatcher shared between non-zero process exit and JSON `"status":"error"` paths.
    /// Returns `true` if `run_agent` should retry the loop after adjusting session/model/account state.
    #[allow(clippy::too_many_arguments)]
    async fn handle_recoverable_cli_error(
        &self,
        bin_path: &std::path::Path,
        active_model: &mut String,
        model_override: Option<&str>,
        use_cli_default: bool,
        target_conv_id: &mut Option<&str>,
        active_acc: Option<&AccountToken>,
        attempt: &mut usize,
        max_attempts: usize,
        err_msg: &str,
        recovery: &mut ModelRecoveryState,
    ) -> bool {
        // 1. Stale `--conversation` UUID on CLI
        if target_conv_id.is_some()
            && !recovery.dropped_stale_conversation
            && is_stale_conversation_error(err_msg)
        {
            warn!(
                "Stale conversation {:?} no longer exists on CLI ({}). Dropping --conversation and retrying with fresh session.",
                target_conv_id, err_msg
            );
            recovery.dropped_stale_conversation = true;
            *target_conv_id = None;
            return true;
        }

        // 2. Retired / unsupported model or `--effort` flag
        if self
            .attempt_model_recovery(bin_path, active_model, model_override, err_msg, recovery)
            .await
        {
            return true;
        }

        // 3. Upstream CloudCode HTTP 404 (`NOT_FOUND: Requested entity was not found`) mid-turn glitch
        if is_upstream_not_found_error(err_msg) {
            if let Some(acc) = active_acc {
                self.pool_manager
                    .mark_cooldown(
                        acc.id,
                        Duration::from_secs(30),
                        Some("Transient Upstream NOT_FOUND (HTTP 404)"),
                    )
                    .await;
            }
            if recovery.upstream_not_found_retries < MAX_UPSTREAM_NOT_FOUND_RETRIES {
                recovery.upstream_not_found_retries += 1;
                if target_conv_id.is_some() {
                    *target_conv_id = None;
                }
                // If an explicit --model keeps 404-ing on retry #2, also fall back to AGY CLI default for this turn.
                if !use_cli_default
                    && recovery.upstream_not_found_retries >= 2
                    && !recovery.omit_model_flag_used
                {
                    recovery.omit_model_flag_used = true;
                    recovery.omit_model_flag = true;
                    recovery.skip_effort = true;
                    warn!(
                        "Repeated upstream HTTP 404 with explicit model '{}'; falling back to AGY CLI default for retry {}/{}",
                        active_model, recovery.upstream_not_found_retries, MAX_UPSTREAM_NOT_FOUND_RETRIES
                    );
                } else {
                    let acc_desc = active_acc
                        .map(|a| format!("#{} ({})", a.id, a.masked_email().unwrap_or_else(|| a.label.clone())))
                        .unwrap_or_else(|| "unknown".to_string());
                    warn!(
                        "Upstream HTTP 404 (Requested entity was not found) on {}; retrying fresh session ({}/{})...",
                        acc_desc, recovery.upstream_not_found_retries, MAX_UPSTREAM_NOT_FOUND_RETRIES
                    );
                }
                tokio::time::sleep(Duration::from_millis(800)).await;
                return true;
            }
            return false;
        }

        // 4. Quota, Auth, or Transient network/stream interruptions
        let is_transient = is_transient_error(err_msg);
        let is_quota = is_quota_error(err_msg);
        let is_auth = is_auth_error(err_msg);

        if let Some(acc) = active_acc {
            if is_quota {
                let cooldown = extract_quota_cooldown_duration(err_msg);
                self.pool_manager
                    .mark_cooldown(acc.id, cooldown, Some("Quota / Rate Limit Exceeded"))
                    .await;
            } else if is_auth {
                self.pool_manager
                    .mark_cooldown(acc.id, Duration::from_secs(72 * 3600), Some("Eligibility Check / Auth Required"))
                    .await;
            } else if is_transient {
                self.pool_manager
                    .mark_cooldown(acc.id, Duration::from_secs(60), Some("Transient Network / Stream Interruption"))
                    .await;
            }
        }

        if is_transient || is_quota || is_auth {
            let next_attempt = *attempt + 1;
            if next_attempt < max_attempts {
                let acc_desc = active_acc
                    .map(|a| format!("#{} ({})", a.id, a.masked_email().unwrap_or_else(|| a.label.clone())))
                    .unwrap_or_else(|| "unknown".to_string());
                warn!(
                    "Attempt {}/{} failed on {} with recoverable error (quota={}, auth={}, transient={}). Retrying with next account...",
                    next_attempt, max_attempts, acc_desc, is_quota, is_auth, is_transient
                );
                if is_transient && target_conv_id.is_some() {
                    warn!(
                        "Transient error on session {:?}. Dropping bloated session and retrying with fresh session.",
                        target_conv_id
                    );
                    *target_conv_id = None;
                }
                *attempt = next_attempt;
                tokio::time::sleep(Duration::from_millis(500)).await;
                return true;
            }
        }

        false
    }

    /// Core execution path shared by all `AgentEnginePort` entry points.
    async fn run_agent(
        &self,
        conversation_id: Option<&str>,
        prompt: &str,
        model_override: Option<&str>,
        turn_token: Option<&str>,
        turn_started_epoch: Option<i64>,
        authority: Authority,
        timeout_override: Option<Duration>,
    ) -> anyhow::Result<AgentResponse> {
        let bin_path = self.resolve_binary();

        let mut active_model = match model_override {
            Some(m) if !m.trim().is_empty() => resolve_model_name(m)?,
            _ => self.model.read().await.clone(),
        };
        if active_model.eq_ignore_ascii_case(AUTO_MODEL_ALIAS) {
            let discovery =
                fetch_models_from_agy_cli_with_binary(&bin_path.to_string_lossy()).await;
            let chosen = select_compatible_model(&discovery.models, AUTO_MODEL_ALIAS)
                .unwrap_or_else(|| DEFAULT_MODEL.to_string());
            if model_override.is_none() && discovery.source == ModelSource::Dynamic {
                *self.model.write().await = chosen.clone();
            }
            active_model = chosen;
        }

        // Ensure workspace directory exists
        if !self.workspace_dir.exists() {
            tokio::fs::create_dir_all(&self.workspace_dir).await?;
        }

        let pool_len = self.pool_manager.len().await;
        let max_attempts = if pool_len == 0 { 2 } else { pool_len.max(2) };

        let mut target_conv_id = conversation_id;

        // Acquire semaphore permit to enforce bounded concurrency (Phase 13)
        let _permit = self
            .concurrency_semaphore
            .acquire()
            .await
            .map_err(|e| anyhow::anyhow!("Gagal memperoleh izin konkurensi (semaphore error): {}", e))?;

        let mut attempt = 0usize;
        let mut recovery = ModelRecoveryState::default();

        while attempt < max_attempts {
            let active_lease = self.pool_manager.lease_next_token(attempt).await;
            let active_acc = active_lease.as_ref().map(|l| l.token.clone());

            let mut cmd = Command::new(&bin_path);
            cmd.kill_on_drop(true);
            cmd.current_dir(&self.workspace_dir);

            if let Some(conv_id) = target_conv_id {
                if !conv_id.trim().is_empty() {
                    cmd.arg("--conversation").arg(conv_id);
                }
            }

            let use_cli_default =
                recovery.omit_model_flag || active_model.eq_ignore_ascii_case(CLI_DEFAULT_MODEL);

            let effort_tier = if recovery.skip_effort || use_cli_default {
                None
            } else {
                effort_tier_for_model(&active_model)
            };

            let effective_timeout = timeout_override.unwrap_or(self.timeout_duration);
            let is_unlimited = effective_timeout.is_zero() || effective_timeout.as_secs() >= 86400;
            let print_timeout_str = if is_unlimited {
                "24h".to_string()
            } else {
                let print_timeout_sec = effective_timeout.as_secs().saturating_sub(5).max(15);
                format!("{}s", print_timeout_sec)
            };

            cmd.arg("-p").arg(prompt);
            cmd.arg("--output-format").arg("json");
            cmd.arg("--print-timeout").arg(&print_timeout_str);
            cmd.arg("--dangerously-skip-permissions");
            if !use_cli_default {
                cmd.arg("--model").arg(&active_model);
            }
            if let Some(eff) = effort_tier {
                cmd.arg("--effort").arg(eff);
            }

            // Phase 21: Prevent unverified mid-turn self-update mutations in production unless explicitly opted in.
            if super::updater::is_auto_update_disabled_by_policy() {
                cmd.env("AGY_CLI_DISABLE_AUTO_UPDATE", "1");
            }

            // Phase 20: Least-Privilege Subprocess Environment Injection (ADR-018).
            // Always remove gateway secrets first to prevent accidental inheritance from parent daemon env.
            cmd.env_remove("WHATSMEOW_API_KEY");
            cmd.env_remove("WHATSMEOW_COMPANION_KEY");
            cmd.env_remove("WHATSMEOW_COMPANION_URL");
            cmd.env_remove("WHATSMEOW_COMPANION_API_KEY");
            cmd.env_remove("AINA_TURN_TOKEN");
            cmd.env_remove("AINA_TURN_STARTED_EPOCH");

            match authority {
                Authority::Guest => {
                    // Guest turns NEVER receive Whatsmeow API keys or Companion URLs.
                    cmd.env_remove("WHATSMEOW_BASE_URL");
                }
                Authority::Staff | Authority::Atasan => {
                    // Verified colleagues receive primary bot gateway access, NEVER Companion private keys.
                    cmd.env("WHATSMEOW_BASE_URL", &self.whatsmeow_base_url);
                    cmd.env("WHATSMEOW_API_KEY", &self.whatsmeow_api_key);
                }
                Authority::Admin => {
                    // Root of Trust receives full configured gateway credentials.
                    cmd.env("WHATSMEOW_BASE_URL", &self.whatsmeow_base_url);
                    cmd.env("WHATSMEOW_API_KEY", &self.whatsmeow_api_key);
                    if let Some(ref comp_url) = self.companion_base_url {
                        cmd.env("WHATSMEOW_COMPANION_URL", comp_url);
                    }
                    if let Some(ref comp_key) = self.companion_api_key {
                        cmd.env("WHATSMEOW_COMPANION_KEY", comp_key);
                    }
                }
            }
            // Scoped, short-lived authorization proof for agent-proposed policy
            // changes (`aina policy ...`) and rate-limited progress updates (`aina progress`).
            // Absent token => guest-level actions only.
            if let Some(token) = turn_token {
                cmd.env("AINA_TURN_TOKEN", token);
            }
            if let Some(started_epoch) = turn_started_epoch {
                cmd.env("AINA_TURN_STARTED_EPOCH", started_epoch.to_string());
            }

            let start_instant = std::time::Instant::now();
            let timeout_opt = if effective_timeout.is_zero() {
                None
            } else {
                Some(effective_timeout)
            };
            let outcome = match run_command_with_pgroup_timeout(&mut cmd, timeout_opt).await {
                Ok(out) => out,
                Err(e) => {
                    error!("Failed to spawn Antigravity CLI binary: {}", e);
                    anyhow::bail!("Failed to execute Antigravity CLI binary: {}", e);
                }
            };

            let output = match outcome {
                SubprocessOutcome::Completed(out) => out,
                SubprocessOutcome::TimedOut { elapsed, .. } => {
                    let acc_desc = active_acc.as_ref()
                        .map(|a| format!("#{} ({})", a.id, a.masked_email().unwrap_or_else(|| a.label.clone())))
                        .unwrap_or_else(|| "unknown".to_string());
                    error!(
                        "Antigravity CLI timed out after {}s on {} (attempt {}/{}; process group terminated)",
                        elapsed.as_secs(),
                        acc_desc,
                        attempt + 1,
                        max_attempts
                    );
                    if timeout_override.is_none() {
                        if let Some(ref acc) = active_acc {
                            self.pool_manager
                                .mark_cooldown(acc.id, Duration::from_secs(300), Some("CLI Execution Timeout (300s)"))
                                .await;
                        }
                        attempt += 1;
                        if attempt < max_attempts {
                            continue;
                        }
                    }
                    let acc_tag = active_acc.as_ref()
                        .map(|a| format!("[Akun #{} ({})] ", a.id, a.masked_email().unwrap_or_else(|| a.label.clone())))
                        .unwrap_or_default();
                    anyhow::bail!(
                        "{}Agent engine timed out after {} seconds (process group terminated).",
                        acc_tag,
                        elapsed.as_secs()
                    );
                }
            };

            let duration = start_instant.elapsed().as_secs_f64();
            let stdout_str = String::from_utf8_lossy(&output.stdout);
            let stderr_str = String::from_utf8_lossy(&output.stderr);

            if !output.status.success() {
                let err_msg = if !stderr_str.trim().is_empty() {
                    stderr_str.trim().to_string()
                } else if !stdout_str.trim().is_empty() {
                    stdout_str.trim().to_string()
                } else {
                    format!("Process exited with status code {:?}", output.status.code())
                };

                if self
                    .handle_recoverable_cli_error(
                        &bin_path,
                        &mut active_model,
                        model_override,
                        use_cli_default,
                        &mut target_conv_id,
                        active_acc.as_ref(),
                        &mut attempt,
                        max_attempts,
                        &err_msg,
                        &mut recovery,
                    )
                    .await
                {
                    continue;
                }

                let acc_tag = active_acc.as_ref()
                    .map(|a| format!("[Akun #{} ({})] ", a.id, a.masked_email().unwrap_or_else(|| a.label.clone())))
                    .unwrap_or_default();
                anyhow::bail!("{}Antigravity CLI failed: {}", acc_tag, err_msg);
            }

            // Find JSON line from output
            let mut parsed: Option<AgyJsonOutput> = None;
            for line in stdout_str.lines().rev() {
                let trimmed = line.trim();
                if trimmed.starts_with('{') && trimmed.ends_with('}') {
                    if let Ok(val) = serde_json::from_str::<AgyJsonOutput>(trimmed) {
                        parsed = Some(val);
                        break;
                    }
                }
            }

            let result = match parsed {
                Some(p) => {
                    if p.status.to_lowercase() == "error" {
                        let err_text = p.error.unwrap_or_else(|| "Unknown error from CLI".to_string());
                        let is_err_transient = is_transient_error(&err_text);

                        // If model already produced a valid, non-empty response before stream interrupted, salvage it!
                        let sanitized_candidate = sanitize_agent_response(&p.response);
                        if !sanitized_candidate.is_empty() && (is_err_transient || err_text.to_lowercase().contains("stream")) {
                            warn!(
                                "Antigravity CLI stream interrupted, but model produced a valid response ({} chars). Gracefully returning response.",
                                sanitized_candidate.len()
                            );
                            return Ok(AgentResponse {
                                conversation_id: p.conversation_id,
                                response_text: sanitized_candidate,
                                duration_seconds: if p.duration_seconds > 0.0 {
                                    p.duration_seconds
                                } else {
                                    duration
                                },
                            });
                        }

                        if self
                            .handle_recoverable_cli_error(
                                &bin_path,
                                &mut active_model,
                                model_override,
                                use_cli_default,
                                &mut target_conv_id,
                                active_acc.as_ref(),
                                &mut attempt,
                                max_attempts,
                                &err_text,
                                &mut recovery,
                            )
                            .await
                        {
                            continue;
                        }
                        let acc_tag = active_acc.as_ref()
                            .map(|a| format!("[Akun #{} ({})] ", a.id, a.masked_email().unwrap_or_else(|| a.label.clone())))
                            .unwrap_or_default();
                        anyhow::bail!("{}Antigravity CLI execution error: {}", acc_tag, err_text);
                    }
                    AgentResponse {
                        conversation_id: p.conversation_id,
                        response_text: sanitize_agent_response(&p.response),
                        duration_seconds: if p.duration_seconds > 0.0 {
                            p.duration_seconds
                        } else {
                            duration
                        },
                    }
                }
                None => {
                    let sanitized = sanitize_agent_response(stdout_str.trim());
                    if sanitized.is_empty() {
                        anyhow::bail!("Antigravity CLI completed without returning a response text.");
                    }
                    AgentResponse {
                        conversation_id: conversation_id.unwrap_or("default").to_string(),
                        response_text: sanitized,
                        duration_seconds: duration,
                    }
                }
            };

            return Ok(result);
        }

        anyhow::bail!("All account attempts exhausted.");
    }
}

#[async_trait]
impl AgentEnginePort for AntigravityCliAdapter {
    async fn execute_with_model(
        &self,
        conversation_id: Option<&str>,
        prompt: &str,
        model_override: Option<&str>,
    ) -> anyhow::Result<AgentResponse> {
        // Internal daemon callers (scheduled tasks / admin simulator) get primary bot access
        // without exposing personal Companion credentials.
        self.run_agent(conversation_id, prompt, model_override, None, None, Authority::Staff, None)
            .await
    }

    async fn execute_with_model_and_capability(
        &self,
        conversation_id: Option<&str>,
        prompt: &str,
        model_override: Option<&str>,
        capability: Option<&crate::core::domain::capability::TurnCapability>,
    ) -> anyhow::Result<AgentResponse> {
        // The token and gateway env vars are scoped strictly to this turn's verified authority.
        // Absent capability defaults fail-closed to Guest (zero gateway secrets).
        let authority = capability.map(|c| c.authority).unwrap_or(Authority::Guest);
        self.run_agent(
            conversation_id,
            prompt,
            model_override,
            capability.map(|c| c.token.as_str()),
            capability.map(|c| c.issued_at),
            authority,
            None,
        )
        .await
    }

    async fn execute_with_capability_and_timeout(
        &self,
        conversation_id: Option<&str>,
        prompt: &str,
        capability: Option<&crate::core::domain::capability::TurnCapability>,
        timeout_override: Option<Duration>,
    ) -> anyhow::Result<AgentResponse> {
        let authority = capability.map(|c| c.authority).unwrap_or(Authority::Guest);
        self.run_agent(
            conversation_id,
            prompt,
            None,
            capability.map(|c| c.token.as_str()),
            capability.map(|c| c.issued_at),
            authority,
            timeout_override,
        )
        .await
    }

    async fn get_model(&self) -> String {
        self.model.read().await.clone()
    }

    async fn set_model(&self, model: &str) -> anyhow::Result<()> {
        let mut validated = resolve_model_name(model)?;
        if validated.eq_ignore_ascii_case(AUTO_MODEL_ALIAS) {
            let bin = self.resolve_binary();
            let discovery =
                fetch_models_from_agy_cli_with_binary(&bin.to_string_lossy()).await;
            validated = select_compatible_model(&discovery.models, AUTO_MODEL_ALIAS)
                .unwrap_or_else(|| DEFAULT_MODEL.to_string());
        }
        let mut lock = self.model.write().await;
        *lock = validated;
        Ok(())
    }

    async fn reconcile_model_with_cli(&self) -> Option<(String, String)> {
        let current = self.model.read().await.clone();
        if current.eq_ignore_ascii_case(CLI_DEFAULT_MODEL) {
            return None;
        }
        let bin = self.resolve_binary();
        let discovery = fetch_models_from_agy_cli_with_binary(&bin.to_string_lossy()).await;
        if discovery.source != ModelSource::Dynamic {
            return None;
        }
        let chosen = select_compatible_model(&discovery.models, &current)?;
        if chosen.eq_ignore_ascii_case(&current) {
            return None;
        }
        warn!(
            "Active model '{}' is unavailable or set to auto; reconciled with live AGY CLI to '{}'",
            current, chosen
        );
        let mut lock = self.model.write().await;
        *lock = chosen.clone();
        Some((current, chosen))
    }

    async fn list_models(&self) -> crate::core::ports::ModelCatalog {
        let bin = self.resolve_binary();
        let discovery = fetch_models_from_agy_cli_with_binary(&bin.to_string_lossy()).await;
        discovery.into()
    }

    async fn is_authenticated(&self) -> bool {
        self.pool_manager.is_authenticated().await
    }

    async fn save_auth_token(&self, token_content: &str) -> anyhow::Result<()> {
        self.pool_manager.save_auth_token(token_content).await
    }

    async fn remove_account(&self, account_id: usize) -> anyhow::Result<bool> {
        self.pool_manager.remove_account(account_id).await
    }

    async fn clear_account_pool(&self) -> anyhow::Result<usize> {
        self.pool_manager.clear_account_pool().await
    }

    async fn get_account_pool_status(&self) -> Vec<crate::core::ports::AccountPoolStatus> {
        self.pool_manager.get_account_pool_status().await
    }

    async fn init_oauth_session(&self) -> anyhow::Result<(String, String)> {
        oauth::init_oauth_session().await
    }

    async fn exchange_oauth_code(&self, session_id: &str, code: &str) -> anyhow::Result<String> {
        let token_content = oauth::exchange_oauth_code(session_id, code).await?;
        self.save_auth_token(&token_content).await?;
        let email = extract_email_from_token(&token_content)
            .unwrap_or_else(|| "Akun Baru".to_string());
        Ok(email)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::adapters::driven::agy_cli::account_pool::AccountToken;


    #[tokio::test]
    async fn test_pool_remove_and_clear() {
        let pool = vec![
            AccountToken::new(1, "Account-Default".to_string(), Some("default@gmail.com".to_string()), "tok1".to_string()),
            AccountToken::new(2, "Account-2".to_string(), Some("second@gmail.com".to_string()), "tok2".to_string()),
            AccountToken::new(3, "Account-3".to_string(), Some("third@gmail.com".to_string()), "tok3".to_string()),
        ];

        let pool_manager = Arc::new(TokenPoolManager::with_pool(pool));
        let adapter = AntigravityCliAdapter::with_pool_manager(
            "/bin/true",
            "gemini-2.5-flash",
            "/tmp",
            60,
            "http://localhost:8080",
            "secret",
            pool_manager,
        );

        // Test remove Account #2
        let removed = adapter.remove_account(2).await.unwrap();
        assert!(removed);

        let status = adapter.get_account_pool_status().await;
        assert_eq!(status.len(), 2);
        assert_eq!(status[0].id, 1);
        assert_eq!(status[0].label, "Account-Default");
        assert_eq!(status[1].id, 2);
        assert_eq!(status[1].label, "Account-2");

        // Test clear (retains primary account)
        let cleared = adapter.clear_account_pool().await.unwrap();
        assert_eq!(cleared, 1);

        let status = adapter.get_account_pool_status().await;
        assert_eq!(status.len(), 1);
        assert_eq!(status[0].id, 1);
        assert_eq!(status[0].label, "Account-Default");
    }

    #[tokio::test]
    async fn test_unlimited_zero_timeout_does_not_timeout_immediately() {
        let pool = vec![
            AccountToken::new(1, "Account-Default".to_string(), Some("default@gmail.com".to_string()), "tok1".to_string()),
        ];
        let pool_manager = Arc::new(TokenPoolManager::with_pool(pool));
        // Using /bin/echo to simulate a successful CLI call returning valid JSON
        let adapter = AntigravityCliAdapter::with_pool_manager(
            "/bin/echo",
            "gemini-2.5-flash",
            "/tmp",
            0, // 0 = unlimited
            "http://localhost:8080",
            "secret",
            pool_manager,
        );

        // When timeout is 0, execution must not fail with timeout
        let res = adapter.execute(Some("c1"), "{\"conversation_id\":\"c1\",\"status\":\"DONE\",\"response\":\"hello\"}").await;
        // Even if echo doesn't parse full prompt flags as real agy, it shouldn't fail with "timed out after 0 seconds"
        if let Err(e) = res {
            assert!(!e.to_string().contains("timed out after 0 seconds"), "Must not time out immediately on zero timeout: {}", e);
        }
    }

    #[tokio::test]
    async fn test_error_attribution_contains_account_info() {
        let pool = vec![
            AccountToken::new(1, "Account-Primary".to_string(), Some("testuser@gmail.com".to_string()), "tok1".to_string()),
        ];
        let pool_manager = Arc::new(TokenPoolManager::with_pool(pool));
        // Using /bin/false to simulate a failed CLI process
        let adapter = AntigravityCliAdapter::with_pool_manager(
            "/bin/false",
            "gemini-2.5-flash",
            "/tmp",
            10,
            "http://localhost:8080",
            "secret",
            pool_manager,
        );

        let res = adapter.execute(None, "hello").await;
        assert!(res.is_err());
        let err_msg = res.unwrap_err().to_string();
        // The error must explicitly contain the account tag [Akun #1 (tes***@gmail.com)]
        assert!(err_msg.contains("[Akun #1 (tes***@gmail.com)]"), "Expected account attribution tag in error, got: {}", err_msg);
    }

    #[tokio::test]
    async fn test_phase20_least_privilege_subprocess_env_isolation() {
        use crate::core::domain::capability::{Authority, TurnCapability};
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("aina_phase20_env_test_{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let script_path = dir.join("fake_agy_env.sh");
        let script = r#"#!/bin/sh
printf '{"conversation_id":"env_test","status":"DONE","response":"BASE=%s|API=%s|COMP_URL=%s|COMP_KEY=%s|TOK=%s|STARTED=%s"}\n' \
  "${WHATSMEOW_BASE_URL:-NONE}" \
  "${WHATSMEOW_API_KEY:-NONE}" \
  "${WHATSMEOW_COMPANION_URL:-NONE}" \
  "${WHATSMEOW_COMPANION_KEY:-NONE}" \
  "${AINA_TURN_TOKEN:-NONE}" \
  "${AINA_TURN_STARTED_EPOCH:-NONE}"
"#;
        std::fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let pool = vec![AccountToken::new(
            1,
            "Test-Account".to_string(),
            Some("test@example.com".to_string()),
            "tok1".to_string(),
        )];
        let adapter = AntigravityCliAdapter::with_companion(
            &script_path,
            "gemini-2.5-flash",
            &dir,
            15,
            "http://127.0.0.1:8080",
            "PRIMARY_SECRET_XYZ",
            Some("http://127.0.0.1:8081".to_string()),
            Some("COMPANION_SECRET_ABC".to_string()),
        )
        .with_test_pool(Arc::new(TokenPoolManager::with_pool(pool)));

        let now = 1_700_000_000;

        // 1. Guest turn: ZERO Whatsmeow or Companion credentials exposed
        let guest_cap = TurnCapability::mint("guest@s.whatsapp.net", Authority::Guest, "guest@s.whatsapp.net", "direct", "m1", now);
        let guest_res = adapter
            .execute_with_capability(None, "hello", Some(&guest_cap))
            .await
            .unwrap();
        assert_eq!(
            guest_res.response_text,
            format!("BASE=NONE|API=NONE|COMP_URL=NONE|COMP_KEY=NONE|TOK={}|STARTED={}", guest_cap.token, now)
        );

        // 2. Missing capability (None): fail-closed to Guest (ZERO credentials)
        let none_res = adapter
            .execute_with_capability(None, "hello", None)
            .await
            .unwrap();
        assert_eq!(
            none_res.response_text,
            "BASE=NONE|API=NONE|COMP_URL=NONE|COMP_KEY=NONE|TOK=NONE|STARTED=NONE"
        );

        // 3. Staff turn: primary gateway key ONLY, ZERO Companion credentials
        let staff_cap = TurnCapability::mint("staff@s.whatsapp.net", Authority::Staff, "staff@s.whatsapp.net", "direct", "m2", now);
        let staff_res = adapter
            .execute_with_capability(None, "hello", Some(&staff_cap))
            .await
            .unwrap();
        assert_eq!(
            staff_res.response_text,
            format!(
                "BASE=http://127.0.0.1:8080|API=PRIMARY_SECRET_XYZ|COMP_URL=NONE|COMP_KEY=NONE|TOK={}|STARTED={}",
                staff_cap.token, now
            )
        );

        // 4. Admin turn: full configured primary + companion credentials
        let admin_cap = TurnCapability::mint("admin@s.whatsapp.net", Authority::Admin, "admin@s.whatsapp.net", "direct", "m3", now);
        let admin_res = adapter
            .execute_with_capability(None, "hello", Some(&admin_cap))
            .await
            .unwrap();
        assert_eq!(
            admin_res.response_text,
            format!(
                "BASE=http://127.0.0.1:8080|API=PRIMARY_SECRET_XYZ|COMP_URL=http://127.0.0.1:8081|COMP_KEY=COMPANION_SECRET_ABC|TOK={}|STARTED={}",
                admin_cap.token, now
            )
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_runtime_self_heals_retired_model_and_passes_xhigh_effort() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("aina_model_heal_test_{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let script_path = dir.join("fake_agy_model.sh");
        // Fake CLI supports `models` returning Gemini 4 Hydrogen variants, rejects
        // retired `gemini-3.8-flash-medium`, and echoes `--model` + `--effort`.
        let script = r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf 'gemini-4-hydrogen-high\tGemini 4 Hydrogen (High)\n'
  printf 'gemini-4-hydrogen-xhigh\tGemini 4 Hydrogen (XHigh)\n'
  printf 'gemini-4-hydrogen-medium\tGemini 4 Hydrogen (Medium)\n'
  exit 0
fi
model=""
effort=""
while [ $# -gt 0 ]; do
  case "$1" in
    --model) model="$2"; shift 2 ;;
    --effort) effort="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [ "$model" = "gemini-3.9-retired-medium" ]; then
  echo "error: invalid model selection (--model \"$model\" --effort \"$effort\"): model $model is not recognized as a known model" >&2
  exit 1
fi
printf '{"conversation_id":"heal_1","status":"SUCCESS","response":"MODEL=%s|EFFORT=%s"}\n' "$model" "$effort"
"#;
        std::fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let pool = vec![AccountToken::new(
            1,
            "Test-Account".to_string(),
            Some("test@example.com".to_string()),
            "tok1".to_string(),
        )];
        let adapter = AntigravityCliAdapter::with_pool_manager(
            &script_path,
            "gemini-3.9-retired-medium",
            &dir,
            15,
            "http://127.0.0.1:8080",
            "secret",
            Arc::new(TokenPoolManager::with_pool(pool)),
        );

        let res = adapter.execute(None, "hello").await.unwrap();
        assert_eq!(res.response_text, "MODEL=gemini-4-hydrogen-medium|EFFORT=medium");
        assert_eq!(adapter.get_model().await, "gemini-4-hydrogen-medium");

        let xhigh_res = adapter
            .execute_with_model(None, "deep", Some("gemini-4-hydrogen-xhigh"))
            .await
            .unwrap();
        assert_eq!(xhigh_res.response_text, "MODEL=gemini-4-hydrogen-xhigh|EFFORT=xhigh");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_runtime_falls_back_to_cli_default_when_models_discovery_unavailable() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("aina_model_omit_test_{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let script_path = dir.join("fake_agy_omit.sh");
        // Fake CLI fails `models`, rejects explicit `--model`, succeeds when `--model` is omitted.
        let script = r#"#!/bin/sh
if [ "$1" = "models" ]; then
  exit 1
fi
model="OMITTED"
while [ $# -gt 0 ]; do
  case "$1" in
    --model) model="$2"; shift 2 ;;
    --effort) shift 2 ;;
    *) shift ;;
  esac
done
if [ "$model" != "OMITTED" ]; then
  echo "error: invalid model selection (--model \"$model\"): unsupported model" >&2
  exit 1
fi
printf '{"conversation_id":"omit_1","status":"SUCCESS","response":"USED_DEFAULT"}\n'
"#;
        std::fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let pool = vec![AccountToken::new(
            1,
            "Test-Account".to_string(),
            Some("test@example.com".to_string()),
            "tok1".to_string(),
        )];
        let adapter = AntigravityCliAdapter::with_pool_manager(
            &script_path,
            "gemini-4-hydrogen-medium",
            &dir,
            15,
            "http://127.0.0.1:8080",
            "secret",
            Arc::new(TokenPoolManager::with_pool(pool)),
        );

        let res = adapter.execute(None, "hello").await.unwrap();
        assert_eq!(res.response_text, "USED_DEFAULT");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_cli_default_mode_omits_model_and_effort_flags() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("aina_cli_default_test_{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let script_path = dir.join("fake_agy_cli_default.sh");
        let script = r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf 'gemini-4-hydrogen-medium\tGemini 4 Hydrogen (Medium)\n'
  exit 0
fi
for arg in "$@"; do
  if [ "$arg" = "--model" ] || [ "$arg" = "--effort" ]; then
    echo "error: unexpected flag $arg in cli-default mode" >&2
    exit 1
  fi
done
printf '{"conversation_id":"cli_def_1","status":"SUCCESS","response":"CLI_DEFAULT_OK"}\n'
"#;
        std::fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let pool = vec![AccountToken::new(
            1,
            "Test-Account".to_string(),
            Some("test@example.com".to_string()),
            "tok1".to_string(),
        )];
        let adapter = AntigravityCliAdapter::with_pool_manager(
            &script_path,
            "cli-default",
            &dir,
            15,
            "http://127.0.0.1:8080",
            "secret",
            Arc::new(TokenPoolManager::with_pool(pool)),
        );

        assert!(adapter.reconcile_model_with_cli().await.is_none());
        let res = adapter.execute(None, "hello").await.unwrap();
        assert_eq!(res.response_text, "CLI_DEFAULT_OK");
        let catalog = adapter.list_models().await;
        assert_eq!(catalog.models.first().map(|m| m.id.as_str()), Some("cli-default"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_stale_conversation_id_recovers_with_fresh_session() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("aina_stale_conv_test_{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let script_path = dir.join("fake_agy_stale_conv.sh");
        let script = r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf 'gemini-4-hydrogen-medium\tGemini 4 Hydrogen (Medium)\n'
  exit 0
fi
for arg in "$@"; do
  if [ "$arg" = "--conversation" ]; then
    echo 'error: conversation "df49484c-a467-4d38-8cbe-b86449a3d6f4" not found' >&2
    exit 1
  fi
done
printf '{"conversation_id":"fresh_conv_999","status":"SUCCESS","response":"RECOVERED_FRESH_SESSION"}\n'
"#;
        std::fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let pool = vec![AccountToken::new(
            1,
            "Test-Account".to_string(),
            Some("test@example.com".to_string()),
            "tok1".to_string(),
        )];
        let adapter = AntigravityCliAdapter::with_pool_manager(
            &script_path,
            "cli-default",
            &dir,
            15,
            "http://127.0.0.1:8080",
            "secret",
            Arc::new(TokenPoolManager::with_pool(pool)),
        );

        let res = adapter
            .execute(Some("df49484c-a467-4d38-8cbe-b86449a3d6f4"), "hello")
            .await
            .unwrap();
        assert_eq!(res.conversation_id, "fresh_conv_999");
        assert_eq!(res.response_text, "RECOVERED_FRESH_SESSION");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_runtime_retries_upstream_not_found_404_with_fresh_session_and_succeeds() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("aina_upstream_404_test_{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let script_path = dir.join("fake_agy_404.sh");
        let counter_path = dir.join("calls.txt");
        let script = format!(
            r#"#!/bin/sh
if [ "$1" = "models" ]; then
  printf 'gemini-4-neon-high\tGemini 4 Neon (High)\n'
  exit 0
fi
has_conv=0
for arg in "$@"; do
  if [ "$arg" = "--conversation" ]; then
    has_conv=1
  fi
done
count=0
if [ -f "{counter}" ]; then
  count=$(cat "{counter}")
fi
count=$((count + 1))
echo "$count" > "{counter}"
if [ "$count" -eq 1 ]; then
  echo 'error: NOT_FOUND (code 404): Requested entity was not found.' >&2
  echo 'AGY_ERROR: {{"short_error":"NOT_FOUND (code 404): Requested entity was not found.","status":"NOT_FOUND","error_code":404,"code_kind":"http","retryable":false,"error_id":"test-404-1"}}' >&2
  exit 1
fi
if [ "$has_conv" -eq 1 ]; then
  echo "error: expected --conversation to be dropped on 404 retry" >&2
  exit 1
fi
printf '{{"conversation_id":"recovered_404_conv","status":"SUCCESS","response":"RECOVERED_AFTER_404"}}\n'
"#,
            counter = counter_path.display()
        );
        std::fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let pool = vec![
            AccountToken::new(1, "Account-1".to_string(), Some("quota@example.com".to_string()), "tok1".to_string()),
            AccountToken::new(2, "Account-2".to_string(), Some("healthy@example.com".to_string()), "tok2".to_string()),
        ];
        let manager = Arc::new(TokenPoolManager::with_pool(pool));
        // Simulate exact production scenario: Account #1 in quota cooldown, Account #2 hits 404 once.
        manager
            .mark_cooldown(1, Duration::from_secs(1800), Some("Quota / Rate Limit Exceeded"))
            .await;

        let adapter = AntigravityCliAdapter::with_pool_manager(
            &script_path,
            "cli-default",
            &dir,
            15,
            "http://127.0.0.1:8080",
            "secret",
            manager,
        );

        let res = adapter
            .execute(Some("old-conv-id"), "cek sumber data")
            .await
            .unwrap();
        assert_eq!(res.conversation_id, "recovered_404_conv");
        assert_eq!(res.response_text, "RECOVERED_AFTER_404");
        assert_eq!(std::fs::read_to_string(&counter_path).unwrap().trim(), "2");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_runtime_upstream_not_found_404_on_explicit_model_falls_back_to_cli_default() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("aina_explicit_404_test_{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let script_path = dir.join("fake_agy_explicit_404.sh");
        let script = r#"#!/bin/sh
if [ "$1" = "models" ]; then
  exit 1
fi
has_model=0
for arg in "$@"; do
  if [ "$arg" = "--model" ]; then
    has_model=1
  fi
done
if [ "$has_model" -eq 1 ]; then
  echo 'error: NOT_FOUND (code 404): Requested entity was not found.' >&2
  exit 1
fi
printf '{"conversation_id":"fallback_404_conv","status":"SUCCESS","response":"FALLBACK_CLI_DEFAULT_OK"}\n'
"#;
        std::fs::write(&script_path, script).unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let pool = vec![AccountToken::new(
            1,
            "Test-Account".to_string(),
            Some("test@example.com".to_string()),
            "tok1".to_string(),
        )];
        let adapter = AntigravityCliAdapter::with_pool_manager(
            &script_path,
            "gemini-4-neon-high",
            &dir,
            15,
            "http://127.0.0.1:8080",
            "secret",
            Arc::new(TokenPoolManager::with_pool(pool)),
        );

        let res = adapter.execute(None, "hello").await.unwrap();
        assert_eq!(res.response_text, "FALLBACK_CLI_DEFAULT_OK");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

