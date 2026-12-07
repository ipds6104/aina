//! Outbound message delivery pipeline: control directives (`[NO_REPLY]`, `[REACT:...]`),
//! redundant report suppression, multi-bubble delivery, and sidecar transcript appending.

use crate::core::domain::{split_response_into_bubbles, IncomingMessage, PresenceState};
use crate::core::ports::{AgentResponse, SessionStorePort, WhatsAppPort};
use std::sync::Arc;
use tracing::info;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryOutcome {
    SentText,
    SentReaction(String),
    SilentSkip,
    SuppressedRedundant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlDirective {
    SilentSkip,
    ReactionOnly(String),
    RedundantReport,
    SendText,
}

pub struct ResponseDeliverer;

impl ResponseDeliverer {
    /// Determines whether the agent mistakenly outputted an internal confirmation report after sending a text.
    pub fn is_redundant_report(response_text: &str) -> bool {
        let trimmed = response_text.trim();
        trimmed.starts_with("Pesan balasan sudah terkirim")
            || trimmed.starts_with("Pesan tanggapan telah berhasil dikirim")
            || trimmed.starts_with("Pesan telah berhasil dikirim")
            || trimmed.starts_with("Pesan berhasil dikirim")
    }

    /// Classifies agent output into an outbound delivery directive.
    /// Supports `[NO_REPLY]` / `[NO_SEND]` / `[SILENT]` for graceful group silence and
    /// `[REACT:<emoji>]` for lightweight emoji-only acknowledgments.
    pub fn parse_control_directive(response_text: &str) -> ControlDirective {
        let trimmed = response_text.trim();
        if trimmed.is_empty() {
            return ControlDirective::SilentSkip;
        }

        let first_line = trimmed
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .trim_matches(|c| matches!(c, '`' | '"' | '\'' | '*' | '_'))
            .trim()
            .trim_end_matches(|c| matches!(c, '.' | '!'));
        let first_upper = first_line.to_ascii_uppercase();
        if matches!(first_upper.as_str(), "[NO_REPLY]" | "[NO_SEND]" | "[SILENT]") {
            return ControlDirective::SilentSkip;
        }

        if !trimmed.contains('\n') {
            let clean = trimmed.trim_matches(|c| matches!(c, '`' | '"' | '\'' | '*' | '_')).trim();
            if clean.len() > 8 && clean[..7].eq_ignore_ascii_case("[react:") && clean.ends_with(']') {
                let emoji = clean[7..clean.len() - 1].trim();
                if !emoji.is_empty()
                    && emoji.len() <= 16
                    && !emoji
                        .chars()
                        .any(|c| c.is_whitespace() || c.is_ascii_alphanumeric())
                {
                    return ControlDirective::ReactionOnly(emoji.to_string());
                }
            }
        }

        if Self::is_redundant_report(trimmed) {
            return ControlDirective::RedundantReport;
        }

        ControlDirective::SendText
    }

    /// Delivers the agent response back to WhatsApp and updates message history and companion media sidecars.
    pub async fn deliver_agent_response(
        whatsapp: &Arc<dyn WhatsAppPort>,
        session_store: &Arc<dyn SessionStorePort>,
        bot_jid: &str,
        msg: &IncomingMessage,
        agent_res: &AgentResponse,
        quote_id: Option<&str>,
    ) -> anyhow::Result<DeliveryOutcome> {
        match Self::parse_control_directive(&agent_res.response_text) {
            ControlDirective::SilentSkip => {
                info!(
                    "Suppressed outbound WhatsApp reply for chat {} via silent control directive",
                    msg.chat_jid
                );
                return Ok(DeliveryOutcome::SilentSkip);
            }
            ControlDirective::ReactionOnly(emoji) => {
                let _ = whatsapp
                    .send_reaction_with_session(&msg.chat_jid, &msg.id, &emoji, msg.session_role)
                    .await;
                let reaction_note = format!("[Reaksi WhatsApp: {}]", emoji);
                session_store
                    .record_message(&msg.chat_jid, bot_jid, &reaction_note, true)
                    .await?;
                return Ok(DeliveryOutcome::SentReaction(emoji));
            }
            ControlDirective::RedundantReport => {
                info!(
                    "Suppressed redundant agent tool confirmation report to prevent double-posting: {}",
                    agent_res.response_text.trim()
                );
                return Ok(DeliveryOutcome::SuppressedRedundant);
            }
            ControlDirective::SendText => {}
        }

        // 1. Record bot reply in session store
        session_store
            .record_message(&msg.chat_jid, bot_jid, &agent_res.response_text, true)
            .await?;

        // 2. Deliver via multi-bubble WhatsApp messages
        let bubbles = split_response_into_bubbles(&agent_res.response_text);
        for (i, bubble) in bubbles.iter().enumerate() {
            let quote = if i == 0 { quote_id } else { None };
            if i > 0 {
                let _ = whatsapp
                    .send_presence_with_session(
                        &msg.chat_jid,
                        PresenceState::Composing,
                        msg.session_role,
                    )
                    .await;
                tokio::time::sleep(tokio::time::Duration::from_millis(600)).await;
            }

            whatsapp
                .send_text_with_session(&msg.chat_jid, bubble, quote, msg.session_role)
                .await?;
        }

        // 3. Append AI response transcript to companion media sidecar .txt if present
        if let Some(ref media_path) = msg.media_path {
            let sidecar_txt_path = std::path::Path::new(media_path).with_extension("txt");
            if sidecar_txt_path.exists() {
                use tokio::io::AsyncWriteExt;
                let append_content =
                    format!("\n--- Analisis & Respon Aina ---\n{}\n", agent_res.response_text);
                if let Ok(mut file) = tokio::fs::OpenOptions::new()
                    .append(true)
                    .open(&sidecar_txt_path)
                    .await
                {
                    let _ = file.write_all(append_content.as_bytes()).await;
                    info!("Appended AI response transcript to sidecar {:?}", sidecar_txt_path);
                }
            }
        }

        Ok(DeliveryOutcome::SentText)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_control_directive_handles_silent_and_reaction_tokens() {
        assert_eq!(
            ResponseDeliverer::parse_control_directive("[NO_REPLY]"),
            ControlDirective::SilentSkip
        );
        assert_eq!(
            ResponseDeliverer::parse_control_directive("  `[no_reply]`  "),
            ControlDirective::SilentSkip
        );
        assert_eq!(
            ResponseDeliverer::parse_control_directive("[NO_REPLY]\n(ditujukan ke rekan lain)"),
            ControlDirective::SilentSkip
        );
        assert_eq!(
            ResponseDeliverer::parse_control_directive("[SILENT]"),
            ControlDirective::SilentSkip
        );
        assert_eq!(
            ResponseDeliverer::parse_control_directive("[REACT:👍]"),
            ControlDirective::ReactionOnly("👍".to_string())
        );
        assert_eq!(
            ResponseDeliverer::parse_control_directive("[react: 🙏 ]"),
            ControlDirective::ReactionOnly("🙏".to_string())
        );
        // Reject invalid ASCII word inside REACT directive so normal text is never mangled
        assert_eq!(
            ResponseDeliverer::parse_control_directive("[REACT:halo]"),
            ControlDirective::SendText
        );
        // Substantive reply mentioning [NO_REPLY] mid-sentence is delivered normally
        assert_eq!(
            ResponseDeliverer::parse_control_directive("Gunakan token [NO_REPLY] untuk diam."),
            ControlDirective::SendText
        );
    }
}
