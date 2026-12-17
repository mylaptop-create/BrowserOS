# Status board — BrowserOS neo patched `0.0.108`

Last updated: 2026-12-17 · branch `neo/0.0.108-patched` · binary sha `79f05ef5246e…`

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
| 13 | Cold-session open under multi-agent contention: `Page.enable` timeout ~22 s | 🧪 fixed in code — one admission-level setup-timeout retry (activate+attach re-run; only idempotent enables ran) + failed attachment detached; awaiting live re-gate on a quiet-ish browser |
| 14 | Tab-group colour off-by-one (blue→grey, red→blue, green→red) | ⛔ Chromium CDP handler, outside this tree; live contract test pins it |
| 15 | C3: close tab on failed bound open | 🅿️ parked — safety tests pin "nothing closed"; orphan sweep covers leaks |
| 16 | MCP `download` tool | ✅ re-fixed — start (60 s) vs completion (30 min) bounds, pre-click queue drain, tentative-GUID replacement, download events mirrored to the broadcast (playwright watcher no longer blinded) |
| 17 | PR #4035 upstream | ⛔ now `CONFLICTING` after upstream moved past `8748f36cc`; refresh by rebasing this branch or open a follow-up PR |
| 18 | Dead-handle successor tombstone | ✅ rebind_replacement CAS (ephemeral successors fast-expire, then every resend minted a session) |
| 19 | Promotion before durable start | ✅ demote() rollback on DB error |
| 20 | Fast-expiry TOCTOU | ✅ idle + dispatch re-check immediately before remove |
| 21 | Group colour update after create | ✅ one retry, then tolerate (no duplicate group on retry) |
| 22 | DropForget eviction on any timeout/cancel | ⛔ next: evict only on observed session-gone; probes/reads currently arm eviction on cancellation (audit 2026-12-17) |
| 23 | Context-scoped fail-open when scope has no `browser_context_id` | ⛔ next: fail closed (`scope.context()?`) in eligible/project_reply paths |
| 24 | `reregister_during_load` strict while `adopt_by_tab` relaxed | ⛔ next: same absent-compatible predicate |
| 25 | Receipt removed before fallible reinsert | ⛔ next: swap under one write lock |
| 26 | Group-join retry aborts early on retryable `Ok(None)` | ⛔ next: use the 5-attempt budget |
| 27 | Stale window carried across rebind | ⛔ next: carry only when same tab and meta absent |

## Environment notes

- Disk pressure on the build host repeatedly breaks builds (`ENOSPC`, rustc killed,
  `index.lock`). Keep ≥10 GB free before a release build.
- Profile/context ids churn per boot — never hardcode; read ports live from
  `~/.config/browser-claw/.browseros/config.json`.
- Never start the browser by hand; one `systemctl --user restart` at a time, never
  back-to-back.
