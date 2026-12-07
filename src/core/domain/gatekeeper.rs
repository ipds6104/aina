use super::message::{ChatType, GatekeeperDecision, IncomingMessage, SessionRole, TriggerKind};

pub struct Gatekeeper;

impl Gatekeeper {
    /// Pure domain decision logic to determine if Aina should respond to an incoming WhatsApp message.
    /// Supports both PrimaryBot (dedicated bot session) and UserCompanion (personal WhatsApp shadow sensor).
    pub fn evaluate(
        msg: &IncomingMessage,
        bot_jid: &str,
        bot_name: &str,
        bot_lid: Option<&str>,
    ) -> GatekeeperDecision {
        // 0. Explicitly ignore incoming status broadcast stories (WhatsApp Status / Stories)
        // When contacts (including Admin) post a WhatsApp story, it arrives with chat_jid="status@broadcast".
        // Aina should NEVER treat an incoming status story as a direct message or auto-reply with a counter status story!
        if msg.chat_jid == "status@broadcast" || msg.chat_jid.starts_with("status@") || msg.sender.jid == "status@broadcast" {
            return GatekeeperDecision::Ignore {
                reason: "WhatsApp status broadcast story ignored".to_string(),
            };
        }

        // 1. Ignore empty text unless media (photo/document) is attached
        let trimmed_text = msg.text.trim();
        if trimmed_text.is_empty() && !msg.has_media {
            return GatekeeperDecision::Ignore {
                reason: "Empty message ignored".to_string(),
            };
        }

        let effective_lid = msg.bot_lid.as_deref().or(bot_lid);

        match msg.session_role {
            SessionRole::PrimaryBot => Self::evaluate_primary_bot(msg, trimmed_text, bot_jid, bot_name, effective_lid),
            SessionRole::UserCompanion => Self::evaluate_user_companion(msg, trimmed_text, bot_jid, bot_name, effective_lid),
        }
    }

    fn evaluate_primary_bot(
        msg: &IncomingMessage,
        trimmed_text: &str,
        bot_jid: &str,
        bot_name: &str,
        bot_lid: Option<&str>,
    ) -> GatekeeperDecision {
        // Ignore own messages to prevent infinite loops on the dedicated bot number
        if msg.is_from_me {
            return GatekeeperDecision::Ignore {
                reason: "Self message ignored".to_string(),
            };
        }

        // Direct Message (1-on-1 private chat) to dedicated bot -> Always respond
        if msg.chat_type == ChatType::DirectMessage {
            return GatekeeperDecision::Respond {
                reason: "Direct message received".to_string(),
                trigger: TriggerKind::Explicit,
            };
        }

        // Group Chat -> Evaluate explicit invocation vs soft quoted reply vs pure pointer
        Self::evaluate_group_trigger(msg, trimmed_text, bot_jid, bot_name, bot_lid)
    }

    fn evaluate_user_companion(
        msg: &IncomingMessage,
        _trimmed_text: &str,
        _bot_jid: &str,
        _bot_name: &str,
        _bot_lid: Option<&str>,
    ) -> GatekeeperDecision {
        match msg.chat_type {
            ChatType::DirectMessage => {
                // Strict Privacy & De-duplication:
                // The companion session is a passive shadow sensor. It never intervenes in personal DMs,
                // and DMs addressed to Aina are already handled directly by the PrimaryBot gateway.
                GatekeeperDecision::Ignore {
                    reason: "Companion session strictly ignores all DMs for privacy and de-duplication".to_string(),
                }
            }
            ChatType::Group => {
                // Passive Sensor (Shadow Mode):
                // Group messages are ingested passively into the knowledge base (FTS5 / SQLite) as ambient context.
                // Aina NEVER sends replies or speaks using the user's personal companion account.
                GatekeeperDecision::RecordOnly {
                    reason: "Companion ambient group message recorded for context".to_string(),
                }
            }
        }
    }

    fn is_bot_jid(candidate: &str, bot_jid_clean: &str, bot_lid_clean: Option<&str>) -> bool {
        (!bot_jid_clean.is_empty() && candidate.contains(bot_jid_clean))
            || bot_lid_clean
                .filter(|lid| !lid.is_empty())
                .map(|lid| candidate.contains(lid))
                .unwrap_or(false)
    }

    /// Returns true ONLY when a quoted reply to Aina contains strictly `@mention` handles to
    /// other group members (and zero words, zero question marks, zero media) — the unambiguous
    /// WhatsApp gesture of pointing a colleague to a previous message.
    fn is_pure_non_bot_mention_pointer(
        msg: &IncomingMessage,
        trimmed_text: &str,
        bot_jid_clean: &str,
        bot_lid_clean: Option<&str>,
    ) -> bool {
        if msg.has_media || msg.mentioned_jids.is_empty() {
            return false;
        }
        let has_bot_mention = msg
            .mentioned_jids
            .iter()
            .any(|m| Self::is_bot_jid(m, bot_jid_clean, bot_lid_clean));
        if has_bot_mention {
            return false;
        }

        let mut saw_at_token = false;
        for token in trimmed_text.split_whitespace() {
            if token.starts_with('@') && token.len() > 1 {
                saw_at_token = true;
                continue;
            }
            // Any alphanumeric word or question mark means real human intent — defer to LLM
            if token.chars().any(|c| c.is_alphanumeric() || c == '?') {
                return false;
            }
        }
        saw_at_token
    }

    fn evaluate_group_trigger(
        msg: &IncomingMessage,
        trimmed_text: &str,
        bot_jid: &str,
        bot_name: &str,
        bot_lid: Option<&str>,
    ) -> GatekeeperDecision {
        let bot_jid_clean = bot_jid.split('@').next().unwrap_or(bot_jid);
        let bot_lid_clean = bot_lid.map(|lid| lid.split('@').next().unwrap_or(lid));
        let lower_text = trimmed_text.to_lowercase();
        let lower_bot_name = bot_name.to_lowercase();

        // 0. Explicit flag from webhook gateway
        if msg.is_bot_mentioned {
            return GatekeeperDecision::Respond {
                reason: "Bot explicitly mentioned via gateway flag".to_string(),
                trigger: TriggerKind::Explicit,
            };
        }

        // 1. Command triggers: !aina, /aina, !ai, /ai
        let cmd_prefixes = [
            format!("!{}", lower_bot_name),
            format!("/{}", lower_bot_name),
            "!ai".to_string(),
            "/ai".to_string(),
            "!aina".to_string(),
            "/aina".to_string(),
        ];
        for prefix in &cmd_prefixes {
            if lower_text == *prefix || lower_text.starts_with(&format!("{} ", prefix)) {
                return GatekeeperDecision::Respond {
                    reason: format!("Command trigger '{}'", prefix),
                    trigger: TriggerKind::Explicit,
                };
            }
        }

        // 2. Mention check via mentioned_jids (matches phone JID OR LID)
        for mentioned in &msg.mentioned_jids {
            if mentioned.contains(bot_jid_clean) {
                return GatekeeperDecision::Respond {
                    reason: "Bot mentioned via JID in group".to_string(),
                    trigger: TriggerKind::Explicit,
                };
            }
            if let Some(lid) = bot_lid_clean {
                if mentioned.contains(lid) {
                    return GatekeeperDecision::Respond {
                        reason: "Bot mentioned via LID in group".to_string(),
                        trigger: TriggerKind::Explicit,
                    };
                }
            }
        }

        // 3. Name prefix / address check in text (checked BEFORE quoted reply so explicit
        //    "Aina tolong cek" while quoting Aina stays Explicit)
        let mut name_patterns = vec![
            format!("@{}", lower_bot_name),
            format!("{}:", lower_bot_name),
            format!("{},", lower_bot_name),
            format!("halo {}", lower_bot_name),
            format!("hai {}", lower_bot_name),
            format!("mbak {}", lower_bot_name),
            format!("kak {}", lower_bot_name),
            format!("tolong {}", lower_bot_name),
            format!("hey {}", lower_bot_name),
        ];

        // If bot LID is known, also recognize @<bot_lid> in raw text!
        if let Some(lid) = bot_lid_clean {
            name_patterns.push(format!("@{}", lid));
        }

        for pattern in &name_patterns {
            if lower_text.starts_with(pattern) || lower_text.contains(pattern) {
                return GatekeeperDecision::Respond {
                    reason: format!("Bot addressed by pattern '{}'", pattern),
                    trigger: TriggerKind::Explicit,
                };
            }
        }

        // 4. Exact match or single word mention at start
        if lower_text == lower_bot_name || lower_text.starts_with(&format!("{} ", lower_bot_name)) {
            return GatekeeperDecision::Respond {
                reason: "Bot name called at beginning of message".to_string(),
                trigger: TriggerKind::Explicit,
            };
        }

        // 5. Quoted message reply check (someone replied to bot's previous message WITHOUT
        //    explicitly naming/tagging the bot)
        if let Some(quoted) = &msg.quoted_message {
            if Self::is_bot_jid(&quoted.sender_jid, bot_jid_clean, bot_lid_clean) {
                if Self::is_pure_non_bot_mention_pointer(msg, trimmed_text, bot_jid_clean, bot_lid_clean) {
                    return GatekeeperDecision::RecordOnly {
                        reason: "Quoted bot message contains only non-bot @mentions (pure group pointer)"
                            .to_string(),
                    };
                }
                let reason = if bot_lid_clean
                    .map(|lid| quoted.sender_jid.contains(lid))
                    .unwrap_or(false)
                {
                    "Bot quoted/replied via LID in group (soft trigger)".to_string()
                } else {
                    "Bot quoted/replied in group (soft trigger)".to_string()
                };
                return GatekeeperDecision::Respond {
                    reason,
                    trigger: TriggerKind::SoftQuotedReply,
                };
            }
        }

        // Default for group messages on primary bot: record for context memory
        GatekeeperDecision::RecordOnly {
            reason: "Group message without direct bot invocation recorded for context".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::message::{ChatType, Platform, Sender, SessionRole};

    fn make_msg(
        chat_type: ChatType,
        text: &str,
        is_from_me: bool,
        session_role: SessionRole,
        chat_jid: &str,
        sender_jid: &str,
    ) -> IncomingMessage {
        IncomingMessage {
            id: "msg-1".to_string(),
            platform: Platform::WhatsApp,
            session_role,
            chat_jid: chat_jid.to_string(),
            chat_type,
            sender: Sender {
                jid: sender_jid.to_string(),
                name: Some("Budi".to_string()),
                alt_jid: None,
            },
            text: text.to_string(),
            timestamp: 1726040000,
            is_from_me,
            quoted_message: None,
            mentioned_jids: vec![],
            is_bot_mentioned: false,
            bot_lid: None,
            has_media: false,
            media_type: None,
            media_path: None,
        }
    }

    #[test]
    fn test_primary_dm_always_responds() {
        let msg = make_msg(
            ChatType::DirectMessage,
            "Halo apa kabar?",
            false,
            SessionRole::PrimaryBot,
            "user-1@s.whatsapp.net",
            "user-1@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::Respond { .. }));
    }

    #[test]
    fn test_primary_group_unmentioned_records_only() {
        let msg = make_msg(
            ChatType::Group,
            "Meeting jam 2 ya semuanya",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "user-1@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::RecordOnly { .. }));
    }

    #[test]
    fn test_primary_group_name_addressed_responds() {
        let msg = make_msg(
            ChatType::Group,
            "Aina, tolong buatkan script backup db",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "user-1@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::Respond { .. }));
    }

    #[test]
    fn test_primary_group_mentioned_via_lid_responds() {
        let mut msg = make_msg(
            ChatType::Group,
            "@109389310636200",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "user-1@s.whatsapp.net",
        );
        msg.mentioned_jids = vec!["109389310636200@lid".to_string()];
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", Some("109389310636200@lid"));
        assert!(matches!(dec, GatekeeperDecision::Respond { .. }));
    }

    #[test]
    fn test_primary_group_raw_text_lid_tag_responds() {
        let msg = make_msg(
            ChatType::Group,
            "Ini tdi, @109389310636200",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "user-1@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", Some("109389310636200@lid"));
        assert!(matches!(dec, GatekeeperDecision::Respond { .. }));
    }

    #[test]
    fn test_primary_group_explicit_flag_responds() {
        let mut msg = make_msg(
            ChatType::Group,
            "tolong periksa",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "user-1@s.whatsapp.net",
        );
        msg.is_bot_mentioned = true;
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::Respond { .. }));
    }

    #[test]
    fn test_primary_self_message_ignored() {
        let msg = make_msg(
            ChatType::DirectMessage,
            "Pesan dari bot sendiri",
            true,
            SessionRole::PrimaryBot,
            "user-1@s.whatsapp.net",
            "628999@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::Ignore { .. }));
    }

    #[test]
    fn test_companion_external_dm_strictly_ignored() {
        // Someone sends a personal DM to user's companion WhatsApp account
        let msg = make_msg(
            ChatType::DirectMessage,
            "Bro ntar malam nongkrong gak?",
            false,
            SessionRole::UserCompanion,
            "friend@s.whatsapp.net",
            "friend@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::Ignore { .. }));
    }

    #[test]
    fn test_companion_dm_strictly_ignored() {
        // User sends a message in DM (e.g. chatting with Aina or chatting with himself)
        let msg = make_msg(
            ChatType::DirectMessage,
            "!aina ingatkan besok belanja server",
            true,
            SessionRole::UserCompanion,
            "628111@s.whatsapp.net",
            "628111@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::Ignore { .. }));
    }

    #[test]
    fn test_companion_group_with_trigger_records_only() {
        // User speaks in group calling !aina; companion records passively and never speaks as user
        let msg = make_msg(
            ChatType::Group,
            "!aina rangkum diskusi barusan",
            true,
            SessionRole::UserCompanion,
            "work-group@g.us",
            "628111@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::RecordOnly { .. }));
    }

    #[test]
    fn test_companion_group_ambient_records_only() {
        // Other members chat in group without trigger -> ambient logging
        let msg = make_msg(
            ChatType::Group,
            "Oke sprint planning jam 10 pagi",
            false,
            SessionRole::UserCompanion,
            "work-group@g.us",
            "colleague@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::RecordOnly { .. }));
    }

    #[test]
    fn test_media_with_empty_text_responds_in_dm() {
        let mut msg = make_msg(
            ChatType::DirectMessage,
            "",
            false,
            SessionRole::PrimaryBot,
            "user-1@s.whatsapp.net",
            "user-1@s.whatsapp.net",
        );
        msg.has_media = true;
        msg.media_type = Some("image".to_string());
        msg.media_path = Some("/data/workspaces/default/media/msg-1.jpg".to_string());

        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::Respond { .. }));
    }

    #[test]
    fn test_status_broadcast_story_strictly_ignored() {
        let msg = make_msg(
            ChatType::DirectMessage,
            "Lagi ngopi santai sambil coding",
            false,
            SessionRole::PrimaryBot,
            "status@broadcast",
            "628111@s.whatsapp.net",
        );
        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(dec, GatekeeperDecision::Ignore { .. }));
    }

    #[test]
    fn test_group_quoted_reply_without_explicit_bot_mention_is_soft_trigger() {
        let mut msg = make_msg(
            ChatType::Group,
            "Tambahin @6281110000002 ke daftar ini ya",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "6281110000001@s.whatsapp.net",
        );
        msg.quoted_message = Some(super::super::message::QuotedMessage {
            id: "q-bot-1".to_string(),
            sender_jid: "628999@s.whatsapp.net".to_string(),
            text: "Rekap peserta rapat hari ini...".to_string(),
            remote_jid: None,
        });
        msg.mentioned_jids = vec!["6281110000002@s.whatsapp.net".to_string()];

        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(
            dec,
            GatekeeperDecision::Respond {
                trigger: TriggerKind::SoftQuotedReply,
                ..
            }
        ));
    }

    #[test]
    fn test_group_quoted_reply_with_explicit_bot_name_stays_explicit_trigger() {
        let mut msg = make_msg(
            ChatType::Group,
            "Aina tolong rapikan tabelnya",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "6281110000001@s.whatsapp.net",
        );
        msg.quoted_message = Some(super::super::message::QuotedMessage {
            id: "q-bot-2".to_string(),
            sender_jid: "628999@s.whatsapp.net".to_string(),
            text: "Draft tabel sementara".to_string(),
            remote_jid: None,
        });

        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(
            dec,
            GatekeeperDecision::Respond {
                trigger: TriggerKind::Explicit,
                ..
            }
        ));
    }

    #[test]
    fn test_group_quoted_reply_pure_non_bot_mention_pointer_records_only() {
        let mut msg = make_msg(
            ChatType::Group,
            "@6281110000002 @10000000000003",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "6281110000001@s.whatsapp.net",
        );
        msg.quoted_message = Some(super::super::message::QuotedMessage {
            id: "q-bot-3".to_string(),
            sender_jid: "109389310636200@lid".to_string(),
            text: "Pengingat jadwal pengumpulan laporan".to_string(),
            remote_jid: None,
        });
        msg.mentioned_jids = vec![
            "6281110000002@s.whatsapp.net".to_string(),
            "10000000000003@lid".to_string(),
        ];

        let dec = Gatekeeper::evaluate(
            &msg,
            "628999@s.whatsapp.net",
            "Aina",
            Some("109389310636200@lid"),
        );
        assert!(matches!(dec, GatekeeperDecision::RecordOnly { .. }));
    }

    #[test]
    fn test_group_quoted_reply_mention_with_question_mark_remains_soft_trigger() {
        let mut msg = make_msg(
            ChatType::Group,
            "@6281110000002 ?",
            false,
            SessionRole::PrimaryBot,
            "group-123@g.us",
            "6281110000001@s.whatsapp.net",
        );
        msg.quoted_message = Some(super::super::message::QuotedMessage {
            id: "q-bot-4".to_string(),
            sender_jid: "628999@s.whatsapp.net".to_string(),
            text: "Daftar petugas jaga".to_string(),
            remote_jid: None,
        });
        msg.mentioned_jids = vec!["6281110000002@s.whatsapp.net".to_string()];

        let dec = Gatekeeper::evaluate(&msg, "628999@s.whatsapp.net", "Aina", None);
        assert!(matches!(
            dec,
            GatekeeperDecision::Respond {
                trigger: TriggerKind::SoftQuotedReply,
                ..
            }
        ));
    }
}

