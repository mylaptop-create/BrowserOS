# Status board — BrowserOS neo patched `0.0.108`

Last updated: 2026-12-19 · branch `neo/0.0.108-patched` · installed binary sha `5e8f44773d51211a…`
(suites: core 507, cdp 30, mcp 280, claw-server 1075, canonical 53, routes 56). Live v2 benches on this
binary: background 4/4, parallel 3 and 5 all pages, groups 3/3 (0 cross-contamination, 0 colour),
windows unchanged, ids 8/8 — clean and at 19–25 concurrent tabs. Rollback `0.0.105` untouched.

Legend: ✅ fixed & verified live · 🧪 fixed, unit/integration green, live re-gate pending ·
⛔ known residual (tracked) · 🅿️ parked by design

## Fixed and verified

| # | Issue | Root cause | Evidence |
|---|---|---|---|
| 1 | Parallel opens fail (`no session with given id`, `No target with given id`) | GUI Chromium creates agent tabs dormant; `(tabId,targetId)` pair replaced ~20 ms after creation, so first navigation on the preliminary session dies | live gates seq 7/7, par3 3/3, par5 5/5 |
| 2 | Session poisoning after a dropped tab | cached session reused after target death; probe applied to foreign pages; `DropForget` eviction reverted by future drop | core 486/486, live re-open ok |
| 3 | `tabs list` returned 0 pages | listing projection required placement/context meta that upstream `#4048` no longer emits | live list returns all pages + groups |
| 4 | Default session groups never created | `neo.toml` had `grouping = "explicit"` since Dec 13 **and** creation receipt was lost on load-time pair-swap | fresh tab lands in group `D68F4FC9…`, startup log `tab_grouping="auto"` |
| 5 | `about:blank` leaks on failed opens | failed bound open left the created tab behind | raw close in `discard_failed_open`, register-failure close; sweep 20 s |
| 6 | Download tool: 44–60 s, double download, `USER_CANCELED`, "Download event stream lost" | untargeted/unbounded event receivers, relay died on transient admission errors | targeted unbounded receivers pinned pre-click; relay exits only on terminal scope errors |
| 7 | Waste sessions ("No page yet" cards) | every legacy initialize persisted a task row; dead-handle successors always persisted | lazy ephemeral-until-real-work sessions, dead-handle intent, handle reservation only when persisted |
| 8 | Cockpit listed empty sessions | dispatch-backed sessions always listed | pageless sessions filtered (help-waiting exempt), fast expiry 60–120 s |
| 9 | Group colour on create ignored | create reply did not apply requested colour | follow-up `updateTabGroup` + contract test |
| 10 | Restart killed child Chromium | default `KillMode` | `KillMode=mixed`, `TimeoutStopSec=120s`; sentinels survived two restarts |
| 11 | Tab restore lost on restart | restore pref off | `session.restore_on_startup=1` (+ `exit_type=Normal` while stopped) |
| 12 | Queue timeouts too short for heavy pages | 30 s open-gate queue | `NEO_OPEN_QUEUE_TIMEOUT_MS=180000` |

## Open / in progress

| # | Issue | State |
|---|---|---|
| 13 | Cold-session open under multi-agent contention: `Page.enable` timeout ~22 s | ✅ fixed & verified live — one admission-level setup-timeout retry + detach; cold stress 12/12 (max 3.7 s, second-read 12/12), gates 7/7 · 3/3 · 5/5, live download 1.9 s on sha `7983ecd3…` (2026-12-18, clean window). Harness now closes its pages: leaked orphans from earlier harness runs had crowded the window to ~42 tabs and caused the 0/12–4/12 runs (not a binary regression) |
| 14 | Tab-group colour shift on **create** (blue→grey, red→blue, green→red) | ✅ verified exact on `5e8f4477…` — 9/9 colours round-trip through create and update, 3/3 concurrent creates exact. The earlier "shift" report came from a bench that compared a colour it never sent; the create path now also re-reads the group from a fresh listing after each update instead of trusting the update reply, and the host prefers the stored (explicit) colour over the slug default when it adopts a group |
| 15 | C3: close tab on failed bound open | 🅿️ parked — safety tests pin "nothing closed"; orphan sweep covers leaks |
| 16 | MCP `download` tool | ✅ re-fixed & unit-pinned — start (60 s) vs completion (30 min) bounds, pre-click queue drain, tentative-GUID replacement, download events mirrored to the broadcast (playwright watcher no longer blinded) |
| 17 | PR #4035 upstream | ⛔ now `CONFLICTING` after upstream moved past `8748f36cc`; refresh by rebasing this branch or open a follow-up PR |
| 18 | Dead-handle successor tombstone | ✅ rebind_replacement CAS (ephemeral successors fast-expire, then every resend minted a session) |
| 19 | Promotion before durable start | ✅ demote() rollback on DB error |
| 20 | Fast-expiry TOCTOU | ✅ idle + dispatch re-check immediately before remove |
| 21 | Group colour update after create | ✅ one retry, then tolerate (no duplicate group on retry) |
| 22 | DropForget eviction on any timeout/cancel | ✅ a drop now only suspects death and confirms it with one `Target.getTargetInfo` read (2 s) on the raw connection; live sessions survive, refused-as-gone ones are forgotten; both fates unit-pinned |
| 23 | Context-scoped fail-open when scope has no `browser_context_id` | 🧭 reviewed, intentionally kept — `page_matches`/`eligible` treat absent meta as compatible by design (mid-load listings omit it; Default capture has no context). `eligible` still pins profile identity strictly; making `scope.context()?` mandatory here would break Default-profile capture that the suite pins. Revisit only if a live case shows a cross-context admit |
| 24 | `reregister_during_load` strict while `adopt_by_tab` relaxed | ✅ shared absent-compatible predicate (`absent_compatible_differs`), unit-pinned |
| 25 | Receipt removed before fallible reinsert | ✅ `replace_created_page`: guard checked and the swap done under one write lock, so a refusal keeps the old pin |
| 26 | Group-join retry aborts early on retryable `Ok(None)` | ✅ retryable join + `Ok(None)` resolution now re-polls freshness and spends the 5-attempt budget instead of failing the open |
| 27 | Stale window carried across rebind | ✅ a window is carried only for the same tab id; unit-pinned (new tab, same tab, real move) |
| 28 | Task summary declared before promotion lost on the stateless path | ✅ summary moved onto `Session` (set/pending/take), flushed after a successful resolution, follows a successor; legacy copy kept for sustain-after-reap; fresh-service test |
| 29 | `tabs list` replaced its hidden-count message with "(no open pages)" | ✅ an empty view keeps the listing tool's own text (the only place the outside-scope count exists); "(no open pages)" only when no text at all; tested |
| 30 | Ephemeral mint could silently replace a live session (blind `insert`) | ✅ both mint points go through `publish_minted`/`entry()`: occupied id warns, gives back the conversation label and returns the owning session; tests both persist modes |
| 31 | Sweep queried the tab ledger past queued writes | ✅ `drain_writes()` FIFO barrier immediately before the narrowed ledger read; regression test with a still-queued claim |
| 32 | Degraded cockpit dropped help-waiting pageless sessions | ✅ bounded `help_waiting_until` on the session (set on request, refreshed per chunk, capped by the registry, cleared on end); the degraded filter keeps them; tests at query and session level |
| 33 | `tabs` hidden count disclosed other profiles'/tasks' totals | ✅ counted from `hidden_in_other_windows` (same profile/context, eligible window excluded by the pin; 0 unbound); visible projection unchanged; test both directions |
| 34 | Tab-group contract case could not tell membership | ✅ unique `contract-group-<color>` titles + exact page-set membership on the group's own line, create reply and list read-back; Biome/tsc clean |
| 35 | Agent tabs stay `about:blank` while the browser window is in the background; they load only when the human visits the window | ✅ **fixed** — measured root cause: a background-created tab's renderer starts only on a real WebContents **Show**; `Browser.activateTab` is the only lever (and a no-op when the tab is already active, which grouping often leaves it). Attach now re-reads the page for a **fresh** tab id, activates only agent-created pages, confirms `isActive` via `getTabInfo` (1.5 s), forces a neighbour→ours switch when the tab was already active, retries `Page.enable` once after a Show, and caps the budget at 3 enables. Activation now measured `Page.enable` in **3 ms** vs an 8 s/25 s+ timeout. Adopted/user tabs are never activated, including on retries |
| 36 | Failed opens leaked `about:blank` tabs for the full 24 h retention, crowding the window until every open slowed to 25–41 s | ✅ **fixed** — new `[tabs] blank_close_after_minutes` (default 10, 0 disables); the orphan sweep judges each tab against its own grace and closes blank failure residue after the short one. Live-owned, active and real-page tabs are never candidates |
| 37 | `tabs new` handed back dead page ids (`Unknown page N`) after the ~20 ms `(tabId,targetId)` pair swap; a group id minted on such a page changed within a second | ✅ **fixed** — blank tabs (every fresh agent tab is `about:blank` during the swap) now rebind to the original page id through a window-partitioned, count-equal, in-grace group pairing; both old ids must be absent, ambiguity allocates; the dead `else if false` branch is gone. `tab_groups create` re-reads and re-resolves a vanished group id by unique title + members, never creates a second group |
| 38 | Agents could not work in groups: first page of a session silently ungrouped; an agent's own `tab_groups create` did not become its session group (task split in two); `tab_groups close` always errored after pages were closed; group line hid the window | ✅ **fixed** — creation receipt retried once after `pages.list()`; own-title create/update adopted as the current group only when every member is owned by this conversation, with the previous scoped placement detached; `close` on an already-closed group answers success; the group line now names its window before the member list |
| 39 | A stale or other-window explicit `groupId` aborted the whole open (`group_out_of_scope`, no page created) | ✅ **fixed for unscoped views** — an explicit id that the whole-browser listing does not contain opens ungrouped with the promised note; a group that was open at the start and vanished mid-open still fails typed, and a bound view still refuses before dispatch (a filtered listing cannot tell "closed" from "out of scope" without leaking scope) |
| 40 | Stray browser windows: raw `Target.createTarget {newWindow:true}` created a window invisibly; a momentarily ineligible window made `tabs new` silently create one | ✅ **fixed** — raw `newWindow:true` is refused with `new_window_not_allowed`; the default-window plan re-reads the catalog and answers `window_unavailable` when a window of the profile exists but is ineligible; only a genuinely windowless profile creates one, through a profile-keyed process-wide single flight, and the reply says `opened page N in new window W`. `windows close` refuses the last window of the profile when it holds tabs this task does not own (`last_window_in_use`) |
| 41 | Parallel agents convoy on one creation lock (`BROWSEROS_SERIAL_OPENS=1` held across the load) | 🧪 **reduced, not removed** — measured on `5e8f4477…`: parallel 3 × 2 = 6/6 in 7.1 s, parallel 5 × 2 = 10/10 in 9.3 s, and at 19–25 concurrent tabs background 4/4 max 1.38 s with no blanks (the old binary took 25–41 s per open in that range). Creations are still serialized (structural cap of 1) and the open gate is still keyed by profile, so cross-agent fairness is FIFO |

## Environment notes

- Disk pressure on the build host repeatedly breaks builds (`ENOSPC`, rustc killed,
  `index.lock`). Keep ≥10 GB free before a release build.
- Profile/context ids churn per boot — never hardcode; read ports live from
  `~/.config/browser-claw/.browseros/config.json`.
- Never start the browser by hand; one `systemctl --user restart` at a time, never
  back-to-back.
- A finished task's tabs are *retained* (by design), and every MCP session gets its own
  group, so a harness that does not close its pages fills the shared window: ~40 tabs
  included, cold opens stall at ~43 s on `Page.enable` and replacement races increase
  (`page_target_changed`, `Unknown page`). `gates.py` and `cold.py` now close every page
  they open (cold also on failure) and `gates.py` counts tabs from the listing text.
