use super::state::{ActiveTaskInfo, WebhookServerState, CHAT_QUEUE_CAPACITY};
use crate::core::domain::IncomingMessage;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{error, info, warn};

pub fn is_kill_or_cancel_command(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    lower == "kill"
        || lower == "stop"
        || lower == "batal"
        || lower == "cancel"
        || lower == "berhenti"
        || lower == "kill task"
        || lower == "stop task"
        || lower == "batalkan"
        || lower == "hentikan"
        || lower.starts_with("/kill")
        || lower.starts_with("/cancel")
        || lower.starts_with("/stop")
        || lower.contains("kill task")
        || lower.contains("stop task")
        || lower.contains("batalkan task")
        || lower.contains("hentikan task")
}

pub fn is_status_or_inquiry_command(text: &str) -> bool {
    crate::core::domain::is_in_flight_progress_inquiry(text)
}

/// Returns true when a direct message warrants immediate `composing` presence
/// prior to waiting out the 3.5s multi-bubble debounce window.
pub fn should_emit_eager_dm_composing(msg: &IncomingMessage) -> bool {
    msg.chat_type == crate::core::domain::ChatType::DirectMessage
        && msg.chat_jid != "status@broadcast"
        && (!msg.text.trim().is_empty() || msg.has_media)
        && !is_kill_or_cancel_command(&msg.text)
        && !is_status_or_inquiry_command(&msg.text)
        && crate::core::domain::detect_conversational_closing(&msg.text).is_none()
}

pub async fn dispatch_message_to_queue(state: &Arc<WebhookServerState>, msg: IncomingMessage) {
    let now_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;

    // 1. Intercept Kill / Cancel / Stop commands IMMEDIATELY (Control Plane Bypass)
    if is_kill_or_cancel_command(&msg.text) {
        let mut active = state.active_tasks.lock().await;
        if let Some(task_info) = active.remove(&msg.chat_jid) {
            task_info.abort_handle.abort();
            info!(
                "Aborted active running task for chat {} due to user kill command: '{}'",
                msg.chat_jid, msg.text
            );

            // 1a. Immediately dismiss typing presence and close active progress session
            let _ = state
                .session_store
                .complete_active_turn_progress_for_chat(&msg.chat_jid)
                .await;
            let _ = state
                .usecase
                .whatsapp()
                .send_presence_with_session(&msg.chat_jid, crate::core::domain::PresenceState::Paused, msg.session_role)
                .await;

            // 1b. Mark any in-progress audits for this chat as cancelled in the database
            let filter = crate::core::domain::ActionAuditFilter {
                chat_jid: Some(msg.chat_jid.clone()),
                status: Some("in_progress".to_string()),
                limit: Some(5),
                ..Default::default()
            };
            if let Ok(in_prog_audits) = state.session_store.query_action_audits(&filter).await {
                for in_prog in in_prog_audits {
                    let dur = (now_epoch - in_prog.created_at_epoch).max(0) as f64;
                    let _ = state.session_store.update_action_audit_result(
                        in_prog.id,
                        in_prog.conversation_id.as_deref(),
                        None,
                        Some("Dibatalkan oleh pengguna (killed by user)"),
                        "cancelled",
                        Some(dur),
                        &[],
                        None,
                    ).await;
                }
            }

            let reply = "Siaapp Bang Ihza, tugas yang sedang berjalan berhasil Aina hentikan paksa (killed) 👍".to_string();
            let _ = state.session_store.record_message(&msg.chat_jid, &state.bot_jid, &reply, true).await;

            // 1c. Record the cancellation action audit
            let conv_id = state.session_store.get_conversation_id(&msg.chat_jid).await.ok().flatten();
            let kill_audit = crate::core::domain::NewWhatsAppActionAudit {
                message_id: msg.id.clone(),
                chat_jid: msg.chat_jid.clone(),
                chat_type: match msg.chat_type {
                    crate::core::domain::ChatType::Group => "group".to_string(),
                    crate::core::domain::ChatType::DirectMessage => "direct".to_string(),
                },
                sender_jid: msg.sender.jid.clone(),
                sender_name: msg.sender.name.clone(),
                decision: "respond".to_string(),
                decision_reason: "User cancelled active task via control command".to_string(),
                conversation_id: conv_id,
                status: "success".to_string(),
                input_text: msg.text.clone(),
                has_media: false,
                media_path: None,
                response_text: Some(reply.clone()),
                error_message: None,
                duration_seconds: Some(0.0),
                tools_invoked: vec!["task_kill".to_string(), "builtin:kill".to_string()],
                usecase: "system_and_control".to_string(),
                created_at_epoch: now_epoch,
                completed_at_epoch: Some(now_epoch),
            };
            let _ = state.session_store.record_action_audit(&kill_audit).await;

            let quote_id = match msg.chat_type {
                crate::core::domain::ChatType::Group => Some(msg.id.as_str()),
                crate::core::domain::ChatType::DirectMessage => None,
            };
            let _ = state.usecase.whatsapp().send_text_with_session(&msg.chat_jid, &reply, quote_id, msg.session_role).await;
            let _ = state.usecase.whatsapp().send_presence_with_session(&msg.chat_jid, crate::core::domain::PresenceState::Paused, msg.session_role).await;
            return;
        } else {
            // Even if no active task is in memory, ensure presence is paused (clears any lingering typing on client)
            let _ = state
                .usecase
                .whatsapp()
                .send_presence_with_session(&msg.chat_jid, crate::core::domain::PresenceState::Paused, msg.session_role)
                .await;

            let reply = "Saat ini tidak ada task atau proses yang sedang berjalan kokk Bang Ihza 👍 (Kondisi sistem aman dan idle)".to_string();
            let _ = state.session_store.record_message(&msg.chat_jid, &state.bot_jid, &reply, true).await;
            let quote_id = match msg.chat_type {
                crate::core::domain::ChatType::Group => Some(msg.id.as_str()),
                crate::core::domain::ChatType::DirectMessage => None,
            };
            let _ = state.usecase.whatsapp().send_text_with_session(&msg.chat_jid, &reply, quote_id, msg.session_role).await;
            let _ = state.usecase.whatsapp().send_presence_with_session(&msg.chat_jid, crate::core::domain::PresenceState::Paused, msg.session_role).await;
            return;
        }
    }

    // 2. Intercept Status / Natural In-Flight Progress Inquiry while a task is actively running
    if is_status_or_inquiry_command(&msg.text) {
        let active_started = {
            let active = state.active_tasks.lock().await;
            active.get(&msg.chat_jid).map(|t| t.started_at_epoch)
        };
        if let Some(started_at) = active_started {
            let elapsed = (now_epoch - started_at).max(0);
            let last_progress = state
                .session_store
                .get_active_turn_progress_for_chat(&msg.chat_jid)
                .await
                .ok()
                .flatten()
                .and_then(|s| s.last_progress_text);
            let reply = crate::core::domain::format_in_flight_status_reply(
                elapsed,
                last_progress.as_deref(),
            );
            let _ = state
                .session_store
                .record_message(&msg.chat_jid, &state.bot_jid, &reply, true)
                .await;
            let quote_id = match msg.chat_type {
                crate::core::domain::ChatType::Group => Some(msg.id.as_str()),
                crate::core::domain::ChatType::DirectMessage => None,
            };
            let _ = state
                .usecase
                .whatsapp()
                .send_text_with_session(&msg.chat_jid, &reply, quote_id, msg.session_role)
                .await;
            return;
        }
    }

    // 3. Normal Message Execution via Queue with Active Task Registration
    // Emit eager composing immediately for non-trivial direct messages so users
    // do not wait through the 3.5s debounce window without typing feedback.
    if should_emit_eager_dm_composing(&msg) && !state.presence_tracker.is_composing(&msg.chat_jid).await {
        let _ = state
            .usecase
            .whatsapp()
            .send_presence_with_session(
                &msg.chat_jid,
                crate::core::domain::PresenceState::Composing,
                msg.session_role,
            )
            .await;
    }

    let uc = Arc::clone(&state.usecase);
    let state_ref = Arc::clone(state);
    // 3500ms (3.5s) debounce window to aggregate rapid consecutive typing bursts (e.g. multi-line thoughts)
    dispatch_incoming_message_to_queue(&state.chat_queues, msg, 300, 3500, move |m| {
        let uc = Arc::clone(&uc);
        let state_worker = Arc::clone(&state_ref);
        async move {
            let chat_jid = m.chat_jid.clone();
            let session_role = m.session_role;
            let started_epoch = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64;

            let join_handle = tokio::spawn(async move { uc.execute(m).await });
            {
                let mut active = state_worker.active_tasks.lock().await;
                active.insert(
                    chat_jid.clone(),
                    ActiveTaskInfo {
                        abort_handle: join_handle.abort_handle(),
                        started_at_epoch: started_epoch,
                    },
                );
            }

            let result = join_handle.await;

            {
                let mut active = state_worker.active_tasks.lock().await;
                active.remove(&chat_jid);
            }

            // Clear lingering typing presence only if composing is currently active
            // (prevents spurious `paused` calls on ambient group records or ignored empty messages)
            if state_worker.presence_tracker.is_composing(&chat_jid).await {
                let _ = state_worker
                    .usecase
                    .whatsapp()
                    .send_presence_with_session(&chat_jid, crate::core::domain::PresenceState::Paused, session_role)
                    .await;
            }

            match result {
                Ok(inner_res) => inner_res,
                Err(e) if e.is_cancelled() => {
                    info!("Task execution for chat {} was cancelled/aborted", chat_jid);
                    Ok(())
                }
                Err(e) => {
                    error!("Task join error for chat {}: {:?}", chat_jid, e);
                    Err(e.into())
                }
            }
        }
    })
    .await;
}

pub async fn dispatch_incoming_message_to_queue<F, Fut>(
    chat_queues: &Arc<tokio::sync::Mutex<HashMap<String, tokio::sync::mpsc::Sender<IncomingMessage>>>>,
    msg: IncomingMessage,
    idle_timeout_secs: u64,
    debounce_ms: u64,
    handler: F,
) where
    F: Fn(IncomingMessage) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = anyhow::Result<()>> + Send + 'static,
{
    let chat_jid = msg.chat_jid.clone();
    let mut queues = chat_queues.lock().await;

    let mut needs_new_worker = false;
    if let Some(tx) = queues.get(&chat_jid) {
        if tx.is_closed() {
            needs_new_worker = true;
        }
    } else {
        needs_new_worker = true;
    }

    if needs_new_worker {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<IncomingMessage>(CHAT_QUEUE_CAPACITY);
        let queues_ref = Arc::clone(chat_queues);
        let worker_chat_jid = chat_jid.clone();
        let handler = Arc::new(handler);

        tokio::spawn(async move {
            info!("Started sequential FIFO message queue worker for chat {}", worker_chat_jid);
            loop {
                match tokio::time::timeout(std::time::Duration::from_secs(idle_timeout_secs), rx.recv()).await {
                    Ok(Some(mut current_msg)) => {
                        // Debounce buffer for rapid consecutive messages
                        if debounce_ms > 0 && !current_msg.has_media {
                            let mut aggregated_texts = vec![current_msg.text.clone()];
                            let debounce_delay = std::time::Duration::from_millis(debounce_ms);
                            let max_wait_deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
                            let mut pending_divergent = None;

                            loop {
                                if std::time::Instant::now() >= max_wait_deadline {
                                    break;
                                }

                                match tokio::time::timeout(debounce_delay, rx.recv()).await {
                                    Ok(Some(next_msg)) => {
                                        if next_msg.sender.jid == current_msg.sender.jid && !next_msg.has_media {
                                            info!(
                                                "Debounce buffer: combining consecutive message from {} in {}",
                                                next_msg.sender.jid, worker_chat_jid
                                            );
                                            aggregated_texts.push(next_msg.text);
                                            current_msg.id = next_msg.id; // quote/reply points to latest bubble
                                        } else {
                                            pending_divergent = Some(next_msg);
                                            break;
                                        }
                                    }
                                    Ok(None) => break,
                                    Err(_) => break, // Debounce timer expired: user finished typing!
                                }
                            }

                            // Non-blockingly drain any messages already available in queue from the same sender
                            while pending_divergent.is_none() {
                                match rx.try_recv() {
                                    Ok(extra_msg) => {
                                        if extra_msg.sender.jid == current_msg.sender.jid && !extra_msg.has_media {
                                            aggregated_texts.push(extra_msg.text);
                                            current_msg.id = extra_msg.id;
                                        } else {
                                            pending_divergent = Some(extra_msg);
                                            break;
                                        }
                                    }
                                    Err(_) => break,
                                }
                            }

                            current_msg.text = aggregated_texts.join("\n");

                            if let Err(e) = handler(current_msg).await {
                                error!("Error processing queued message for {}: {:?}", worker_chat_jid, e);
                            }

                            if let Some(divergent_msg) = pending_divergent {
                                if let Err(e) = handler(divergent_msg).await {
                                    error!("Error processing queued divergent message for {}: {:?}", worker_chat_jid, e);
                                }
                            }
                        } else {
                            if let Err(e) = handler(current_msg).await {
                                error!("Error processing queued message for {}: {:?}", worker_chat_jid, e);
                            }
                        }
                    }
                    Ok(None) => break,
                    Err(_) => {
                        // Idle timeout reached without incoming messages
                        let mut lock = queues_ref.lock().await;
                        if rx.is_empty() {
                            lock.remove(&worker_chat_jid);
                            info!("Sequential queue worker idle timeout for chat {}, cleaned up", worker_chat_jid);
                            break;
                        }
                    }
                }
            }
        });

        queues.insert(chat_jid.clone(), tx);
    }

    if let Some(tx) = queues.get(&chat_jid) {
        match tx.try_send(msg) {
            Ok(()) => {}
            Err(tokio::sync::mpsc::error::TrySendError::Full(dropped)) => {
                warn!(
                    "Bounded chat queue full (capacity {}) for {}; dropping message {} to protect memory",
                    CHAT_QUEUE_CAPACITY, chat_jid, dropped.id
                );
            }
            Err(tokio::sync::mpsc::error::TrySendError::Closed(dropped)) => {
                error!(
                    "Failed to enqueue message {} into closed queue for {}",
                    dropped.id, chat_jid
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::{ChatType, Platform, Sender, SessionRole};

    fn make_msg(chat_jid: &str, chat_type: ChatType, text: &str, has_media: bool) -> IncomingMessage {
        IncomingMessage {
            id: "MSG_1".to_string(),
            platform: Platform::WhatsApp,
            session_role: SessionRole::PrimaryBot,
            chat_jid: chat_jid.to_string(),
            chat_type,
            sender: Sender {
                jid: chat_jid.to_string(),
                name: Some("Tester".to_string()),
                alt_jid: None,
            },
            text: text.to_string(),
            timestamp: 1700000000,
            is_from_me: false,
            quoted_message: None,
            mentioned_jids: vec![],
            is_bot_mentioned: false,
            bot_lid: None,
            has_media,
            media_type: None,
            media_path: None,
        }
    }

    #[test]
    fn test_should_emit_eager_dm_composing_rules() {
        assert!(should_emit_eager_dm_composing(&make_msg(
            "6285772372655@s.whatsapp.net",
            ChatType::DirectMessage,
            "Halo Aina",
            false,
        )));
        assert!(should_emit_eager_dm_composing(&make_msg(
            "6285772372655@s.whatsapp.net",
            ChatType::DirectMessage,
            "",
            true,
        )));
        assert!(!should_emit_eager_dm_composing(&make_msg(
            "120363432293033316@g.us",
            ChatType::Group,
            "Halo Aina",
            false,
        )));
        assert!(!should_emit_eager_dm_composing(&make_msg(
            "status@broadcast",
            ChatType::DirectMessage,
            "Story",
            false,
        )));
        assert!(!should_emit_eager_dm_composing(&make_msg(
            "6285772372655@s.whatsapp.net",
            ChatType::DirectMessage,
            "   ",
            false,
        )));
        assert!(!should_emit_eager_dm_composing(&make_msg(
            "6285772372655@s.whatsapp.net",
            ChatType::DirectMessage,
            "Makasih Aina",
            false,
        )));
        assert!(!should_emit_eager_dm_composing(&make_msg(
            "6285772372655@s.whatsapp.net",
            ChatType::DirectMessage,
            "kill",
            false,
        )));
    }
}

