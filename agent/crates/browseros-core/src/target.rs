//! Immutable execution views over a shared browser runtime. Task hosts own logical binding;
//! views capture it once and keep management callable even when normal admission fails.
use crate::{
    BrowserContextId, BrowserProfileId, BrowserSession, CoreError, NativeCapabilities,
    NativeFeature, PageId, SessionId, TabId, TargetError, WindowId,
};
use crate::{
    input::Input,
    navigation::Navigation,
    observer::Observer,
    page_signals::PageSignals,
    pages::{MovePageOptions, NewPageOptions, PageCreation, PageInfo, PageSession},
    pointer::Pointer,
    profiles::{
        BrowserProfileInfo, LoadProfileOutcome, ProfileSelector, unbound_profile,
        unbound_profile_missing,
    },
    screenshot::{ScreenshotBackground, ScreenshotCaptureOptions, ScreenshotCaptureResult},
    windows::WindowInfo,
};
use browseros_cdp::{CdpError, CdpEvent};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, OnceLock},
};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum WindowSelection {
    Working {
        #[serde(rename = "windowId")]
        window_id: WindowId,
    },
    Pinned {
        #[serde(rename = "windowId")]
        window_id: WindowId,
    },
}
/// Host-owned saved-profile intent. The directory guards native handle reuse; a working window
/// chooses placement, while a pin restricts every page/window capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetIntent {
    pub browser_profile_id: BrowserProfileId,
    /// Guards against stale process-lifetime handle reuse; name is display only.
    pub directory: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowSelection>,
}
/// Revision of an intent copied at call admission; core never reads the host store mid-call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetBinding {
    #[serde(flatten)]
    pub intent: TargetIntent,
    pub revision: u64,
}
/// Live identity and placement frozen for one call. Loading or creating a window requires a
/// later capture to use its new context or placement; this scope never refreshes into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedScope {
    pub binding: TargetBinding,
    pub profile: BrowserProfileInfo,
    pub context_id: Option<BrowserContextId>,
    pub placement_window: Option<WindowId>,
    pub connection_epoch: u64,
    pub source: TargetSource,
}
/// Where a capture's target came from. An explicit binding is the task host's saved override;
/// the default (the original Default profile) is resolved again from the live catalog on every
/// capture, so its process-lifetime handles are always fresh and it is never persisted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetSource {
    Explicit,
    Default,
}
pub struct PageListing {
    pub pages: Vec<PageInfo>,
    /// Complete inventory after global reconciliation, including pages hidden by this view.
    pub live_page_ids: BTreeSet<PageId>,
    /// How many of this caller's own tabs the projection withholds: pages of the captured
    /// profile/context sitting in an eligible window the pin excludes. It never counts another
    /// profile's or another task's pages, and is 0 for an unbound view, so it is only ever a
    /// statement about the caller's own windows.
    pub hidden: usize,
}
/// Synchronous admission hook used before and after native attachment. Implementations must
/// validate the supplied incarnation rather than authorize only the reusable PageId.
pub trait PageAdmission: Send + Sync {
    fn admit(&self, fresh: &PageInfo) -> Result<(), CoreError>;
}
/// A tab [`BrowserView::open_page`] opened, and how loading its URL went.
#[derive(Debug)]
pub struct OpenedPage {
    pub page: PageInfo,
    /// `None` for about:blank, which the tab shows from the start. Otherwise what `goto`
    /// reported: the status, a download, or why the URL did not load.
    pub load: Option<Result<crate::navigation::GotoOutcome, CoreError>>,
}

/// Task execution capability over global infrastructure. Bound views expose guarded handles
/// and projected inventories; profile management can recover an invalid captured intent.
#[derive(Clone)]
pub struct BrowserView {
    session: Arc<BrowserSession>,
    pointer: Option<Pointer>,
    binding: Option<TargetBinding>,
    /// A saved binding this view did not apply because the native browser lacks profile
    /// targeting. Routing is unbound; hosts only disclose it, and it stays persisted so a
    /// capable browser retries it later.
    unapplied: Option<TargetBinding>,
    /// Which target this capture used; None for unbound views (host infrastructure, and every
    /// call on a native without profile targeting).
    source: Option<TargetSource>,
    capture: Result<Option<CapturedScope>, TargetError>,
    unbound_default_window: Option<WindowId>,
    signals: Arc<PageSignals>,
    signal_windows: Arc<std::sync::RwLock<BTreeSet<WindowId>>>,
    // Ordinary unbound calls follow the live connection. Supplied snapshots without a
    // creation receipt retain call-entry epoch; native creations retain their own later epoch.
    initial_epoch: u64,
    expected_created_page: Option<PageInfo>,
    expected_creation_epoch: Option<u64>,
    // Caller hooks and response snapshots can await before deriving a creation capability.
    // View clones share immutable native creation identities/epochs; global reconciliation
    // can replace a PageId's registry entry without rewriting this call's creation authority.
    creation_receipts: Arc<std::sync::RwLock<HashMap<PageId, PageCreation>>>,
    // The window this admitted view opened for a windowless Default profile. Placement is
    // captured once and never refreshes, so without this every page opened through the same
    // call (Promise.all in a run) would open its own window. Shared by clones; the async lock
    // makes creation single-flight.
    default_window: Arc<tokio::sync::Mutex<Option<WindowId>>>,
    /// The window this call's default-window creation actually made, if any. It exists only so
    /// the tool reply can name the window: a caller reading "opened page N" alone cannot tell
    /// that a new window appeared. Shared by clones, set at creation, never on reuse.
    default_window_created: Arc<std::sync::Mutex<Option<WindowId>>>,
    /// Hosted viewport modes; `None` keeps every page's geometry as it is.
    viewports: Option<Arc<crate::viewport::Viewports>>,
    /// Features the host withholds for this call (a plan limit). Every gate reads them through
    /// [`Self::native`], so tools, run discovery and raw CDP refuse them alike.
    withheld: crate::WithheldFeatures,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetStatus {
    pub profile: Option<BrowserProfileInfo>,
    pub windows: Vec<WindowId>,
    pub placement_window_id: Option<WindowId>,
    pub error: Option<String>,
}
mod cdp_policy;
mod events;
pub(crate) mod page_access;
use page_access::PageAccess;

/// Event attribution reads the native frame-tree shape, which lists only local frames.
fn contains_frame(tree: &Value, id: &str) -> bool {
    tree["frame"]["id"] == id
        || tree["childFrames"]
            .as_array()
            .is_some_and(|children| children.iter().any(|child| contains_frame(child, id)))
}

/// Native window plus the identity sidecar from the same reply. Keeping the raw value avoids
/// treating the legacy directory label as a context while the generated protocol evolves.
#[derive(Clone)]
pub(super) struct NativeWindow {
    info: WindowInfo,
    meta: crate::ProfileMeta,
    raw: Value,
}

struct LiveScope {
    scope: CapturedScope,
    windows: Vec<NativeWindow>,
}

impl WindowSelection {
    fn id(self) -> WindowId {
        match self {
            Self::Working { window_id } | Self::Pinned { window_id } => window_id,
        }
    }
}
impl CapturedScope {
    /// The failure once this capture's live identity can no longer be trusted (connection epoch
    /// changed, handle or context gone). An explicit binding needs explicit reselection; the
    /// default has no saved handle to repair, so the next call simply resolves it afresh.
    fn gone(&self) -> TargetError {
        match self.source {
            TargetSource::Explicit => {
                TargetError::ProfileGone(self.profile.browser_profile_id.clone())
            }
            TargetSource::Default => TargetError::DefaultProfileUnavailable(
                "the Default profile or browser connection changed during this call".into(),
            ),
        }
    }
    fn pin(&self) -> Option<WindowId> {
        match self.binding.intent.window {
            Some(WindowSelection::Pinned { window_id }) => Some(window_id),
            _ => None,
        }
    }
    fn context(&self) -> Result<&BrowserContextId, TargetError> {
        self.context_id
            .as_ref()
            .ok_or_else(|| TargetError::ProfileNotLoaded(self.profile.browser_profile_id.clone()))
    }
    fn window_matches(&self, window: &NativeWindow) -> bool {
        eligible(window, &self.profile)
            && self.pin().is_none_or(|pin| pin.0 == window.info.window_id)
    }
    /// Whether this page belongs to the captured profile/context at all. This is the part of
    /// admission a window placement cannot widen or narrow: another profile's or another
    /// task's page fails it, so listings and counts built on it stay within one scope.
    fn page_in_profile(&self, page: &PageInfo) -> bool {
        // Absent meta passes; present-but-different fails — on EITHER side. The
        // captured scope may itself carry no context id (Default capture), in
        // which case a page presenting one must not be filtered out: the
        // eligible-window conjunct in `page_matches` still proves profile (and
        // context whenever the profile reports one).
        !crate::connection::EXCLUDED_URL_PREFIXES
            .iter()
            .any(|prefix| page.url.starts_with(prefix))
            && page
                .browser_profile_id
                .as_ref()
                .is_none_or(|profile| profile == &self.profile.browser_profile_id)
            && page.live_browser_context_id.as_ref().is_none_or(|context| {
                self.context_id
                    .as_ref()
                    .is_none_or(|scope_context| scope_context == context)
            })
    }
    fn page_matches(&self, page: &PageInfo, windows: &[NativeWindow]) -> bool {
        self.page_in_profile(page)
            && page.window_id.is_some_and(|id| {
                windows
                    .iter()
                    .any(|window| window.info.window_id == id.0 && self.window_matches(window))
            })
    }
    /// Whether this page is one of the caller's OWN tabs that the projection withholds: same
    /// profile/context, in an eligible window — one a wider (unpinned) view of this scope would
    /// show — that the pin excludes. Counting anything else as hidden (another profile's tabs,
    /// a popup, the raw browser-wide inventory) would tell this caller how many tabs other
    /// tasks or profiles have open.
    fn hidden_in_other_windows(&self, page: &PageInfo, windows: &[NativeWindow]) -> bool {
        self.page_in_profile(page)
            && page.window_id.is_some_and(|id| {
                windows.iter().any(|window| {
                    window.info.window_id == id.0
                        && eligible(window, &self.profile)
                        && !self.window_matches(window)
                })
            })
    }
    fn admit_page(&self, page: &PageInfo, windows: &[NativeWindow]) -> Result<(), CoreError> {
        if self.page_matches(page, windows) {
            Ok(())
        } else {
            Err(TargetError::PageOutOfScope(page.page_id.clone()).into())
        }
    }
}

fn eligible(window: &NativeWindow, profile: &BrowserProfileInfo) -> bool {
    window.raw["windowType"] == "normal"
        && window.meta.browser_profile_id.as_ref() == Some(&profile.browser_profile_id)
        && profile
            .browser_context_id
            .as_ref()
            .is_none_or(|context| window.meta.live_browser_context_id.as_ref() == Some(context))
}

/// Which window a windowless bound open may use, decided from a fresh catalog read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DefaultWindowPlan {
    /// A window this view may act in is already open: use it instead of adding another.
    Reuse(WindowId),
    /// This profile has no window at all: create one.
    Create,
}

/// Decides a default window from the live catalog rather than from `eligible()` alone.
///
/// `eligible()` answers "may this view act in that window right now", not "does this profile
/// have a window". When the only window of a profile comes back momentarily without its
/// profile/context sidecar, or the user's focused window is a popup, `eligible()` is empty
/// while the profile plainly has a window. Creating a window in that state leaves a second
/// window behind that no caller asked for, and the reply ("opened page N") never says so.
/// So every window that could be this profile's — eligible, unattributable, wrong type or
/// another context — blocks creation; only a catalog with no window of this profile does not.
/// The caller lists windows and retries, which is cheap and visible, instead of silently
/// gaining a window.
pub(super) fn plan_default_window(
    windows: &[NativeWindow],
    scope: &CapturedScope,
) -> Result<DefaultWindowPlan, CoreError> {
    if let Some(window) = windows.iter().find(|window| scope.window_matches(window)) {
        return Ok(DefaultWindowPlan::Reuse(WindowId(window.info.window_id)));
    }
    if let Some(window) = windows
        .iter()
        .find(|window| possibly_profile_window(window, &scope.profile))
    {
        return Err(window_unavailable(window, &scope.profile));
    }
    Ok(DefaultWindowPlan::Create)
}

/// Whether this window could be the captured profile's own, judged from a reply that may be
/// incomplete. A window reported for another profile is that profile's and never blocks
/// creation; one reported without the identity sidecar (or with the same live context only)
/// could be ours, so it is never a reason to add a second window of the same profile.
fn possibly_profile_window(window: &NativeWindow, profile: &BrowserProfileInfo) -> bool {
    match window.meta.browser_profile_id.as_ref() {
        Some(id) => id == &profile.browser_profile_id,
        None => match (
            window.meta.live_browser_context_id.as_ref(),
            profile.browser_context_id.as_ref(),
        ) {
            (Some(context), Some(scope_context)) => context == scope_context,
            _ => true,
        },
    }
}

/// A window of this profile exists but this view cannot act in it: the caller retries after
/// looking at the window rather than getting a second one. The reason is kept short and names
/// only this profile's own window, never metadata from another profile.
fn window_unavailable(window: &NativeWindow, profile: &BrowserProfileInfo) -> CoreError {
    let reason = if window.raw["windowType"] != "normal" {
        format!(
            "it is a {} window, not a normal one",
            window.raw["windowType"].as_str().unwrap_or("non-normal")
        )
    } else if window.meta.browser_profile_id.is_none() {
        "its reply names neither a profile nor a live context for it".to_string()
    } else {
        "it belongs to another context of this profile".to_string()
    };
    CoreError::Message(format!(
        "window_unavailable: window {} of profile {} is not usable for this open ({reason}); list windows and retry, or use windows create if you deliberately need a new window",
        window.info.window_id, profile.browser_profile_id
    ))
}

/// Process-wide single flight for default-window creation, keyed by profile.
///
/// The per-view `default_window` mutex only serializes one view's own opens; two sessions
/// bound to the same profile capture separately, and their two views would each create a
/// window of their own for that profile. This map is the only place the whole process agrees
/// on "one creator per profile"; everyone who arrives later queues on the same lock, re-reads
/// the catalog and reuses the window the first one made. One tiny lock per profile the host
/// ever opened is kept for the process lifetime rather than reclaimed mid-flight.
static DEFAULT_WINDOW_FLIGHTS: OnceLock<
    std::sync::Mutex<HashMap<BrowserProfileId, Arc<tokio::sync::Mutex<()>>>>,
> = OnceLock::new();

fn default_window_flight(
    profile: &BrowserProfileId,
) -> Result<Arc<tokio::sync::Mutex<()>>, CoreError> {
    let flights = DEFAULT_WINDOW_FLIGHTS.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let mut flights = flights
        .lock()
        .map_err(|_| CoreError::Message("default window flight lock poisoned".into()))?;
    Ok(Arc::clone(
        flights
            .entry(profile.clone())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
    ))
}
fn decode<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, CoreError> {
    serde_json::from_value(value).map_err(|err| CoreError::Message(err.to_string()))
}
fn native_missing(err: CoreError) -> CoreError {
    match &err {
        CoreError::Cdp(CdpError::Protocol { code, message })
            if *code == -32601
                || message.to_ascii_lowercase().contains("method not found")
                || message.contains("wasn't found") =>
        {
            TargetError::UnsupportedNative.into()
        }
        _ => err,
    }
}
fn capture_error(error: CoreError, id: &BrowserProfileId) -> TargetError {
    match error {
        CoreError::Target(error) => error,
        _ => TargetError::ProfileGone(id.clone()),
    }
}
/// Every failure to resolve the default is the same recoverable state for the agent: select
/// a profile explicitly, or retry once the browser settles. The reason is kept for diagnosis.
fn default_capture_error(error: CoreError) -> TargetError {
    match error {
        CoreError::Target(TargetError::DefaultProfileUnavailable(reason)) => {
            TargetError::DefaultProfileUnavailable(reason)
        }
        error => TargetError::DefaultProfileUnavailable(error.to_string()),
    }
}

/// Readiness refresh for a just-created bound tab, retried briefly while a
/// concurrent listing's rewrite (placement reported incompletely, target
/// mid-swap, entry momentarily pruned) is still settling — the bound analogue
/// of the unbound creation readback poll. Only those transient incarnation
/// errors retry: a genuine replacement fails every attempt and still surfaces
/// as `PageTargetChanged` after the bounded tries, and epoch/scope failures
/// (profile gone, window out of scope is placement-transient only when it is
/// the creation's own scope admission on a not-yet-complete reply) return at
/// once. Nothing is adopted here: admission still keys on the creation's tab
/// and target until the load's own exit re-resolution.
async fn fresh_creation_ready(access: &PageAccess) -> Result<PageInfo, CoreError> {
    const ATTEMPTS: usize = 5;
    let mut attempt = 0;
    loop {
        attempt += 1;
        match access.fresh().await {
            Ok(info) => return Ok(info),
            Err(err) => {
                let transient = matches!(
                    err,
                    CoreError::Target(TargetError::PageTargetChanged(_))
                        | CoreError::Target(TargetError::PageOutOfScope(_))
                        | CoreError::UnknownPage(_)
                );
                if !transient || attempt >= ATTEMPTS {
                    return Err(err);
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
    }
}

/// Whether a group-join attempt failed in the pair-swap class: the tab the
/// attempt named was replaced (or momentarily pruned) between the freshness
/// read and dispatch, so a committed-incarnation re-resolution may recover it.
/// A native group failure (e.g. the group vanished, answered as a plain CDP
/// protocol error) is deliberately not in this class: it keeps the existing
/// group-gone mapping and close-on-failure contract immediately.
fn group_join_retryable(error: &CoreError) -> bool {
    matches!(error, CoreError::Target(TargetError::PageTargetChanged(_)))
        || matches!(
            error,
            CoreError::Target(TargetError::CdpUnsupported { method })
                if method.as_str() == "Browser.addTabsToGroup"
        )
        || matches!(
            error,
            CoreError::Cdp(CdpError::Protocol { message, .. })
                if message.to_ascii_lowercase().contains("no tab with given id")
        )
        || error.to_string().contains("No tab with given id")
        // A just-created entry pruned from a concurrent listing surfaces from
        // dispatch admission as UnknownPage; it is the same transient window
        // `fresh_creation_ready` already polls through.
        || matches!(
            error,
            CoreError::UnknownPage(_) | CoreError::UnknownPageShort(_)
        )
}

impl BrowserView {
    /// Admits one call. Precedence: an explicit saved binding, then (with no binding) the
    /// browser's original Default profile; both run through the same scoped execution. Natives
    /// without profile targeting keep the unbound routing they always had. The result is
    /// immutable: rebinding, loading or reconnecting later never refreshes this view.
    pub async fn capture(
        session: Arc<BrowserSession>,
        binding: Option<TargetBinding>,
        unbound_default_window: Option<WindowId>,
    ) -> Self {
        Self::capture_with(
            session,
            binding,
            unbound_default_window,
            true,
            crate::WithheldFeatures::none(),
        )
        .await
    }
    /// [`Self::capture`] or [`Self::capture_for_management`] for a host that withholds native
    /// features this call. With profile targeting withheld, an unbound call still runs in the
    /// original Default profile (the browser decides that, not the user), while a task bound to
    /// another profile fails admission with [`TargetError::ProfileWithheld`] and sends nothing:
    /// acting in a different signed-in account is worse than stopping.
    pub async fn capture_withholding(
        session: Arc<BrowserSession>,
        binding: Option<TargetBinding>,
        unbound_default_window: Option<WindowId>,
        manages_target: bool,
        withheld: crate::WithheldFeatures,
    ) -> Self {
        Self::capture_with(
            session,
            binding,
            unbound_default_window,
            !manages_target,
            withheld,
        )
        .await
    }
    /// Admission for profile management (discovery and selection). Same precedence as
    /// [`Self::capture`], but an unloaded Default is captured as it is instead of being loaded:
    /// choosing or listing profiles must never load an unrelated profile as a side effect.
    pub async fn capture_for_management(
        session: Arc<BrowserSession>,
        binding: Option<TargetBinding>,
        unbound_default_window: Option<WindowId>,
    ) -> Self {
        Self::capture_with(
            session,
            binding,
            unbound_default_window,
            false,
            crate::WithheldFeatures::none(),
        )
        .await
    }
    async fn capture_with(
        session: Arc<BrowserSession>,
        binding: Option<TargetBinding>,
        unbound_default_window: Option<WindowId>,
        load_default: bool,
        withheld: crate::WithheldFeatures,
    ) -> Self {
        let mut view = Self::unbound(session, unbound_default_window);
        view.withheld = withheld;
        if withheld.contains(NativeFeature::ProfileTargeting)
            && view
                .session
                .native()
                .implements(NativeFeature::ProfileTargeting)
            && let Some(binding) = binding
                .as_ref()
                .filter(|binding| binding.intent.directory != crate::DEFAULT_PROFILE_DIRECTORY)
        {
            view.capture = Err(TargetError::ProfileWithheld {
                name: binding.intent.name.clone(),
            });
            view.source = Some(TargetSource::Explicit);
            view.binding = Some(binding.clone());
            return view;
        }
        // Older natives cannot honor regular-profile routing (they ignore the context params),
        // so they keep the unbound path, send no getProfiles, and only disclose an explicit
        // binding saved on a newer browser. A capable browser retries it on a later capture.
        if !view
            .session
            .native()
            .implements(NativeFeature::ProfileTargeting)
        {
            view.unapplied = binding;
            return view;
        }
        // No lock or host store is retained. Rebinding later cannot change this call's context
        // or chosen placement; a failed capture still carries an explicit intent for management.
        let (binding, capture) = match binding {
            Some(binding) => {
                let capture = view
                    .capture_scope(&binding, TargetSource::Explicit)
                    .await
                    .map(Some)
                    .map_err(|err| capture_error(err, &binding.intent.browser_profile_id));
                view.source = Some(TargetSource::Explicit);
                (Some(binding), capture)
            }
            None => {
                view.source = Some(TargetSource::Default);
                match view.capture_default(load_default).await {
                    Ok(scope) => (Some(scope.binding.clone()), Ok(Some(scope))),
                    // No silent fallback to the focused window or another profile: ordinary
                    // calls fail admission, while profile management stays usable.
                    Err(err) => (None, Err(default_capture_error(err))),
                }
            }
        };
        view.capture = capture;
        view.binding = binding;
        let scope = view.scope().ok().flatten().cloned();
        let pages = view.session.pages.clone();
        let connection = view.session.connection();
        let windows = view.signal_windows.clone();
        view.signals = PageSignals::scoped(
            &view.session.page_signals,
            Arc::new(move |page| {
                let Some(scope) = &scope else {
                    return false;
                };
                connection.is_connected()
                    && connection.connection_epoch() == scope.connection_epoch
                    && windows
                        .read()
                        .ok()
                        .is_some_and(|windows| pages.admitted_cached(page, scope, &windows))
            }),
        );
        if view.scope().ok().flatten().is_some() {
            let _ = view.validate_live().await;
        }
        view
    }
    /// D5 committed-incarnation resolution for a just-created bound tab whose
    /// create reply described a preliminary `(tabId, targetId)` pair that the
    /// browser replaced before handout (D4 H1 two-stage commit). Pair-change
    /// only, by design: if the original tabId is still in the inventory this
    /// returns `None` and the pinned strict checks decide — a same-tabId
    /// target replacement stays refused (`a_bound_view_never_loads_or_adopts_
    /// a_replaced_tab`, `bound_creation_origin_rejects_replacement_…`).
    /// Otherwise the committed tab must be the unique blank tab, in matching
    /// placement (fields a listing omits fall back to the creation reply),
    /// whose tabId did not exist before this creation (`before_tabs`,
    /// captured under the creation lock, which serializes bound creations).
    /// Zero or multiple candidates refuse. A resolved incarnation is
    /// collapsed under the original page id via
    /// `restore_committed_incarnation`, retiring any +1 duplicate a listing
    /// allocated for it.
    async fn resolve_committed_creation(
        &self,
        original: &PageInfo,
        before_tabs: &BTreeSet<TabId>,
    ) -> Result<Option<PageInfo>, CoreError> {
        let listed = self.session.pages.list().await?;
        if listed.iter().any(|page| page.tab_id == original.tab_id) {
            return Ok(None);
        }
        let compatible = |page: &PageInfo| {
            (page.window_id.is_none()
                || original.window_id.is_none()
                || page.window_id == original.window_id)
                && (page.browser_profile_id.is_none()
                    || original.browser_profile_id.is_none()
                    || page.browser_profile_id == original.browser_profile_id)
                && (page.live_browser_context_id.is_none()
                    || original.live_browser_context_id.is_none()
                    || page.live_browser_context_id == original.live_browser_context_id)
                && (page.url.is_empty() || page.url == crate::pages::BLANK_URL)
                && !before_tabs.contains(&page.tab_id)
        };
        // D-v5: more than one plausible committed blank is normal. The GUI
        // browser creates the tab, then replaces its (tabId, targetId) pair,
        // and a concurrent listing can allocate the +1 duplicate while the
        // committed tab is still registering. The D7 trace shows the listing
        // rebinding the committed tab **under our own page id**
        // (`2:tab…570` for original page 2, `5:tab…574` for original page 5),
        // while a parallel sibling's committed blank appears under its own
        // page id. So: prefer the candidate already bound to this page id; a
        // lone candidate is still taken; anything else stays refused (never
        // adopt a sibling's tab).
        let candidates: Vec<&crate::pages::PageInfo> =
            listed.iter().filter(|page| compatible(page)).collect();
        let found = match candidates.len() {
            0 => return Ok(None),
            1 => candidates[0],
            _ => match candidates
                .iter()
                .find(|page| page.page_id == original.page_id)
            {
                Some(own) => *own,
                None => return Ok(None),
            },
        };
        let mut merged = found.clone();
        if merged.window_id.is_none() {
            merged.window_id = original.window_id;
        }
        if merged.browser_profile_id.is_none() {
            merged.browser_profile_id = original.browser_profile_id.clone();
        }
        if merged.live_browser_context_id.is_none() {
            merged.live_browser_context_id = original.live_browser_context_id.clone();
        }
        if merged.url.is_empty() {
            merged.url.clone_from(&original.url);
        }
        let committed = self
            .session
            .pages
            .restore_committed_incarnation(PageInfo {
                page_id: original.page_id.clone(),
                ..merged
            })
            .await?;
        Ok(Some(committed))
    }
    /// Replace the creation receipt for `committed`'s page id with the
    /// committed incarnation, under the creation's own epoch `guard`.
    /// Placement fields the committed reply omits (window/profile/context,
    /// an empty url) are merged from the existing receipt snapshot — the
    /// same fallback `resolve_committed_creation` applies from the creation
    /// reply — so the retained receipt never loses placement the creation
    /// itself proved. Callers must only pass incarnations core itself
    /// resolved during the current open (committed-incarnation resolution
    /// in `load_opened`/the group-join retry); a third-party replacement
    /// landing after handout is never passed here and keeps failing the
    /// receipt check in `with_expected_created_page`.
    fn retain_committed_incarnation(
        &self,
        committed: &PageInfo,
        guard: &crate::connection::EpochGuard,
    ) -> Result<PageInfo, CoreError> {
        let mut merged = committed.clone();
        if let Ok(receipts) = self.creation_receipts.read()
            && let Some(snapshot) = receipts.get(&committed.page_id).map(|c| c.original.clone())
        {
            if merged.window_id.is_none() {
                merged.window_id = snapshot.window_id;
            }
            if merged.browser_profile_id.is_none() {
                merged.browser_profile_id = snapshot.browser_profile_id.clone();
            }
            if merged.live_browser_context_id.is_none() {
                merged.live_browser_context_id = snapshot.live_browser_context_id.clone();
            }
            if merged.url.is_empty() {
                merged.url.clone_from(&snapshot.url);
            }
        }
        self.replace_created_page(PageCreation {
            original: merged.clone(),
            guard: guard.clone(),
        })?;
        Ok(merged)
    }
    /// The epoch guard a `load_opened` committed-incarnation retention must
    /// reuse: the creation receipt's own guard when one exists (both bound
    /// setup and unbound creation retain it before the load), else the
    /// loading access's guard, else this view's.
    fn load_committed_guard(
        &self,
        page_id: &PageId,
        access: &PageAccess,
    ) -> Option<crate::connection::EpochGuard> {
        if let Ok(receipts) = self.creation_receipts.read()
            && let Some(guard) = receipts.get(page_id).map(|c| c.guard.clone())
        {
            return Some(guard);
        }
        access
            .epoch_guard()
            .ok()
            .flatten()
            .or_else(|| self.epoch_guard().ok().flatten())
    }
    /// Best-effort receipt retention for an incarnation `load_opened`
    /// itself resolved during this open: returns the merged committed info
    /// (absent placement filled from the creation snapshot) and leaves the
    /// original `committed` untouched when no guard is available or the
    /// retention is refused, so the load's outcome never changes shape.
    fn retain_load_committed_incarnation(
        &self,
        committed: &PageInfo,
        access: &PageAccess,
    ) -> PageInfo {
        let Some(guard) = self.load_committed_guard(&committed.page_id, access) else {
            return committed.clone();
        };
        self.retain_committed_incarnation(committed, &guard)
            .unwrap_or_else(|_| committed.clone())
    }
    /// [`Self::resolve_committed_creation`] plus receipt replacement, for the
    /// group-join retry: when the browser commits a further incarnation while
    /// setup is joining the group, the preliminary receipt must be replaced by
    /// the committed one before `with_expected_created_page` can rebuild the
    /// creating view from it — the strict receipt check would otherwise refuse
    /// the very incarnation resolution just proved. The epoch guard stays the
    /// creation's own. `Ok(None)` (original tab still listed, or no unique
    /// committed candidate) leaves the existing receipt untouched.
    async fn resolve_and_retain_committed_creation(
        &self,
        creation: &PageCreation,
        before_tabs: &BTreeSet<TabId>,
    ) -> Result<Option<PageInfo>, CoreError> {
        let Some(committed) = self
            .resolve_committed_creation(&creation.original, before_tabs)
            .await?
        else {
            return Ok(None);
        };
        let retained = self.retain_committed_incarnation(&committed, &creation.guard)?;
        Ok(Some(retained))
    }
    pub fn unbound(session: Arc<BrowserSession>, unbound_default_window: Option<WindowId>) -> Self {
        Self {
            initial_epoch: session.connection().connection_epoch(),
            expected_created_page: None,
            expected_creation_epoch: None,
            creation_receipts: Arc::new(std::sync::RwLock::new(HashMap::new())),
            default_window: Arc::new(tokio::sync::Mutex::new(None)),
            default_window_created: Arc::new(std::sync::Mutex::new(None)),
            viewports: None,
            signals: session.page_signals.clone(),
            signal_windows: Arc::new(std::sync::RwLock::new(BTreeSet::new())),
            session,
            pointer: None,
            binding: None,
            unapplied: None,
            source: None,
            capture: Ok(None),
            unbound_default_window,
            withheld: crate::WithheldFeatures::none(),
        }
    }
    /// Withholds `withheld` from this view's calls on top of what the browser lacks: discovery,
    /// typed calls and raw CDP all refuse them. For views that are not captured per task (a
    /// script engine's own view); captured views take it through `capture_withholding`.
    #[must_use]
    pub fn withholding(mut self, withheld: crate::WithheldFeatures) -> Self {
        self.withheld = withheld;
        self
    }
    #[must_use]
    pub fn with_pointer(mut self, pointer: Pointer) -> Self {
        self.pointer = Some(pointer);
        self
    }
    /// Enables viewport modes for this view's calls. Without it, `set_viewport` is refused and
    /// `prepare_viewport` does nothing.
    #[must_use]
    pub fn with_viewports(mut self, viewports: Arc<crate::viewport::Viewports>) -> Self {
        self.viewports = Some(viewports);
        self
    }
    #[must_use]
    pub fn offers_viewport(&self) -> bool {
        self.viewports.is_some()
    }
    pub async fn set_viewport(
        &self,
        page: PageId,
        request: crate::viewport::ViewportRequest,
        cancel: &tokio_util::sync::CancellationToken,
    ) -> Result<crate::viewport::ViewportReport, CoreError> {
        match &self.viewports {
            Some(viewports) => viewports.set(self, page, request, cancel).await,
            None => Err(CoreError::Message(
                "setViewport is only available on a hosted BrowserOS neo server".to_string(),
            )),
        }
    }
    /// The request this tab's fixed viewport mode was set with, exactly as given, whether or
    /// not its current page session has it applied yet. `None` while the tab is in the default
    /// mode, and on a view without `Viewports`. Setting it again restores the same mode, which
    /// is how a takeover's fit puts back the agent's own emulation when it releases the tab.
    #[must_use]
    pub fn current_viewport(&self, page: &PageId) -> Option<crate::viewport::ViewportRequest> {
        self.viewports.as_ref()?.current(page)
    }
    /// The script's configured viewport, independent of a temporary owner fit. It stays
    /// with the tab across runs; a tab with no Playwright override returns `None`.
    #[must_use]
    pub fn playwright_viewport(&self, page: &PageId) -> Option<crate::viewport::Size> {
        self.viewports.as_ref()?.playwright_size(page)
    }
    /// Admits and locks a Playwright resize without sending it. The caller checks permission
    /// after this await, then immediately applies the change. Fits keep their measured path.
    pub async fn prepare_playwright_viewport(
        &self,
        page: PageId,
        request: crate::viewport::ViewportRequest,
    ) -> Result<crate::viewport::ViewportChange, CoreError> {
        match &self.viewports {
            Some(viewports) => viewports.prepare_change(self, page, request).await,
            None => Err(CoreError::Message(
                "setViewport is only available on a hosted BrowserOS neo server".to_owned(),
            )),
        }
    }
    /// Holds the page without changing anything, for work outside a page operation that must
    /// not overlap viewport changes, such as a background screenshot: a capture
    /// rewrites the page's emulation until it finishes.
    pub async fn hold_viewport(&self, page: PageId) -> crate::viewport::ViewportLease {
        match &self.viewports {
            Some(viewports) => viewports.hold(self, page).await,
            None => crate::viewport::ViewportLease::default(),
        }
    }
    /// A caller's raw `method` can replace what a fixed viewport set on its page session. The
    /// guard, dropped when the call ends however it ends, makes that tab's next operation put
    /// its mode back.
    async fn viewport_reapply(
        &self,
        method: &str,
        page: Option<PageId>,
        session: Option<&SessionId>,
    ) -> Option<crate::viewport::Reapply> {
        let viewports = self.viewports.as_ref()?;
        if !crate::viewport::overrides(method) {
            return None;
        }
        let page = match page {
            Some(page) => page,
            None => self.session.pages.page_for_session(session?).await?.page_id,
        };
        Some(viewports.reapply(page))
    }
    /// Puts back a fixed viewport the page lost before a page operation; never touches the
    /// window. Hold the lease until the operation, including its readback, is done.
    pub async fn prepare_viewport(
        &self,
        page: PageId,
    ) -> Result<crate::viewport::ViewportLease, CoreError> {
        match &self.viewports {
            Some(viewports) => viewports.prepare(self, page).await,
            None => Ok(crate::viewport::ViewportLease::default()),
        }
    }
    pub fn binding(&self) -> Option<&TargetBinding> {
        self.binding.as_ref()
    }
    pub fn scope(&self) -> Result<Option<&CapturedScope>, TargetError> {
        self.capture
            .as_ref()
            .map(Option::as_ref)
            .map_err(Clone::clone)
    }
    pub fn admission_error(&self) -> Option<&TargetError> {
        self.capture.as_ref().err()
    }
    /// The saved binding capture left unapplied on a native without profile targeting.
    pub fn unapplied_binding(&self) -> Option<&TargetBinding> {
        self.unapplied.as_ref()
    }
    /// Explicit binding or the implicit default; None for unbound views. With the default,
    /// `binding()` is the effective (unsaved) binding, so every scoped reader treats it alike.
    #[must_use]
    pub fn target_source(&self) -> Option<TargetSource> {
        self.source
    }
    /// The browser's capabilities as this call sees them: what it implements, less what the
    /// host withholds.
    #[must_use]
    pub fn native(&self) -> NativeCapabilities {
        self.session.native().withholding(self.withheld)
    }
    #[must_use]
    pub fn supports(&self, feature: NativeFeature) -> bool {
        self.native().supports(feature)
    }
    pub fn require(&self, feature: NativeFeature) -> Result<(), CoreError> {
        self.native().require(feature)
    }

    /// Derive before spawning creation follow-up work, then carry this same view through every
    /// awaited helper and MCP dispatch. PageId/native tab/window IDs can survive target reuse;
    /// a creation receipt validates even a snapshot read after ownership/response awaits.
    /// Preserving that original incarnation guards title/expansion writes as well as final add.
    /// For ordinary unbound calls, a native creation receipt also retains its creation epoch.
    pub fn with_expected_created_page(&self, created: &PageInfo) -> Result<Self, CoreError> {
        if created.window_id.is_none() {
            return Err(TargetError::PageOutOfScope(created.page_id.clone()).into());
        }
        if let Some(scope) = self.scope()? {
            scope.context()?;
            self.check_epoch(scope)?;
            // Placement absent is not placement different: a supplied page
            // whose listing omitted profile/context sidecars still matches
            // this scope; one carrying a different profile/context does not.
            if !created
                .browser_profile_id
                .as_ref()
                .is_none_or(|profile| profile == &scope.profile.browser_profile_id)
                || !created
                    .live_browser_context_id
                    .as_ref()
                    .is_none_or(|context| Some(context) == scope.context_id.as_ref())
                || scope
                    .pin()
                    .is_some_and(|pin| created.window_id != Some(pin))
            {
                return Err(TargetError::PageOutOfScope(created.page_id.clone()).into());
            }
        }
        let receipt = self
            .creation_receipts
            .read()
            .map_err(|_| CoreError::Message("creation receipt lock poisoned".into()))?
            .get(&created.page_id)
            .cloned();
        if let Some(original) = &receipt
            && !original.original.placement_compatible(created)
        {
            return Err(TargetError::PageTargetChanged(original.original.page_id.clone()).into());
        }
        if let Some(expected) = &self.expected_created_page
            && !expected.placement_compatible(created)
        {
            return Err(TargetError::PageTargetChanged(expected.page_id.clone()).into());
        }
        let mut derived = self.clone();
        if let Some(receipt) = receipt {
            derived.expected_created_page = Some(receipt.original);
            derived.expected_creation_epoch = Some(receipt.guard.expected);
        } else {
            derived.expected_created_page = Some(created.clone());
        }
        if let Some(guard) = derived.epoch_guard()? {
            guard.check(derived.session.connection().as_ref())?;
        }
        Ok(derived)
    }

    /// Publish native creation authority before returning to the host. Bound creation records
    /// it before readiness; unbound readiness retains the same private authority in PageManager.
    /// Later reads may refresh presentation fields, but cannot replace this target or epoch.
    fn retain_created_page(&self, creation: PageCreation) -> Result<(), CoreError> {
        let mut receipts = self
            .creation_receipts
            .write()
            .map_err(|_| CoreError::Message("creation receipt lock poisoned".into()))?;
        creation.guard.check(self.session.connection().as_ref())?;
        if let Some(original) = receipts.get(&creation.original.page_id) {
            if !original.original.same_incarnation(&creation.original)
                || original.guard.expected != creation.guard.expected
            {
                return Err(
                    TargetError::PageTargetChanged(original.original.page_id.clone()).into(),
                );
            }
        } else {
            receipts.insert(creation.original.page_id.clone(), creation);
        }
        Ok(())
    }

    /// Pins a page's new committed incarnation into the receipt map, replacing the
    /// preliminary one.
    ///
    /// Unlike [`Self::retain_created_page`] this does not refuse a different incarnation:
    /// the caller has already resolved the replacement, and the receipt must follow it.
    /// The epoch guard is checked *before* the swap and the map is left untouched when
    /// that check fails — a removed-then-refused receipt (the old remove + insert) lost
    /// the pin and left the next strict retention unable to recognise the committed tab.
    fn replace_created_page(&self, creation: PageCreation) -> Result<(), CoreError> {
        let mut receipts = self
            .creation_receipts
            .write()
            .map_err(|_| CoreError::Message("creation receipt lock poisoned".into()))?;
        creation.guard.check(self.session.connection().as_ref())?;
        receipts.insert(creation.original.page_id.clone(), creation);
        Ok(())
    }

    pub(super) fn epoch_guard(&self) -> Result<Option<crate::connection::EpochGuard>, CoreError> {
        if let Some(scope) = self.scope()? {
            return Ok(Some(crate::connection::EpochGuard {
                expected: scope.connection_epoch,
                invalidated: scope.gone(),
            }));
        }
        Ok(self
            .expected_created_page
            .as_ref()
            .map(|page| crate::connection::EpochGuard {
                expected: self.expected_creation_epoch.unwrap_or(self.initial_epoch),
                invalidated: TargetError::PageTargetChanged(page.page_id.clone()),
            }))
    }

    /// Every page the registry knows, as of its last reconciliation.
    pub(crate) async fn known_page_ids(&self) -> BTreeSet<PageId> {
        self.session.pages.known_page_ids().await
    }
    /// Policy-free native discovery/cleanup still uses the capture's atomic transport guard.
    /// Callers own routing admission; using this helper does not authorize a new root method.
    pub(crate) async fn send_at_capture(
        &self,
        method: &str,
        params: Value,
        session: Option<&SessionId>,
    ) -> Result<Value, CoreError> {
        let endpoint = match session {
            Some(session) => {
                crate::ProtocolSession::for_session(self.session.connection(), session.clone())
            }
            None => crate::ProtocolSession::root(self.session.connection()),
        };
        endpoint
            .with_epoch_guard(self.epoch_guard()?)
            .send_value(method, params)
            .await
    }

    async fn validate_expected_created_page(&self) -> Result<(), CoreError> {
        let Some(expected) = &self.expected_created_page else {
            return Ok(());
        };
        let fresh = self
            .session
            .pages
            .refresh_with_epoch(expected.page_id.clone(), self.epoch_guard()?)
            .await?
            .ok_or_else(|| TargetError::PageTargetChanged(expected.page_id.clone()))?;
        // Tab identity plus placement compatibility: a fresh reply that
        // omits window/profile/context still describes the created tab
        // (placement absent is not placement different), while a
        // present-but-different window/profile/context — or a different
        // tab/target, even if the tabId or pageId survived — is a
        // replacement (pinned by created_page_constraint_*). Pair-swap
        // recovery lives in the group-join retry loop and `load_opened`
        // via resolve_committed_creation, not here.
        if !expected.placement_compatible(&fresh) {
            return Err(TargetError::PageTargetChanged(expected.page_id.clone()).into());
        }
        Ok(())
    }

    /// Every profile management path (load, resolve, status) reads the catalog here first,
    /// so this is where an unsupported native is refused before `Browser.getProfiles`.
    pub async fn list_profiles(&self) -> Result<Vec<BrowserProfileInfo>, CoreError> {
        self.require(NativeFeature::ProfileTargeting)?;
        #[derive(Deserialize)]
        struct Reply {
            profiles: Vec<BrowserProfileInfo>,
        }
        let value = self
            .session
            .cdp("Browser.getProfiles", json!({}), None)
            .await
            .map_err(native_missing)?;
        Ok(decode::<Reply>(value)?.profiles)
    }
    pub async fn load_profile(
        &self,
        id: &BrowserProfileId,
    ) -> Result<LoadProfileOutcome, CoreError> {
        // Management deliberately ignores the view's capture. A stale view must be recoverable,
        // but loading it does not refresh that already admitted execution into a new context.
        crate::resolve_profile(
            &self.list_profiles().await?,
            &ProfileSelector::Id(id.clone()),
        )?;
        let value = self
            .session
            .cdp(
                "Browser.loadProfile",
                json!({"browserProfileId":id.as_str()}),
                None,
            )
            .await
            .map_err(|err| TargetError::ProfileLoadFailed(err.to_string()))?;
        let outcome: LoadProfileOutcome = decode(value)?;
        if outcome.profile.browser_profile_id != *id
            || !outcome.profile.loaded
            || outcome.profile.browser_context_id.is_none()
        {
            return Err(TargetError::ProfileLoadFailed(
                "native returned an inconsistent loaded profile".into(),
            )
            .into());
        }
        Ok(outcome)
    }
    async fn read_windows(&self) -> Result<Vec<NativeWindow>, CoreError> {
        self.read_windows_with_epoch(None).await
    }

    async fn read_windows_with_epoch(
        &self,
        guard: Option<crate::connection::EpochGuard>,
    ) -> Result<Vec<NativeWindow>, CoreError> {
        let value = crate::ProtocolSession::root(self.session.connection())
            .with_epoch_guard(guard)
            .send_value("Browser.getWindows", json!({}))
            .await?;
        value["windows"]
            .as_array()
            .ok_or_else(|| CoreError::Message("missing native windows".into()))?
            .iter()
            .map(|raw| {
                Ok(NativeWindow {
                    info: decode(raw.clone())?,
                    meta: decode(raw.clone())?,
                    raw: raw.clone(),
                })
            })
            .collect()
    }
    pub async fn resolve_intent(
        &self,
        selector: &ProfileSelector,
        window: Option<WindowSelection>,
    ) -> Result<TargetIntent, CoreError> {
        let profile = crate::resolve_profile(&self.list_profiles().await?, selector)?;
        if let Some(selection) = window {
            let windows = self.read_windows().await?;
            let native = windows
                .iter()
                .find(|window| window.info.window_id == selection.id().0)
                .ok_or(TargetError::WindowIneligible(selection.id()))?;
            if native.raw["windowType"] != "normal"
                || native.meta.browser_profile_id.is_none()
                || native.meta.live_browser_context_id.is_none()
            {
                return Err(TargetError::WindowIneligible(selection.id()).into());
            }
            if !eligible(native, &profile) {
                return Err(TargetError::WindowOutOfScope(selection.id()).into());
            }
        }
        Ok(TargetIntent {
            browser_profile_id: profile.browser_profile_id,
            directory: profile.directory,
            name: profile.name,
            window,
        })
    }
    pub async fn intent_for_window(
        &self,
        window: WindowSelection,
    ) -> Result<TargetIntent, CoreError> {
        // Older natives' windows lack the identity sidecar; refuse as unsupported rather
        // than reporting every window as ineligible.
        self.require(NativeFeature::ProfileTargeting)?;
        let windows = self.read_windows().await?;
        let native = windows
            .iter()
            .find(|native| native.info.window_id == window.id().0)
            .ok_or(TargetError::WindowIneligible(window.id()))?;
        if native.raw["windowType"] != "normal" || native.meta.live_browser_context_id.is_none() {
            return Err(TargetError::WindowIneligible(window.id()).into());
        }
        let id = native
            .meta
            .browser_profile_id
            .clone()
            .ok_or(TargetError::WindowIneligible(window.id()))?;
        self.resolve_intent(&ProfileSelector::Id(id), Some(window))
            .await
    }
    async fn read_catalog(
        &self,
        guard: &crate::connection::EpochGuard,
    ) -> Result<Vec<BrowserProfileInfo>, CoreError> {
        let catalog = crate::ProtocolSession::root(self.session.connection())
            .with_epoch_guard(Some(guard.clone()))
            .send_value("Browser.getProfiles", json!({}))
            .await
            .map_err(native_missing)?;
        decode(catalog["profiles"].clone())
    }
    async fn capture_scope(
        &self,
        binding: &TargetBinding,
        source: TargetSource,
    ) -> Result<CapturedScope, CoreError> {
        let epoch = self.session.connection().connection_epoch();
        let guard = crate::connection::EpochGuard {
            expected: epoch,
            invalidated: TargetError::ProfileGone(binding.intent.browser_profile_id.clone()),
        };
        let catalog = self.read_catalog(&guard).await?;
        self.scope_in_catalog(catalog, binding, source, guard).await
    }
    /// Resolves the original Default profile afresh for this call. Its handles are process
    /// lifetime, so they are never saved: each capture reads the live catalog, loads Default if
    /// needed and allowed (an existing profile only; loading opens no window), and then
    /// captures it like an explicit binding, including placement and the epoch guard.
    async fn capture_default(&self, load: bool) -> Result<CapturedScope, CoreError> {
        let epoch = self.session.connection().connection_epoch();
        let guard = crate::connection::EpochGuard {
            expected: epoch,
            invalidated: TargetError::DefaultProfileUnavailable(
                "the browser connection changed while resolving the Default profile".into(),
            ),
        };
        let mut catalog = self.read_catalog(&guard).await?;
        let choice_withheld = self.withheld.contains(NativeFeature::ProfileTargeting);
        let profile = unbound_profile(&catalog, choice_withheld)
            .cloned()
            .ok_or_else(|| {
                TargetError::DefaultProfileUnavailable(unbound_profile_missing(&catalog))
            })?;
        if load && (!profile.loaded || profile.browser_context_id.is_none()) {
            // A concurrent capture may load it too; the native joins that load. Cancellation
            // can leave the load running, which only leaves Default loaded for the next call.
            crate::ProtocolSession::root(self.session.connection())
                .with_epoch_guard(Some(guard.clone()))
                .send_value(
                    "Browser.loadProfile",
                    json!({"browserProfileId": profile.browser_profile_id.as_str()}),
                )
                .await
                .map_err(|err| {
                    TargetError::DefaultProfileUnavailable(format!(
                        "loading the Default profile failed: {err}"
                    ))
                })?;
            catalog = self.read_catalog(&guard).await?;
        }
        // The effective binding uses this capture's live handle. Revision 0 never collides with
        // a saved override, whose revisions start at 1; nothing writes it to the host store.
        let binding = TargetBinding {
            intent: TargetIntent {
                browser_profile_id: profile.browser_profile_id,
                directory: profile.directory,
                name: profile.name,
                window: None,
            },
            revision: 0,
        };
        self.scope_in_catalog(catalog, &binding, TargetSource::Default, guard)
            .await
    }
    async fn scope_in_catalog(
        &self,
        catalog: Vec<BrowserProfileInfo>,
        binding: &TargetBinding,
        source: TargetSource,
        guard: crate::connection::EpochGuard,
    ) -> Result<CapturedScope, CoreError> {
        let epoch = guard.expected;
        let profile = catalog
            .into_iter()
            .find(|profile| {
                profile.browser_profile_id == binding.intent.browser_profile_id
                    && profile.directory == binding.intent.directory
            })
            .ok_or_else(|| TargetError::ProfileGone(binding.intent.browser_profile_id.clone()))?;
        let windows = self.read_windows_with_epoch(Some(guard)).await?;
        let eligible = windows
            .iter()
            .filter(|window| eligible(window, &profile))
            .collect::<Vec<_>>();
        let selected = match binding.intent.window {
            Some(WindowSelection::Pinned { window_id }) => Some(
                eligible
                    .iter()
                    .find(|window| window.info.window_id == window_id.0)
                    .ok_or(TargetError::PinnedWindowClosed(window_id))?
                    .info
                    .window_id,
            ),
            Some(WindowSelection::Working { window_id }) => eligible
                .iter()
                .find(|window| window.info.window_id == window_id.0)
                .map(|window| window.info.window_id),
            None => None,
        };
        let placement_window = selected
            .or_else(|| {
                eligible
                    .iter()
                    .find(|window| window.info.is_active)
                    .map(|window| window.info.window_id)
            })
            .or_else(|| eligible.iter().map(|window| window.info.window_id).max())
            .map(WindowId);
        if epoch != self.session.connection().connection_epoch() || !self.session.is_connected() {
            return Err(TargetError::ProfileGone(binding.intent.browser_profile_id.clone()).into());
        }
        Ok(CapturedScope {
            binding: binding.clone(),
            context_id: profile.browser_context_id.clone(),
            profile,
            placement_window,
            connection_epoch: epoch,
            source,
        })
    }
    pub async fn status(&self, binding: &TargetBinding) -> TargetStatus {
        let profile = match self.list_profiles().await {
            Ok(profiles) => profiles.into_iter().find(|profile| {
                profile.browser_profile_id == binding.intent.browser_profile_id
                    && profile.directory == binding.intent.directory
            }),
            Err(err) => {
                return TargetStatus {
                    profile: None,
                    windows: Vec::new(),
                    placement_window_id: None,
                    error: Some(err.to_string()),
                };
            }
        };
        let windows = match (&profile, self.read_windows().await) {
            (Some(profile), Ok(windows)) => windows
                .into_iter()
                .filter(|window| eligible(window, profile))
                .map(|window| WindowId(window.info.window_id))
                .collect(),
            (_, Err(err)) => {
                return TargetStatus {
                    profile,
                    windows: Vec::new(),
                    placement_window_id: None,
                    error: Some(err.to_string()),
                };
            }
            _ => Vec::new(),
        };
        match self.capture_scope(binding, TargetSource::Explicit).await {
            Ok(scope) => TargetStatus {
                profile,
                windows,
                placement_window_id: scope.placement_window,
                error: None,
            },
            Err(err) => TargetStatus {
                profile,
                windows,
                placement_window_id: None,
                error: Some(err.to_string()),
            },
        }
    }
    async fn validate_live(&self) -> Result<Option<LiveScope>, CoreError> {
        let Some(scope) = self.scope()? else {
            self.validate_expected_created_page().await?;
            return Ok(None);
        };
        if let Ok(mut windows) = self.signal_windows.write() {
            windows.clear();
        }
        self.check_epoch(scope)?;
        let catalog = self
            .send_at_capture("Browser.getProfiles", json!({}), None)
            .await
            .map_err(native_missing)?;
        let current = decode::<Vec<BrowserProfileInfo>>(catalog["profiles"].clone())?
            .into_iter()
            .find(|profile| {
                profile.browser_profile_id == scope.profile.browser_profile_id
                    && profile.directory == scope.binding.intent.directory
            })
            .ok_or_else(|| scope.gone())?;
        // Catalog discovery is an async handoff. A restart invalidates the saved identity
        // even when its returned handle/directory happen to match an unloaded capture.
        self.check_epoch(scope)?;
        // Live identity is never refreshed in place. Even a successful load in this run requires
        // a fresh call to capture the new context; old sessions cannot start using it silently.
        if current.browser_context_id != scope.context_id || current.loaded != scope.profile.loaded
        {
            // Loading does not remove the saved profile: this call still lacks a captured
            // live context. Preserve that recovery error instead of misclassifying it as gone.
            let error = if !scope.profile.loaded && scope.context_id.is_none() {
                TargetError::ProfileNotLoaded(scope.profile.browser_profile_id.clone())
            } else {
                scope.gone()
            };
            return Err(error.into());
        }
        let windows = self.read_windows_with_epoch(self.epoch_guard()?).await?;
        if let Some(pin) = scope.pin()
            && !windows
                .iter()
                .any(|window| window.info.window_id == pin.0 && scope.window_matches(window))
        {
            return Err(TargetError::PinnedWindowClosed(pin).into());
        }
        self.check_epoch(scope)?;
        self.validate_expected_created_page().await?;
        if let Ok(mut signal_windows) = self.signal_windows.write() {
            *signal_windows = windows
                .iter()
                .filter(|window| scope.window_matches(window))
                .map(|window| WindowId(window.info.window_id))
                .collect();
        }
        Ok(Some(LiveScope {
            scope: scope.clone(),
            windows,
        }))
    }
    fn check_epoch(&self, scope: &CapturedScope) -> Result<(), CoreError> {
        if !self.session.is_connected()
            || self.session.connection().connection_epoch() != scope.connection_epoch
        {
            return Err(scope.gone().into());
        }
        Ok(())
    }
    async fn validate_window(&self, id: WindowId) -> Result<(), CoreError> {
        if let Some(live) = self.validate_live().await? {
            live.scope.context()?;
            if !live
                .windows
                .iter()
                .any(|window| window.info.window_id == id.0 && live.scope.window_matches(window))
            {
                return Err(TargetError::WindowOutOfScope(id).into());
            }
        }
        Ok(())
    }
    pub async fn list_pages(&self) -> Result<PageListing, CoreError> {
        self.scope()?;
        // Reconciliation owns detachment and tab ownership. It must see every profile before
        // projection, otherwise listing one profile would erase the others from shared state.
        let all = self
            .session
            .pages
            .list_with_epoch(self.epoch_guard()?)
            .await?;
        let live_page_ids = all.iter().map(|page| page.page_id.clone()).collect();
        // The count reports how much of the caller's OWN inventory the projection withholds:
        // pages of this profile/context in an eligible window the pin excludes. The raw
        // inventory is browser-wide (reconciliation must see every profile), so subtracting
        // the projected pages from it counted other profiles' and other tasks' tabs and
        // disclosed their totals to this caller.
        let (hidden, pages) = match self.validate_live().await? {
            Some(live) => {
                let hidden = all
                    .iter()
                    .filter(|page| live.scope.hidden_in_other_windows(page, &live.windows))
                    .count();
                let pages = all
                    .into_iter()
                    .filter(|page| live.scope.page_matches(page, &live.windows))
                    .collect();
                (hidden, pages)
            }
            // Unbound routing has no scope to leak across, and hides nothing from view.
            None => (0, all),
        };
        Ok(PageListing {
            hidden,
            pages,
            live_page_ids,
        })
    }
    pub async fn refresh_page(&self, page: PageId) -> Result<Option<PageInfo>, CoreError> {
        self.scope()?;
        let fresh = self
            .session
            .pages
            .refresh_with_epoch(page, self.epoch_guard()?)
            .await?;
        if let Some(live) = self.validate_live().await? {
            live.scope.context()?;
            if let Some(page) = &fresh {
                live.scope.admit_page(page, &live.windows)?;
            }
        }
        Ok(fresh)
    }
    pub async fn page(&self, page: PageId) -> Result<PageInfo, CoreError> {
        self.refresh_page(page.clone())
            .await?
            .ok_or(CoreError::UnknownPage(page))
    }
    async fn page_access(&self, page: PageId) -> Result<Option<Arc<PageAccess>>, CoreError> {
        if self.epoch_guard()?.is_none() {
            return Ok(None);
        }
        let fresh = self.page(page).await?;
        Ok(Some(Arc::new(PageAccess::new(self.clone(), fresh))))
    }
    pub async fn page_session(&self, page: PageId) -> Result<PageSession, CoreError> {
        match self.page_access(page.clone()).await? {
            Some(access) => access.session().await,
            None => self.session.pages.get_session(page).await,
        }
    }
    /// Acquires a session after this view's policy and a caller's native-incarnation check.
    /// The additional check brackets attachment; returned sessions retain this view's existing
    /// protocol guards. The callback is borrowed only for acquisition, not retained for sends.
    pub async fn page_session_admitted(
        &self,
        page: PageId,
        additional: &dyn PageAdmission,
    ) -> Result<PageSession, CoreError> {
        match self.page_access(page.clone()).await? {
            Some(access) => access.session_admitted(Some(additional)).await,
            None => {
                self.session
                    .pages
                    .get_session_admitted(page, additional)
                    .await
            }
        }
    }
    /// Repairs an interrupted viewport before an SDK operation uses its admitted session.
    /// This configures no new request. Call before taking a viewport lease; legacy callers
    /// that already hold one continue using `prepare_viewport`'s existing repair path.
    pub async fn repair_viewport(
        &self,
        page: &PageId,
        session: &PageSession,
    ) -> Result<(), CoreError> {
        if let Some(viewports) = &self.viewports
            && self.signals().pending_dialog(page).is_none()
        {
            viewports.repair_pending(self, page, session).await?;
        }
        Ok(())
    }
    /// A frame endpoint admitted through this page capability, including same-process children.
    pub async fn frame_session(
        &self,
        page: PageId,
        frame: crate::FrameId,
    ) -> Result<crate::ProtocolSession, CoreError> {
        let access = Arc::new(PageAccess::new(
            self.clone(),
            self.page(page.clone()).await?,
        ));
        let root = access.session().await?.session;
        let tree = root.send_value("Page.getFrameTree", json!({})).await?;
        if tree["frameTree"]["frame"]["id"] == frame.as_str() {
            return Ok(root);
        }
        fn children(node: &Value, frames: &mut Vec<crate::FrameId>) {
            if matches!(
                node["nodeName"].as_str(),
                Some("IFRAME" | "FRAME" | "OBJECT" | "EMBED" | "FENCEDFRAME")
            ) && let Some(id) = node["frameId"].as_str()
            {
                frames.push(crate::FrameId(id.to_owned()));
            }
            for key in ["children", "shadowRoots"] {
                for child in node[key].as_array().into_iter().flatten() {
                    children(child, frames);
                }
            }
            if let Some(document) = node.get("contentDocument") {
                children(document, frames);
            }
        }
        let mut pending = vec![root];
        let mut visited = BTreeSet::new();
        while let Some(parent) = pending.pop() {
            if !visited.insert(parent.session_id().cloned()) {
                continue;
            }
            // Page.getFrameTree omits remote children. Piercing DOM includes their owners,
            // including those under closed shadow roots, without granting a foreign target.
            let document = parent
                .send_value("DOM.getDocument", json!({"depth":-1,"pierce":true}))
                .await?;
            let mut frames = Vec::new();
            children(&document["root"], &mut frames);
            for child in frames {
                let owner = parent
                    .send_value("DOM.getFrameOwner", json!({"frameId":child.as_str()}))
                    .await?;
                let backend = owner["backendNodeId"]
                    .as_i64()
                    .ok_or_else(|| CoreError::Message("Frame owner has no backend node".into()))?;
                let described = parent
                    .send_value(
                        "DOM.describeNode",
                        json!({"backendNodeId":backend,"depth":1}),
                    )
                    .await?;
                let cross_process = described["node"].get("contentDocument").is_none();
                let target = self
                    .session
                    .frames()
                    .resolve_frame_target_with_epoch(
                        page.clone(),
                        Some(child.clone()),
                        Some(&parent),
                        cross_process,
                        access.epoch_guard()?,
                    )
                    .await?;
                let session = access
                    .frame_capability(target.session, child.clone(), parent.clone(), backend)
                    .await?;
                if child == frame {
                    return Ok(session);
                }
                if cross_process && !session.same_session(&parent) {
                    pending.push(session);
                }
            }
        }
        Err(CoreError::Message(format!(
            "Frame {} is no longer part of page {page:?}",
            frame.as_str()
        )))
    }
    pub async fn observe(&self, page: PageId) -> Result<Arc<Observer>, CoreError> {
        let access = self.page_access(page.clone()).await?;
        let observer = self.session.observe(page).await;
        Ok(match access {
            Some(access) => Arc::new(observer.with_access(access)),
            None => observer,
        })
    }
    /// The factor core multiplies pointer coordinates by before it dispatches them on `page`'s
    /// root session. A zoomed mobile preview takes them in its scaled on-screen space, so the
    /// factor is its zoom divided by 100. Every other page, and every view without viewport
    /// modes, uses 1.0. OOPIF sessions take their own coordinates unscaled. Callers that send
    /// `Input.dispatchMouseEvent` themselves apply it so their input lands where core's would.
    /// It reads cached state and does not admit the page.
    #[must_use]
    pub fn pointer_scale(&self, page: &PageId) -> f64 {
        self.viewports
            .as_ref()
            .map_or(1.0, |viewports| viewports.pointer_scale(page))
    }
    pub async fn input(&self, page: PageId) -> Result<Input, CoreError> {
        let access = self.page_access(page.clone()).await?;
        let observer = self.session.observe(page.clone()).await;
        let scale = self.pointer_scale(&page);
        let input = match access {
            Some(access) => Input::new(
                Arc::new(observer.with_access(access.clone())),
                self.session.pages.clone(),
                page,
            )
            .with_access(access),
            None => Input::new(observer, self.session.pages.clone(), page),
        };
        Ok(input.with_pointer(self.pointer).with_pointer_scale(scale))
    }
    pub async fn nav(&self, page: PageId) -> Result<Navigation, CoreError> {
        let access = self.page_access(page.clone()).await?;
        let nav = self.session.nav(page);
        Ok(match access {
            Some(access) => nav.with_access(access),
            None => nav,
        })
    }
    /// Captures under this view's target admission and checks freshness before returning pixels.
    pub async fn screenshot(
        &self,
        page: PageId,
        o: ScreenshotCaptureOptions,
    ) -> Result<ScreenshotCaptureResult, CoreError> {
        if self.epoch_guard()?.is_none() {
            let session = self.session.pages.get_session(page.clone()).await?;
            let observer = self.session.observe(page).await;
            return crate::screenshot::capture_screenshot_with_annotations(
                session.session,
                observer,
                o,
            )
            .await;
        }
        let access = self
            .page_access(page.clone())
            .await?
            .ok_or_else(|| cdp_policy::unsupported("Page.captureScreenshot"))?;
        let session = access.session().await?;
        let observer = Arc::new(self.session.observe(page).await.with_access(access.clone()));
        let capture =
            crate::screenshot::capture_screenshot_with_annotations(session.session, observer, o)
                .await?;
        access.fresh().await?;
        Ok(capture)
    }

    /// Captures caller-normalized `Page.captureScreenshot` parameters, retaining the view's
    /// native target/profile admission and freshness checks. The SDK uses this when Playwright
    /// geometry differs from core's viewport/full-page presets; both paths share the capture
    /// queue and pointer hiding.
    pub async fn screenshot_cdp(&self, page: PageId, params: Value) -> Result<String, CoreError> {
        self.screenshot_cdp_with_background(page, params, ScreenshotBackground::Default)
            .await
    }

    /// A normalized capture with a temporary background. Core holds its shared capture lock
    /// through set, capture and reset, so concurrent audit/desktop images cannot see it.
    pub async fn screenshot_cdp_with_background(
        &self,
        page: PageId,
        params: Value,
        background: ScreenshotBackground,
    ) -> Result<String, CoreError> {
        let capture = self.begin_screenshot(page, background).await?;
        let data = capture.capture(params).await;
        capture.finish().await;
        data
    }

    /// Begin one admitted capture sequence. The returned lease shares audit/desktop capture
    /// serialization and can capture multiple PNG tiles without releasing temporary state.
    pub async fn begin_screenshot(
        &self,
        page: PageId,
        background: ScreenshotBackground,
    ) -> Result<crate::screenshot::ScreenshotCapture, CoreError> {
        if self.epoch_guard()?.is_none() {
            let session = self.session.pages.get_session(page).await?;
            return crate::screenshot::ScreenshotCapture::acquire(
                session.session,
                None,
                background,
            )
            .await;
        }
        let access = self
            .page_access(page)
            .await?
            .ok_or_else(|| cdp_policy::unsupported("Page.captureScreenshot"))?;
        let session = access.session().await?;
        crate::screenshot::ScreenshotCapture::acquire(session.session, Some(access), background)
            .await
    }

    pub async fn active_page(&self) -> Result<Option<PageInfo>, CoreError> {
        let Some(scope) = self.scope()? else {
            if self.expected_created_page.is_some() {
                let result = self.cdp("Browser.getActiveTab", json!({}), None).await?;
                let target = result["tab"]["targetId"].as_str();
                return Ok(self
                    .list_pages()
                    .await?
                    .pages
                    .into_iter()
                    .find(|page| Some(page.target_id.as_str()) == target));
            }
            return self.session.pages.get_active().await;
        };
        scope.context()?;
        let window = scope.placement_window.ok_or_else(|| {
            TargetError::NoProfileWindow(scope.profile.browser_profile_id.clone())
        })?;
        let result = self
            .cdp("Browser.getActiveTab", json!({"windowId":window.0}), None)
            .await?;
        let Some(target) = result["tab"]["targetId"].as_str() else {
            return Ok(None);
        };
        Ok(self
            .list_pages()
            .await?
            .pages
            .into_iter()
            .find(|page| page.target_id.as_str() == target))
    }
    /// Opens a tab on `url`. A URL that fails to load still leaves the tab open; use
    /// [`Self::open_page`] to learn how the load went.
    pub async fn new_page(&self, url: &str, opts: NewPageOptions) -> Result<PageInfo, CoreError> {
        Ok(self.open_page(url, opts).await?.page)
    }

    /// Opens a tab on about:blank, then navigates it to `url` the way `goto` does, as
    /// Playwright's `newPage` and `goto`.
    ///
    /// Creating the tab at `url` hid how the load went: `Browser.createTab` answers before the
    /// page commits, so a creation had to wait out a placeholder about:blank, and a URL that
    /// failed showed Chrome's error page as if it had loaded. Navigating the open tab reports
    /// the failure, a download or the HTTP status in [`OpenedPage::load`]. Creation has
    /// succeeded once the tab exists, so whatever happens while it loads, the tab being
    /// replaced or closed included, is reported there rather than as an error.
    pub async fn open_page(
        &self,
        url: &str,
        mut opts: NewPageOptions,
    ) -> Result<OpenedPage, CoreError> {
        // An explicit context asks createTab for profile routing, the same gated behavior the
        // raw guard refuses; older natives would ignore it and open in the last-active window.
        if opts.browser_context_id.is_some() {
            self.require(NativeFeature::ProfileTargeting)?;
        }
        let Some(scope) = self.scope()? else {
            if self.expected_created_page.is_some() {
                return Err(cdp_policy::unsupported("Browser.createTab"));
            }
            opts.window_id = opts.window_id.or(self.unbound_default_window);
            // The open-gate permit for this logical open is acquired inside
            // `new_page_info`; do not pre-acquire here (double acquisition
            // self-deadlocks at cap 1 — see `open_gate`'s lock-order contract).
            let (creation, fresh) = self.session.pages.new_page_info(opts).await?;
            let original = creation.original.clone();
            // The tab exists but no caller has it yet: a failure to retain or
            // derive the creation view closes it again (agent34, Issue 12).
            let creating_view = match self
                .retain_created_page(creation.clone())
                .and_then(|()| self.with_expected_created_page(&original))
            {
                Ok(view) => view,
                Err(err) => {
                    self.session.pages.close_created(&creation).await;
                    return Err(err);
                }
            };
            // An unbound view resolves pages by ID, which would follow a reconciliation or a
            // reconnect onto another target. Load through the creation's own incarnation.
            let access = Arc::new(PageAccess::new(creating_view, original));
            return self.load_opened(fresh, access, url, None).await;
        };
        scope.context()?;
        if opts
            .browser_context_id
            .as_ref()
            .is_some_and(|id| Some(id) != scope.context_id.as_ref())
        {
            return Err(TargetError::CdpUnsupported {
                method: "Browser.createTab".into(),
            }
            .into());
        }
        let window = match opts.window_id.or(scope.placement_window) {
            Some(window) => window,
            None if scope.source == TargetSource::Default => self.create_default_window().await?,
            None => {
                return Err(
                    TargetError::NoProfileWindow(scope.profile.browser_profile_id.clone()).into(),
                );
            }
        };
        self.validate_window(window).await?;
        if let Some(group) = &opts.tab_group_id {
            self.validate_group(group, Some(window)).await?;
        }
        // Outer Issue 7 cap first (see `open_gate`): one permit for this logical
        // open, acquired after validation (which may list) and before the inner
        // creation lock — the same permit -> creation -> state order as
        // `new_page_info`. Keyed on the bound profile so fairness shares are
        // per profile until transport-session identity reaches core. Held for
        // the rest of this call, so it also bounds this branch's initial load.
        let _open_permit = self
            .session
            .pages
            .acquire_open_slot(scope.profile.browser_profile_id.as_str())
            .await?;
        // Serialize native creation against other views' creations on the shared
        // browser (see `PageManager::lock_creation`): from `createTab` through
        // adopt, committed-incarnation resolution and setup readiness, no other
        // bound creation may interleave — the `before_tabs` candidate set and
        // the adopt/retry decisions are only sound under that serialization.
        // The guard is dropped as soon as setup succeeds, BEFORE the initial
        // load (D6): holding it through the load (D2) convoys every parallel
        // open behind the first load's settle/CDP round-trips on an unbounded
        // lock wait, so one stalled load (e.g. an attach to a preliminary
        // target mid-replacement on the GUI browser) hangs the whole batch
        // past the run budget instead of failing one open (E5g hang face).
        // Post-adopt swaps during the now-unlocked load are handled by the
        // committed-incarnation resolution in `load_opened`'s error branch and
        // `load_opened`'s tab-keyed adoption, not by serialization.
        // Validation above (which may list) deliberately happens before the
        // gate is taken. Lock order is unchanged: permit -> creation -> state
        // (single acquisition order for every creation path; no step below
        // re-takes the creation lock — refresh/list/group/load take only the
        // state lock).
        let creation_guard = self.session.pages.lock_creation().await;
        // Tabs that existed before this creation (D5): committed-incarnation
        // resolution may only adopt a blank tab whose id is absent here. Taken
        // under the creation lock so a sibling bound creation cannot interleave
        // a new tab into the candidate set; listings take only the state lock.
        let before_tabs: BTreeSet<TabId> = self
            .list_pages()
            .await?
            .pages
            .iter()
            .map(|page| page.tab_id)
            .collect();
        let created = self
            .cdp(
                "Browser.createTab",
                json!({"url":crate::pages::BLANK_URL,"windowId":window.0,"background":true}),
                None,
            )
            .await?;
        let created_target = created["tab"]["targetId"].as_str().map(str::to_owned);
        let opened = self
            .finish_created_page(
                created,
                opts.tab_group_id,
                url,
                &before_tabs,
                creation_guard,
            )
            .await;
        if opened.is_err()
            && let Some(target) = created_target
        {
            // The tab exists but the open failed, so nothing will ever own or close it.
            self.discard_failed_open(&target).await;
        }
        opened
    }

    /// Closes a tab a failed open created and drops what the registry kept for it.
    async fn discard_failed_open(&self, target: &str) {
        // Raw ungated send, mirroring scoped_root_cdp's own created-tab cleanup:
        // the close itself must not go through scoped `cdp()` admission, which
        // can refuse `Browser.closeTab` for the very listing/placement gap that
        // failed the open and leak the ownerless tab. Best-effort by design.
        let _ = self
            .send_at_capture("Browser.closeTab", json!({"targetId": target}), None)
            .await;
        if let Ok(mut receipts) = self.creation_receipts.write() {
            receipts.retain(|_, creation| creation.original.target_id.as_str() != target);
        }
        if let Ok(guard) = self.epoch_guard() {
            let _ = self.session.pages.list_with_epoch(guard).await;
        }
    }

    /// Registers a tab `open_page` just created, groups it and loads `url` into it.
    async fn finish_created_page(
        &self,
        created: Value,
        tab_group_id: Option<String>,
        url: &str,
        before_tabs: &BTreeSet<TabId>,
        creation_guard: tokio::sync::MutexGuard<'_, ()>,
    ) -> Result<OpenedPage, CoreError> {
        let guard = self
            .epoch_guard()?
            .ok_or_else(|| CoreError::Message("missing bound page epoch".into()))?;
        // The browser already created the tab. Every failure below happens
        // before the page reaches a caller, so each one closes the tab again
        // instead of leaving an ownerless about:blank behind (agent34,
        // Issue 12) — but only once the tab is provably not adoptable: an
        // adoption refused because a concurrent listing registered this tab
        // under its live (post-swap) target is retried by tab id and the live
        // tab is adopted, never closed.
        let creation = match self
            .session
            .pages
            .adopt_created(
                created["tab"].clone(),
                crate::pages::BLANK_URL,
                guard.clone(),
            )
            .await
        {
            Ok(creation) => creation,
            Err(err) => {
                let retried = if matches!(err, CoreError::Target(TargetError::PageTargetChanged(_)))
                {
                    self.session
                        .pages
                        .adopt_created_by_tab(created["tab"].clone(), guard)
                        .await
                        .ok()
                        .flatten()
                } else {
                    None
                };
                match retried {
                    Some(creation) => creation,
                    None => {
                        // The caller closes the created tab by the reply's
                        // target (discard_failed_open) on any error returned
                        // here, so no close is sent from this branch.
                        drop(creation_guard);
                        return Err(err);
                    }
                }
            }
        };
        // D5: if the browser committed a different tab than the reply
        // described (preliminary pair replaced), resolve it *before* the
        // receipt pins the preliminary incarnation below. Resolution errors
        // fall through unchanged: the strict setup path surfaces the typed
        // failure (and close-on-fail) exactly as before.
        let creation = match self
            .resolve_committed_creation(&creation.original, &before_tabs)
            .await
        {
            Ok(Some(committed)) => PageCreation {
                original: committed,
                guard: creation.guard.clone(),
            },
            _ => creation,
        };
        // Seed the capability from the adopted creation BEFORE its first refresh. Asking
        // page_access(PageId) here would adopt a replacement reconciled during that await.
        let setup = async {
            self.retain_created_page(creation.clone())?;
            let mut creating_view = self.with_expected_created_page(&creation.original)?;
            let mut access = PageAccess::new(creating_view.clone(), creation.original.clone());
            if let Some(group) = &tab_group_id {
                // Bounded retry for the pair-swap window between the freshness
                // read and the join dispatch: each attempt re-runs
                // `fresh_creation_ready`, then the join. A pair-swap-class
                // failure re-resolves the committed incarnation once per
                // attempt; a committed tab replaces the receipt and rebuilds
                // the creating view/access before the next attempt names its
                // tab id. Non-pair-swap failures (a group Chromium dropped
                // mid-join answers as a plain CDP error) keep the existing
                // group-gone mapping and return at once.
                const MAX_ATTEMPTS: usize = 5;
                let mut attempt = 0;
                loop {
                    attempt += 1;
                    // Freshness failure is terminal (pre-existing contract): the tab
                    // was already replaced before the join, and committed-incarnation
                    // resolution ran once before setup. Only join-dispatch failures
                    // retry, and only when a committed incarnation was re-resolved —
                    // re-polling readiness five times would just burn the budget.
                    let fresh = fresh_creation_ready(&access).await?;
                    match creating_view
                        .cdp(
                            "Browser.addTabsToGroup",
                            json!({"groupId":group,"tabIds":[fresh.tab_id.0]}),
                            None,
                        )
                        .await
                    {
                        Ok(_) => break,
                        Err(error) => {
                            let error_fallback = error.clone();
                            if !group_join_retryable(&error) || attempt >= MAX_ATTEMPTS {
                                let mapped = match self.validate_group(group, None).await {
                                    Err(
                                        gone @ CoreError::Target(TargetError::GroupOutOfScope(_)),
                                    ) => gone,
                                    _ => error,
                                };
                                Err::<(), CoreError>(mapped)?;
                            }
                            match self
                                .resolve_and_retain_committed_creation(&creation, before_tabs)
                                .await
                            {
                                Ok(Some(committed)) => {
                                    creating_view = self.with_expected_created_page(&committed)?;
                                    access = PageAccess::new(creating_view.clone(), committed);
                                }
                                // Nothing unique to rebind to yet (the original tab is
                                // still the listed one, or siblings race): the join error
                                // was retryable and the budget is not spent, so re-poll
                                // freshness and retry inside the same loop instead of
                                // failing an open whose tab is still healthy.
                                Ok(None) if attempt < MAX_ATTEMPTS => {}
                                _ => {
                                    let mapped = match self.validate_group(group, None).await {
                                        Err(
                                            gone @ CoreError::Target(TargetError::GroupOutOfScope(
                                                _,
                                            )),
                                        ) => gone,
                                        _ => error_fallback,
                                    };
                                    Err::<(), CoreError>(mapped)?;
                                }
                            }
                            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                        }
                    }
                }
            }
            let settled = fresh_creation_ready(&access).await?;
            Ok::<_, CoreError>((settled, access))
        }
        .await;
        let (settled, access) = match setup {
            Ok(ready) => ready,
            Err(err) => {
                drop(creation_guard);
                // The caller closes by the create reply's target on failure.
                // Only close here when committed-incarnation resolution
                // adopted a different incarnation than the reply described;
                // that tab is unreachable by the caller's close.
                let reply_target = created["tab"]["targetId"].as_str();
                if Some(creation.original.target_id.as_str()) != reply_target {
                    self.session.pages.close_created(&creation).await;
                } else {
                    // Same incarnation the caller will close by target: drop
                    // the registry entry here (no CDP) so no page id outlives
                    // the close — a young entry would survive the discard
                    // listing's prune grace.
                    self.session.pages.forget_created(&creation).await;
                }
                return Err(err);
            }
        };
        // D6: setup is settled and the incarnation is pinned by the creation
        // receipt. By default the creation lock is released before the load, so
        // sibling creations run concurrently with it (that is the design the
        // suite pins). On a GUI-launched browser with one window, measured live,
        // a sibling creation inside that window *discards the loading tab*: five
        // concurrent opens leave only the last two alive. `BROWSEROS_SERIAL_OPENS`
        // holds the lock through the load instead, so each open is atomic — the
        // queue is the price of reliability on that browser.
        let serial_opens = std::env::var_os("BROWSEROS_SERIAL_OPENS").is_some();
        // Both branches consume the guard: `None` releases it right here (the
        // default, suite-pinned behaviour), `Some` holds it across the load.
        let held_guard = if serial_opens {
            Some(creation_guard)
        } else {
            drop(creation_guard);
            None
        };
        // C3 stays parked: a bound open that fails keeps returning the page with
        // `load: Some(Err(..))` exactly as before. Closing the created tab here
        // would change the shape the safety tests pin ("nothing is closed"), so
        // the leak stays with the janitor until a test-aware version lands.
        let opened = self
            .load_opened(settled, Arc::new(access), url, Some(before_tabs))
            .await;
        drop(held_guard);
        opened
    }

    /// Loads `url` into a tab just opened on about:blank, reporting how the load went.
    ///
    /// `access` is seeded from the creation reply, never resolved anew by page ID: a tab
    /// reconciled onto a new target *before* the load starts is neither navigated nor
    /// adopted. The load then reports `PageTargetChanged`, and the page keeps the
    /// identity its creation returned. A replacement that lands *after* the navigation
    /// was sent is adopted at exit by tab (the wait has already completed on the held
    /// session), so the handed-back page id still resolves — to the incarnation the
    /// tab now sits on.
    async fn load_opened(
        &self,
        mut page: PageInfo,
        access: Arc<PageAccess>,
        url: &str,
        before_tabs: Option<&BTreeSet<TabId>>,
    ) -> Result<OpenedPage, CoreError> {
        if url.is_empty() || url == crate::pages::BLANK_URL {
            return Ok(OpenedPage { page, load: None });
        }
        // D-v5b (proved live): the GUI browser replaces the created tab's
        // (tabId, targetId) pair moments after creation, and a navigation sent
        // on the session attached to the preliminary pair dies with
        // `no session with given id` / `No target with given id`. A follow-up
        // navigate on an already-created tab always works, because it attaches
        // a fresh session to the *committed* incarnation.
        //
        // D-v5c: doing that settle-list *before* every load churned the
        // registry for parallel siblings (a sibling's own listing ran while we
        // re-listed, dropping live page ids: `Unknown page`). So the happy
        // path is untouched — one plain goto — and only a *failed* load pays
        // for the second-call shape: list once (the browser's commit point),
        // re-resolve the committed incarnation under the handed id, drop the
        // stale cached session, and retry once on the live target.
        //
        // The retry runs **only** when resolution found a pair-changed
        // committed tab. A same-tabId replacement (no candidates) keeps the
        // strict refund: the load stays failed and nothing is navigated or
        // adopted (`a_bound_view_never_loads_or_adopts_a_replaced_tab`).
        let mut load = self
            .session
            .nav(page.page_id.clone())
            .with_access(access.clone())
            .goto(url)
            .await;
        if load.is_err()
            && let Some(before) = before_tabs
        {
            let resolved = match self.session.pages.list().await {
                Ok(_) => self
                    .resolve_committed_creation(&page, before)
                    .await
                    .ok()
                    .flatten(),
                Err(_) => None,
            };
            if let Some(committed) = resolved {
                // Core resolved this incarnation during this open, so the
                // creation receipt becomes it: retaining the preliminary
                // receipt would make the host's `created_page()` fail every
                // later `with_expected_created_page` with PageTargetChanged
                // and no default group would ever be created.
                page = self.retain_load_committed_incarnation(&committed, &access);
                self.session.pages.drop_cached_session(&page).await;
                // Re-seed the capability from the committed registry entry:
                // the original access is pinned to the preliminary
                // incarnation's target, whose session is the dead one that
                // just failed, so reusing it retries the same dead session.
                let retry_access = self
                    .page_access(page.page_id.clone())
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| access.clone());
                load = self
                    .session
                    .nav(page.page_id.clone())
                    .with_access(retry_access)
                    .goto(url)
                    .await;
            }
        }
        // The page as the load left it: the registry still holds the about:blank it was
        // created on. A load that ran resolves through exit adoption; a load that was
        // refused (entry swap, unloadable URL) keeps the strict readback, so a
        // pre-load replacement is never adopted here.
        let page = match &load {
            Ok(_) => match access.fresh_after_load().await {
                Ok(adopted) => {
                    // Exit adoption resolved a different incarnation for
                    // this tab during this load: retain it as the creation
                    // receipt (see the retry retention above). An unchanged
                    // incarnation keeps the original receipt untouched.
                    if page.same_tab_incarnation(&adopted) {
                        adopted
                    } else {
                        self.retain_load_committed_incarnation(&adopted, &access)
                    }
                }
                Err(_) => page,
            },
            Err(_) => match access.fresh().await {
                Ok(fresh) => fresh,
                Err(_) => {
                    // D5: a pair-swapped committed tab (preliminary tab gone,
                    // unique new blank in scope — see
                    // `resolve_committed_creation`) resolves to the live
                    // incarnation under this page id; the load error still
                    // stands in `OpenedPage.load`. Anything else keeps the
                    // creation snapshot, exactly as a genuine mid-load death
                    // must. Same-tabId replacements never resolve here.
                    let resolved = match before_tabs {
                        Some(before) => self
                            .resolve_committed_creation(&page, before)
                            .await
                            .ok()
                            .flatten(),
                        None => None,
                    };
                    // Core resolved this incarnation during this open, so
                    // it also becomes the creation receipt (see the retry
                    // retention above); the load error still stands.
                    resolved
                        .map(|committed| {
                            self.retain_load_committed_incarnation(&committed, &access)
                        })
                        .unwrap_or(page)
                }
            },
        };
        Ok(OpenedPage {
            page,
            load: Some(load),
        })
    }
    /// The default profile has no normal window yet: open one (normal and inactive, in the
    /// captured Default context) instead of failing or using another profile's window. It goes
    /// through the scoped root policy, which validates the reply against this capture, and is
    /// reused by every later creation through the same admitted view. The caller then creates
    /// its tab in it with createTab, so each page is identified by its own creation reply (the
    /// window keeps the browser's initial tab). An explicit target without a window keeps
    /// `no_profile_window` instead.
    ///
    /// Creation is never inferred from an empty `eligible()` set: the catalog is re-read under
    /// a process-wide per-profile flight, and any window that could already be this profile's
    /// answers `window_unavailable` instead. Only a profile that has no window at all gets one,
    /// so a reply that momentarily omits a window's sidecars (or a focused popup) can never
    /// leave a second window behind. The view's own cache stays first: one open call that
    /// creates the window shares it with every later open through the same view.
    pub(super) async fn create_default_window(&self) -> Result<WindowId, CoreError> {
        let Some(scope) = self.scope()? else {
            return Err(cdp_policy::unsupported("Browser.createWindow"));
        };
        let mut opened = self.default_window.lock().await;
        if let Some(window) = *opened
            && self.validate_window(window).await.is_ok()
        {
            return Ok(window);
        }
        // Two sessions bound to the same profile capture separately, so their per-view locks
        // never meet; the profile-keyed flight is what keeps them from each opening a window
        // of their own (see [`DEFAULT_WINDOW_FLIGHTS`]). The second arrival re-reads the
        // catalog below and reuses the first one's window.
        let flight = default_window_flight(&scope.profile.browser_profile_id)?;
        let _flight = flight.lock().await;
        // Decide from a fresh read, never from the frozen capture: a window may exist since
        // capture (made by this flight's predecessor, by the user, or by another host) and the
        // capture's placement cannot see it.
        let windows = self.read_windows_with_epoch(self.epoch_guard()?).await?;
        let window = match plan_default_window(&windows, scope)? {
            DefaultWindowPlan::Reuse(window) => window,
            DefaultWindowPlan::Create => {
                let created =
                    Box::pin(self.scoped_root_cdp("Browser.createWindow", json!({}))).await?;
                let window = created["window"]["windowId"]
                    .as_i64()
                    .map(WindowId)
                    .ok_or_else(|| cdp_policy::unsupported("Browser.createWindow"))?;
                self.record_created_default_window(window);
                window
            }
        };
        *opened = Some(window);
        Ok(window)
    }
    /// Remembers the window this call created for a windowless profile so the tool reply can
    /// name it: "opened page N" alone cannot tell a caller that a new window appeared. Set only
    /// on creation, never on reuse, and poisoning is ignored on purpose — this is a reply hint,
    /// not admission.
    fn record_created_default_window(&self, window: WindowId) {
        if let Ok(mut created) = self.default_window_created.lock() {
            *created = Some(window);
        }
    }
    /// The window this call's opens created for a windowless profile, if any. `None` when the
    /// open reused a window, and for views that never create default windows at all.
    #[must_use]
    pub fn created_default_window(&self) -> Option<WindowId> {
        self.default_window_created
            .lock()
            .ok()
            .and_then(|created| *created)
    }
    pub async fn close_page(&self, page: PageId) -> Result<(), CoreError> {
        if self.epoch_guard()?.is_none() {
            return self.session.pages.close(page).await;
        }
        let fresh = self.page(page).await?;
        self.cdp(
            "Browser.closeTab",
            json!({"targetId":fresh.target_id.as_str()}),
            None,
        )
        .await?;
        self.session
            .pages
            .list_with_epoch(self.epoch_guard()?)
            .await?;
        Ok(())
    }
    pub async fn move_page(
        &self,
        page: PageId,
        opts: MovePageOptions,
    ) -> Result<PageInfo, CoreError> {
        if self.epoch_guard()?.is_none() {
            return self.session.pages.move_page(page, opts).await;
        }
        let fresh = self.page(page.clone()).await?;
        let window = opts
            .window_id
            .or(fresh.window_id)
            .ok_or(TargetError::PageOutOfScope(page.clone()))?;
        let mut params = json!({"targetId":fresh.target_id.as_str(),"windowId":window.0});
        if let Some(index) = opts.index {
            params["index"] = json!(index);
        }
        self.cdp("Browser.moveTab", params, None).await?;
        self.page(page).await
    }
    pub async fn resolve_tab_ids(
        &self,
        tabs: &[TabId],
    ) -> Result<HashMap<TabId, PageId>, CoreError> {
        self.scope()?;
        let all = self
            .session
            .pages
            .list_with_epoch(self.epoch_guard()?)
            .await?;
        let mut resolved = HashMap::new();
        for tab in tabs {
            if let Some(page) = all.iter().find(|page| &page.tab_id == tab) {
                let admitted = self.page(page.page_id.clone()).await?;
                resolved.insert(admitted.tab_id, admitted.page_id);
            } else if self.binding.is_some() {
                return Err(cdp_policy::unsupported("Browser.resolveTabIds"));
            }
        }
        Ok(resolved)
    }
    pub async fn tab_id_of(&self, page: PageId) -> Option<TabId> {
        self.session.pages.get_tab_id(page).await
    }
    /// Whether core opened this tab for the agent, as
    /// [`PageManager::is_agent_created`](crate::pages::PageManager::is_agent_created) defines
    /// it. Any other tab, such as a popup or the user's own tab, keeps its real focus state, so
    /// a caller that needs focus emulation there turns it on per action. It reads the registry
    /// and does not admit the page.
    pub async fn is_agent_created(&self, page: &PageId) -> bool {
        self.session.pages.is_agent_created(page).await
    }
    pub fn signals(&self) -> &Arc<PageSignals> {
        // This synchronous API exposes a read-only cache projection. Callers must perform the
        // relevant async page admission before readback; it cannot refresh native ownership.
        &self.signals
    }
    /// One file-transfer implementation for granular tools and embedded scripts, retaining
    /// this capture's profile, window and connection admission through asynchronous work.
    pub fn files(&self) -> crate::file_transfers::FileTransfers {
        crate::file_transfers::FileTransfers {
            view: self.clone(),
            state: self.session.file_transfers.clone(),
        }
    }
    pub fn cdp_events(&self) -> broadcast::Receiver<Arc<CdpEvent>> {
        self.scoped_events()
    }
    pub async fn list_windows(&self) -> Result<Vec<WindowInfo>, CoreError> {
        match self.validate_live().await? {
            Some(live) => Ok(live
                .windows
                .into_iter()
                .filter(|window| live.scope.window_matches(window))
                .map(|window| window.info)
                .collect()),
            None if self.expected_created_page.is_some() => Ok(self
                .read_windows_with_epoch(self.epoch_guard()?)
                .await?
                .into_iter()
                .map(|window| window.info)
                .collect()),
            None => self.session.windows.list().await,
        }
    }
    pub async fn create_window(&self) -> Result<WindowInfo, CoreError> {
        if self.epoch_guard()?.is_none() {
            return self.session.windows.create().await;
        }
        let result = self.cdp("Browser.createWindow", json!({}), None).await?;
        decode(result["window"].clone())
    }
    pub async fn close_window(&self, w: WindowId) -> Result<(), CoreError> {
        if self.epoch_guard()?.is_none() {
            return self.session.windows.close(w).await;
        }
        self.refuse_last_window_close(w).await?;
        self.cdp("Browser.closeWindow", json!({"windowId":w.0}), None)
            .await?;
        Ok(())
    }
    /// Refuses a close that would remove the last normal window of the captured profile while
    /// that window holds tabs this view cannot account for as its own.
    ///
    /// The last window is the only placement every other caller of the profile can open into;
    /// closing it makes Chromium answer their next open by creating a fresh window — the silent
    /// auto-window that always reacts to a window's disappearance. Dropping the tabs it holds
    /// silently is worse than failing this one call, so the guard refuses instead of closing.
    /// Every other close (another eligible window still open, or a window with only this view's
    /// own pages) keeps working.
    ///
    /// Ownership here is core's own terms: the registry places every live tab, while the
    /// projection lists only pages this view admits. A tab in the roster but not in the
    /// projection — another profile's, another context's, or one the pin hides — is not this
    /// view's to destroy, and a native `tabCount` above the admitted count is the same
    /// statement from the window's side. Per-task ownership of same-profile tabs lives in the
    /// task host, not in core; a host that knows it may tighten this further.
    async fn refuse_last_window_close(&self, w: WindowId) -> Result<(), CoreError> {
        let Some(live) = self.validate_live().await? else {
            return Ok(());
        };
        let scope = &live.scope;
        let mut eligible_windows = live
            .windows
            .iter()
            .filter(|window| eligible(window, &scope.profile));
        let is_last = eligible_windows
            .next()
            .is_some_and(|window| window.info.window_id == w.0)
            && eligible_windows.next().is_none();
        if !is_last {
            return Ok(());
        }
        let Some(native) = live
            .windows
            .iter()
            .find(|window| window.info.window_id == w.0)
        else {
            return Ok(());
        };
        let all = self
            .session
            .pages
            .list_with_epoch(self.epoch_guard()?)
            .await?;
        let own = self.list_pages().await?.pages;
        let mut foreign: Vec<PageId> = all
            .iter()
            .filter(|page| page.window_id == Some(w))
            .filter(|page| !own.iter().any(|own| own.page_id == page.page_id))
            .map(|page| page.page_id.clone())
            .collect();
        let own_in_window = own.iter().filter(|page| page.window_id == Some(w)).count();
        if foreign.is_empty()
            && usize::try_from(native.info.tab_count).unwrap_or(0) <= own_in_window
        {
            return Ok(());
        }
        foreign.sort();
        let listed = foreign
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let detail = if listed.is_empty() {
            "none admitted".to_string()
        } else {
            listed
        };
        Err(CoreError::Message(format!(
            "last_window_in_use: window {w} is the last window of profile {} and holds tabs this task does not own ({detail}); list windows and the tabs in it, or close those pages first",
            scope.profile.browser_profile_id
        )))
    }
    pub async fn cdp(
        &self,
        method: &str,
        params: Value,
        session: Option<&SessionId>,
    ) -> Result<Value, CoreError> {
        // Raw CDP passes the native gate before any routing. Only methods and (method,
        // parameter) pairs a FEATURES row lists can be refused; internal calls never send them.
        self.native().check_raw(method, &params)?;
        let _reapply = self.viewport_reapply(method, None, session).await;
        if self.scope()?.is_none() {
            if self.expected_created_page.is_some() {
                // An unbound creation callback remains global in routing, but it cannot
                // replace its original page or connection after an awaited lookup.
                self.validate_expected_created_page().await?;
                let result = self.send_at_capture(method, params, session).await?;
                self.validate_expected_created_page().await?;
                return Ok(result);
            }
            return self.session.cdp(method, params, session).await;
        }
        if let Some(session) = session {
            let page = self
                .session
                .pages
                .page_for_session(session)
                .await
                .ok_or_else(|| cdp_policy::unsupported(method))?;
            let admitted = self.page_session(page.page_id).await?;
            if &admitted.session_id != session {
                return Err(cdp_policy::unsupported(method));
            }
            return admitted.session.send_value(method, params).await;
        }
        self.scoped_root_cdp(method, params).await
    }
    /// The page whose attached CDP session is `session`, if the registry knows it.
    pub async fn page_for_session(&self, session: &SessionId) -> Option<PageId> {
        self.session
            .pages
            .page_for_session(session)
            .await
            .map(|page| page.page_id)
    }

    pub async fn cdp_json_for_page(
        &self,
        page: PageId,
        method: &str,
        params_json: &str,
    ) -> Result<String, CoreError> {
        self.native().check_raw_json(method, params_json)?;
        let _reapply = self
            .viewport_reapply(method, Some(page.clone()), None)
            .await;
        if self.epoch_guard()?.is_none() {
            return self
                .session
                .cdp_json_for_page(page, method, params_json)
                .await;
        }
        self.page_session(page)
            .await?
            .session
            .send_raw_json(method, params_json)
            .await
    }
    pub async fn evaluate_extension_workers(
        &self,
        expression: &str,
    ) -> Result<Vec<Value>, CoreError> {
        let cancel = tokio_util::sync::CancellationToken::new();
        let _cancel_on_drop = cancel.clone().drop_guard();
        let view = self.clone();
        let expression = expression.to_string();
        // Keep the attach request owned until its response arrives, even if its caller drops.
        // Otherwise native could create a session after cancellation and lose its ID before
        // cleanup. Cancellation stops evaluation; this owned task always completes detachment.
        tokio::spawn(async move { view.evaluate_workers_owned(&expression, &cancel).await })
            .await
            .map_err(|err| CoreError::Message(format!("extension evaluation task failed: {err}")))?
    }

    async fn evaluate_workers_owned(
        &self,
        expression: &str,
        cancel: &tokio_util::sync::CancellationToken,
    ) -> Result<Vec<Value>, CoreError> {
        let live = self.validate_live().await?;
        let context = live.as_ref().map(|live| live.scope.context()).transpose()?;
        // This adapter owns a short-lived root/session pair. Even an unbound evaluation
        // cannot carry its attached session ID onto a replacement socket during cleanup.
        let worker_guard = self
            .epoch_guard()?
            .unwrap_or(crate::connection::EpochGuard {
                expected: self.session.connection().connection_epoch(),
                invalidated: TargetError::CdpUnsupported {
                    method: "evaluate_extension_workers".into(),
                },
            });
        let root = crate::ProtocolSession::root(self.session.connection())
            .with_epoch_guard(Some(worker_guard.clone()));
        let targets = root.send_value("Target.getTargets", json!({})).await?;
        let mut values = Vec::new();
        for target in targets["targetInfos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|target| {
                target["type"] == "service_worker"
                    && target["url"]
                        .as_str()
                        .is_some_and(|url| url.starts_with("chrome-extension://"))
                    && context.is_none_or(|context| target["browserContextId"] == context.as_str())
            })
        {
            self.validate_live().await?;
            if cancel.is_cancelled() {
                return Err(CoreError::Message("extension evaluation cancelled".into()));
            }
            let attached = match root
                .send_value(
                    "Target.attachToTarget",
                    json!({"targetId":target["targetId"],"flatten":true}),
                )
                .await
            {
                Ok(attached) => attached,
                Err(err @ CoreError::Target(_)) => return Err(err),
                Err(_) => continue,
            };
            let session = attached["sessionId"]
                .as_str()
                .map(SessionId::from)
                .ok_or_else(|| CoreError::Message("missing extension sessionId".into()))?;
            // Attachment belongs to this adapter, not the global page registry. Always detach,
            // including failed evaluation/admission; callers receive only by-value candidates.
            let evaluation = async {
                if cancel.is_cancelled() {
                    return Err(CoreError::Message("extension evaluation cancelled".into()));
                }
                self.validate_live().await?;
                let fresh_targets = root.send_value("Target.getTargets", json!({})).await?;
                let fresh = fresh_targets["targetInfos"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|fresh| fresh["targetId"] == target["targetId"])
                    .ok_or_else(|| cdp_policy::unsupported("Runtime.evaluate"))?;
                if fresh["type"] != "service_worker"
                    || !fresh["url"]
                        .as_str()
                        .is_some_and(|url| url.starts_with("chrome-extension://"))
                    || context.is_some_and(|context| fresh["browserContextId"] != context.as_str())
                {
                    return Err(cdp_policy::unsupported("Runtime.evaluate"));
                }
                let worker =
                    crate::ProtocolSession::for_session(self.session.connection(), session.clone())
                        .with_epoch_guard(Some(worker_guard.clone()));
                // A service worker has a single JavaScript context, which is what the page
                // world names for it.
                let result = crate::PageJs::page_world(&worker)
                    .eval_value(expression)
                    .await?;
                self.validate_live().await?;
                Ok::<_, CoreError>(result)
            };
            let evaluation = tokio::select! {
                result = evaluation => result,
                _ = cancel.cancelled() => Err(CoreError::Message("extension evaluation cancelled".into())),
            };
            // Session IDs belong to one websocket. Disconnect already releases the attachment;
            // never detach an old ID on a new connection that might have reused its value.
            let detach = root
                .send_value("Target.detachFromTarget", json!({"sessionId":session}))
                .await;
            detach?;
            match evaluation {
                Ok(result) => {
                    if let Some(value) = result.value {
                        values.push(value);
                    }
                }
                Err(CoreError::Target(err)) => return Err(err.into()),
                _ => {}
            }
        }
        if values.is_empty() {
            Err(CoreError::Message(
                "No extension worker could be evaluated".into(),
            ))
        } else {
            Ok(values)
        }
    }
}

#[cfg(test)]
mod tests;

/// Window-creation admission (default window, process-wide flight, close guard) driven through
/// the public view, kept apart from `tests.rs`'s native fixture so the two can evolve alone.
#[cfg(test)]
#[path = "target/default_window_tests.rs"]
mod default_window_tests;

#[path = "native_operation.rs"]
mod native_operation;

#[path = "credential_routing.rs"]
mod credentials;

#[path = "payment_card_routing.rs"]
mod payment_cards;
