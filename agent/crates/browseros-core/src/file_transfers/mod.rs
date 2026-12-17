//! File selection and download capture behind one scoped browser interface. BrowserSession
//! owns chooser state across calls; this handle retains the caller's immutable BrowserView.
//! The browser keeps download naming/history, while all local-file checks happen beside it.
mod file_chooser_interception;
mod state;
pub use file_chooser_interception::FileChooserInterception;
pub(crate) use state::TransferState;

use crate::{BrowserView, CoreError, FrameId, PageId, PageJs, ProtocolSession, Ref, SessionId};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// Bounds click -> first accepted download event (and a click whose download never begins).
/// Completion has its own, much larger allowance: a legitimately slow transfer must not be
/// reported as a retryable timeout — retrying a timeout is what duplicated downloads.
const DOWNLOAD_START_TIMEOUT: Duration = Duration::from_secs(60);
const DOWNLOAD_COMPLETION_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const CHOOSER_TIMEOUT: Duration = Duration::from_secs(10);

/// Recoverable file-input selection, scoped internally to one document/session request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChooser {
    pub(crate) epoch: u64,
    pub(crate) request: u64,
    pub(crate) session: SessionId,
    pub(crate) frame: FrameId,
    pub(crate) backend_node_id: Option<i64>,
    pub multiple: bool,
}

/// A completed file at the path chosen and recorded by the browser.
#[derive(Debug)]
pub struct DownloadedFile {
    pub path: PathBuf,
    pub filename: String,
    pub bytes: u64,
}

/// The file-transfer seam used by MCP and embedded scripts. Chooser node/session handles
/// remain internal: callers can target an input/opener ref or finish a pending chooser.
pub struct FileTransfers {
    pub(crate) view: BrowserView,
    pub(crate) state: Arc<TransferState>,
}

impl FileTransfers {
    /// Borrows interception for a listener or wait on an admitted page. Concurrent callers
    /// and uploads share ownership; dropping the last lease restores an adopted tab.
    pub async fn intercept_choosers(
        &self,
        page: PageId,
    ) -> Result<FileChooserInterception, CoreError> {
        let session = self.view.page_session(page).await?.session;
        self.state.lease_interception(&session).await
    }
    /// Observe without changing Chrome's destination or collision handling. Enabling events
    /// is connection/context setup, serialized across callers rather than toggled per click.
    async fn enable_downloads(&self) -> Result<(), CoreError> {
        let scope = self.view.scope()?;
        let key = (
            scope.map_or(self.state.epoch(), |scope| scope.connection_epoch),
            scope
                .and_then(|scope| scope.context_id.as_ref())
                .map(|id| id.as_str().to_owned()),
        );
        let mut contexts = self.state.download_contexts.lock().await;
        if !contexts.contains(&key) {
            self.view
                .cdp(
                    "Browser.setDownloadBehavior",
                    json!({"behavior":"default","eventsEnabled":true}),
                    None,
                )
                .await?;
            contexts.retain(|(epoch, _)| *epoch == key.0);
            contexts.insert(key);
        }
        Ok(())
    }

    pub async fn download(
        &self,
        page: PageId,
        reference: &Ref,
    ) -> Result<DownloadedFile, CoreError> {
        let lock = self.state.operation(page.clone());
        let _operation = lock.lock_owned().await;
        // Pin the target/session snapshot now: ownership checks below run against this
        // session only, and the closing target comparison uses this target, so a
        // mid-call navigation or target swap cannot lend the call another page's frame.
        let session = self.view.page_session(page.clone()).await?;
        let pinned_target = session.target_id.clone();
        let pinned_session = session.session.clone();
        self.enable_downloads().await?;
        // Subscribe after downloads are enabled and before the click — tiny/blob
        // downloads can finish before the click ack — and hold both targeted receivers
        // for the whole call: their unbounded channels drop nothing, unlike the scoped
        // broadcast relay whose ring can lag. The download pair is subscribed mirrored,
        // so the connection's broadcast keeps feeding the playwright target watcher and
        // the scoped relay while these receivers are held.
        let (mut begins, mut progresses) = self.view.download_events();
        let input = self.view.input(page.clone()).await?;
        // A stream that already closed before the click (connection churn while the
        // input was resolved) will never deliver an event; recreate the subscription
        // once, here only. After the click, a closed stream instead disables its
        // select branch below — recreating it then could lose the live download's guid.
        if targeted_closed(&mut begins) || targeted_closed(&mut progresses) {
            (begins, progresses) = self.view.download_events();
        }
        // Drop everything queued before our click. Another tab's or agent's download
        // (or a page auto-download) would otherwise be read first and pin the call to
        // the wrong GUID, after which the real events would be ignored.
        drain_queue(&mut begins);
        drain_queue(&mut progresses);
        // Signalled once our download is accepted (owned, or tentatively on an
        // inconclusive probe). The start bound covers click -> first accepted event;
        // once started, the larger completion bound applies.
        let accepted = Arc::new(tokio::sync::Notify::new());
        let notified = accepted.clone();
        let capture = async move {
            let mut guid = None::<String>;
            // Whether `guid` was proven owned by the pinned session. A tentative GUID
            // (probe inconclusive after its retry) may be replaced by a later event
            // this session owns.
            let mut owned = false;
            let mut begins_open = true;
            let mut progresses_open = true;
            loop {
                if !begins_open && !progresses_open {
                    // Both targeted streams closed after the click: no event can
                    // arrive on them, and recreating mid-download would lose the
                    // guid. Park here; the outer start deadline bounds the wait.
                    std::future::pending::<()>().await;
                    continue;
                }
                // Biased toward begins: a download's WillBegin is delivered before
                // its Progress, so when both are queued the guid must be accepted
                // before its first Progress is read. A closed stream (None)
                // disables only its own branch; it never fails the download.
                let received = tokio::select! {
                    biased;
                    event = begins.recv(), if begins_open => {
                        if event.is_none() { begins_open = false; }
                        event
                    }
                    event = progresses.recv(), if progresses_open => {
                        if event.is_none() { progresses_open = false; }
                        event
                    }
                };
                let Some(event) = received else {
                    continue;
                };
                match event.method.as_str() {
                    "Browser.downloadWillBegin" if !owned => {
                        if let Some(frame) = event.params["frameId"].as_str() {
                            // A click may create the iframe that initiates its
                            // download, so prove ownership live at the event — but
                            // only against the pinned session, never a freshly
                            // resolved page a target change could swap in. One
                            // inconclusive (non-Target) probe is retried once.
                            let mut probe = pinned_frame_owns(&pinned_session, frame).await;
                            if let Err(error) = &probe
                                && !matches!(error, CoreError::Target(_))
                            {
                                probe = pinned_frame_owns(&pinned_session, frame).await;
                            }
                            match probe {
                                Ok(true) => {
                                    if let Some(id) = event.params["guid"].as_str() {
                                        guid = Some(id.to_owned());
                                        owned = true;
                                        notified.notify_one();
                                    }
                                }
                                Ok(false) => {}
                                Err(error @ CoreError::Target(_)) => return Err(error),
                                Err(_) => {
                                    // Still inconclusive after the retry: take the
                                    // GUID tentatively (the Progress filePath plus
                                    // downloaded_file's on-disk check is
                                    // authoritative) only when nothing is bound; a
                                    // later owned WillBegin replaces it.
                                    if guid.is_none()
                                        && let Some(id) = event.params["guid"].as_str()
                                    {
                                        guid = Some(id.to_owned());
                                        notified.notify_one();
                                    }
                                }
                            }
                        }
                    }
                    "Browser.downloadProgress"
                        if guid.as_deref().is_some_and(|id| event.params["guid"] == id) =>
                    {
                        match event.params["state"].as_str() {
                            Some("canceled") => {
                                return Err(CoreError::Message("Download was canceled".into()));
                            }
                            Some("completed") => {
                                let path = event.params["filePath"].as_str().filter(|path| !path.is_empty())
                                    .ok_or_else(|| CoreError::Message("Download completed but the browser did not report the saved path".into()))?;
                                return downloaded_file(PathBuf::from(path)).await;
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        };
        let transfer = async {
            tokio::pin!(capture);
            // The renderer may wait on a download while acknowledging input; let either
            // completion path progress without making event observation depend on that ack.
            tokio::select! {
                result = input.click(reference, Default::default()) => { result?; capture.await }
                result = &mut capture => result,
            }
        };
        // Poll the transfer against a start deadline that is extended once the download
        // is known to have begun; a started transfer is then bounded only by the
        // completion allowance. Completion used to share the 60 s start bound, turning a
        // slow download into a "timed out" error whose retry clicked again and left the
        // first transfer canceled in history.
        let mut transfer = Box::pin(transfer);
        let deadline = tokio::time::sleep(DOWNLOAD_START_TIMEOUT);
        tokio::pin!(deadline);
        let started_signal = accepted.notified();
        tokio::pin!(started_signal);
        let mut began = false;
        let result = loop {
            tokio::select! {
                result = &mut transfer => break result,
                _ = &mut started_signal, if !began => {
                    began = true;
                    deadline.as_mut().reset(
                        tokio::time::Instant::now() + DOWNLOAD_COMPLETION_TIMEOUT,
                    );
                }
                _ = &mut deadline => {
                    break Err(if began {
                        CoreError::Message(format!(
                            "Download did not finish within {}ms after it started",
                            DOWNLOAD_COMPLETION_TIMEOUT.as_millis()
                        ))
                    } else {
                        CoreError::Message(
                            "Download timed out after 60000ms; check for a Save As dialog or a blocked download".into(),
                        )
                    });
                }
            }
        }?;
        if self.view.page(page.clone()).await?.target_id != pinned_target {
            return Err(crate::TargetError::PageTargetChanged(page).into());
        }
        Ok(result)
    }

    /// Pending selection is recoverable across calls, but only while its input's frame and
    /// session still belong to this live page. Never return a foreign profile's chooser.
    pub async fn pending_chooser(&self, page: PageId) -> Result<Option<FileChooser>, CoreError> {
        if !self.state.has_pending() {
            return Ok(None);
        }
        let root = self.view.page_session(page.clone()).await?;
        if let Some(error) = self.state.setup_error(&root.session_id) {
            return Err(CoreError::Message(format!(
                "File chooser interception failed: {error}"
            )));
        }
        for chooser in self.state.choosers() {
            match self
                .view
                .frame_session(page.clone(), chooser.frame.clone())
                .await
            {
                Ok(session)
                    if session.session_id() == Some(&chooser.session)
                        || chooser.session == root.session_id =>
                {
                    return Ok(Some(chooser));
                }
                Err(error @ CoreError::Target(_)) => return Err(error),
                _ => {}
            }
        }
        Ok(None)
    }

    /// Input acknowledgements can precede the UI-thread chooser notification. Give that
    /// handoff a small bounded observation window; ordinary pending-state reads never wait.
    pub async fn chooser_after_action(
        &self,
        page: PageId,
    ) -> Result<Option<FileChooser>, CoreError> {
        if !self.state.has_interception() && !self.state.has_pending() {
            return Ok(None);
        }
        let mut changes = self.state.changes();
        let deadline = tokio::time::sleep(Duration::from_millis(100));
        tokio::pin!(deadline);
        loop {
            if let Some(chooser) = self.pending_chooser(page.clone()).await? {
                return Ok(Some(chooser));
            }
            tokio::select! {
                () = &mut deadline => return Ok(None),
                result = changes.changed() => if result.is_err() { return Ok(None); },
            }
        }
    }

    pub async fn upload(
        &self,
        page: PageId,
        reference: Option<&Ref>,
        files: &[String],
    ) -> Result<(), CoreError> {
        let lock = self.state.operation(page.clone());
        let _operation = lock.lock_owned().await;
        // Admission precedes even local-path validation: a stale/foreign view must not turn
        // this interface into a filesystem existence probe through its error messages.
        self.view.page(page.clone()).await?;
        // Fail before clicking or consuming a chooser, so fixing a bad path is retryable.
        check_local_files(files).await?;
        if let Some(reference) = reference {
            if self.pending_chooser(page.clone()).await?.is_some() {
                return Err(CoreError::Message(
                    "A file chooser is already pending; omit ref to finish it".into(),
                ));
            }
            let resolved = self
                .view
                .observe(page.clone())
                .await?
                .resolve_ref(reference)
                .await?;
            let node = resolved
                .session
                .send_value(
                    "DOM.describeNode",
                    json!({"backendNodeId":resolved.backend_node_id}),
                )
                .await?;
            if is_file_input(&node["node"]) {
                let multiple = has_attribute(&node["node"], "multiple");
                return set_files(&resolved.session, resolved.backend_node_id, multiple, files)
                    .await;
            }
            // The opener can delegate to an ancestor/sibling frame (for example via
            // postMessage). Lease the page tree, rather than only the opener's subtree.
            let interception = self.view.page_session(page.clone()).await?.session;
            let mut lease = self.state.lease_interception(&interception).await?;
            let mut changes = self.state.changes();
            let wait = async {
                loop {
                    if let Some(chooser) = self.pending_chooser(page.clone()).await? {
                        return Ok::<_, CoreError>(chooser);
                    }
                    changes.changed().await.map_err(|_| {
                        CoreError::Message("File chooser event stream closed".into())
                    })?;
                }
            };
            let input = self.view.input(page.clone()).await?;
            let select = async {
                tokio::pin!(wait);
                let chooser = tokio::select! {
                    result = input.click(reference, Default::default()) => { result?; wait.await? }
                    result = &mut wait => result?,
                };
                self.select_chooser(page.clone(), &chooser, files).await
            };
            let result = tokio::time::timeout(CHOOSER_TIMEOUT, select)
                .await
                .map_err(|_| {
                    CoreError::Message(
                        "Upload control did not open a file chooser within 10000ms".into(),
                    )
                })?;
            lease.release().await?;
            result
        } else {
            let chooser = self.pending_chooser(page.clone()).await?.ok_or_else(|| {
                CoreError::Message(
                    "No file chooser is pending; provide a file input or upload-button ref".into(),
                )
            })?;
            self.select_chooser(page, &chooser, files).await
        }
    }

    /// Sets `files` on a file input the caller found itself, such as neo-playwright's
    /// `setInputFiles` on an element of its isolated world. A backend node id resolves only on
    /// the session of the target that holds the node, so `session` must be the endpoint the
    /// node was resolved in: the page's root session or a frame's session from
    /// [`crate::frames::FrameRegistry`]. Core admits `page` and trusts the caller that
    /// `session` belongs to it, the same split neo-playwright uses for every call of an
    /// operation.
    ///
    /// The rules are those of [`Self::upload`] with a file-input ref. Transfers on one page run
    /// one at a time, admission comes before any local-path check, every path must be a
    /// readable file, a single-file input refuses several files, and an empty `files` clears
    /// the selection. It neither opens nor finishes a file chooser.
    pub async fn upload_node(
        &self,
        page: PageId,
        session: &ProtocolSession,
        backend_node_id: i64,
        files: &[String],
    ) -> Result<(), CoreError> {
        let lock = self.state.operation(page.clone());
        let _operation = lock.lock_owned().await;
        self.view.page(page).await?;
        check_local_files(files).await?;
        let node = session
            .send_value("DOM.describeNode", json!({"backendNodeId":backend_node_id}))
            .await?;
        if !is_file_input(&node["node"]) {
            return Err(CoreError::Message(
                "Node is not a file input element".into(),
            ));
        }
        let multiple = has_attribute(&node["node"], "multiple");
        set_files(session, backend_node_id, multiple, files).await
    }

    async fn select_chooser(
        &self,
        page: PageId,
        chooser: &FileChooser,
        files: &[String],
    ) -> Result<(), CoreError> {
        let Some(node) = chooser.backend_node_id else {
            self.state.clear(chooser);
            return Err(CoreError::Message("This picker does not expose a file input; automated selection is currently unsupported".into()));
        };
        if files.len() > 1 && !chooser.multiple {
            return Err(CoreError::Message(
                "This file input accepts only one file".into(),
            ));
        }
        let session = self
            .view
            .frame_session(page.clone(), chooser.frame.clone())
            .await?;
        // Recheck after async admission: navigation or another selector must not replace the
        // request while a local file or a profile lookup is being awaited.
        if !self.state.choosers().contains(chooser) {
            return Err(CoreError::Message(
                "The file chooser is stale; open it again".into(),
            ));
        }
        // A page can remove or replace its hidden input without navigating. Do not leave a
        // dead request permanently blocking later opener refs; cardinality errors above
        // retain the request, while a missing/replaced native node requires opening it again.
        let node_info = session
            .send_value("DOM.describeNode", json!({"backendNodeId":node}))
            .await;
        match node_info {
            Ok(info) if is_file_input(&info["node"]) => {}
            Ok(_) => {
                self.state.clear(chooser);
                return Err(CoreError::Message(
                    "The chooser input changed; open the chooser again".into(),
                ));
            }
            Err(error) => {
                self.state.clear(chooser);
                return Err(error);
            }
        }
        let connected = PageJs::isolated(&session)
            .call::<bool>(node, "function() { return this.isConnected; }", &[])
            .await;
        match connected {
            Ok(true) => {}
            Ok(false) => {
                self.state.clear(chooser);
                return Err(CoreError::Message(
                    "The chooser input was removed; open the chooser again".into(),
                ));
            }
            Err(error) => {
                self.state.clear(chooser);
                return Err(error);
            }
        }
        if let Err(error) = set_files(&session, node, chooser.multiple, files).await {
            self.state.clear(chooser);
            return Err(error);
        }
        self.view.page(page).await?;
        self.state.clear(chooser);
        Ok(())
    }
}

/// Fails unless every path names a regular file this process can open. Callers run it after
/// admission and before touching the page.
async fn check_local_files(files: &[String]) -> Result<(), CoreError> {
    for file in files {
        let path = PathBuf::from(file);
        let metadata = tokio::fs::metadata(&path)
            .await
            .map_err(|error| CoreError::Message(format!("Cannot upload {file}: {error}")))?;
        if !metadata.is_file() {
            return Err(CoreError::Message(format!(
                "Upload path is not a file: {file}"
            )));
        }
        tokio::fs::File::open(&path).await.map_err(|error| {
            CoreError::Message(format!("Cannot read upload file {file}: {error}"))
        })?;
    }
    Ok(())
}

async fn set_files(
    session: &ProtocolSession,
    node: i64,
    multiple: bool,
    files: &[String],
) -> Result<(), CoreError> {
    if files.len() > 1 && !multiple {
        return Err(CoreError::Message(
            "This file input accepts only one file".into(),
        ));
    }
    session
        .send_value(
            "DOM.setFileInputFiles",
            json!({"backendNodeId":node,"files":files}),
        )
        .await?;
    // Chrome can treat an empty native file list as cancelling the chooser and preserve
    // its previous selection. Our explicit files=[] contract clears it; use the isolated
    // world so page-installed setters cannot observe or replace this internal operation.
    if files.is_empty()
        && !PageJs::isolated(session)
            .call::<bool>(
                node,
                "function() { if (this.files.length) { this.value = ''; this.dispatchEvent(new Event('input', { bubbles: true, composed: true })); this.dispatchEvent(new Event('change', { bubbles: true })); } return this.files.length === 0; }",
                &[],
            )
            .await?
    {
        return Err(CoreError::Message("Could not clear the file selection".into()));
    }
    Ok(())
}
fn has_attribute(node: &Value, name: &str) -> bool {
    node["attributes"]
        .as_array()
        .is_some_and(|attributes| attributes.chunks(2).any(|pair| pair[0] == name))
}
fn is_file_input(node: &Value) -> bool {
    node["nodeName"]
        .as_str()
        .is_some_and(|name| name.eq_ignore_ascii_case("input"))
        && node["attributes"].as_array().is_some_and(|attributes| {
            attributes.chunks(2).any(|pair| {
                pair.first().is_some_and(|name| name == "type")
                    && pair
                        .get(1)
                        .and_then(Value::as_str)
                        .is_some_and(|kind| kind.eq_ignore_ascii_case("file"))
            })
        })
}
async fn downloaded_file(path: PathBuf) -> Result<DownloadedFile, CoreError> {
    if !path.is_absolute() {
        return Err(CoreError::Message(
            "Browser reported a non-absolute download path".into(),
        ));
    }
    for _ in 0..20 {
        if let Ok(metadata) = tokio::fs::metadata(&path).await
            && metadata.is_file()
        {
            let filename = path
                .file_name()
                .ok_or_else(|| CoreError::Message("Download has no filename".into()))?
                .to_string_lossy()
                .into_owned();
            return Ok(DownloadedFile {
                path,
                filename,
                bytes: metadata.len(),
            });
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Err(CoreError::Message(format!(
        "Download completed but no file exists at {}",
        path.display()
    )))
}

/// Whether a targeted receiver is already disconnected (and drained) before the click.
/// An empty-but-open receiver is alive; a buffered event is consumed and counts as
/// alive, as any pre-click event is by construction not this call's download.
fn targeted_closed<T>(receiver: &mut mpsc::UnboundedReceiver<T>) -> bool {
    matches!(
        receiver.try_recv(),
        Err(tokio::sync::mpsc::error::TryRecvError::Disconnected)
    )
}

/// Drops everything already queued on a receiver. Only used before the click: after it,
/// every event may belong to this call.
fn drain_queue<T>(receiver: &mut mpsc::UnboundedReceiver<T>) {
    while receiver.try_recv().is_ok() {}
}

/// Whether `frame` appears in a `Page.getFrameTree` reply's `frameTree` value. Local
/// frames only: remote (cross-process) frames are absent from the tree.
fn frame_tree_owns(tree: &Value, frame: &str) -> bool {
    tree["frame"]["id"].as_str() == Some(frame)
        || tree["childFrames"]
            .as_array()
            .is_some_and(|children| children.iter().any(|child| frame_tree_owns(child, frame)))
}

/// Whether a `DOM.getDocument` node's subtree contains an embedding element for
/// `frame`. Mirrors the ownership walk `BrowserView::frame_session` uses to resolve
/// remote frames, but reads only the document it is given.
fn document_owns_frame(node: &Value, frame: &str) -> bool {
    if matches!(
        node["nodeName"].as_str(),
        Some("IFRAME" | "FRAME" | "OBJECT" | "EMBED" | "FENCEDFRAME")
    ) && node["frameId"].as_str() == Some(frame)
    {
        return true;
    }
    for key in ["children", "shadowRoots"] {
        if node[key]
            .as_array()
            .is_some_and(|items| items.iter().any(|child| document_owns_frame(child, frame)))
        {
            return true;
        }
    }
    node.get("contentDocument")
        .is_some_and(|document| document_owns_frame(document, frame))
}

/// Frame ownership against the session pinned at `download` entry — never a freshly
/// resolved page, so a target change mid-click cannot lend this call another target's
/// frame. `Ok(true)` proves the frame belongs to the pinned page (its local frame
/// tree, or a remote frame's embedding element in its document); `Ok(false)`
/// conclusively does not. Errors propagate untouched: the caller fails fast on
/// `Target` errors and tentatively accepts on any other, inconclusive failure.
async fn pinned_frame_owns(pinned: &ProtocolSession, frame: &str) -> Result<bool, CoreError> {
    let tree = pinned.send_value("Page.getFrameTree", json!({})).await?;
    if frame_tree_owns(&tree["frameTree"], frame) {
        return Ok(true);
    }
    // Remote frames can be absent from getFrameTree; their embedding element in the
    // pinned document is the remaining pinned-only proof.
    let document = pinned
        .send_value("DOM.getDocument", json!({"depth": -1, "pierce": true}))
        .await?;
    Ok(document_owns_frame(&document["root"], frame))
}

#[cfg(test)]
mod tests;
