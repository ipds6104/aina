//! Antigravity CLI adapter module partitioned according to Single Responsibility Principle (SRP):
//! - `adapter`: Process runner and AgentEnginePort implementation.
//! - `account_pool`: Multi-account pool lifecycle, cooldown calculation, and quota error detection.
//! - `models`: AI model catalog and alias normalization.
//! - `oauth`: OAuth browser PKCE session directories and authorization code sanitization.
//! - `sanitizer`: Agent response post-processing and intermediate log stripping.

pub mod account_pool;
pub mod adapter;
pub mod models;
pub mod oauth;
pub mod sanitizer;
pub mod updater;

#[allow(unused_imports)]
pub use account_pool::{
    extract_email_from_token, extract_quota_cooldown_duration, is_auth_error, is_quota_error,
    is_transient_error, mask_email, AccountToken, StoredAccountToken,
};
pub use adapter::AntigravityCliAdapter;
#[allow(unused_imports)]
pub use models::{
    effort_tier_for_model, fetch_models_from_agy_cli, fetch_models_from_agy_cli_with_binary,
    get_available_models, is_effort_unsupported_error, is_unsupported_model_error,
    resolve_model_name, select_compatible_model, AUTO_MODEL_ALIAS, CLI_DEFAULT_MODEL,
    DEFAULT_MODEL, DynamicModelDiscovery, DynamicModelEntry, ModelSource,
};
#[allow(unused_imports)]
pub use oauth::{get_oauth_session_dir, is_safe_session_id, sanitize_oauth_code};
#[allow(unused_imports)]
pub use sanitizer::sanitize_agent_response;
#[allow(unused_imports)]
pub use updater::{is_auto_canary_update_enabled, is_auto_update_disabled_by_policy, AgyUpdater};
