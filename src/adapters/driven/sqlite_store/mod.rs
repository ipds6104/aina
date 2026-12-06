pub mod audit;
pub mod experience;
pub mod metacog;
pub mod scheduler;
pub mod schema;
pub mod session;

use crate::core::domain::{
    ActionAuditFilter, AuditSummaryReport, MetacognitiveCalibrationStats, MetacognitivePrediction,
    NewMetacognitivePrediction, NewScheduledTask, NewWhatsAppActionAudit, ScheduledTask,
    ScheduledTaskRun, SchedulerDiagnostics, WhatsAppActionAudit,
};
use crate::core::ports::{SessionStorePort, UserProfile};
use async_trait::async_trait;
use rusqlite::Connection;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::info;

pub struct SqliteSessionStore {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteSessionStore {
    pub fn new<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path_ref)?;
        // Agent-spawned CLIs (`aina policy ...`) and rolling blue/green containers
        // open concurrent connections on the shared WAL database. A 15s busy timeout
        // prevents transient SQLITE_BUSY errors during zero-downtime swaps.
        conn.busy_timeout(std::time::Duration::from_secs(15))?;
        schema::init_schema(&conn)?;

        info!("SQLite database initialized at {:?}", path_ref);
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }
}

#[async_trait]
impl SessionStorePort for SqliteSessionStore {
    async fn get_conversation_id(&self, chat_jid: &str) -> anyhow::Result<Option<String>> {
        let conn = self.conn.lock().await;
        session::get_conversation_id(&conn, chat_jid)
    }

    async fn get_active_conversation_id(
        &self,
        chat_jid: &str,
        max_inactivity_secs: u64,
        max_turns: u32,
    ) -> anyhow::Result<Option<String>> {
        let conn = self.conn.lock().await;
        session::get_active_conversation_id(&conn, chat_jid, max_inactivity_secs, max_turns)
    }

    async fn touch_conversation_activity(&self, chat_jid: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::touch_conversation_activity(&conn, chat_jid)
    }

    async fn search_message_history(
        &self,
        chat_jid: &str,
        sender_jid: Option<&str>,
        query: &str,
        limit: usize,
    ) -> anyhow::Result<Vec<crate::core::ports::ChatMessageRecord>> {
        let conn = self.conn.lock().await;
        session::search_message_history(&conn, chat_jid, sender_jid, query, limit)
    }

    async fn get_recent_messages(
        &self,
        chat_jid: &str,
        sender_jid: Option<&str>,
        limit: usize,
    ) -> anyhow::Result<Vec<crate::core::ports::ChatMessageRecord>> {
        let conn = self.conn.lock().await;
        session::get_recent_messages(&conn, chat_jid, sender_jid, limit)
    }


    async fn save_conversation_id(&self, chat_jid: &str, conv_uuid: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::save_conversation_id(&conn, chat_jid, conv_uuid)
    }

    async fn delete_conversation_id(&self, chat_jid: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::delete_conversation_id(&conn, chat_jid)
    }

    async fn record_message(
        &self,
        chat_jid: &str,
        sender_jid: &str,
        text: &str,
        is_from_me: bool,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::record_message(&conn, chat_jid, sender_jid, text, is_from_me)
    }

    async fn get_user_profile(&self, sender_jid: &str) -> anyhow::Result<Option<UserProfile>> {
        let conn = self.conn.lock().await;
        session::get_user_profile(&conn, sender_jid)
    }

    async fn save_user_profile(&self, profile: &UserProfile) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::save_user_profile(&conn, profile)
    }

    async fn delete_user_profile(&self, sender_jid: &str) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        session::delete_user_profile(&conn, sender_jid)
    }

    async fn list_unconfirmed_profiles(&self) -> anyhow::Result<Vec<UserProfile>> {
        let conn = self.conn.lock().await;
        session::list_unconfirmed_profiles(&conn)
    }

    async fn verify_user_profile(
        &self,
        sender_jid: &str,
        verified_name: Option<&str>,
        verified_role: Option<&str>,
        authority_level: &str,
        verified_by: &str,
        notes: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::verify_user_profile(&conn, sender_jid, verified_name, verified_role, authority_level, verified_by, notes)
    }

    async fn reject_user_claim(&self, sender_jid: &str, reason: &str, rejected_by: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::reject_user_claim(&conn, sender_jid, reason, rejected_by)
    }

    async fn resolve_canonical_jid(&self, jid: &str) -> anyhow::Result<String> {
        let conn = self.conn.lock().await;
        session::resolve_canonical_jid(&conn, jid)
    }

    async fn link_jid_alias(
        &self,
        alias_jid: &str,
        canonical_jid: &str,
        source: &str,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::link_jid_alias(&conn, alias_jid, canonical_jid, source)
    }

    async fn list_identity_jids(&self, jid: &str) -> anyhow::Result<Vec<String>> {
        let conn = self.conn.lock().await;
        session::list_identity_jids(&conn, jid)
    }

    async fn create_scheduled_task(&self, task: &NewScheduledTask) -> anyhow::Result<i64> {
        let conn = self.conn.lock().await;
        scheduler::create_scheduled_task(&conn, task)
    }

    async fn list_scheduled_tasks(&self, active_only: bool) -> anyhow::Result<Vec<ScheduledTask>> {
        let conn = self.conn.lock().await;
        scheduler::list_scheduled_tasks(&conn, active_only)
    }

    async fn get_due_scheduled_tasks(&self, current_epoch: i64) -> anyhow::Result<Vec<ScheduledTask>> {
        let conn = self.conn.lock().await;
        scheduler::get_due_scheduled_tasks(&conn, current_epoch)
    }

    async fn update_scheduled_task_run(
        &self,
        id: i64,
        last_run: i64,
        next_run: Option<i64>,
        is_active: bool,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        scheduler::update_scheduled_task_run(&conn, id, last_run, next_run, is_active)
    }

    async fn delete_scheduled_task(&self, id: i64) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        scheduler::delete_scheduled_task(&conn, id)
    }

    async fn get_scheduled_task(&self, id: i64) -> anyhow::Result<Option<ScheduledTask>> {
        let conn = self.conn.lock().await;
        scheduler::get_scheduled_task(&conn, id)
    }

    async fn get_scheduled_task_by_slug(&self, slug: &str) -> anyhow::Result<Option<ScheduledTask>> {
        let conn = self.conn.lock().await;
        scheduler::get_scheduled_task_by_slug(&conn, slug)
    }

    async fn toggle_scheduled_task(&self, id: i64) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        scheduler::toggle_scheduled_task(&conn, id)
    }

    async fn set_scheduled_task_active(&self, id: i64, is_active: bool) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        scheduler::set_scheduled_task_active(&conn, id, is_active)
    }

    async fn update_scheduled_task(
        &self,
        id: i64,
        title: Option<&str>,
        target_jid: Option<&str>,
        payload: Option<&str>,
        schedule_type: Option<&str>,
        schedule_expr: Option<&str>,
        next_run_epoch: Option<i64>,
        category: Option<&str>,
    ) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        scheduler::update_scheduled_task(
            &conn,
            id,
            title,
            target_jid,
            payload,
            schedule_type,
            schedule_expr,
            next_run_epoch,
            category,
        )
    }

    async fn record_scheduled_task_run(
        &self,
        task_id: i64,
        task_title: &str,
        target_jid: &str,
        status: &str,
        duration_secs: f64,
        error_message: Option<&str>,
        output_preview: Option<&str>,
    ) -> anyhow::Result<i64> {
        let conn = self.conn.lock().await;
        scheduler::record_scheduled_task_run(
            &conn,
            task_id,
            task_title,
            target_jid,
            status,
            duration_secs,
            error_message,
            output_preview,
        )
    }

    async fn list_scheduled_task_runs(&self, limit: usize) -> anyhow::Result<Vec<ScheduledTaskRun>> {
        let conn = self.conn.lock().await;
        scheduler::list_scheduled_task_runs(&conn, limit)
    }

    async fn update_scheduled_task_result(
        &self,
        id: i64,
        status: &str,
        error_message: Option<&str>,
        duration_secs: f64,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        scheduler::update_scheduled_task_result(&conn, id, status, error_message, duration_secs)
    }

    async fn get_scheduler_diagnostics(&self) -> anyhow::Result<SchedulerDiagnostics> {
        let conn = self.conn.lock().await;
        scheduler::get_scheduler_diagnostics(&conn)
    }

    async fn record_action_audit(&self, audit: &NewWhatsAppActionAudit) -> anyhow::Result<i64> {
        let conn = self.conn.lock().await;
        audit::record_action_audit(&conn, audit)
    }

    async fn update_action_audit_result(
        &self,
        id: i64,
        conversation_id: Option<&str>,
        response_text: Option<&str>,
        error_message: Option<&str>,
        status: &str,
        duration_seconds: Option<f64>,
        tools_invoked: &[String],
        usecase: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        audit::update_action_audit_result(
            &conn,
            id,
            conversation_id,
            response_text,
            error_message,
            status,
            duration_seconds,
            tools_invoked,
            usecase,
        )
    }

    async fn query_action_audits(
        &self,
        filter: &ActionAuditFilter,
    ) -> anyhow::Result<Vec<WhatsAppActionAudit>> {
        let conn = self.conn.lock().await;
        audit::query_action_audits(&conn, filter)
    }

    async fn get_action_audit_by_id(&self, id: i64) -> anyhow::Result<Option<WhatsAppActionAudit>> {
        let conn = self.conn.lock().await;
        audit::get_action_audit_by_id(&conn, id)
    }

    async fn get_action_audit_by_message_id(&self, message_id: &str) -> anyhow::Result<Option<WhatsAppActionAudit>> {
        let conn = self.conn.lock().await;
        audit::get_action_audit_by_message_id(&conn, message_id)
    }

    async fn get_action_audit_summary(&self) -> anyhow::Result<AuditSummaryReport> {
        let conn = self.conn.lock().await;
        audit::get_action_audit_summary(&conn)
    }

    async fn record_metacognitive_prediction(
        &self,
        pred: &NewMetacognitivePrediction,
    ) -> anyhow::Result<i64> {
        let conn = self.conn.lock().await;
        metacog::record_metacognitive_prediction(&conn, pred)
    }

    async fn resolve_metacognitive_prediction(
        &self,
        prediction_id: &str,
        actual_outcome: f64,
        duration_secs: f64,
        error_detail: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        metacog::resolve_metacognitive_prediction(&conn, prediction_id, actual_outcome, duration_secs, error_detail)
    }

    async fn list_metacognitive_predictions(
        &self,
        limit: usize,
        domain_filter: Option<&str>,
    ) -> anyhow::Result<Vec<MetacognitivePrediction>> {
        let conn = self.conn.lock().await;
        metacog::list_metacognitive_predictions(&conn, limit, domain_filter)
    }

    async fn get_metacognitive_calibration_stats(&self) -> anyhow::Result<MetacognitiveCalibrationStats> {
        let conn = self.conn.lock().await;
        metacog::get_metacognitive_calibration_stats(&conn)
    }

    async fn record_group_membership(
        &self,
        group_jid: &str,
        user_jid: &str,
        user_name: Option<&str>,
        role_in_group: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::record_group_membership(&conn, group_jid, user_jid, user_name, role_in_group)
    }

    async fn get_user_groups(&self, user_jid: &str) -> anyhow::Result<Vec<String>> {
        let conn = self.conn.lock().await;
        session::get_user_groups(&conn, user_jid)
    }

    async fn get_group_members(&self, group_jid: &str) -> anyhow::Result<Vec<crate::core::ports::GroupMemberRecord>> {
        let conn = self.conn.lock().await;
        session::get_group_members(&conn, group_jid)
    }

    async fn is_user_in_group(&self, user_jid: &str, group_jid: &str) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        session::is_user_in_group(&conn, user_jid, group_jid)
    }

    async fn is_group_trusted(&self, group_jid: &str) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        session::is_group_trusted(&conn, group_jid)
    }

    async fn set_group_trusted(&self, group_jid: &str, is_trusted: bool, authorized_by: Option<&str>) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::set_group_trusted(&conn, group_jid, is_trusted, authorized_by)
    }

    async fn authorize_user(&self, user_jid: &str, role: &str, authority: &str, notes: Option<&str>, granted_by: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::authorize_user(&conn, user_jid, role, authority, notes, granted_by)
    }

    async fn create_turn_capability(
        &self,
        capability: &crate::core::domain::capability::TurnCapability,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::create_turn_capability(&conn, capability)
    }

    async fn get_turn_capability(
        &self,
        token: &str,
    ) -> anyhow::Result<Option<crate::core::domain::capability::TurnCapability>> {
        let conn = self.conn.lock().await;
        session::get_turn_capability(&conn, token)
    }

    async fn purge_expired_turn_capabilities(&self, now: i64) -> anyhow::Result<usize> {
        let conn = self.conn.lock().await;
        session::purge_expired_turn_capabilities(&conn, now)
    }

    async fn create_turn_progress_session(
        &self,
        progress_session: &crate::core::domain::TurnProgressSession,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::create_turn_progress_session(&conn, progress_session)
    }

    async fn get_turn_progress_session(
        &self,
        turn_token: &str,
    ) -> anyhow::Result<Option<crate::core::domain::TurnProgressSession>> {
        let conn = self.conn.lock().await;
        session::get_turn_progress_session(&conn, turn_token)
    }

    async fn get_active_turn_progress_for_chat(
        &self,
        chat_jid: &str,
    ) -> anyhow::Result<Option<crate::core::domain::TurnProgressSession>> {
        let conn = self.conn.lock().await;
        session::get_active_turn_progress_for_chat(&conn, chat_jid)
    }

    async fn take_pending_progress_messages(
        &self,
        turn_token: &str,
    ) -> anyhow::Result<Vec<crate::core::domain::PendingProgressMessage>> {
        let conn = self.conn.lock().await;
        session::take_pending_progress_messages(&conn, turn_token)
    }

    async fn complete_turn_progress_session(&self, turn_token: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::complete_turn_progress_session(&conn, turn_token)
    }

    async fn complete_active_turn_progress_for_chat(&self, chat_jid: &str) -> anyhow::Result<()> {
        let conn = self.conn.lock().await;
        session::complete_active_turn_progress_for_chat(&conn, chat_jid)
    }

    async fn record_experience(&self, exp: &crate::core::domain::NewExperienceRecord) -> anyhow::Result<String> {
        let conn = self.conn.lock().await;
        experience::record_experience(&conn, exp)
    }

    async fn get_experience(&self, id: &str) -> anyhow::Result<Option<crate::core::domain::ExperienceRecord>> {
        let conn = self.conn.lock().await;
        experience::get_experience(&conn, id)
    }

    async fn search_experiences(
        &self,
        query: &str,
        domain: Option<&str>,
        limit: usize,
    ) -> anyhow::Result<Vec<crate::core::domain::ExperienceRecord>> {
        let conn = self.conn.lock().await;
        experience::search_experiences(&conn, query, domain, limit)
    }

    async fn list_experiences(
        &self,
        domain: Option<&str>,
        limit: usize,
    ) -> anyhow::Result<Vec<crate::core::domain::ExperienceRecord>> {
        let conn = self.conn.lock().await;
        experience::list_experiences(&conn, domain, limit)
    }

    async fn distill_experiences(
        &self,
        apply: bool,
    ) -> anyhow::Result<crate::core::domain::ExperienceDistillSummary> {
        let conn = self.conn.lock().await;
        experience::distill_experiences(&conn, apply)
    }

    async fn record_tool_execution(
        &self,
        exec: &crate::core::domain::NewAgentToolExecution,
    ) -> anyhow::Result<crate::core::domain::AgentToolExecution> {
        let conn = self.conn.lock().await;
        audit::record_tool_execution(&conn, exec)
    }

    async fn get_tool_executions_by_sender(
        &self,
        sender_jid: &str,
        limit: usize,
    ) -> anyhow::Result<Vec<crate::core::domain::AgentToolExecution>> {
        let conn = self.conn.lock().await;
        audit::get_tool_executions_by_sender(&conn, sender_jid, limit)
    }

    async fn get_tool_executions_by_tool(
        &self,
        tool_name: &str,
        limit: usize,
    ) -> anyhow::Result<Vec<crate::core::domain::AgentToolExecution>> {
        let conn = self.conn.lock().await;
        audit::get_tool_executions_by_tool(&conn, tool_name, limit)
    }

    async fn verify_audit_hash_chain(&self) -> anyhow::Result<bool> {
        let conn = self.conn.lock().await;
        audit::verify_audit_hash_chain(&conn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fts5_support() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute("CREATE VIRTUAL TABLE test_fts USING fts5(content);", []).unwrap();
        conn.execute("INSERT INTO test_fts (content) VALUES ('halo dunia');", []).unwrap();
        let mut stmt = conn.prepare("SELECT content FROM test_fts WHERE test_fts MATCH 'dunia'").unwrap();
        let res: String = stmt.query_row([], |r| r.get(0)).unwrap();
        assert_eq!(res, "halo dunia");
    }

    #[tokio::test]
    async fn test_scheduled_tasks_crud_and_due_query() {
        let dir = std::env::temp_dir().join(format!("aina_test_sched_{}", rand::random::<u32>()));
        let db_file = dir.join("test.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        let new_task = crate::core::domain::NewScheduledTask {
            title: "Pengingat YouTube".to_string(),
            task_type: crate::core::domain::ScheduledTaskType::DirectNotification,
            target_jid: "6289625345646@s.whatsapp.net".to_string(),
            payload: "Buka YouTube ya!".to_string(),
            schedule_type: "once".to_string(),
            schedule_expr: "22:26".to_string(),
            next_run_epoch: 1000,
            slug: None,
            category: None,
            source: None,
            metadata: None,
        };

        let task_id = store.create_scheduled_task(&new_task).await.unwrap();
        assert!(task_id > 0);

        // Deduplication test: adding task with same target & close timestamp should return same task_id
        let duplicate_task = crate::core::domain::NewScheduledTask {
            title: "Pengingat YouTube (Updated)".to_string(),
            task_type: crate::core::domain::ScheduledTaskType::DirectNotification,
            target_jid: "6289625345646@s.whatsapp.net".to_string(),
            payload: "Buka YouTube ya, jangan lupa!".to_string(),
            schedule_type: "once".to_string(),
            schedule_expr: "22:26".to_string(),
            next_run_epoch: 1000,
            slug: None,
            category: None,
            source: None,
            metadata: None,
        };
        let dup_id = store.create_scheduled_task(&duplicate_task).await.unwrap();
        assert_eq!(task_id, dup_id);

        let active_tasks = store.list_scheduled_tasks(true).await.unwrap();
        assert_eq!(active_tasks.len(), 1);
        assert_eq!(active_tasks[0].title, "Pengingat YouTube (Updated)");

        // Query when now < 1000 -> not due yet
        let due_before = store.get_due_scheduled_tasks(999).await.unwrap();
        assert_eq!(due_before.len(), 0);

        // Query when now >= 1000 -> due!
        let due_after = store.get_due_scheduled_tasks(1000).await.unwrap();
        assert_eq!(due_after.len(), 1);
        assert_eq!(due_after[0].id, task_id);

        // Update run
        store.update_scheduled_task_run(task_id, 1000, None, false).await.unwrap();
        let active_after = store.list_scheduled_tasks(true).await.unwrap();
        assert_eq!(active_after.len(), 0);

        // Clean up
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_action_audits_crud_filter_and_summary() {
        let dir = std::env::temp_dir().join(format!("aina_test_audit_db_{}", rand::random::<u32>()));
        let db_file = dir.join("test_audit.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        let new_audit = crate::core::domain::NewWhatsAppActionAudit {
            message_id: "MSG_AUDIT_101".to_string(),
            chat_jid: "628123456789@s.whatsapp.net".to_string(),
            chat_type: "direct".to_string(),
            sender_jid: "628123456789@s.whatsapp.net".to_string(),
            sender_name: Some("Budi".to_string()),
            decision: "respond".to_string(),
            decision_reason: "Direct message always responds".to_string(),
            conversation_id: None,
            status: "in_progress".to_string(),
            input_text: "Halo tolong bantu ekstrak data".to_string(),
            has_media: false,
            media_path: None,
            response_text: None,
            error_message: None,
            duration_seconds: None,
            tools_invoked: vec![],
            usecase: "data_analysis".to_string(),
            created_at_epoch: 1774000000,
            completed_at_epoch: None,
        };

        let audit_id = store.record_action_audit(&new_audit).await.unwrap();
        assert!(audit_id > 0);

        // Fetch by id
        let fetched = store.get_action_audit_by_id(audit_id).await.unwrap().unwrap();
        assert_eq!(fetched.message_id, "MSG_AUDIT_101");
        assert_eq!(fetched.status, "in_progress");
        assert_eq!(fetched.usecase, "data_analysis");

        // Fetch by message_id
        let fetched_by_msg = store.get_action_audit_by_message_id("MSG_AUDIT_101").await.unwrap().unwrap();
        assert_eq!(fetched_by_msg.id, audit_id);
        assert_eq!(fetched_by_msg.usecase, "data_analysis");

        // Update result
        store.update_action_audit_result(
            audit_id,
            Some("conv-uuid-12345"),
            Some("Ini hasil ekstraksi data Anda"),
            None,
            "success",
            Some(2.45),
            &["run_command".to_string(), "view_file".to_string()],
            Some("data_analysis"),
        ).await.unwrap();

        let updated = store.get_action_audit_by_id(audit_id).await.unwrap().unwrap();
        assert_eq!(updated.status, "success");
        assert_eq!(updated.conversation_id.as_deref(), Some("conv-uuid-12345"));
        assert_eq!(updated.duration_seconds, Some(2.45));
        assert_eq!(updated.tools_invoked, vec!["run_command".to_string(), "view_file".to_string()]);
        assert_eq!(updated.usecase, "data_analysis");

        // Query filter by status, usecase, and tool
        let filter = crate::core::domain::ActionAuditFilter {
            status: Some("success".to_string()),
            usecase: Some("data_analysis".to_string()),
            tool: Some("run_command".to_string()),
            ..Default::default()
        };
        let query_res = store.query_action_audits(&filter).await.unwrap();
        assert_eq!(query_res.len(), 1);

        // Summary report
        let summary = store.get_action_audit_summary().await.unwrap();
        assert_eq!(summary.total_actions, 1);
        assert_eq!(summary.total_responses, 1);
        assert_eq!(summary.total_errors, 0);
        assert!((summary.avg_duration_seconds - 2.45).abs() < 0.01);
        assert_eq!(summary.most_active_chats.len(), 1);
        assert_eq!(summary.top_tools_used.len(), 2);
        assert_eq!(summary.top_usecases.len(), 1);
        assert_eq!(summary.top_usecases[0].key, "data_analysis");
        assert_eq!(summary.top_usecases[0].count, 1);
        assert_eq!(summary.tool_call_frequency.len(), 2);

        // Clean up
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_active_session_lifecycle_and_message_retrieval() {
        let dir = std::env::temp_dir().join(format!("aina_test_active_sess_{}", rand::random::<u32>()));
        let db_file = dir.join("test.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        let chat = "6289999999@s.whatsapp.net";

        // Initially no conversation
        assert_eq!(store.get_active_conversation_id(chat, 7200, 40).await.unwrap(), None);

        // Save conversation
        store.save_conversation_id(chat, "conv-active-uuid-1").await.unwrap();

        // Immediately active within 7200s window and turn < 40
        let active = store.get_active_conversation_id(chat, 7200, 40).await.unwrap();
        assert_eq!(active.as_deref(), Some("conv-active-uuid-1"));

        // Touch activity increments turn_count
        store.touch_conversation_activity(chat).await.unwrap();
        let active2 = store.get_active_conversation_id(chat, 7200, 40).await.unwrap();
        assert_eq!(active2.as_deref(), Some("conv-active-uuid-1"));

        // When max_turns is set to 2, turn_count (which is now 2) causes rollover
        let active_rolled = store.get_active_conversation_id(chat, 7200, 2).await.unwrap();
        assert_eq!(active_rolled, None);

        // Test with 0 seconds window (or simulate expiration)
        // With 0 max_inactivity_secs, elapsed is >= 0 so immediately expires if elapsed > 0
        // Record message history
        store.record_message(chat, chat, "Halo Aina, tolong bantu setting coolify", false).await.unwrap();
        store.record_message(chat, "bot@s.whatsapp.net", "Halo! Tentu, coolify sudah siap", true).await.unwrap();
        store.record_message(chat, chat, "Berapa port default coolify?", false).await.unwrap();

        // Search message history
        let search_results = store.search_message_history(chat, None, "coolify", 5).await.unwrap();
        assert_eq!(search_results.len(), 3);
        assert!(search_results.iter().any(|m| m.text.contains("setting coolify")));

        assert!(search_results.iter().any(|m| m.text.contains("default coolify")));

        // Search message history empty query
        let empty_search = store.search_message_history(chat, None, "", 5).await.unwrap();
        assert!(empty_search.is_empty());

        // Get recent messages
        let recent = store.get_recent_messages(chat, None, 2).await.unwrap();
        assert_eq!(recent.len(), 2);
        // Chronological order: first is bot, then user
        assert_eq!(recent[0].text, "Halo! Tentu, coolify sudah siap");
        assert_eq!(recent[1].text, "Berapa port default coolify?");

        // Clean up
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_group_memberships_crud_and_cross_channel_resolution() {
        let dir = std::env::temp_dir().join(format!("aina_test_group_mem_{}", rand::random::<u32>()));
        let db_file = dir.join("test.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        let group_jid = "120363253842861469@g.us";
        let user_jid = "628111222333@s.whatsapp.net";

        // Initially no group
        let groups_init = store.get_user_groups(user_jid).await.unwrap();
        assert!(groups_init.is_empty());
        assert!(!store.is_user_in_group(user_jid, group_jid).await.unwrap());

        // Record membership
        store.record_group_membership(group_jid, user_jid, Some("Adwin Haithay"), Some("member")).await.unwrap();

        // Check user groups
        let groups = store.get_user_groups(user_jid).await.unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0], group_jid);
        assert!(store.is_user_in_group(user_jid, group_jid).await.unwrap());

        // Check group members
        let members = store.get_group_members(group_jid).await.unwrap();
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].user_jid, user_jid);
        assert_eq!(members[0].user_name.as_deref(), Some("Adwin Haithay"));
        assert_eq!(members[0].role_in_group, "member");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_experience_records_crud_and_search() {
        let dir = std::env::temp_dir().join(format!("aina_test_exp_{}", rand::random::<u32>()));
        let db_file = dir.join("test_exp.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        let new_exp = crate::core::domain::NewExperienceRecord {
            domain: "coding_agent".to_string(),
            cue: "Ketika pengguna meminta render 3D Blender di PRoot ARM64".to_string(),
            lesson: "Jangan panggil binary blender langsung; buatkan script Python atau gunakan generate_image".to_string(),
            evidence: "Telah diverifikasi pada task triage, mencegah exit 127".to_string(),
            confidence: Some(0.98),
            task_id: Some("task_3d_01".to_string()),
        };

        let exp_id = store.record_experience(&new_exp).await.unwrap();
        assert!(!exp_id.is_empty());

        // Get by ID
        let fetched = store.get_experience(&exp_id).await.unwrap().expect("Experience not found");
        assert_eq!(fetched.id, exp_id);
        assert_eq!(fetched.domain, "coding_agent");
        assert_eq!(fetched.cue, new_exp.cue);
        assert!((fetched.confidence - 0.98).abs() < 1e-4);

        // Search by keyword
        let search_results = store.search_experiences("Blender", None, 5).await.unwrap();
        assert_eq!(search_results.len(), 1);
        assert_eq!(search_results[0].id, exp_id);

        // List by domain
        let domain_list = store.list_experiences(Some("coding_agent"), 10).await.unwrap();
        assert_eq!(domain_list.len(), 1);

        let other_domain_list = store.list_experiences(Some("survey_data"), 10).await.unwrap();
        assert_eq!(other_domain_list.len(), 0);

        // Phase 24 MDL Subsumption & Reinforce: recording an equivalent lesson increments reuse_count without duplicating row
        let dup_exp = crate::core::domain::NewExperienceRecord {
            domain: "coding_agent".to_string(),
            cue: "Ketika pengguna meminta render 3D Blender di PRoot ARM64".to_string(),
            lesson: "Jangan panggil binary blender langsung; buatkan script Python atau gunakan generate_image".to_string(),
            evidence: "Re-verified on chat turn #2".to_string(),
            confidence: Some(0.99),
            task_id: Some("task_3d_02".to_string()),
        };
        let dup_id = store.record_experience(&dup_exp).await.unwrap();
        assert_eq!(dup_id, exp_id);
        let reinforced = store.get_experience(&exp_id).await.unwrap().unwrap();
        assert_eq!(reinforced.reuse_count, 2);
        assert!(reinforced.evidence.contains("Re-verified on chat turn #2"));

        // Phase 24 Distillation clustering: distinct yet related record creates 2nd row (subsumption < 0.55),
        // then distill_experiences clusters both into 1 lifted parent record (C > 0)
        let rel_exp = crate::core::domain::NewExperienceRecord {
            domain: "coding_agent".to_string(),
            cue: "Eksekusi beban tinggi grafis PRoot ARM64 melebihi batas memori".to_string(),
            lesson: "Batasi konsumsi RAM saat jalankan script Python di container ARM64 agar tidak out-of-memory".to_string(),
            evidence: "OOM trace #2 pada container".to_string(),
            confidence: Some(0.94),
            task_id: None,
        };
        let rel_id = store.record_experience(&rel_exp).await.unwrap();
        assert_ne!(rel_id, exp_id);
        let distill = store.distill_experiences(true).await.unwrap();
        assert!(distill.applied);
        assert!(distill.clusters_found >= 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_user_profile_semantic_fields() {
        let dir = std::env::temp_dir().join(format!("aina_test_profile_{}", rand::random::<u32>()));
        let db_file = dir.join("test_profile.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        let profile = UserProfile {
            sender_jid: "6281234567890@s.whatsapp.net".to_string(),
            name: Some("Budi Santoso".to_string()),
            role: Some("Data Scientist".to_string()),
            authority_level: "staff".to_string(),
            notes: Some("Rekan kerja BPS".to_string()),
            granted_by: Some("admin".to_string()),
            granted_at: Some(1726000000),
            role_hierarchy: Some("staff".to_string()),
            communication_prefs: Some("to-the-point, ringkas, jangan basa-basi".to_string()),
            active_projects: Some("Survei Angkatan Kerja Nasional (Sakernas)".to_string()),
            durable_constraints: Some("Jangan kirim pesan di luar jam kerja (08:00-16:00)".to_string()),
            confidence_score: Some(0.95),
            ..Default::default()
        };

        store.save_user_profile(&profile).await.unwrap();

        let fetched = store.get_user_profile("6281234567890@s.whatsapp.net").await.unwrap().expect("Profile not found");
        assert_eq!(fetched.name.as_deref(), Some("Budi Santoso"));
        assert_eq!(fetched.communication_prefs.as_deref(), Some("to-the-point, ringkas, jangan basa-basi"));
        assert_eq!(fetched.active_projects.as_deref(), Some("Survei Angkatan Kerja Nasional (Sakernas)"));
        assert_eq!(fetched.durable_constraints.as_deref(), Some("Jangan kirim pesan di luar jam kerja (08:00-16:00)"));
        assert!((fetched.confidence_score.unwrap() - 0.95).abs() < 1e-4);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_tamper_evident_tool_execution_hash_chain() {
        let dir = std::env::temp_dir().join(format!("aina_test_chain_{}", rand::random::<u32>()));
        let db_file = dir.join("test_chain.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        // 1. Initial empty chain should verify successfully
        assert!(store.verify_audit_hash_chain().await.unwrap());

        // 2. Insert 3 chained tool executions
        let sender = "6289625345646@s.whatsapp.net";
        for i in 1..=3 {
            let exec = crate::core::domain::NewAgentToolExecution {
                action_audit_id: Some(100 + i),
                turn_token_prefix: format!("tok_turn_{:02}", i),
                sender_jid: sender.to_string(),
                sender_authority: "staff".to_string(),
                tool_name: format!("tool_step_{}", i),
                command_payload: format!("{{\"step\": {}}}", i),
                execution_status: "success".to_string(),
                exit_code: Some(0),
                duration_ms: i * 50,
                created_at_epoch: 1726000000 + i,
            };
            let recorded = store.record_tool_execution(&exec).await.unwrap();
            assert_eq!(recorded.id, i);
            assert_eq!(recorded.record_hash.len(), 64);
        }

        // 3. Chain verification must pass
        assert!(store.verify_audit_hash_chain().await.unwrap());

        // 4. Query tool executions by sender
        let sender_execs = store.get_tool_executions_by_sender(sender, 10).await.unwrap();
        assert_eq!(sender_execs.len(), 3);
        assert_eq!(sender_execs[0].tool_name, "tool_step_3"); // ORDER BY id DESC

        // 5. Query by tool name
        let step2_execs = store.get_tool_executions_by_tool("tool_step_2", 10).await.unwrap();
        assert_eq!(step2_execs.len(), 1);
        assert_eq!(step2_execs[0].id, 2);

        // 6. Adversarial Tamper: modify row 2 payload directly via SQLite connection
        {
            let conn = rusqlite::Connection::open(&db_file).unwrap();
            conn.execute("UPDATE agent_tool_executions SET command_payload = '{\"tampered\": true}' WHERE id = 2", []).unwrap();
        }

        // 7. Chain verification must now FAIL and detect data manipulation
        let verify_result = store.verify_audit_hash_chain().await;
        assert!(verify_result.is_err(), "Verification should fail when audit trail is tampered");
        let err_msg = verify_result.unwrap_err().to_string();
        assert!(err_msg.contains("Integritas data termanipulasi pada audit ID 2"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_turn_progress_session_atomic_outbox_and_completion() {
        use crate::core::domain::{ProgressDecision, ProgressPolicy, TurnProgressSession};

        let dir = std::env::temp_dir().join(format!("aina_test_progress_{}", rand::random::<u32>()));
        let db_file = dir.join("test_progress.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        let sess = TurnProgressSession {
            turn_token: "tok_prog_abc123".to_string(),
            chat_jid: "6281234567890@s.whatsapp.net".to_string(),
            chat_type: "direct".to_string(),
            message_id: "msg_prog_1".to_string(),
            started_at_epoch: 1_700_000_000,
            last_progress_at_epoch: None,
            last_progress_text: None,
            progress_count: 0,
            is_active: true,
        };
        store.create_turn_progress_session(&sess).await.unwrap();

        let policy = ProgressPolicy::default();

        // Enqueue via raw connection (simulating `aina progress` CLI subprocess)
        {
            let conn = rusqlite::Connection::open(&db_file).unwrap();
            let (dec1, _) = session::try_enqueue_turn_progress_update(
                &conn,
                "tok_prog_abc123",
                "Ketemu EPUB di katalog, lagi Aina download dari mirror yaa.",
                &policy,
                1_700_000_030,
            )
            .unwrap()
            .expect("session must exist");
            assert!(matches!(dec1, ProgressDecision::Allow { .. }));

            // Immediate second call within 90s cooldown must be atomically denied
            let (dec2, _) = session::try_enqueue_turn_progress_update(
                &conn,
                "tok_prog_abc123",
                "Update terlalu cepat",
                &policy,
                1_700_000_060,
            )
            .unwrap()
            .expect("session must exist");
            assert!(matches!(dec2, ProgressDecision::Deny { code: "cooldown_active", .. }));
        }

        // Active lookup by chat reflects latest real progress text
        let active = store
            .get_active_turn_progress_for_chat("6281234567890@s.whatsapp.net")
            .await
            .unwrap()
            .expect("active session expected");
        assert_eq!(active.progress_count, 1);
        assert_eq!(
            active.last_progress_text.as_deref(),
            Some("Ketemu EPUB di katalog, lagi Aina download dari mirror yaa.")
        );

        // Daemon drains outbox once (second drain is empty)
        let pending = store.take_pending_progress_messages("tok_prog_abc123").await.unwrap();
        assert_eq!(pending.len(), 1);
        assert!(pending[0].text.contains("Ketemu EPUB"));
        let empty = store.take_pending_progress_messages("tok_prog_abc123").await.unwrap();
        assert!(empty.is_empty());

        // Enqueue second message after cooldown, then complete session BEFORE drain:
        // undelivered stale message MUST be discarded so it never races past final answer
        {
            let conn = rusqlite::Connection::open(&db_file).unwrap();
            let (dec3, _) = session::try_enqueue_turn_progress_update(
                &conn,
                "tok_prog_abc123",
                "Konversi selesai, lagi upload ke Drive yaa.",
                &policy,
                1_700_000_200,
            )
            .unwrap()
            .unwrap();
            assert!(matches!(dec3, ProgressDecision::Allow { .. }));
        }
        store.complete_turn_progress_session("tok_prog_abc123").await.unwrap();
        assert!(store
            .take_pending_progress_messages("tok_prog_abc123")
            .await
            .unwrap()
            .is_empty());
        assert!(store
            .get_active_turn_progress_for_chat("6281234567890@s.whatsapp.net")
            .await
            .unwrap()
            .is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_jid_alias_unifies_profile_callsign_groups_and_recall() {
        let dir = std::env::temp_dir().join(format!("aina_test_alias_{}", rand::random::<u32>()));
        let db_file = dir.join("test_alias.db");
        let store = SqliteSessionStore::new(&db_file).unwrap();

        let pn_jid = "6285750055399@s.whatsapp.net";
        let lid_jid = "204483476861062@lid";
        let group_jid = "12036300998877@g.us";

        let profile = UserProfile {
            sender_jid: pn_jid.to_string(),
            name: Some("Syarifah Apriani".to_string()),
            preferred_callsign: Some("Kak Ani".to_string()),
            role: Some("Ketua Tim Produksi".to_string()),
            authority_level: "staff".to_string(),
            verification_status: "VERIFIED".to_string(),
            ..Default::default()
        };
        store.save_user_profile(&profile).await.unwrap();
        store.link_jid_alias(lid_jid, pn_jid, "whatsmeow_sender_alt").await.unwrap();
        store.record_group_membership(group_jid, lid_jid, Some("Syarifah"), Some("member")).await.unwrap();
        store.record_message(group_jid, lid_jid, "Laporan produksi bulan Desember sudah siap", false).await.unwrap();

        // Lookup by @lid resolves seamlessly to the canonical PN profile & callsign
        assert_eq!(store.resolve_canonical_jid(lid_jid).await.unwrap(), pn_jid);
        let via_lid = store.get_user_profile(lid_jid).await.unwrap().expect("alias must resolve profile");
        assert_eq!(via_lid.sender_jid, pn_jid);
        assert_eq!(via_lid.resolved_callsign(), Some("Kak Ani"));

        // Saving through @lid updates canonical row instead of creating a duplicate split row
        let mut updated = via_lid.clone();
        updated.sender_jid = lid_jid.to_string();
        updated.notes = Some("Preferensi: Kak Ani".to_string());
        store.save_user_profile(&updated).await.unwrap();
        let identity_jids = store.list_identity_jids(lid_jid).await.unwrap();
        assert!(identity_jids.contains(&pn_jid.to_string()));
        assert!(identity_jids.contains(&lid_jid.to_string()));

        // Group memberships and cross-channel search expand across @lid <-> @s.whatsapp.net
        let groups_via_pn = store.get_user_groups(pn_jid).await.unwrap();
        assert_eq!(groups_via_pn, vec![group_jid.to_string()]);
        let recalled = store
            .search_message_history(pn_jid, Some(pn_jid), "produksi Desember", 5)
            .await
            .unwrap();
        assert_eq!(recalled.len(), 1);
        assert!(recalled[0].text.contains("Laporan produksi"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

