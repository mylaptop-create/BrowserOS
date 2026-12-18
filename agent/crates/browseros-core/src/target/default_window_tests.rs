//! Window-creation admission, driven through the public view over a fake catalog: a default
//! window is reused when the profile already has one, refused when a window of the profile
//! exists but is momentarily unusable, created exactly once under the process-wide flight, and
//! never closed while it still holds tabs this view does not own.
//!
//! These stay out of `tests.rs`: its native fixture models tab/group races, while this file
//! only needs a catalog that changes when a window is created, so the window rules can be read
//! on their own.
use super::*;
use crate::{BrowserSessionHooks, testing::TestConnection};
use browseros_cdp::{CdpError, CdpEvent};
use futures_util::future::BoxFuture;
use std::{
    error::Error,
    sync::atomic::{AtomicUsize, Ordering},
};
use tokio::sync::{broadcast, mpsc};

type TestResult = Result<(), Box<dyn Error>>;

/// The first native release with profile targeting, so a captured binding is admitted.
fn current_native() -> NativeCapabilities {
    NativeCapabilities::from_browseros_version(Some("0.51.1.3"))
}

fn profiles() -> Value {
    json!({"profiles":[
        {"browserProfileId":"eng","name":"eng","directory":"directory-eng","loaded":true,
         "browserContextId":"live-eng"},
        {"browserProfileId":"sales","name":"sales","directory":"directory-sales","loaded":true,
         "browserContextId":"live-sales"}
    ]})
}

/// A native window as `Browser.getWindows` reports it. `profile: None` models the reply that
/// momentarily omits the identity sidecars, which is what made an eligible set look empty.
fn window(window_id: i64, kind: &str, profile: Option<&str>, tab_count: i64) -> Value {
    let mut value = json!({
        "windowId": window_id,
        "windowType": kind,
        "bounds": {},
        "isActive": false,
        "isVisible": true,
        "tabCount": tab_count,
        "browserContextId": "legacy-directory-not-a-context"
    });
    if let Some(profile) = profile {
        value["browserProfileId"] = json!(profile);
        value["liveBrowserContextId"] = json!(format!("live-{profile}"));
    }
    value
}

fn windows(windows: Vec<Value>) -> Value {
    json!({ "windows": windows })
}

fn tab(tab_id: i64, window_id: i64, profile: &str) -> Value {
    json!({
        "tabId": tab_id,
        "targetId": format!("target-{tab_id}"),
        "windowId": window_id,
        "url": format!("https://{profile}.test/{tab_id}"),
        "title": profile,
        "isActive": false,
        "isLoading": false,
        "loadProgress": 1.0,
        "isPinned": false,
        "isHidden": false,
        "browserContextId": "legacy-directory-not-a-context",
        "browserProfileId": profile,
        "liveBrowserContextId": format!("live-{profile}")
    })
}

fn tabs(tabs: Vec<Value>) -> Value {
    json!({ "tabs": tabs })
}

fn binding() -> TargetBinding {
    TargetBinding {
        intent: TargetIntent {
            browser_profile_id: BrowserProfileId("eng".into()),
            directory: "directory-eng".into(),
            name: "eng".into(),
            window: None,
        },
        revision: 1,
    }
}

/// A fake connection whose `Browser.getWindows` answers the catalog as it stands, and whose
/// `Browser.createWindow` really adds the window it answers with. Counting the reads instead
/// would encode how many validations this build happens to run; the catalog only has to say
/// what the browser would. Everything else is scripted on the wrapped [`TestConnection`], so
/// an unexpected method still fails loudly.
struct WindowCatalog {
    inner: Arc<TestConnection>,
    windows: std::sync::Mutex<Vec<Value>>,
    created: AtomicUsize,
    created_window: i64,
}

impl WindowCatalog {
    fn new(inner: Arc<TestConnection>, windows: Vec<Value>, created_window: i64) -> Arc<Self> {
        Arc::new(Self {
            inner,
            windows: std::sync::Mutex::new(windows),
            created: AtomicUsize::new(0),
            created_window,
        })
    }

    fn created(&self) -> usize {
        self.created.load(Ordering::SeqCst)
    }

    /// The stateful part of the catalog: a window creation adds the window this fake made, and
    /// the next read reports it, exactly as the browser does.
    fn stateful(&self, method: &str) -> Option<Result<Value, CdpError>> {
        let catalog = match self.windows.lock() {
            Ok(catalog) => catalog.clone(),
            Err(err) => return Some(Err(test_state_error(&err))),
        };
        match method {
            "Browser.getWindows" => Some(Ok(windows(catalog))),
            "Browser.createWindow" => {
                self.created.fetch_add(1, Ordering::SeqCst);
                let made = window(self.created_window, "normal", Some("eng"), 1);
                if let Ok(mut catalog) = self.windows.lock() {
                    catalog.push(made.clone());
                }
                Some(Ok(json!({ "window": made })))
            }
            _ => None,
        }
    }
}

fn test_state_error(err: &impl std::fmt::Display) -> CdpError {
    CdpError::Protocol {
        code: -1,
        message: err.to_string(),
    }
}

impl crate::CdpConnection for WindowCatalog {
    fn send<'a>(
        &'a self,
        method: &'a str,
        params: Value,
        session: Option<&'a SessionId>,
    ) -> BoxFuture<'a, Result<Value, CdpError>> {
        Box::pin(async move {
            if let Some(reply) = self.stateful(method) {
                return reply;
            }
            self.inner.send(method, params, session).await
        })
    }

    fn send_raw_json<'a>(
        &'a self,
        method: &'a str,
        params_json: &'a str,
        session: Option<&'a SessionId>,
    ) -> BoxFuture<'a, Result<String, CdpError>> {
        Box::pin(async move {
            let params = serde_json::from_str(params_json)?;
            let value = self.send(method, params, session).await?;
            serde_json::to_string(&value).map_err(CdpError::from)
        })
    }

    fn send_at_epoch<'a>(
        &'a self,
        _expected_epoch: u64,
        method: &'a str,
        params: Value,
        session: Option<&'a SessionId>,
    ) -> BoxFuture<'a, Result<Value, CdpError>> {
        Box::pin(async move {
            if let Some(reply) = self.stateful(method) {
                return reply;
            }
            self.inner.send_at_epoch(1, method, params, session).await
        })
    }

    fn send_raw_json_at_epoch<'a>(
        &'a self,
        expected_epoch: u64,
        method: &'a str,
        params_json: &'a str,
        session: Option<&'a SessionId>,
    ) -> BoxFuture<'a, Result<String, CdpError>> {
        Box::pin(async move {
            let params = serde_json::from_str(params_json)?;
            let value = self
                .send_at_epoch(expected_epoch, method, params, session)
                .await?;
            serde_json::to_string(&value).map_err(CdpError::from)
        })
    }

    fn events(&self) -> broadcast::Receiver<Arc<CdpEvent>> {
        self.inner.events()
    }

    fn events_targeted(&self, method: &str) -> mpsc::UnboundedReceiver<CdpEvent> {
        self.inner.events_targeted(method)
    }

    fn is_connected(&self) -> bool {
        self.inner.is_connected()
    }

    fn connection_epoch(&self) -> u64 {
        self.inner.connection_epoch()
    }
}

/// The scripted half: catalog and tabs the fake browser answers besides the window list.
fn scripted(tab_reply: Option<Value>) -> Arc<TestConnection> {
    let connection = TestConnection::new(Vec::<(&'static str, Value)>::new());
    connection
        .always("Browser.getProfiles", profiles())
        .unwrap_or_else(|err| panic!("standing profile reply: {err}"));
    if let Some(reply) = tab_reply {
        connection
            .always("Browser.getTabs", reply)
            .unwrap_or_else(|err| panic!("standing tab reply: {err}"));
    }
    connection
}

async fn view(connection: Arc<WindowCatalog>) -> BrowserView {
    BrowserView::capture(
        BrowserSession::new_with_native(
            connection,
            BrowserSessionHooks::default(),
            current_native(),
        ),
        Some(binding()),
        None,
    )
    .await
}

fn code(error: CoreError, expected: &str) -> TestResult {
    if error.to_string().starts_with(expected) {
        Ok(())
    } else {
        Err(format!("expected {expected}, got {error}").into())
    }
}

/// An eligible window of the profile is reused, never duplicated: the fresh catalog read
/// decides, so a window another caller or the user opened since capture ends the question.
#[tokio::test]
async fn existing_profile_window_is_reused() -> TestResult {
    let connection =
        WindowCatalog::new(scripted(None), vec![window(5, "normal", Some("eng"), 1)], 9);
    let view = view(connection.clone()).await;

    assert_eq!(view.create_default_window().await?, WindowId(5));
    assert_eq!(connection.created(), 0);
    // Reuse is not creation: the reply hint stays empty so "opened page N" is not decorated.
    assert_eq!(view.created_default_window(), None);
    Ok(())
}

/// The live failure this guard exists for: the only window of this profile came back without
/// its profile/context sidecar, so `eligible()` is empty while the profile plainly has a
/// window. Creating another would leave a stray window behind; the open must fail typed and
/// create nothing.
#[tokio::test]
async fn profile_window_without_metadata_never_creates_another() -> TestResult {
    let connection = WindowCatalog::new(scripted(None), vec![window(5, "normal", None, 1)], 9);
    let view = view(connection.clone()).await;

    let error = view
        .create_default_window()
        .await
        .err()
        .ok_or("a second window was created although the profile has one")?;

    assert!(
        error.to_string().starts_with("window_unavailable:"),
        "{error}"
    );
    assert!(error.to_string().contains("window 5"), "{error}");
    assert!(
        error.to_string().contains("list windows and retry"),
        "{error}"
    );
    assert_eq!(connection.created(), 0);
    Ok(())
}

/// A focused popup is not a usable window, but it is still this profile's window: it answers
/// `window_unavailable`, not a second normal window.
#[tokio::test]
async fn focused_popup_of_the_profile_never_creates_a_window() -> TestResult {
    let connection =
        WindowCatalog::new(scripted(None), vec![window(5, "popup", Some("eng"), 1)], 9);
    let view = view(connection.clone()).await;

    let error = view
        .create_default_window()
        .await
        .err()
        .ok_or("a window was created instead of reporting the popup")?;

    code(error, "window_unavailable:")?;
    assert_eq!(connection.created(), 0);
    Ok(())
}

/// A profile with no window at all is the one case that creates: one normal window, and the
/// view remembers it as created so the reply can name it.
#[tokio::test]
async fn profile_without_any_window_creates_exactly_one() -> TestResult {
    let connection = WindowCatalog::new(scripted(None), vec![], 7);
    let view = view(connection.clone()).await;

    assert_eq!(view.create_default_window().await?, WindowId(7));
    assert_eq!(connection.created(), 1);
    assert_eq!(view.created_default_window(), Some(WindowId(7)));
    Ok(())
}

/// Two sessions bound to the same profile capture separately, so only the process-wide
/// profile-keyed flight can stop them both creating a window. The loser re-reads the catalog
/// and takes the winner's window: one create call, one window id for both callers.
#[tokio::test]
async fn concurrent_creates_for_one_profile_make_one_window() -> TestResult {
    let connection = WindowCatalog::new(scripted(None), vec![], 5);
    let first = view(connection.clone()).await;
    let second = view(connection.clone()).await;

    let (left, right) = tokio::join!(
        first.create_default_window(),
        second.create_default_window()
    );

    assert_eq!(left?, WindowId(5));
    assert_eq!(right?, WindowId(5));
    assert_eq!(connection.created(), 1);
    Ok(())
}

/// Closing the last window of the profile while it holds a tab this view does not admit would
/// drop another profile's page and leave every later open to Chromium's own new window.
#[tokio::test]
async fn last_window_with_foreign_tabs_is_refused() -> TestResult {
    let scripted = scripted(Some(tabs(vec![tab(1, 5, "eng"), tab(2, 5, "sales")])));
    scripted
        .always("Browser.closeWindow", json!({}))
        .unwrap_or_else(|err| panic!("standing close reply: {err}"));
    let connection = WindowCatalog::new(scripted, vec![window(5, "normal", Some("eng"), 2)], 9);
    let view = view(connection.clone()).await;

    let error = view
        .close_window(WindowId(5))
        .await
        .err()
        .ok_or("the last window was closed over another profile's tab")?;

    assert!(
        error.to_string().starts_with("last_window_in_use:"),
        "{error}"
    );
    assert!(error.to_string().contains("window 5"), "{error}");
    assert_eq!(
        connection
            .inner
            .calls()?
            .iter()
            .filter(|call| call.method == "Browser.closeWindow")
            .count(),
        0
    );
    Ok(())
}

/// The same last window with only this view's own tab closes normally: the guard is a
/// statement about tabs it cannot account for, not a ban on closing windows.
#[tokio::test]
async fn last_window_with_only_own_tabs_closes() -> TestResult {
    let scripted = scripted(Some(tabs(vec![tab(1, 5, "eng")])));
    scripted
        .always("Browser.closeWindow", json!({}))
        .unwrap_or_else(|err| panic!("standing close reply: {err}"));
    let connection = WindowCatalog::new(scripted, vec![window(5, "normal", Some("eng"), 1)], 9);
    let view = view(connection.clone()).await;

    view.close_window(WindowId(5)).await?;

    assert_eq!(
        connection
            .inner
            .calls()?
            .iter()
            .filter(|call| call.method == "Browser.closeWindow")
            .count(),
        1
    );
    Ok(())
}
