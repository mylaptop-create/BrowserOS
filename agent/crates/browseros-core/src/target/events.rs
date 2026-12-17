//! Bound event streams expose only admitted page endpoints and download GUIDs whose initiating
//! frame belongs to the captured scope. A relay exits as soon as its last subscriber drops.
use super::*;
use std::collections::HashSet;
use tokio::sync::mpsc;

impl BrowserView {
    /// Targeted (unbounded, drop-nothing) receivers for the two browser-wide download
    /// events, on this view's connection. `FileTransfers::download` subscribes through
    /// here after enabling downloads and before its click, and holds both receivers for
    /// the whole call: the scoped broadcast relay below filters through a 128-slot ring
    /// whose lag can lose `Browser.downloadWillBegin` before a click returns, while an
    /// unbounded targeted channel cannot lag.
    pub(crate) fn download_events(
        &self,
    ) -> (
        mpsc::UnboundedReceiver<CdpEvent>,
        mpsc::UnboundedReceiver<CdpEvent>,
    ) {
        (
            self.session
                .cdp_events_targeted_mirrored("Browser.downloadWillBegin"),
            self.session
                .cdp_events_targeted_mirrored("Browser.downloadProgress"),
        )
    }
    pub(super) fn scoped_events(&self) -> broadcast::Receiver<Arc<CdpEvent>> {
        // Only a genuinely unbound view (older native, host infrastructure) gets the global
        // stream. A capture that failed, including an unusable default, relays nothing.
        if matches!(self.capture, Ok(None)) {
            return self.session.cdp_events();
        }
        let (sender, receiver) = broadcast::channel(128);
        let mut source = self.session.cdp_events();
        let view = self.clone();
        tokio::spawn(async move {
            let mut downloads = HashSet::new();
            loop {
                let event = tokio::select! {
                    _ = sender.closed() => break,
                    event = source.recv() => match event {
                        Ok(event) => event,
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    },
                };
                let admitted = tokio::select! {
                    _ = sender.closed() => break,
                    admitted = view.admit_event(&event,&mut downloads) => admitted,
                };
                match admitted {
                    Ok(true) => {
                        if sender.send(event).is_err() {
                            break;
                        }
                    }
                    Ok(false) => {}
                    // Transient per-event admission failures (a page snapshot racing
                    // navigation, a transient getFrameTree refusal) skip this event
                    // and keep relaying. Terminal scope failures (profile gone,
                    // target replaced, connection epoch changed) exit the relay so
                    // subscribers learn the capture is stale instead of waiting
                    // forever — pinned by the stale-context projection test.
                    Err(error) => {
                        let terminal = matches!(
                            error,
                            CoreError::Target(
                                TargetError::ProfileGone(_) | TargetError::PageTargetChanged(_)
                            ) | CoreError::Cdp(
                                browseros_cdp::CdpError::ConnectionEpochChanged { .. }
                            )
                        );
                        if terminal {
                            break;
                        }
                    }
                }
            }
        });
        receiver
    }
    async fn admit_event(
        &self,
        event: &CdpEvent,
        downloads: &mut HashSet<String>,
    ) -> Result<bool, CoreError> {
        self.validate_live().await?;
        if let Some(session) = &event.session_id {
            let Some(page) = self
                .session
                .pages
                .page_for_session(&SessionId::from(session.as_str()))
                .await
            else {
                return Ok(false);
            };
            return Ok(self.page(page.page_id).await.is_ok());
        }
        match event.method.as_str() {
            "Browser.downloadWillBegin" => {
                let Some(frame) = event.params["frameId"].as_str() else {
                    return Ok(false);
                };
                // Per-page failures skip that page only: one tab mid-navigation or
                // mid-attach must neither abort admission for this event nor kill
                // the relay before the page that owns the frame is reached. The sweep
                // runs twice: a transient per-page failure (a page snapshot racing
                // navigation, a refused getFrameTree) that skipped the owning page on
                // the first pass is retried, instead of dropping the GUID and with it
                // every later downloadProgress event for this download.
                for _attempt in 0..2 {
                    let Ok(listing) = self.list_pages().await else {
                        continue;
                    };
                    for page in listing.pages {
                        let Ok(session) = self.page_session(page.page_id.clone()).await else {
                            continue;
                        };
                        let Ok(tree) = session
                            .session
                            .send_value("Page.getFrameTree", json!({}))
                            .await
                        else {
                            continue;
                        };
                        // Remote frames can be absent from getFrameTree. Resolve their DOM owner
                        // through this same captured page capability before admitting a GUID.
                        let belongs = contains_frame(&tree["frameTree"], frame)
                            || self
                                .frame_session(page.page_id.clone(), crate::FrameId(frame.into()))
                                .await
                                .is_ok();
                        if belongs && let Some(guid) = event.params["guid"].as_str() {
                            downloads.insert(guid.into());
                            return Ok(true);
                        }
                    }
                }
                Ok(false)
            }
            "Browser.downloadProgress" => Ok(event.params["guid"]
                .as_str()
                .is_some_and(|guid| downloads.contains(guid))),
            _ => Ok(false),
        }
    }
}
