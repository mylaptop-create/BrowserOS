//! Reliable cleanup of finished-agent browser tabs.
//!
//! Releasing a session's tab ownership stamps the ledger but never closes the
//! Chrome tab. This reconciliation sweep closes any tab that was agent-owned but
//! now has no live owner, once the retention window has elapsed, sparing the tab the
//! user is currently viewing. A tab an open failed to set up leaves on `about:blank`:
//! it never became the page the task wanted, so it holds no content and is failure
//! residue, closed after a much shorter blank grace instead of crowding the tab strip
//! for the full retention window. It is idempotent and only acts on tabs the browser
//! still reports open, so it survives crashes, disconnects, ungrouped tabs, and
//! popup children.

use crate::{db::SessionTabLedger, error::AppResult, services::browser::BrowserService};
use browseros_core::PageId;
use std::{collections::HashMap, time::Duration};
use tracing::warn;

/// The url of a tab that never navigated anywhere: what an open leaves behind when its
/// setup failed before the task's page loaded.
const BLANK_URL: &str = "about:blank";

/// One tab the browser currently reports open.
struct LiveTab {
    tab_id: i64,
    is_active: bool,
    /// The live page is still the blank tab an open starts on, so it holds nothing a
    /// person or a task could want.
    is_blank: bool,
}

/// Whether the reported url is an empty tab: `about:blank`, or no url at all. Exactly
/// these are failure residue; a real page (`chrome://newtab`, a navigated tab) is never
/// blank even when it looks empty, so it keeps the retention grace.
fn is_blank_url(url: &str) -> bool {
    let url = url.trim();
    url.is_empty() || url == BLANK_URL
}

/// The latest release stamp still inside `grace`: a tab released before this instant has
/// outlived it.
fn cutoff(now: i64, grace: Duration) -> i64 {
    now.saturating_sub(i64::try_from(grace.as_millis()).unwrap_or(i64::MAX))
}

/// The ledger cutoff for the extra blank-tab pass, or `None` when that grace is off
/// (zero), in which case the sweep lists the ledger once and works on the retention grace
/// alone.
fn blank_cutoff(now: i64, blank_grace: Duration) -> Option<i64> {
    (!blank_grace.is_zero()).then(|| cutoff(now, blank_grace))
}

/// The tabs to close this pass. Each tab is judged against its own grace: the retention
/// grace for any orphaned owned tab, the shorter blank grace only for a tab the browser
/// still reports on `about:blank`. An active tab is spared and closed on a later pass once
/// the person moves off it; an orphaned tab the browser no longer lists is already gone and
/// needs nothing; a tab with a live owner is not in either ledger listing at all.
fn tabs_to_close(retention_orphans: &[i64], blank_orphans: &[i64], live: &[LiveTab]) -> Vec<i64> {
    live.iter()
        .filter(|tab| !tab.is_active)
        .filter(|tab| {
            retention_orphans.contains(&tab.tab_id)
                || (tab.is_blank && blank_orphans.contains(&tab.tab_id))
        })
        .map(|tab| tab.tab_id)
        .collect()
}

/// Closes finished-agent tabs whose grace has elapsed, returning how many closed. A tab
/// still on `about:blank` uses `blank_grace` (`Duration::ZERO` disables that extra pass);
/// every other tab uses `cleanup_grace`. Browser errors (unreachable or a failed listing)
/// abort the pass harmlessly; the next tick retries once the browser is reachable again.
pub async fn sweep_orphaned_tabs(
    session_tabs: &SessionTabLedger,
    browser: &BrowserService,
    now: i64,
    cleanup_grace: Duration,
    blank_grace: Duration,
) -> AppResult<usize> {
    let retention_cutoff = cutoff(now, cleanup_grace);
    // The ledger query is a cutoff over release stamps, so the two graces are read as two
    // listings rather than one narrowed cutoff: taking the shorter one for both would
    // consider retention tabs far too early. Each listing is still a single query, and the
    // second is skipped when it cannot add a tab the first does not already cover.
    let orphaned = session_tabs
        .list_orphaned_owned_tabs(retention_cutoff)
        .await?;
    let blank_orphaned = match blank_cutoff(now, blank_grace) {
        Some(cutoff) if cutoff > retention_cutoff => {
            session_tabs.list_orphaned_owned_tabs(cutoff).await?
        }
        _ => Vec::new(),
    };
    if orphaned.is_empty() && blank_orphaned.is_empty() {
        return Ok(0);
    }
    let Some(session) = browser.session().await else {
        return Ok(0);
    };
    let pages = match session.pages.list().await {
        Ok(pages) => pages,
        Err(error) => {
            warn!(error = %error, "agent tab cleanup could not list tabs");
            return Ok(0);
        }
    };
    let live: Vec<LiveTab> = pages
        .iter()
        .map(|page| LiveTab {
            tab_id: page.tab_id.0,
            is_active: page.is_active,
            is_blank: is_blank_url(&page.url),
        })
        .collect();
    let page_by_tab: HashMap<i64, PageId> = pages
        .iter()
        .map(|page| (page.tab_id.0, page.page_id.clone()))
        .collect();

    // The candidate set is a snapshot; between it and the close a live session
    // could reclaim a tab or the user could bring one to the foreground. Re-check
    // both the instant before each close to shrink that window to a negligible
    // residual (CDP has no atomic close-if-unowned-and-inactive). The freshest
    // foreground read is a single `get_active` taken just before the loop.
    let foreground = session
        .pages
        .get_active()
        .await
        .ok()
        .flatten()
        .map(|page| page.tab_id.0);

    let mut closed = 0;
    for tab_id in tabs_to_close(&orphaned, &blank_orphaned, &live) {
        let Some(page_id) = page_by_tab.get(&tab_id) else {
            continue;
        };
        if Some(tab_id) == foreground {
            continue;
        }
        if session_tabs.open_owner_exists(tab_id).await? {
            continue;
        }
        match session.pages.close(page_id.clone()).await {
            Ok(()) => closed += 1,
            Err(error) => warn!(tab_id, error = %error, "agent tab cleanup close failed"),
        }
    }
    Ok(closed)
}

#[cfg(test)]
mod tests {
    use super::{LiveTab, blank_cutoff, is_blank_url, tabs_to_close};
    use crate::db::{DATABASE_FILENAME, Database, SessionTabLedger};
    use std::time::Duration;

    fn tab(tab_id: i64, is_active: bool, is_blank: bool) -> LiveTab {
        LiveTab {
            tab_id,
            is_active,
            is_blank,
        }
    }

    fn page(tab_id: i64, is_active: bool) -> LiveTab {
        tab(tab_id, is_active, false)
    }

    fn blank(tab_id: i64, is_active: bool) -> LiveTab {
        tab(tab_id, is_active, true)
    }

    #[test]
    fn closes_a_blank_orphan_once_the_blank_grace_elapses() {
        // Released past the short blank grace but still inside retention: the blank
        // listing alone carries it.
        assert_eq!(tabs_to_close(&[], &[11], &[blank(11, false)]), vec![11]);
    }

    #[test]
    fn keeps_a_blank_orphan_inside_the_blank_grace() {
        // Released before the retention cutoff but after the blank one, so neither
        // listing names it.
        assert!(tabs_to_close(&[], &[], &[blank(12, false)]).is_empty());
    }

    #[test]
    fn keeps_a_non_blank_orphan_inside_the_retention_grace() {
        // Past the blank grace, but a real page gets no shortening.
        assert!(tabs_to_close(&[], &[13], &[page(13, false)]).is_empty());
    }

    #[test]
    fn spares_the_active_blank_orphan() {
        // The person is looking at it; a later pass closes it once they move off.
        assert!(tabs_to_close(&[21], &[21], &[blank(21, true)]).is_empty());
    }

    #[test]
    fn closes_non_blank_orphans_on_the_retention_grace_as_before() {
        assert_eq!(tabs_to_close(&[31], &[], &[page(31, false)]), vec![31]);
        // An active retention-aged tab is still spared.
        assert!(tabs_to_close(&[32], &[], &[page(32, true)]).is_empty());
    }

    #[test]
    fn skips_tabs_the_browser_no_longer_lists() {
        assert!(tabs_to_close(&[41], &[41], &[page(42, false)]).is_empty());
    }

    #[tokio::test]
    async fn a_blank_tab_a_live_session_still_owns_is_never_a_candidate() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let ledger =
            SessionTabLedger::new(Database::open(dir.path().join(DATABASE_FILENAME)).await?);
        // An open row is a live owner, so both listings exclude it even though the
        // browser reports a blank tab: an agent may still reuse it.
        ledger.enqueue_claim_tab_for_session(
            51,
            None,
            "session-a".to_string(),
            "agent-a".to_string(),
            10,
        );
        ledger.drain_writes().await;
        let retention = ledger.list_orphaned_owned_tabs(1_000).await?;
        let blank_orphaned = ledger.list_orphaned_owned_tabs(500).await?;
        assert!(retention.is_empty() && blank_orphaned.is_empty());
        assert!(tabs_to_close(&retention, &blank_orphaned, &[blank(51, false)]).is_empty());
        Ok(())
    }

    #[test]
    fn a_disabled_blank_grace_runs_the_retention_pass_only() {
        // Zero means off, so no blank listing is made.
        assert_eq!(blank_cutoff(1_000, Duration::ZERO), None);
        assert_eq!(
            blank_cutoff(1_000, Duration::from_secs(10 * 60)),
            Some(1_000 - 600_000)
        );
        // Without a blank listing a blank tab inside retention stays...
        assert!(tabs_to_close(&[], &[], &[blank(61, false)]).is_empty());
        // ...and one past retention still closes.
        assert_eq!(tabs_to_close(&[62], &[], &[blank(62, false)]), vec![62]);
    }

    #[test]
    fn only_the_empty_tab_url_counts_as_blank() {
        assert!(is_blank_url("about:blank"));
        assert!(is_blank_url(" about:blank "));
        // A listing with no url at all is the same empty tab.
        assert!(is_blank_url(""));
        assert!(is_blank_url("   "));
        // Anything the browser actually navigated to is a real page.
        assert!(!is_blank_url("https://example.com"));
        assert!(!is_blank_url("chrome://newtab"));
        assert!(!is_blank_url("about:blank#done"));
    }
}
