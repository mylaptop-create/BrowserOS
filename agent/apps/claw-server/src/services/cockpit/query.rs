//! Read-side projection for the live-session cockpit.
//!
//! Connected sessions drive inclusion. Durable Chrome-tab ownership is then reconciled against
//! one current browser snapshot, with activity joined only as metadata. This
//! keeps historical session reads on the audit path and prevents stale page or target identities
//! from becoming public API.

use crate::{
    db::audit_log::TaskSummary,
    error::AppResult,
    services::{
        browser::{BrowserService, hex_for_slug},
        cockpit::{TabActivityService, ToolEvent},
        profiles::{ProfileService, StoredAgentProfile},
        sessions::{Session, Sessions},
    },
};
use browseros_core::pages::PageInfo;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use crate::db::{AuditLog, SessionTabLedger};

#[derive(Debug, Clone, Default)]
pub struct LiveSessionFilters {
    pub profile_id: Option<String>,
    pub slug: Option<String>,
    pub site: Option<String>,
    pub search: Option<String>,
    pub since: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveActivityState {
    Active,
    Idle,
}

#[derive(Debug, Clone)]
pub struct LiveTabProjection {
    pub browser_tab_id: i64,
    pub url: String,
    pub title: String,
    pub first_activity_at: Option<i64>,
    pub last_activity_at: Option<i64>,
    pub last_tool_name: Option<String>,
    pub tool_count: i64,
    pub recent_tools: Vec<ToolEvent>,
}

#[derive(Debug, Clone)]
pub struct LiveStateProjection {
    pub state: LiveActivityState,
    pub browser_tabs: Vec<LiveTabProjection>,
    /// The browser snapshot was unavailable, so tabs could not be reconciled; the
    /// session is carried only on its open tab ownership (see the degraded branch).
    pub browser_unavailable: bool,
}

#[derive(Debug, Clone)]
pub struct LiveSessionProjection {
    pub task: TaskSummary,
    pub profile_id: Option<String>,
    pub harness: Option<String>,
    pub color: String,
    pub label: String,
    pub name: String,
    pub live: LiveStateProjection,
}

struct ProjectedTab {
    ownership_id: i64,
    session_id: String,
    active: bool,
    tab: LiveTabProjection,
}

pub struct CockpitQuery {
    sessions: Arc<Sessions>,
    profiles: Arc<ProfileService>,
    audit_log: Arc<AuditLog>,
    session_tabs: Arc<SessionTabLedger>,
    browser: Arc<BrowserService>,
    tab_activity: Arc<TabActivityService>,
}

impl CockpitQuery {
    #[must_use]
    pub fn new(
        sessions: Arc<Sessions>,
        profiles: Arc<ProfileService>,
        audit_log: Arc<AuditLog>,
        session_tabs: Arc<SessionTabLedger>,
        browser: Arc<BrowserService>,
        tab_activity: Arc<TabActivityService>,
    ) -> Self {
        Self {
            sessions,
            profiles,
            audit_log,
            session_tabs,
            browser,
            tab_activity,
        }
    }

    pub async fn list(
        &self,
        filters: &LiveSessionFilters,
    ) -> AppResult<Vec<LiveSessionProjection>> {
        let sessions = self.sessions.snapshot().await;
        // A task blocked on a person stays in the cockpit even when it has no tab to show;
        // read that off the sessions themselves here, before filters and before a browser
        // snapshot decides which of them hold a tab. The http layer applies the same
        // exemption from the help registry for a browser it could reach.
        let help_waiting = sessions
            .iter()
            .filter(|session| session.is_help_waiting())
            .map(|session| session.id().as_str().to_string())
            .collect::<HashSet<_>>();
        let profiles = self.profiles.list_profiles().await?;
        let mut projected = Vec::with_capacity(sessions.len());

        for session in sessions {
            let Some(task) = self
                .audit_log
                .get_task_summary(session.id().as_str())
                .await?
            else {
                continue;
            };
            if task.dispatch_count <= 0 {
                continue;
            }
            let profile = matched_profile(&session, &profiles);
            let projection = LiveSessionProjection {
                label: profile
                    .map(|profile| profile.name.clone())
                    .unwrap_or_else(|| task.agent_label.clone()),
                name: session.display_name(&task.title).await,
                profile_id: profile.map(|profile| profile.id.clone()),
                harness: profile.map(|profile| profile.harness.to_string()),
                color: hex_for_slug(session.agent().slug()).to_string(),
                task,
                live: LiveStateProjection {
                    state: LiveActivityState::Idle,
                    browser_tabs: Vec::new(),
                    browser_unavailable: false,
                },
            };
            if matches_filters(&projection, filters) {
                projected.push(projection);
            }
        }

        self.session_tabs.drain_writes().await;
        let session_ids = projected
            .iter()
            .map(|projected| projected.task.session_id.clone())
            .collect::<Vec<_>>();
        let ownership = self
            .session_tabs
            .list_open_session_tabs(&session_ids)
            .await?;
        let Some(pages) = self.current_pages().await else {
            // No snapshot to reconcile against: keep only sessions still connected
            // with an open ownership row, and drop truly pageless ones. A session
            // waiting on a human is not "truly pageless": it was deliberately
            // left without a projection so the person gets the card and takeover
            // bar back, so it survives on that exemption instead of disappearing
            // from the cockpit exactly when it is needed.
            let connected = self.connected_session_ids().await;
            let owned_session_ids = ownership
                .iter()
                .map(|row| row.session_id.as_str())
                .collect::<HashSet<_>>();
            return Ok(projected
                .into_iter()
                .filter(|projected| {
                    connected.contains(&projected.task.session_id)
                        && (owned_session_ids.contains(projected.task.session_id.as_str())
                            || help_waiting.contains(&projected.task.session_id))
                })
                .map(|mut projected| {
                    projected.live.browser_unavailable = true;
                    projected
                })
                .collect());
        };
        let pages_by_tab = pages
            .iter()
            .map(|page| (page.tab_id.0, page))
            .collect::<HashMap<_, _>>();
        let activity = self.tab_activity.reconcile_pages(&pages).await;
        let activity_by_incarnation = activity
            .iter()
            .map(|record| {
                (
                    (
                        record.session_id.as_str(),
                        record.tab_id,
                        record.page_id,
                        record.target_id.as_str(),
                    ),
                    record,
                )
            })
            .collect::<HashMap<_, _>>();
        let mut tab_candidates = Vec::new();
        for ownership in ownership {
            let Some(page) = pages_by_tab.get(&ownership.tab_id) else {
                continue;
            };
            let record = activity_by_incarnation.get(&(
                ownership.session_id.as_str(),
                ownership.tab_id,
                page.page_id.0,
                page.target_id.as_str(),
            ));
            let active = record.is_some_and(|record| record.status == "active");
            let tab = LiveTabProjection {
                browser_tab_id: ownership.tab_id,
                url: page.url.clone(),
                title: page.title.clone(),
                first_activity_at: record.map(|record| record.first_tool_at),
                last_activity_at: record.map(|record| record.last_tool_at),
                last_tool_name: record.map(|record| record.last_tool_name.clone()),
                tool_count: record
                    .map(|record| i64::try_from(record.tool_count).unwrap_or(i64::MAX))
                    .unwrap_or(0),
                recent_tools: record
                    .map(|record| record.recent_tools.clone())
                    .unwrap_or_default(),
            };
            tab_candidates.push(ProjectedTab {
                ownership_id: ownership.id,
                session_id: ownership.session_id,
                active,
                tab,
            });
        }

        // Reconciliation can overlap a transfer. Keep only candidates whose original ownership row
        // remains open, so the stale snapshot attributes the tab to neither session.
        self.session_tabs.drain_writes().await;
        let current_ownership_ids = self
            .session_tabs
            .list_open_session_tabs(&session_ids)
            .await?
            .into_iter()
            .map(|ownership| ownership.id)
            .collect::<HashSet<_>>();
        let connected = self.connected_session_ids().await;
        let mut tabs_by_session = tab_candidates
            .into_iter()
            .filter(|candidate| current_ownership_ids.contains(&candidate.ownership_id))
            .fold(
                HashMap::<String, Vec<ProjectedTab>>::new(),
                |mut by_session, candidate| {
                    by_session
                        .entry(candidate.session_id.clone())
                        .or_default()
                        .push(candidate);
                    by_session
                },
            );
        Ok(projected
            .into_iter()
            .filter(|projected| connected.contains(&projected.task.session_id))
            .map(|mut projected| {
                let candidates = tabs_by_session
                    .remove(&projected.task.session_id)
                    .unwrap_or_default();
                projected.live.state = if candidates.iter().any(|candidate| candidate.active) {
                    LiveActivityState::Active
                } else {
                    LiveActivityState::Idle
                };
                projected.live.browser_tabs = candidates
                    .into_iter()
                    .map(|candidate| candidate.tab)
                    .collect();
                projected.live.browser_tabs.sort_by(|left, right| {
                    right
                        .last_activity_at
                        .cmp(&left.last_activity_at)
                        .then_with(|| left.browser_tab_id.cmp(&right.browser_tab_id))
                });
                projected
            })
            .collect())
    }

    async fn connected_session_ids(&self) -> HashSet<String> {
        self.sessions
            .snapshot()
            .await
            .into_iter()
            .map(|session| session.id().as_str().to_string())
            .collect()
    }

    async fn current_pages(&self) -> Option<Vec<PageInfo>> {
        let browser = self.browser.session().await?;
        if !browser.is_connected() {
            return None;
        }
        match browser.pages.list().await {
            Ok(pages) => Some(pages),
            Err(error) => {
                tracing::warn!(error = %error, "failed to reconcile live browser pages");
                None
            }
        }
    }
}

fn matched_profile<'a>(
    session: &Session,
    profiles: &'a [StoredAgentProfile],
) -> Option<&'a StoredAgentProfile> {
    let profile_id = session.agent().profile_id()?;
    profiles
        .iter()
        .find(|profile| profile.id == profile_id.as_str())
}

fn matches_filters(projection: &LiveSessionProjection, filters: &LiveSessionFilters) -> bool {
    if filters
        .profile_id
        .as_ref()
        .is_some_and(|profile_id| projection.profile_id.as_ref() != Some(profile_id))
        || filters
            .slug
            .as_ref()
            .is_some_and(|slug| &projection.task.slug != slug)
        || filters
            .site
            .as_ref()
            .is_some_and(|site| projection.task.site.as_ref() != Some(site))
        || filters
            .since
            .is_some_and(|since| projection.task.started_at < since)
    {
        return false;
    }
    filters.search.as_ref().is_none_or(|search| {
        let search = search.to_ascii_lowercase();
        projection.task.title.to_ascii_lowercase().contains(&search)
            || projection.name.to_ascii_lowercase().contains(&search)
            || projection.label.to_ascii_lowercase().contains(&search)
            || projection.task.slug.to_ascii_lowercase().contains(&search)
            || projection
                .task
                .site
                .as_ref()
                .is_some_and(|site| site.to_ascii_lowercase().contains(&search))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assemble_query(
        sessions: Arc<Sessions>,
        profiles: Arc<ProfileService>,
        audit_log: Arc<AuditLog>,
        session_tabs: Arc<SessionTabLedger>,
        browser: Arc<BrowserService>,
        tab_activity: Arc<TabActivityService>,
    ) -> CockpitQuery {
        CockpitQuery::new(
            sessions,
            profiles,
            audit_log,
            session_tabs,
            browser,
            tab_activity,
        )
    }

    #[test]
    fn constructor_accepts_explicit_dependencies() {
        let _constructor = assemble_query;
    }

    /// The degraded branch keeps only sessions with an open ownership row, because it has
    /// no snapshot to prove a tab is live. A task waiting on a person must not fall out with
    /// them: it is pageless precisely because its page was handed to the person, and dropping
    /// it takes away the card, banner and takeover bar they need to hand it back.
    #[tokio::test]
    async fn degraded_snapshot_keeps_a_help_waiting_pageless_session() -> anyhow::Result<()> {
        use crate::{
            db::audit_log::{RecordToolDispatchInput, bounded_args_json, result_meta},
            ids::DispatchId,
            services::browser::TabRegistry,
            storage::JsonStore,
        };
        use serde_json::json;
        use std::time::Duration;

        let dir = tempfile::tempdir()?;
        let database = crate::db::Database::open(dir.path().join("cockpit.sqlite")).await?;
        let audit_log = Arc::new(AuditLog::new(database.clone()));
        let session_tabs = Arc::new(SessionTabLedger::new(database));
        let sessions = Sessions::new(
            audit_log.clone(),
            session_tabs.clone(),
            Duration::from_secs(600),
            Duration::from_secs(600),
            Duration::from_secs(600),
            Duration::from_secs(60),
        );
        let profiles = Arc::new(ProfileService::new(JsonStore::new(
            dir.path().join("store"),
        )));
        // Never started, so there is no browser session: this is the degraded branch.
        let browser = BrowserService::new(
            0,
            sessions.ownership(),
            TabRegistry::new(session_tabs.clone(), sessions.ownership()),
            browseros_core::NativeCapabilities::from_browseros_version(None),
        );
        let activity = Arc::new(TabActivityService::default());

        let waiting = session("waiting-on-human");
        let quiet = session("quiet-pageless");
        for live in [&waiting, &quiet] {
            sessions.insert_for_testing(live.clone()).await;
            audit_log
                .record_session_start(
                    live.id().as_str(),
                    live.convo_id().as_str(),
                    live.agent().slug(),
                    live.agent().label(),
                    live.client_name(),
                    live.client_version(),
                )
                .await?;
            audit_log
                .record_tool_dispatch(RecordToolDispatchInput {
                    agent_id: live.convo_id().as_str().to_string(),
                    slug: live.agent().slug().to_string(),
                    agent_label: live.agent().label().to_string(),
                    session_id: live.id().as_str().to_string(),
                    tool_name: "snapshot".to_string(),
                    page_id: None,
                    tab_id: None,
                    target_id: None,
                    url: None,
                    title: None,
                    args_json: bounded_args_json(&json!({})),
                    result_meta: result_meta(false, false, &json!({}), 0),
                    duration_ms: 1,
                    dispatch_id: DispatchId::new(),
                    created_at: None,
                    parent_dispatch_id: None,
                    tool_input_token_estimate: 0,
                    tool_output_token_estimate: 0,
                    token_estimator_version: 1,
                })
                .await?;
        }
        waiting.mark_help_waiting(Duration::from_secs(60));

        let query = assemble_query(
            sessions,
            profiles,
            audit_log,
            session_tabs,
            browser,
            activity,
        );
        let listed = query.list(&LiveSessionFilters::default()).await?;
        assert_eq!(
            listed
                .iter()
                .map(|projection| projection.task.session_id.as_str())
                .collect::<Vec<_>>(),
            vec!["waiting-on-human"],
            "only the session blocked on a person survives a snapshot it cannot be seen in"
        );
        let only = &listed[0];
        assert!(only.live.browser_unavailable);
        assert!(only.live.browser_tabs.is_empty());
        Ok(())
    }

    fn session(id: &str) -> Arc<Session> {
        Session::new(
            crate::ids::SessionId::new(id),
            crate::identity::ClientIdentity::Ephemeral {
                slug: "codex".to_string(),
                label: "Codex".to_string(),
            },
            crate::identity::ConversationIdentity::new("codex", id.to_string()),
            "Codex".to_string(),
            tokio::time::Instant::now(),
        )
    }
}
