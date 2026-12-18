use super::usage::{SessionUsageSnapshot, UsageTracker};
use crate::{
    identity::{ClientIdentity, ConversationIdentity},
    ids::{ConvoId, DispatchId, SessionId},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{Mutex, Notify},
    time::Instant,
};
use tokio_util::sync::CancellationToken;

/// Runtime state for one MCP transport session.
/// Its `SessionId` owns transport and audit lifetime; its `ConvoId` separately
/// keys tab ownership.
pub struct Session {
    id: SessionId,
    agent: ClientIdentity,
    identity: ConversationIdentity,
    usage: UsageTracker,
    // A matching saved profile can replace the declared name with an unrelated
    // slug. Retain its recognized product before that resolution, for display
    // only, and freeze it alongside the raw protocol client metadata.
    declared_client_product: Option<&'static str>,
    // The client version reported at mint, kept so a promoted session can record an
    // accurate start when its first real work arrives.
    client_version: String,
    // A handle-less pure-utility probe runs in an ephemeral session that is never
    // persisted to the audit, so such calls do not surface as standalone tasks. It is
    // promoted to a real task the moment the agent reuses its handle for real work.
    ephemeral: AtomicBool,
    dispatches: Mutex<DispatchState>,
    dispatches_drained: Notify,
    operator_stop_requested: AtomicBool,
    task_declared: AtomicBool,
    pursue_handed_back: AtomicBool,
    /// The summary `name_session` declared while this session was still ephemeral.
    ///
    /// It moves with the session rather than with the connection that declared it: the
    /// modern stateless path builds a fresh service, and so a fresh lifecycle, for every
    /// request, so a summary parked on that connection would be gone before the session
    /// became a task. It is stored on the session itself, taken by the promotion that
    /// creates the task row.
    pending_task_summary: std::sync::Mutex<Option<String>>,
    /// Until when this session waits on a human-help answer.
    ///
    /// The help registry is the authority on requests, but it lives on `AppState` and the
    /// cockpit query is built without it. The session carries the one fact that query
    /// cannot otherwise see: a task blocked on a person has to stay listed even with no
    /// tab of its own, or the card, banner and takeover bar disappear exactly when they
    /// are needed. The deadline is the registry's own cap, so a snapshot cannot keep a
    /// stale card alive past the point the request expires, even when its agent never
    /// waits again.
    help_waiting_until: std::sync::Mutex<Option<Instant>>,
    cancel: CancellationToken,
    last_activity: Mutex<Instant>,
}

struct DispatchState {
    accepting: bool,
    active: BTreeMap<DispatchId, CancellationToken>,
    pending_operator_audits: BTreeSet<DispatchId>,
}

impl Session {
    #[must_use]
    pub fn new(
        id: SessionId,
        agent: ClientIdentity,
        identity: ConversationIdentity,
        client_name: String,
        now: Instant,
    ) -> Arc<Self> {
        Self::new_with_declared_product(
            id,
            agent,
            identity,
            client_name,
            String::new(),
            None,
            false,
            now,
        )
    }

    /// Creates a session with its declared product fallback already fixed, before
    /// the registry publishes it to concurrent dispatches. It never affects ownership.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new_with_declared_product(
        id: SessionId,
        agent: ClientIdentity,
        identity: ConversationIdentity,
        client_name: String,
        client_version: String,
        declared_client_product: Option<&'static str>,
        ephemeral: bool,
        now: Instant,
    ) -> Arc<Self> {
        Arc::new(Self {
            id,
            agent,
            identity,
            usage: UsageTracker::new(client_name),
            declared_client_product,
            client_version,
            ephemeral: AtomicBool::new(ephemeral),
            dispatches: Mutex::new(DispatchState {
                accepting: true,
                active: BTreeMap::new(),
                pending_operator_audits: BTreeSet::new(),
            }),
            dispatches_drained: Notify::new(),
            operator_stop_requested: AtomicBool::new(false),
            task_declared: AtomicBool::new(false),
            pursue_handed_back: AtomicBool::new(false),
            pending_task_summary: std::sync::Mutex::new(None),
            help_waiting_until: std::sync::Mutex::new(None),
            cancel: CancellationToken::new(),
            last_activity: Mutex::new(now),
        })
    }

    #[must_use]
    pub fn id(&self) -> &SessionId {
        &self.id
    }

    #[must_use]
    pub fn agent(&self) -> &ClientIdentity {
        &self.agent
    }

    #[must_use]
    pub fn convo_id(&self) -> &ConvoId {
        self.identity.convo_id()
    }

    #[must_use]
    pub fn generated_label(&self) -> &str {
        self.identity.generated_label()
    }

    #[must_use]
    pub fn client_name(&self) -> &str {
        self.usage.client_name()
    }

    #[must_use]
    pub fn declared_client_product(&self) -> Option<&'static str> {
        self.declared_client_product
    }

    #[must_use]
    pub fn client_version(&self) -> &str {
        &self.client_version
    }

    /// An ephemeral session executes a handle-less probe without ever being recorded
    /// as a task: the audit skips its start and its dispatches, so it leaves no row,
    /// until the agent reuses its handle for real work and it is promoted.
    #[must_use]
    pub fn is_ephemeral(&self) -> bool {
        self.ephemeral.load(Ordering::Acquire)
    }

    /// Turns a probe's ephemeral session into a real task the first time real work reuses
    /// its handle. Returns true only for the call that performed the transition, so the
    /// caller records the session start exactly once even under concurrent reuse.
    pub fn promote(&self) -> bool {
        self.ephemeral
            .compare_exchange(true, false, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Puts a promoted session back to ephemeral when recording its start failed. Without
    /// this, a failed start leaves a session that is no longer ephemeral — so it can never
    /// be promoted again and its start row is never written — and that no longer fast-expires
    /// like an abandoned probe. Only the promoting call reverts, before real work runs.
    pub fn demote(&self) {
        self.ephemeral.store(true, Ordering::Release);
    }

    pub fn mark_used(&self) {
        self.usage.mark_used();
    }

    #[must_use]
    pub fn is_used(&self) -> bool {
        self.usage.is_used()
    }

    pub async fn record_tool_usage(
        &self,
        tool_name: &str,
        elapsed: Duration,
        concurrent_used_sessions: usize,
    ) {
        self.usage
            .record(tool_name, elapsed, concurrent_used_sessions)
            .await;
    }

    pub(crate) async fn usage_snapshot(&self) -> SessionUsageSnapshot {
        self.usage.snapshot().await
    }

    pub async fn label(&self) -> String {
        self.identity.label().await
    }

    /// The name an operator sees for this session. The generated label only identifies the
    /// conversation, so until the agent names the session the stored task title stands in.
    pub async fn display_name(&self, stored_title: &str) -> String {
        let label = self.label().await;
        if label == self.generated_label() && !stored_title.is_empty() {
            return stored_title.to_owned();
        }
        label
    }

    /// A new name is a new task, so pursue may take it even if it handed the last one back.
    pub async fn rename(&self, new_label: String) -> String {
        let old_label = self.identity.rename(new_label.clone()).await;
        if old_label != new_label {
            self.pursue_handed_back.store(false, Ordering::Release);
        }
        old_label
    }

    pub async fn take_rename_nudge(&self) -> Option<String> {
        self.identity.take_rename_nudge().await
    }

    pub async fn touch(&self, now: Instant) {
        *self.last_activity.lock().await = now;
    }

    pub async fn idle_for(&self, now: Instant) -> Duration {
        now.saturating_duration_since(*self.last_activity.lock().await)
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    pub async fn try_register_dispatch(
        &self,
        dispatch_id: DispatchId,
        token: CancellationToken,
    ) -> bool {
        let mut state = self.dispatches.lock().await;
        if !state.accepting {
            token.cancel();
            return false;
        }
        state.active.insert(dispatch_id, token);
        true
    }

    pub fn request_operator_stop(&self) {
        self.operator_stop_requested.store(true, Ordering::Release);
    }

    #[must_use]
    pub fn operator_stop_requested(&self) -> bool {
        self.operator_stop_requested.load(Ordering::Acquire)
    }

    /// True only on the first call, so a session declares its task category to
    /// analytics at most once even if `name_session` is called again to rename.
    #[must_use]
    pub fn try_mark_task_declared(&self) -> bool {
        self.task_declared
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Whether a pursue run in this task decided it could not go on and handed the task back.
    /// From then on the task carries on with run, until the session is named for a new task.
    #[must_use]
    pub fn pursue_handed_back(&self) -> bool {
        self.pursue_handed_back.load(Ordering::Acquire)
    }

    /// A newly created SDK task is fresh work even when its display label repeats.
    /// Ordinary touches of an existing task must keep an outstanding handback intact.
    pub fn reset_pursue_handoff(&self) {
        self.pursue_handed_back.store(false, Ordering::Release);
    }

    pub fn mark_pursue_handed_back(&self) {
        self.pursue_handed_back.store(true, Ordering::Release);
    }

    /// Keeps the summary a task declared before it had a row of its own.
    ///
    /// A probe names its task and states why; the session is still ephemeral then, so
    /// there is nothing to write the summary to. The promotion that creates the task
    /// row takes it from here. Last write wins, as with a rename.
    pub fn set_pending_task_summary(&self, summary: String) {
        *self
            .pending_task_summary
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(summary);
    }

    /// The summary waiting to be written onto a task row, if any.
    #[must_use]
    pub fn pending_task_summary(&self) -> Option<String> {
        self.pending_task_summary
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Takes the pending summary, so a promotion writes it exactly once.
    pub fn take_pending_task_summary(&self) -> Option<String> {
        self.pending_task_summary
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
    }

    /// Marks this session as waiting on a human for the next `window`, the registry's
    /// own cap. Refreshed by every request and wait on the session, so a long hand-over
    /// stays visible while the registry keeps the request open.
    pub fn mark_help_waiting(&self, window: Duration) {
        *self
            .help_waiting_until
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Instant::now() + window);
    }

    /// Ends the help wait: the request was resolved, cancelled or expired, so a pageless
    /// session no longer has a reason to stay in the cockpit.
    pub fn clear_help_waiting(&self) {
        *self
            .help_waiting_until
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    }

    /// Whether a human-help request owned by this session is still expected to be
    /// waiting. Expires on its own, so a connection that never returns cannot pin a
    /// stale card in the cockpit.
    #[must_use]
    pub fn is_help_waiting(&self) -> bool {
        self.help_waiting_until
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_some_and(|until| Instant::now() < until)
    }

    /// Keeps Stop-owned calls active until their effects finish and audit reconciliation is queued.
    pub async fn begin_finish_dispatch(&self, dispatch_id: &DispatchId) -> bool {
        let drained = {
            let mut state = self.dispatches.lock().await;
            if !state.accepting {
                return false;
            }
            state.active.remove(dispatch_id);
            state.active.is_empty()
        };
        if drained {
            self.dispatches_drained.notify_waiters();
        }
        true
    }

    pub async fn finish_interrupted_dispatch(&self, dispatch_id: &DispatchId) {
        let drained = {
            let mut state = self.dispatches.lock().await;
            state.active.remove(dispatch_id);
            if self.operator_stop_requested() {
                state.pending_operator_audits.insert(dispatch_id.clone());
            }
            state.active.is_empty()
        };
        if drained {
            self.dispatches_drained.notify_waiters();
        }
    }

    /// Returns true when completion linearized before teardown; false when teardown owns it.
    pub async fn finish_dispatch(&self, dispatch_id: &DispatchId) -> bool {
        let completed_before_stop = self.begin_finish_dispatch(dispatch_id).await;
        if !completed_before_stop {
            self.finish_interrupted_dispatch(dispatch_id).await;
        }
        completed_before_stop
    }

    /// Cancels one in-flight call without closing admission, so the session keeps working: the
    /// person took over the page the call was acting on.
    pub async fn interrupt_dispatch(&self, dispatch_id: &DispatchId) -> bool {
        let token = self
            .dispatches
            .lock()
            .await
            .active
            .get(dispatch_id)
            .cloned();
        token.is_some_and(|token| {
            token.cancel();
            true
        })
    }

    pub async fn active_dispatch_count(&self) -> usize {
        self.dispatches.lock().await.active.len()
    }

    pub async fn stop_dispatches(&self) -> usize {
        let tokens = {
            let mut state = self.dispatches.lock().await;
            state.accepting = false;
            state.active.values().cloned().collect::<Vec<_>>()
        };
        for token in &tokens {
            token.cancel();
        }
        self.cancel.cancel();
        tokens.len()
    }

    pub async fn wait_for_dispatches(&self) {
        loop {
            let drained = self.dispatches_drained.notified();
            if self.dispatches.lock().await.active.is_empty() {
                return;
            }
            drained.await;
        }
    }

    pub async fn pending_operator_cancellation_audits(&self) -> Vec<DispatchId> {
        self.dispatches
            .lock()
            .await
            .pending_operator_audits
            .iter()
            .cloned()
            .collect()
    }

    pub async fn mark_operator_cancellation_audit_reconciled(&self, dispatch_id: &DispatchId) {
        self.dispatches
            .lock()
            .await
            .pending_operator_audits
            .remove(dispatch_id);
    }

    #[must_use]
    pub fn child_token(&self) -> CancellationToken {
        self.cancel.child_token()
    }
}

#[cfg(test)]
mod tests {
    use super::Session;
    use crate::{
        identity::{ClientIdentity, ConversationIdentity},
        ids::{DispatchId, SessionId},
    };
    use tokio::time::Instant;
    use tokio_util::sync::CancellationToken;

    fn test_session(id: &str) -> std::sync::Arc<Session> {
        Session::new(
            SessionId::new(id),
            ClientIdentity::Ephemeral {
                slug: "codex".to_string(),
                label: "Codex".to_string(),
            },
            ConversationIdentity::new("codex", "steady-otter".to_string()),
            "Codex".to_string(),
            Instant::now(),
        )
    }

    #[test]
    fn task_declared_marks_only_once() {
        let session = test_session("session-task");
        assert!(session.try_mark_task_declared());
        assert!(!session.try_mark_task_declared());
        assert!(!session.try_mark_task_declared());
    }

    /// A summary declared before the task row exists waits on the session, and a promotion
    /// that writes it takes it, so a second promotion cannot write it again.
    #[test]
    fn the_pending_task_summary_waits_on_the_session_until_it_is_taken() {
        let session = test_session("session-summary");
        assert_eq!(session.pending_task_summary(), None);
        session.set_pending_task_summary("compare release notes".to_string());
        assert_eq!(
            session.pending_task_summary().as_deref(),
            Some("compare release notes")
        );
        assert_eq!(
            session.take_pending_task_summary().as_deref(),
            Some("compare release notes")
        );
        assert_eq!(session.pending_task_summary(), None);
        assert_eq!(session.take_pending_task_summary(), None);
    }

    /// A help wait keeps a pageless session visible, but only for its window: nobody waiting
    /// on the request again must not pin a card in the cockpit forever.
    #[tokio::test]
    async fn a_help_wait_is_bounded_and_cleared_when_it_ends() {
        let session = test_session("session-help");
        assert!(!session.is_help_waiting());
        session.mark_help_waiting(std::time::Duration::from_secs(60));
        assert!(session.is_help_waiting());
        session.clear_help_waiting();
        assert!(!session.is_help_waiting());

        session.mark_help_waiting(std::time::Duration::from_millis(1));
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        assert!(
            !session.is_help_waiting(),
            "the deadline stands in for a request that expired"
        );
    }

    #[tokio::test]
    async fn a_new_task_name_lets_pursue_take_the_session_again() {
        let session = test_session("session-pursue");
        session.rename("cart errand".to_string()).await;
        session.mark_pursue_handed_back();
        session.rename("cart errand".to_string()).await;
        assert!(
            session.pursue_handed_back(),
            "the same task keeps its hand back"
        );
        session.rename("flight search".to_string()).await;
        assert!(!session.pursue_handed_back(), "a new task starts fresh");
    }

    #[tokio::test]
    async fn only_an_agent_given_name_outranks_the_stored_title() {
        let session = test_session("session-display");
        assert_eq!(
            session.display_name("Browsed www.bbc.com").await,
            "Browsed www.bbc.com"
        );
        assert_eq!(session.display_name("").await, "steady-otter");
        session.rename("bbc-headlines".to_string()).await;
        assert_eq!(
            session.display_name("Browsed www.bbc.com").await,
            "bbc-headlines"
        );
    }

    #[tokio::test]
    async fn stop_cancels_registered_dispatch_and_rejects_late_registration() {
        let session = test_session("session-stop");
        let active = CancellationToken::new();
        assert!(
            session
                .try_register_dispatch(DispatchId::new(), active.clone())
                .await
        );

        assert_eq!(session.stop_dispatches().await, 1);
        assert!(active.is_cancelled());
        assert!(session.child_token().is_cancelled());

        let late = CancellationToken::new();
        assert!(
            !session
                .try_register_dispatch(DispatchId::new(), late.clone())
                .await
        );
        assert!(late.is_cancelled());
    }

    #[tokio::test]
    async fn stopping_idle_session_closes_future_dispatch_admission() {
        let session = test_session("session-idle");
        assert_eq!(session.stop_dispatches().await, 0);
        let late = CancellationToken::new();
        assert!(!session.try_register_dispatch(DispatchId::new(), late).await);
    }

    #[tokio::test]
    async fn finish_linearizes_against_stop() {
        let completed = test_session("session-completed");
        let completed_id = DispatchId::new();
        assert!(
            completed
                .try_register_dispatch(completed_id.clone(), CancellationToken::new())
                .await
        );
        assert!(completed.finish_dispatch(&completed_id).await);
        assert_eq!(completed.stop_dispatches().await, 0);

        let interrupted = test_session("session-interrupted");
        let interrupted_id = DispatchId::new();
        assert!(
            interrupted
                .try_register_dispatch(interrupted_id.clone(), CancellationToken::new())
                .await
        );
        assert_eq!(interrupted.stop_dispatches().await, 1);
        assert!(!interrupted.finish_dispatch(&interrupted_id).await);
    }

    #[tokio::test]
    async fn operator_stop_keeps_late_audits_pending_until_reconciled() {
        let session = test_session("session-pending-audit");
        let dispatch_id = DispatchId::new();
        assert!(
            session
                .try_register_dispatch(dispatch_id.clone(), CancellationToken::new())
                .await
        );
        session.request_operator_stop();
        assert_eq!(session.stop_dispatches().await, 1);

        assert!(!session.begin_finish_dispatch(&dispatch_id).await);
        session.finish_interrupted_dispatch(&dispatch_id).await;
        assert_eq!(
            session.pending_operator_cancellation_audits().await,
            vec![dispatch_id.clone()]
        );
        session
            .mark_operator_cancellation_audit_reconciled(&dispatch_id)
            .await;
        assert!(
            session
                .pending_operator_cancellation_audits()
                .await
                .is_empty()
        );
    }
}
