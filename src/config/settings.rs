use serde::Deserialize;
use std::env;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub app: SystemConfig,
    pub server: ServerConfig,
    pub whatsmeow: WhatsmeowConfig,
    pub agent: AgentConfig,
    pub scheduler: SchedulerConfig,
    pub database: DatabaseConfig,
    #[serde(default)]
    pub oidc: OidcConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SystemConfig {
    #[serde(default = "default_timezone")]
    pub timezone: String,
    #[serde(default = "default_timezone_offset")]
    pub timezone_offset_hours: i32,
    #[serde(default = "default_locale")]
    pub locale: String,
}

fn default_timezone() -> String {
    "Asia/Jakarta".to_string()
}

fn default_timezone_offset() -> i32 {
    7 // WIB (UTC+7)
}

fn default_locale() -> String {
    "id-ID".to_string()
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self {
            timezone: default_timezone(),
            timezone_offset_hours: default_timezone_offset(),
            locale: default_locale(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WhatsmeowConfig {
    pub base_url: String,
    pub api_key: String,
    pub bot_jid: String,
    pub bot_name: String,
    #[serde(default = "default_send_endpoint")]
    pub send_endpoint: String,
    #[serde(default = "default_presence_endpoint")]
    pub presence_endpoint: String,
    #[serde(default)]
    pub bot_session_id: Option<String>,
    #[serde(default)]
    pub bot_lid: Option<String>,
    #[serde(default)]
    pub companion_jid: Option<String>,
    #[serde(default)]
    pub companion_name: Option<String>,
    #[serde(default)]
    pub companion_session_id: Option<String>,
    #[serde(default)]
    pub companion_base_url: Option<String>,
    #[serde(default)]
    pub companion_api_key: Option<String>,
}

fn default_send_endpoint() -> String {
    "/api/v1/messages/send-text".to_string()
}

fn default_presence_endpoint() -> String {
    "/send/presence".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct AgentConfig {
    #[serde(default = "default_binary_path")]
    pub binary_path: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_workspace")]
    pub workspace_dir: String,
    #[serde(default)]
    pub knowledge_base_dir: Option<String>,
    #[serde(default)]
    pub knowledge_base_repo: Option<String>,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u64,
    #[serde(default = "default_persona_file")]
    pub persona_file: String,
    #[serde(default = "default_organization_file")]
    pub organization_file: String,
    #[serde(default = "default_admin_jid")]
    pub admin_jid: String,
}

fn default_binary_path() -> String {
    "agy".to_string()
}

fn default_model() -> String {
    "cli-default".to_string()
}

fn default_workspace() -> String {
    "./workspaces/default".to_string()
}

fn default_timeout() -> u64 {
    0 // 0 = unlimited / no timeout (runs as long as needed)
}

fn default_persona_file() -> String {
    "config/persona.md".to_string()
}

fn default_organization_file() -> String {
    "config/organization.md".to_string()
}

fn default_admin_jid() -> String {
    String::new()
}

#[derive(Debug, Clone, Deserialize)]
pub struct SchedulerConfig {
    #[serde(default = "default_scheduler_enabled")]
    pub enabled: bool,
    #[serde(default = "default_scheduler_interval")]
    pub interval_seconds: u64,
    #[serde(default = "default_scheduler_task_timeout")]
    pub task_timeout_seconds: u64,
    #[serde(default = "default_scheduler_command_timeout")]
    pub command_timeout_seconds: u64,
    #[serde(default = "default_scheduler_max_concurrent")]
    pub max_concurrent_tasks: usize,
}

fn default_scheduler_enabled() -> bool {
    true
}

fn default_scheduler_interval() -> u64 {
    60
}

fn default_scheduler_task_timeout() -> u64 {
    600 // 10 minutes hard ceiling per scheduled agent task (prevents 24h idle wait hangs)
}

fn default_scheduler_command_timeout() -> u64 {
    180 // 3 minutes hard ceiling per direct deterministic command
}

fn default_scheduler_max_concurrent() -> usize {
    3 // Up to 3 concurrent scheduled tasks; direct notifications never block behind agents
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseConfig {
    #[serde(default = "default_db_path")]
    pub path: String,
}

fn default_db_path() -> String {
    "data/aina.db".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct OidcConfig {
    #[serde(default = "default_oidc_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub issuer_url: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub redirect_uri: Option<String>,
    #[serde(default = "default_oidc_scopes")]
    pub scopes: String,
    #[serde(default = "default_oidc_provider_name")]
    pub provider_name: String,
    #[serde(default)]
    pub session_secret: Option<String>,
    #[serde(default)]
    pub admin_users: Option<Vec<String>>,
    #[serde(default)]
    pub allowed_domains: Option<Vec<String>>,
}

fn default_oidc_enabled() -> bool {
    false
}

fn default_oidc_scopes() -> String {
    "openid profile email".to_string()
}

fn default_oidc_provider_name() -> String {
    "Single Sign-On (SSO)".to_string()
}

impl Default for OidcConfig {
    fn default() -> Self {
        Self {
            enabled: default_oidc_enabled(),
            issuer_url: None,
            client_id: None,
            client_secret: None,
            redirect_uri: None,
            scopes: default_oidc_scopes(),
            provider_name: default_oidc_provider_name(),
            session_secret: None,
            admin_users: None,
            allowed_domains: None,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            app: SystemConfig::default(),
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 8090,
            },
            whatsmeow: WhatsmeowConfig {
                base_url: "http://localhost:3000".to_string(),
                api_key: "default-secret".to_string(),
                bot_jid: "628123456789@s.whatsapp.net".to_string(),
                bot_name: "Aina".to_string(),
                send_endpoint: default_send_endpoint(),
                presence_endpoint: default_presence_endpoint(),
                bot_session_id: None,
                bot_lid: None,
                companion_jid: None,
                companion_name: None,
                companion_session_id: None,
                companion_base_url: None,
                companion_api_key: None,
            },
            agent: AgentConfig {
                binary_path: default_binary_path(),
                model: default_model(),
                workspace_dir: default_workspace(),
                knowledge_base_dir: None,
                knowledge_base_repo: None,
                timeout_seconds: default_timeout(),
                persona_file: default_persona_file(),
                organization_file: default_organization_file(),
                admin_jid: default_admin_jid(),
            },
            scheduler: SchedulerConfig {
                enabled: default_scheduler_enabled(),
                interval_seconds: default_scheduler_interval(),
                task_timeout_seconds: default_scheduler_task_timeout(),
                command_timeout_seconds: default_scheduler_command_timeout(),
                max_concurrent_tasks: default_scheduler_max_concurrent(),
            },
            database: DatabaseConfig {
                path: default_db_path(),
            },
            oidc: OidcConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn load_dotenv() {
        let candidates = [Path::new(".env"), Path::new("../.env")];
        for path in &candidates {
            if let Ok(content) = fs::read_to_string(path) {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty() || trimmed.starts_with('#') {
                        continue;
                    }
                    if let Some((key, val)) = trimmed.split_once('=') {
                        let key = key.trim();
                        let mut val = val.trim();
                        if (val.starts_with('"') && val.ends_with('"'))
                            || (val.starts_with('\'') && val.ends_with('\''))
                        {
                            if val.len() >= 2 {
                                val = &val[1..val.len() - 1];
                            }
                        }
                        if env::var(key).is_err() {
                            unsafe {
                                env::set_var(key, val);
                            }
                        }
                    }
                }
                break;
            }
        }
    }

    pub fn load_from_file_or_default<P: AsRef<Path>>(path: P) -> Self {
        Self::load_dotenv();
        let mut config = if let Ok(content) = fs::read_to_string(path) {
            serde_yaml::from_str(&content).unwrap_or_default()
        } else {
            AppConfig::default()
        };

        config.apply_env_overrides();
        config
    }

    /// Overrides configuration parameters using Environment Variables (ideal for Coolify/Docker)
    pub fn apply_env_overrides(&mut self) {
        // Server overrides (Coolify often injects PORT)
        if let Ok(port_str) = env::var("PORT").or_else(|_| env::var("SERVER_PORT")) {
            if let Ok(p) = port_str.parse::<u16>() {
                self.server.port = p;
            }
        }
        if let Ok(host) = env::var("SERVER_HOST") {
            self.server.host = host;
        }

        // Whatsmeow overrides
        if let Ok(val) = env::var("WHATSMEOW_BASE_URL") {
            self.whatsmeow.base_url = val;
        }
        if let Ok(val) = env::var("WHATSMEOW_API_KEY").or_else(|_| env::var("AINA_API_KEY")) {
            self.whatsmeow.api_key = val;
        }
        if let Ok(val) = env::var("WHATSMEOW_BOT_JID") {
            self.whatsmeow.bot_jid = val;
        }
        if let Ok(val) = env::var("WHATSMEOW_BOT_NAME") {
            self.whatsmeow.bot_name = val;
        }
        if let Ok(val) = env::var("WHATSMEOW_SEND_ENDPOINT") {
            self.whatsmeow.send_endpoint = val;
        }
        if let Ok(val) = env::var("WHATSMEOW_PRESENCE_ENDPOINT") {
            self.whatsmeow.presence_endpoint = val;
        }
        if let Ok(val) = env::var("WHATSMEOW_BOT_SESSION_ID") {
            if !val.trim().is_empty() {
                self.whatsmeow.bot_session_id = Some(val);
            }
        }
        if let Ok(val) = env::var("WHATSMEOW_BOT_LID").or_else(|_| env::var("BOT_LID")) {
            if !val.trim().is_empty() {
                self.whatsmeow.bot_lid = Some(val);
            }
        }
        if let Ok(val) = env::var("WHATSMEOW_COMPANION_JID") {
            if !val.trim().is_empty() {
                self.whatsmeow.companion_jid = Some(val);
            }
        }
        if let Ok(val) = env::var("WHATSMEOW_COMPANION_NAME") {
            if !val.trim().is_empty() {
                self.whatsmeow.companion_name = Some(val);
            }
        }
        if let Ok(val) = env::var("WHATSMEOW_COMPANION_SESSION_ID") {
            if !val.trim().is_empty() {
                self.whatsmeow.companion_session_id = Some(val);
            }
        }
        if let Ok(val) = env::var("WHATSMEOW_COMPANION_BASE_URL").or_else(|_| env::var("WHATSMEOW_COMPANION_URL")) {
            if !val.trim().is_empty() {
                self.whatsmeow.companion_base_url = Some(val);
            }
        }
        if let Ok(val) = env::var("WHATSMEOW_COMPANION_API_KEY") {
            if !val.trim().is_empty() {
                self.whatsmeow.companion_api_key = Some(val);
            }
        }

        // Agent overrides
        if let Ok(val) = env::var("AGENT_BINARY_PATH").or_else(|_| env::var("AGY_BINARY_PATH")) {
            self.agent.binary_path = val;
        }
        if let Ok(val) = env::var("AGENT_MODEL") {
            self.agent.model = val;
        }
        if let Ok(val) = env::var("AGENT_WORKSPACE").or_else(|_| env::var("AINA_WORKSPACE")) {
            self.agent.workspace_dir = val;
        }
        if let Ok(val) = env::var("AINA_KB_DIR")
            .or_else(|_| env::var("KNOWLEDGE_BASE_DIR"))
            .or_else(|_| env::var("AGENT_KB_DIR"))
        {
            if !val.trim().is_empty() {
                self.agent.knowledge_base_dir = Some(val.trim().to_string());
            }
        }
        if let Ok(val) = env::var("KNOWLEDGE_BASE_REPO").or_else(|_| env::var("AINA_KB_REPO")) {
            if !val.trim().is_empty() {
                self.agent.knowledge_base_repo = Some(val.trim().to_string());
            }
        }
        if let Ok(val) = env::var("AGENT_TIMEOUT_SECONDS") {
            if let Ok(t) = val.parse::<u64>() {
                self.agent.timeout_seconds = t;
            }
        }
        if let Ok(val) = env::var("AGENT_PERSONA_FILE") {
            self.agent.persona_file = val;
        }
        if let Ok(val) = env::var("AGENT_ORGANIZATION_FILE").or_else(|_| env::var("ORGANIZATION_FILE")) {
            self.agent.organization_file = val;
        }
        if let Ok(val) = env::var("ADMIN_JID").or_else(|_| env::var("AINA_ADMIN_JID")) {
            if !val.trim().is_empty() {
                self.agent.admin_jid = val;
            }
        }
        // WhatsApp may address the same human by a privacy identifier (LID) in
        // groups and by phone JID in DMs. Both must be listed to be admin.
        if let Ok(val) = env::var("ADMIN_LID").or_else(|_| env::var("AINA_ADMIN_LID")) {
            let val = val.trim();
            if !val.is_empty() {
                if self.agent.admin_jid.trim().is_empty() {
                    self.agent.admin_jid = val.to_string();
                } else {
                    self.agent.admin_jid =
                        format!("{},{}", self.agent.admin_jid.trim(), val);
                }
            }
        }
        // Documented Root of Trust fallback: the Companion account is the owner.
        if self.agent.admin_jid.trim().is_empty() {
            if let Some(ref companion) = self.whatsmeow.companion_jid {
                if !companion.trim().is_empty() {
                    self.agent.admin_jid = companion.clone();
                }
            }
        }

        // Scheduler overrides
        if let Ok(val) = env::var("SCHEDULER_ENABLED") {
            self.scheduler.enabled = val.to_lowercase() == "true" || val == "1";
        }
        if let Ok(val) = env::var("SCHEDULER_INTERVAL_SECONDS") {
            if let Ok(i) = val.parse::<u64>() {
                self.scheduler.interval_seconds = i;
            }
        }
        if let Ok(val) = env::var("SCHEDULER_TASK_TIMEOUT_SECONDS") {
            if let Ok(t) = val.parse::<u64>() {
                self.scheduler.task_timeout_seconds = t.max(30);
            }
        }
        if let Ok(val) = env::var("SCHEDULER_COMMAND_TIMEOUT_SECONDS") {
            if let Ok(t) = val.parse::<u64>() {
                self.scheduler.command_timeout_seconds = t.max(10);
            }
        }
        if let Ok(val) = env::var("SCHEDULER_MAX_CONCURRENT_TASKS") {
            if let Ok(c) = val.parse::<usize>() {
                self.scheduler.max_concurrent_tasks = c.clamp(1, 16);
            }
        }

        // Database overrides
        if let Ok(val) = env::var("DATABASE_PATH") {
            self.database.path = val;
        }

        // App / Locale / Timezone overrides (WIB default)
        if let Ok(val) = env::var("AINA_TIMEZONE").or_else(|_| env::var("TZ")) {
            if !val.trim().is_empty() {
                self.app.timezone = val;
            }
        }
        if let Ok(val) = env::var("AINA_TIMEZONE_OFFSET").or_else(|_| env::var("TIMEZONE_OFFSET")) {
            if let Ok(offset) = val.parse::<i32>() {
                self.app.timezone_offset_hours = offset;
            }
        }
        if let Ok(val) = env::var("AINA_LOCALE").or_else(|_| env::var("LANG")).or_else(|_| env::var("LC_ALL")) {
            if !val.trim().is_empty() {
                self.app.locale = val;
            }
        }

        // OIDC / Single Sign-On (SSO) overrides (Framework-Agnostic)
        if let Ok(val) = env::var("OIDC_ENABLED").or_else(|_| env::var("AINA_OIDC_ENABLED")) {
            let lower = val.to_lowercase();
            self.oidc.enabled = lower == "true" || lower == "1" || lower == "yes";
        }
        if let Ok(val) = env::var("OIDC_ISSUER_URL").or_else(|_| env::var("AINA_OIDC_ISSUER_URL")) {
            if !val.trim().is_empty() {
                self.oidc.issuer_url = Some(val.trim().to_string());
            }
        }
        if let Ok(val) = env::var("OIDC_CLIENT_ID").or_else(|_| env::var("AINA_OIDC_CLIENT_ID")) {
            if !val.trim().is_empty() {
                self.oidc.client_id = Some(val.trim().to_string());
            }
        }
        if let Ok(val) = env::var("OIDC_CLIENT_SECRET").or_else(|_| env::var("AINA_OIDC_CLIENT_SECRET")) {
            if !val.trim().is_empty() {
                self.oidc.client_secret = Some(val.trim().to_string());
            }
        }
        if let Ok(val) = env::var("OIDC_REDIRECT_URI")
            .or_else(|_| env::var("OIDC_REDIRECT_URL"))
            .or_else(|_| env::var("AINA_OIDC_REDIRECT_URI"))
            .or_else(|_| env::var("AINA_OIDC_REDIRECT_URL"))
        {
            if !val.trim().is_empty() {
                self.oidc.redirect_uri = Some(val.trim().to_string());
            }
        }
        if let Ok(val) = env::var("OIDC_SCOPES").or_else(|_| env::var("AINA_OIDC_SCOPES")) {
            if !val.trim().is_empty() {
                self.oidc.scopes = val.trim().to_string();
            }
        }
        if let Ok(val) = env::var("OIDC_PROVIDER_NAME").or_else(|_| env::var("AINA_OIDC_PROVIDER_NAME")) {
            if !val.trim().is_empty() {
                self.oidc.provider_name = val.trim().to_string();
            }
        }
        if let Ok(val) = env::var("OIDC_SESSION_SECRET")
            .or_else(|_| env::var("SESSION_SECRET"))
            .or_else(|_| env::var("AINA_OIDC_SESSION_SECRET"))
        {
            if !val.trim().is_empty() {
                self.oidc.session_secret = Some(val.trim().to_string());
            }
        }
        if let Ok(val) = env::var("OIDC_ADMIN_USERS").or_else(|_| env::var("AINA_OIDC_ADMIN_USERS")) {
            if !val.trim().is_empty() {
                let list: Vec<String> = val.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                self.oidc.admin_users = Some(list);
            }
        }
        if let Ok(val) = env::var("OIDC_ALLOWED_DOMAINS").or_else(|_| env::var("AINA_OIDC_ALLOWED_DOMAINS")) {
            if !val.trim().is_empty() {
                let list: Vec<String> = val.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                self.oidc.allowed_domains = Some(list);
            }
        }
    }

    pub fn load_persona(&self) -> String {
        if let Ok(persona_override) = env::var("AINA_PERSONA_TEXT") {
            if !persona_override.trim().is_empty() {
                return persona_override;
            }
        }

        fs::read_to_string(&self.agent.persona_file).unwrap_or_else(|_| {
            "Kamu adalah Aina, asisten dan rekan kerja cerdas yang ramah, cekatan, dan solutif."
                .to_string()
        })
    }

    pub fn load_organization(&self) -> String {
        if let Ok(org_override) = env::var("AINA_ORGANIZATION_TEXT") {
            if !org_override.trim().is_empty() {
                return org_override;
            }
        }

        fs::read_to_string(&self.agent.organization_file).unwrap_or_else(|_| {
            "Organisasi: Layanan Teknis & Rekayasa Perangkat Lunak. Peran Aina: Rekan Kerja Teknis."
                .to_string()
        })
    }
}
