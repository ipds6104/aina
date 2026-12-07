use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatType {
    DirectMessage,
    Group,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Sender {
    pub jid: String,
    pub name: Option<String>,
    /// Optional alternate JID provided by the gateway (e.g. canonical `@s.whatsapp.net`
    /// phone JID when the group event's primary `jid` is a WhatsApp `@lid`).
    #[serde(default)]
    pub alt_jid: Option<String>,
}

impl Sender {
    /// Returns `(alias_jid, canonical_jid)` when `jid` and `alt_jid` form a valid
    /// `@lid` <-> `@s.whatsapp.net` pair, preferring `@s.whatsapp.net` as canonical.
    pub fn lid_phone_alias_pair(&self) -> Option<(&str, &str)> {
        let alt = self.alt_jid.as_deref().map(str::trim).filter(|s| !s.is_empty())?;
        let primary = self.jid.trim();
        if primary.is_empty() || primary == alt {
            return None;
        }
        if primary.ends_with("@lid") && alt.ends_with("@s.whatsapp.net") {
            Some((primary, alt))
        } else if alt.ends_with("@lid") && primary.ends_with("@s.whatsapp.net") {
            Some((alt, primary))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotedMessage {
    pub id: String,
    pub sender_jid: String,
    pub text: String,
    #[serde(default)]
    pub remote_jid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    WhatsApp,
    WebSimulator,
    Discord,
    Telegram,
    Custom(String),
}

impl std::fmt::Display for Platform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Platform::WhatsApp => write!(f, "WhatsApp"),
            Platform::WebSimulator => write!(f, "Web Dashboard / Simulator"),
            Platform::Discord => write!(f, "Discord"),
            Platform::Telegram => write!(f, "Telegram"),
            Platform::Custom(s) => write!(f, "{}", s),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionRole {
    PrimaryBot,
    UserCompanion,
}

impl Default for SessionRole {
    fn default() -> Self {
        SessionRole::PrimaryBot
    }
}

impl std::fmt::Display for SessionRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionRole::PrimaryBot => write!(f, "PrimaryBot"),
            SessionRole::UserCompanion => write!(f, "UserCompanion"),
        }
    }
}

fn default_platform() -> Platform {
    Platform::WhatsApp
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncomingMessage {
    pub id: String,
    #[serde(default = "default_platform")]
    pub platform: Platform,
    #[serde(default)]
    pub session_role: SessionRole,
    pub chat_jid: String,
    pub chat_type: ChatType,
    pub sender: Sender,
    pub text: String,
    pub timestamp: i64,
    pub is_from_me: bool,
    pub quoted_message: Option<QuotedMessage>,
    pub mentioned_jids: Vec<String>,
    #[serde(default)]
    pub is_bot_mentioned: bool,
    #[serde(default)]
    pub bot_lid: Option<String>,
    #[serde(default)]
    pub has_media: bool,
    #[serde(default)]
    pub media_type: Option<String>,
    #[serde(default)]
    pub media_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerKind {
    /// Direct message or explicit group invocation (`@Aina`, `!aina`, bot name, gateway mention).
    Explicit,
    /// Group message that only quotes/replies to one of the bot's prior messages without
    /// explicitly naming or tagging the bot. May be continuing a dialogue with Aina or
    /// pointing another group member to Aina's previous message.
    SoftQuotedReply,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatekeeperDecision {
    Respond { reason: String, trigger: TriggerKind },
    Ignore { reason: String },
    RecordOnly { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresenceState {
    Composing,
    Paused,
}
