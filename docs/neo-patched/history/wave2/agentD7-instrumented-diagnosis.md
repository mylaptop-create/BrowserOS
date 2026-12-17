# D7 — Instrumented diagnosis + fix-v4 for the bound-path parallel-open HANG

**Date:** 2026-12-13 · **Agent:** D7
**Verdict: stall site PROVEN locally; `fix-v4.patch` ready (3 files, +163/−3 vs pin+D2+D5v2+D6v3). New tests fail pre-fix (bounded 10 s timeouts) / pass post-fix; full `browseros-core` (446) + `browseros-mcp` (272) suites green on VPS. Local binary restored to pin105-v4 (`4d9d53c0…`) and verified serving; no other local change left behind.**

Numbering note: the brief's "pin105-v3 (sha 4d9d53c0…)" is the binary E2f/E3g call **pin105-v4** (lineage pin+D2+D5v2+D6v3); the E2 `pin105-v3` file is `d20c08c8…` (pin+D2+D5v2, D6-labbed PASS). All D7 stages used `4d9d53c0…` (the installed binary), staged on VPS from `agentE2-release-build/bin/browseros-claw-server-patched-pin105-v4`.

## Stage 1 — Lab (VPS, bound pin105-v4): PASS, no repro

VPS `instabox-mylaptop-free-vps` (`herdr-ibx-mylaptop`), `/data/home/neo-test-d3` runner (D3 script), sidecar `instance.browseros_version="0.53.0.2"` (bound forced), Chromium `/data/home/neo-test-w3-03/browseros/browserclaw`, fresh temp profile per run, `CLAW_LOG=debug`. Build-lock: `mkdir /data/home/wave2/.build-lock-d7` (the pre-existing `/data/home/wave2/.build-lock` is a stale plain file from w2-10, not overwritten), released after Stage 3 `cargo clean`.

| Run | Result |
|---|---|
| r1 standard bound (single + parallel-3+snapshots) | **PASS** — verdict `pass:true`, 3/3 parallel ok_snap (391 ms), fetches 4/4, blanks MCP/CDP delta 0 (`logs/stage1-r1-results.json`) |
| s1 stress bound (6× parallel-3 = 18 opens) | **PASS** — `ok_snap 18/18`, final blanks [1] only, 18/18 fetches (`logs/stage1-s1-results.json`) |

Lab lacks the local precondition (same conclusion as D3/D6). → Stage 2.

## Stage 2 — Instrumented local run: exact stall site

**Build:** pin4 tree (`src-pin4`, v0.0.105) + instrumentation (`instrument.patch`, 6 files) in docker `ubuntu:24.04` on VPS → `browseros-claw-server-d7instr` sha `e803d4ba…`, marker `=0.0.105;` ×1, GLIBC max 2.39 (`logs/build-instr-run.log`). Tracing: file-append `D7TRACE` lines to `/tmp/opencode/d7-trace.log` (+ stderr) at createTab reply, `project_reply` listing, adopt/adopt-by-tab, `resolve_committed_creation` listing+candidates, setup/`fresh_creation_ready` attempts, creation-lock + open-gate acquire/release, `load_opened` entry/exit, goto/`send_navigation` milestones, `fresh_during_load`, session-admitted steps, and **every CDP send** (`SEND_BEGIN`/`SEND_WRITTEN`/`SEND_REPLY`+elapsed in `browseros-cdp`).

**Swap (authorized procedure):** owner file `/tmp/opencode/neo-owner.json` (D7) → backup installed binary to `…/bin/browseros-claw-server.bak-d7preinstr` (sha `4d9d53c0…` verified both sides) → one `systemctl --user stop` (20 s) → same-dir temp + atomic rename → one `start` → MainPID 893489, `initialize` 200/`0.0.105`, claw pid from 0.0.105 path (`logs/swap-in.log`). Fixture server own PID on 18080.

**Run (persistent session, `scripts/d7_local.py`): single-open control FIRST, then parallel-×3 ONCE.**

| Step | Result |
|---|---|
| baseline | `[1] chrome://newtab/` only, blanks 0 |
| **single-control** | **HANG** — `run exceeded 60000ms` (60053 ms). Leaked blank `[2]` |
| **parallel-3** | **HANG** — `run exceeded 60000ms` (60050 ms). Leaked blanks `[4,5,6]` (final list) |
| fixture fetches | **0** (only my curl pre-check) |

New datum vs E5h: **a single open hangs too** — the hang is not parallel-specific (E5h was T4-first, single untested on this lineage).

**Trace pair analysis (single open, page 2) — `logs/trace-key-excerpt.log`, full `logs/d7-trace.log` (2970 lines):**

1. `Browser.createTab` reply pair = **tab 1413061569 / tgt 638ADF50…**; `project_reply` listing agrees (`tab_seen=true admitted=true`).
2. `ADOPT_CREATED ok page=2` on the preliminary pair.
3. Next listing (resolve): preliminary tab **gone**; committed pair = **tab 1413061570 / tgt 0B4BB764…** — the D4 H1 two-stage commit/pair-swap, reproduced live (tabId and targetId both change, ~2 ms after reply).
4. `resolve_committed_creation`: exactly 1 candidate → resolves to committed pair; setup `fresh_creation_ready` succeeds first try (root `Browser.getTabInfo` answers at browser level); creation lock released (D6 point); `LOAD_OPENED`/`GOTO` entered; `fresh_during_load` ok.
5. `SESSION_ADMITTED` → `Target.attachToTarget(0B4BB764…)` → **reply ok in 1 ms** (new session `B7DB72A7…`).
6. **`Page.enable` on that session: SEND_BEGIN + SEND_WRITTEN, then NEVER replies.** No `SEND_REPLY`, no `SESSION_ADMITTED get_session_done`, **`Page.navigate` is never sent in the entire run** (count 0), zero fetches. The run budget (60 s) expires while the caller sits in attach setup; each CDP send's own timeout is also 60 s, so nothing surfaces before the budget.

Whole-trace accounting: 659 sends begun, 657 replied — **the only 2 unanswered sends in the entire instrumented run are both `Page.enable`** (single id=57; parallel par3 id=296, same shape: pair-swap → unique candidate → attach ok → `Page.enable` silence). Parallel par1 (no swap at resolve time) failed fast at attach (`ok=false`, load Err, exit) and par2 (two candidates after a watcher listing allocated tab1572) failed fast in setup (5× `PageTargetChanged`, close_created no-op on the rebound entry) — neither reached `Page.enable`; the batch still hung on par3/single.

**Raw-CDP discrimination probes** (direct to CDP 9178, on the leaked own blanks; `scripts/d7_raw_cdp_probe{,2}.py`, all timed):
- Committed targets 0B4BB764… (page2) and D141D20F… (page4): attach replies, but `Page.enable`, `Runtime.runIfWaitingForDebugger`, and `Runtime.evaluate` **all time out (8 s)** on every fresh session. The renderer never answers session commands.
- User newtab control (DC2780E9…): all answer instantly.
- **`Browser.activateTab {tabId:1413061570}` → immediately afterwards attach + `Page.enable` + `Runtime.evaluate` all reply instantly.** (`Target.activateTarget` after that also worked; activateTab was first and sufficient. `Browser.showTab` is rejected by this Chromium: "Hidden tabs are no longer supported.")

**Mechanism (proven):** on the local GUI BrowserOS, `Browser.createTab(background:true)` commits a background tab whose renderer is **not started until the tab is activated**. Browser-level calls (`getTabs`, `getTabInfo`, `Target.attachToTarget`) answer normally — so every pre-attach admission (D2 lock, D5 resolution, `fresh_creation_ready`) passes — but the first session-level send in attach setup (`Page.enable`, `pages.rs` `attach_with_epoch`, unbounded `await?` under the 60 s CDP request timeout) is written to a session whose renderer does not exist yet and is never answered. Pre-D5 binaries failed fast because admission refused the preliminary pair *before* attach; D5 correctly seeds the committed incarnation, which walks straight into this dormant-renderer wall; D6's lock drop could not help because a single open already hangs. In the lab (claw-launched headless Chromium, fresh profile) background tabs get renderers without activation, hence 98/98 + 18/18 passes.

**Restore:** reverse swap from `.bak-d7preinstr`, one stop/one start → MainPID 907992, on-disk sha `4d9d53c0…`, `initialize` HTTP 200 `0.0.105` (`logs/restore-v4.log`, `logs/local-neo-after.txt`). Owner file removed, fixture PID killed (18080 free). Leaked blanks from the instrumented run were destroyed with the service restarts (browser relaunched); no user tab was navigated/closed by D7 (raw-CDP probes attached/detached only, plus one `Browser.activateTab` on my own leaked blank 1413061570).

## Stage 3 — Fix v4 (`fix-v4.patch`, sha256 `4cc8d330…`, apply-check clean vs pin4)

Base: `src-pin4` committed as `7fdd094` on VPS `/data/home/neo-test-d7/tree-fix` (pages.rs blob `f04199b` = D6 post-change ✓). 3 files, +163/−3, `cargo fmt` clean.

1. **`pages.rs` `attach_with_epoch`** — on a session-cache miss for an **agent-created** tab, best-effort `Browser.activateTab{tabId}` (root session, 3 s bound, outcome ignored) **before** `Target.attachToTarget`. Agent-created only (`owned` from `agent_created` registry): a user's adopted tab is never activated/stolen. Browsers without the native method error immediately or time out bounded — ignored, behavior unchanged. This is the exact wake order proven by the raw-CDP probe.
2. **`pages.rs` `attach_with_epoch`** — `Page.enable`/`DOM.enable` bounded by `SESSION_SETUP_TIMEOUT` (5 s); on expiry return `CdpError::SessionGone`, so `send_navigation`'s existing retry re-attaches once (re-activating first) and every other caller fails in seconds with a typed error instead of hanging to the 60 s CDP/run budgets. Defense-in-depth if activation is unavailable on some browser.
3. **`timeouts.rs`** — the two new bounds (`TAB_ACTIVATION_TIMEOUT=3s`, `SESSION_SETUP_TIMEOUT=5s`) next to `CDP_REQUEST_TIMEOUT`.
4. **`target/tests.rs`** — fixture: `Page.enable` held unanswered until `Browser.activateTab` arrives (models the dormant GUI renderer); two regression tests (below).

Deliberately not done: no change to D5 resolution, D6 lock scope, gate, or `project_reply` — the trace shows all of them working; the stall was downstream in attach setup.

## Tests (VPS, system rustc 1.99.0, `TMPDIR=/data/home/neo-test-d7/tmp2`, `ulimit -n 65536`)

| Test | Pre-fix (pin4 + tests only) | Post-fix |
|---|---|---|
| `bound_create_with_committed_tab_activates_before_session_setup` — preliminary-pair swap + dormant-renderer fake, bounded 8 s open | **FAIL** `timed out: Page.enable unanswered (tab never activated)` | ok |
| `parallel_bound_opens_activate_tabs_before_session_setup` — 3 parallel bound opens, same fake, bounded 10 s joins | **FAIL** `timed out: parallel Page.enable unanswered` | ok (3 navigations, ≥3 activations) |
| Full `browseros-core --lib` | — | **446 passed** (444 + 2 new) |
| Full `browseros-mcp --lib` | — | **272 passed** |
| `cargo fmt -p browseros-core --check` | — | clean |

Logs: `logs/prefix-new-tests.log`, `logs/postfix-new-tests.log`, `logs/postfix-full-suites.log`. (First full-suite attempt failed 3 core + 11 mcp with `PermissionDenied` — the docker build had created `/work/tmp` root-owned on the VPS mount; rerun with a user-owned TMPDIR is the green run above. Environment artifact, not the fix.)

## Risks / honest gaps

- **Not yet proven on the real GUI browser.** The wake mechanism is proven by raw CDP against the live local Chromium (activate → session answers), and the unit fake models exactly that; but the patched binary itself has not been run locally (that is the E3 restage + E5 discriminating retest: single first, then parallel). Expected shape if right: single and parallel opens complete live locally (tab activates during attach, briefly taking selection in its window).
- **Activation focus side-effect:** parallel agent opens will each select their tab in the shared window during load attach; the last finisher's tab stays selected. Agent-created tabs only; user tabs are never activated by this path. If that proves objectionable in soak, the follow-up is a BrowserOS-native "wake without select" call — none exists in the probed API surface (`Browser.showTab` is rejected by this Chromium).
- **Orphan sessions on setup timeout:** when the 5 s bound fires, the half-attached session is not detached (not cached; CDP pending slot is freed on drop). Chromium tolerates repeated attach/detach cycles (probes did many); a future cleanup could detach on timeout.
- **Residual local faces untouched:** par2-style two-candidate refusal (fast-fail, leaked watcher-allocated blank) and par1-style attach refusal remain as D5 designed (fail-closed, no hang). The instrumented run shows they fail in ≤1 s; whether they occur often enough locally to matter is a soak question, not a hang.

## Deliverables (this folder)

- `report.md` (this file)
- `fix-v4.patch` (sha256 `4cc8d3309a1a96baa44790f25cbe6c93d1d5a7b9d7c34ec6652b467d6ec73a04`, 238 lines, vs pin+D2+D5v2+D6v3 `7fdd094`; `git apply --check` clean)
- `instrument.patch` (sha256 `801bfd22…`, the throwaway Stage-2 tracing vs same base)
- `bin/browseros-claw-server-d7instr` (`e803d4ba…`, instrumented 0.0.105 binary)
- `scripts/` — `apply_d7_instrumentation.py`, `apply_d7_fix.py`, `build-instr-container.sh`, `d7_local.py`, `d7_raw_cdp_probe.py`, `d7_raw_cdp_probe2.py`
- `logs/` — stage1 results, swap-in/restore, d7-local results, full trace + key excerpt, raw-CDP probes, pre/post test logs, lock records (`vps-lock-stage.log`; released 11:39:24Z after `cargo clean`, 791 MiB removed, no cargo/rustc left)
- VPS trees retained: `/data/home/neo-test-d7/tree-fix` (base + fix), `tree-instr` (base + instrumentation)

**Ready for E3 restage? Yes** — with the discriminating order retained (single open first, then parallel). Expected post-fix E5h shape: opens complete live (was: 60 s hang even single); if activation is refused on some path, opens fail in ~5–10 s typed, never hang.
