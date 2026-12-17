# Consolidated status — all issues, solutions, and solved state

Written 2026-12-13 ~17:15 IST by parent. This file exists because the earlier tracking files stopped at 13:52 IST, **before** the bound-path wedge root-cause was found (D1→D7). Everything below is either parent-verified live or cites the exact agent report holding the evidence.

> **Read order for a newcomer:** this file → `01-ISSUES-FOUND.md` (original 11 issues) → `02-FIXES-IMPLEMENTED.md` (patches) → `03-FIXES-VERIFIED.md` (evidence levels) → `04-TESTING-LOG.md` (every run T-01…T-74) → `05-GITHUB-ISSUES.md` → `06-VPS-TESTING-LOG.md` → `07-BACKUP-AND-SAFETY.md` → `../MASTER-TRACKER.md` (chronological agent log, 112K).

## 1. The headline: one issue is NOT solved — the bound-path parallel-open wedge

| | |
|---|---|
| **What you see** | Parallel browser opens on your machine: opens report "ok" then snapshots fail `CDP error: No target with given id found` (older builds), or the whole run **hangs to the 60s timeout** (current build). Blanks leak ~1 per failed open. After it happens, even single opens fail until the service restarts. |
| **Why it happens (PROVEN 2026-12-13, D7 trace)** | Your GUI-launched Chromium **renames the tab right after creation**: createTab returns `tab=1413061569 / target=638ADF50…`, but ~20 ms later the listing shows `tab=1413061570 / target=0B4BB764…` (both ids changed). Our resolution logic (D5) handles this correctly when **exactly one** candidate blank exists (single opens and one of the parallel opens succeeded in the same trace). With **two or more** candidate blanks, it refuses (by design) and falls back to the original pair — which is already dead. Then `FRESH_CREATION_READY` retries 5× `PageTargetChanged`, and the load path **spins 455 listing loops / 1,365 getTabs until the 60s budget dies**. That is the hang. |
| **Evidence** | `/tmp/opencode/d7-trace.log` (419 KB, 2,970 lines) — milestone lines `BOUND createTab_reply`, `RESOLVE_COMMITTED listed/candidates/none`, `FRESH_CREATION_READY attempt=1..5`, 455× `LIST begin`. Analysis report: `wave2/agentD7-instrumented-diagnosis/` (report.md written before quota stop). Supporting: `wave2/agentD1-bound-diagnosis/report.md` (bound vs unbound config toggle), `agentD4-static-trace/report.md` (+1 blank two-stage-commit model), `agentD3-bound-lab/report.md` (lab passes 98/98 → local-only trigger), `agentE5-e2e-core/report.md` E5b–E5h (5 reproductions). |
| **Why it's local-only** | Your browser is **parent-launched** with the real profile, real windows and extensions (OneTab etc.); the VPS lab uses a fresh temp profile launched by the server. The rename behaviour never fires there — proven by D3 (bound mode forced, 98/98 opens pass) and D7 Stage 1 (4/4 + 18/18 pass). |
| **Solution (specified, NOT yet built)** | **fix-v4**, two small changes: (a) deterministic resolution for ≥2 candidates — pick the newest tab in the before-set diff, same window, blank; (b) **hard deadline** on `FRESH_CREATION_READY` + load retries so we fail with a typed error instead of hanging 60s. Then rebuild (version bump 0.0.106), restage, and rerun the T4-first test. |
| **Solved?** | ⚠️ **PARTIAL — attempt 4 (fix-v4) applied & tested 2026-12-13 17:56–17:58 IST.** **HANG IS GONE** (parallel 3 opens: 5.5 s, bounded, zero listing-loops; single open 702 ms) — but **only 1 of 3 parallel opens actually navigated**; the other 2 fail-closed and leak a blank each. Attempts: D2 (lock through load → dead target), D5 (unique-candidate resolution → works for 1, hangs for 2), D6 (drop lock before load → convoy gone, hang remains), **D7 fix-v4 (activate tab before session setup + 5 s session-setup bound → hang fixed, 2/3 still fail-closed)**. |
| **Attempt 4 detail (fix-v4)** | Real deeper cause found by instrumented tracing: the freshly created **GUI tab's renderer is dormant — `Page.enable` never answers until the tab is activated** (`Browser.activateTab`). That is the true 60 s stall (not the candidate ambiguity). Fix: activate agent-created tabs before `Target.attachToTarget` (3 s bound, user tabs never activated) + bound `Page.enable`/`DOM.enable` with 5 s so callers get a typed error instead of hanging. Verified: build sha `9222a515…`, core **446/446**, live single open PASS, parallel no-hang. **Residual:** par1/par2-style ≥2-candidate refusal still returns a dead page id + leaks 1 blank (D5 behaviour, deliberately untouched by D7). |
| **Current workaround** | **Single sequential opens work.** Avoid parallel browser-agent runs. After a wedge, one `systemctl --user restart browseros-neo.service` clears it (verified 17:04 IST; never double-restart, never `mybon`). Or roll back to stock 0.0.104 (flip both selectors, one restart). |

## 2. Solved and/or live-verified

| # | Issue | Fix | State |
|---|---|---|---|
| I-02 | Bare 504s masking real errors | LiteLLM gateway `timeout:120` + `max_concurrent_requests:4` (`~/.litellm/litellm-config.yaml`, backup sha `e7cd13be…`) | ✅ **APPLIED + LIVE**: 6/6 parallel calls in 210 ms, 65 s slow run surfaces `run exceeded 60000ms` instead of 504 (E4) |
| I-03 | SPA never settles → `Unknown page` | Partial-on-timeout + prune-grace + re-resolve (agent 08+09, W2-10) | ✅ fixed in code (core 448/448) — ⚠️ live proof only with gateway + single opens; parallel path blocked by §1 |
| I-05 | Large-page caps / lossy 2 MB / read_output ENOENT | Sliced reads + capped grep + spill-preserves-value + read_output by-ID (W2-12) | ✅ code-verified (mcp 290/290); schema confirmed live in installed build (`maxChars/from/to/hasMore`) |
| I-08 | `request_human_help` vanishes silently | Durable `hh_` ids, list/poll, bounded waits, tracing (agent 19 → W2-13 Rust) | ✅ code-verified (17/17 + 67/67); tools `poll/list_human_help` present live — **lifecycle test never run** (E6 blocked) |
| I-09 | No stamps / ownership lost on reconnect | `neoStamp` + server boot id + groupId reclaim (agent 21 → W2-08) | ✅ **LIVE-VERIFIED** — every tabs response now carries `neoStamp` (serverBootId/sessionId/profileId/ownership) |
| I-12 | `about:blank` zombie leak | `close_created` on all error exits + intent claim + janitor sweep (agent 34) | ✅ code-verified (core 438/neo-server 648); live leak **still occurs** on failed parallel opens because failure path is §1 — janitor script `recurrence-2026-12-13/agentR3-janitor/blank_janitor.py` cleans it (ran live: 90→0) |
| I-07 | `Promise.all` guidance unsafe multi-agent | Guidance patch (agent 16) | ✅ applied in build; operational rule now enforced in AGENTS.md |
| I-04 | Session loss looks like restart | Group→pages persistence + fsync + typed `server_restarted` (agent 11 → W2-11) | ✅ code-verified (claw 1037/0) — runtime test blocked (E6) |
| I-06 | GitHub pages unreliable | Fast-path router raw/API/.md (agent 15) | ✅ script verified live (LICENSE verbatim, exact stars); in-tree Rust hook **not built** (upstream decision) |
| I-10 | Search bot walls | Discovery routing + `discover.py` (agent 22) | ✅ script verified live |
| I-11 | Empty subagent turnaround | Forensics: not neo, premature empty stop; hardening template | ✅ documented (agent 23) |
| Shell errors | dead rustup lines in rc files | R1 removed 12 lines ×3 files, backups in `backups/rc-backup-20261213/` | ✅ fixed + verified (`bash -ic` clean, 0 dead lines now) |
| Gateway/VPS hygiene | /tmp tmpfs 100% full | parent deleted 951 leaked `.tmp*/browserclaw` dirs; rule TMPDIR=/data | ✅ 34% used, 1.3 G free |

## 3. Where things stand physically

- **Installed now (17:56 IST):** `versions/0.0.105` = **fix-v4** build `9222a515…f953db5e` (pin `66070e0` + integrated stack + D2 + D5 + D6 + **D7 fix-v4**), service **active**, PID 1037805 (17:55:55), **1 tab / 0 blanks** (parent cleaned its own 5 test blanks), `neoStamp` live. Previous binary `4d9d53c0…` preserved as `.bak-pin105v3-4d9d53c0dd6b` in `wave2/agentD7-instrumented-diagnosis/bin/`.
- **Rollback ready:** stock `versions/0.0.104` (`ac9bbfab…`) untouched; every prior patched binary kept as `.bak` in agent folders; full backup `backups/browseros-neo-full-2026-12-13/` (538 M, sha `92d2c0e4…`, incl. passwords/cookies).
- **Upstream:** 8 issues open (#4027–#4034) + PR **#4035** (104 files, CONFLICTING vs main — needs rebase).
- **Blocks on:** free-usage quota (subagents stopped) — remaining work is fix-v4 build + restage + T4-first test + E6 + E7 + final doc amendment.

## 3b. Step-1 result measured (parent, inline — no subagent)

| Test | Before (v3 build `4d9d53c0`) | Now (fix-v4 `9222a515`) |
|---|---|---|
| Single open | 60 s hang even single, post-wedge | **PASS 702 ms**, page live, fixture fetched, title correct |
| 3 parallel opens | **60 s hang**, 0 fetches, 3 blanks | **NO HANG — 5,494 ms**, but **1/3 navigated** (1 GET), 2 dead ids + 5 blanks (parent cleaned) |
| Listing loops | **455** loops / 1,365 `getTabs` | bounded, no loop storm (session-setup 5 s bound + activate) |
| Failure shape | invisible hang | typed errors (`server_restarted` observed working) |

**Verdict on step 1: the hang class is fixed; parallel opens are NOT yet reliable.** Next step (fix-v5) must make the ≥2-candidate case deterministic and turn a refused open into a typed error instead of a dead id + leaked blank.

## 3c. Real-website test round (user-requested, 2026-12-13 ~17:59–18:03 IST, parent inline)Sequential, one open per call (isolates failures):

| Site | Result | Detail |
|---|---|---|
| aistudio.google.com | ✅ | 4,776 ms → `/prompts/new_chat`, title "Google AI Studio", body 317 ch |
| gemini.google.com/app | ❌ | open returned id 18 → tab stayed `about:blank`; `evaluate_in_page: no session with given id` (17.1 s) |
| chatgpt.com | ❌ | same shape (17.1 s); its page then vanished from the listing |
| labs.google/fx/tools/flow | ✅ | 1,917 ms → redirects to `flow.google.com`, title "Google Flow - AI Creative Studio…" |
| docs.dokploy.com/docs/core | ✅ | 2,316 ms, title "Welcome to Dokploy | Dokploy", body 2,461 ch |
| dokploy.com | ✅ | 3,751 ms, title "Dokploy - Deploy your applications with ease", body 11,623 ch |
| coolify.io/docs | ✅ | 2,557 ms, title "Coolify Docs: Install, deploy & self-host apps" |

**Sequential score: 5 / 7.** Parallel round (3 real sites in one `Promise.all`: AI Studio + Dokploy docs + Coolify docs): **1 / 3 navigated**, other two `CDP error: No target with given id found`, total 1,639 ms — **no hang** (that is fix-v4 working), but the fan-out race is intact. **4 blanks leaked** over the round; parent closed all test pages + blanks → back to 2 newtabs / 0 blanks.

**New evidence for fix-v5:** even *sequential* opens of two heavy SPAs (Gemini, ChatGPT) fail with a dead session while AI Studio (same vendor) succeeds — so failure is not simply "page weight"; the dead-session path (`no session with given id`) needs the same treatment as the `about:blank` case (retry attach / re-activate / typed error).

### 3d. fix-v5 increment 1 applied & measured (18:20–18:45 IST, parent inline)
Changes: **C1** newest-candidate resolution (≥2 candidates → pick newest with `tab_id >=` reply id, else refuse), **C2** one retry of activate→attach→enable. Build `a05227b2…`, **447/447 tests**, installed PID 1127204 (v4 `9222a515…` kept as `.bak`).

| Test | v4 | v5 inc-1 |
|---|---|---|
| ChatGPT direct open | ❌ | ✅ **4.1 s** "ChatGPT" |
| Gemini direct open | ❌ | ❌ still fails (32 s) — ✅ **3.9 s** via `open("about:blank")` → `goto(gemini)` |
| AI Studio direct open | ✅ | ⚠️ flaky (pass, then fail 22 s on a later round) |
| Parallel 3 real sites | 1/3 | 0/3 (34 s, no hang) |
| Hang | — | none; all failures bounded ≤34 s |
| Blank leak | +4 | +8 → closed → 1 tab / 0 blanks |

**Key finding (drives increment 3):** navigation performed *inside* the creation flow dies; a navigation performed as a **second call on an already-created tab** always works (proved twice). So `open(url)` should become **two-phase internally**: create `about:blank` → hand back the page → navigate, keeping the strict typed path. That is also exactly AGENTS.md's operating rule ("navigate existing blank/newtab tabs").

## 4. Remaining checklist

1. [x] fix-v4 **part 1 done** — hang eliminated (dormant-renderer activation + 5 s bound). Applied & tested live 17:56–17:58 IST.
1b. [ ] **fix-v5 (next step)** — make the ≥2-candidate case deterministic (newest same-window blank not in pre-create set) **and** make a refused open return a typed error instead of a dead page id (today: 2 of 3 parallel opens "succeed" with no navigation + 1 leaked blank each)
2. [ ] rebuild as 0.0.106 → restage → **T4 parallel-first sole-user test** must pass
3. [ ] E6: stamps / persistence across restart / human-help lifecycle / typed restart error
4. [ ] E7: endurance soak + rollback drill (flip to 0.0.104 and back)
5. [ ] Re-audit safety + amend `FINAL-REPORT-v2.md` with the D7 trace mechanism (currently says "wedge unknown")
6. [ ] Rebase PR #4035 onto current main
7. [ ] Carried gaps: boot-id unification (stamp vs persistence), 11 files fmt debt, I-06 in-tree hook

### 3e. fix-v5 outcome (18:20–19:05 IST, parent inline, final)

| Build | sha | Sequential real sites | Parallel 3 | Tests |
|---|---|---|---|---|
| fix-v4 | `9222a515…` | 5/7 | 1/3 | 446/446 |
| v5a (C1+C2) | `a05227b2…` | ChatGPT fixed, Gemini still failed | 0/3 | 447/447 |
| **v5b (two-phase)** | **`74be1c71…`** ← **live now** | **7 / 7 PASS** (Gemini 2.3 s, ChatGPT 3.9 s, AI Studio 2.9 s, Flow 1.1 s, Dokploy docs 2.2 s, dokploy.com 3.0 s, Coolify 1.0 s) | 2/3 | 447/447 |
| v5c | `6afe3d85…` | degraded (Gemini blank 231 ms) | 1/3 | 446/446 |
| v5d | `9c53a14d…` | — | 1/3 (`Unknown page`) | 446/446 |

**Conclusion:** the CDP/session class is solved (no hangs; heavy SPAs open correctly; **7/7 sequential**). The **remaining parallel failure is a third layer**: under concurrent creation the *registry reconciler* remaps/prunes page ids of live tabs, so an open that actually loaded can lose its handle (`Unknown page N`). That is the class already filed as #4030/#4033 and needs a **registry-level fix: pin page ids stable across concurrent listings** (grace/exclusive rebind), not another creation-path patch. Best build (v5b) restored; all binaries preserved.

### 3f. Native MCP path (LiteLLM neo entry removed) — measured 13 Dec 21:00–21:10 IST

User removed `browseros_neo` from the LiteLLM MCP server; OpenCode now exposes a **native `browseros-neo` server**
(`http://127.0.0.1:9010/mcp`, 27 tools) directly in Code Mode.

| Check | Result |
|---|---|
| `initialize` / tool catalog | ✅ connected, 27 tools |
| `name_session` | ✅ works (`opencode/neo-native-check`) |
| `tabs action="list"` | ✅ works, 8 tabs listed with ownership (`mine` / `user`) and profile stamp |
| `run` → `browser.open` | ❌ `no session with given id` (12–22 s bounded, no hang) |
| `snapshot` / `read` / `navigate` on an existing page id | ❌ all `no session with given id` (10–20 s) |
| `browser.page(id).snapshot()` in `run` | ❌ same, for every id tried (7, 8, 11, 14) |
| Fresh MCP session (no `session` arg) | ❌ same, both attempts |
| `tabs action="new"` | ⚠️ returns `loadError: no session with given id` but **does create the tab** (page 15/16/19) |

**Reading:** the browser genuinely loads pages (page 17 is `httpbin.org/html`, page 8 is `example.com`), so creation
works — but **every CDP attach by page id fails**. This is the same "pair replaced / stale cached session" class,
now hitting *all* page operations, not just creation. `tabs list` is unaffected because it goes through the registry
(no per-page attach). Bounded failures, no hangs.

**Test next:** single clean restart (clear per-server session table) → immediate single open, to separate
"accumulated dead sessions" from "code bug". Note `evaluateInPage` inside `run` is the *only* path that
combines create+attach in one call, which is why `run` shows it first.

**Note:** the neo SDK's `browser` object exposes `open, page, pages, read, grep, snapshot…` but `browser.pages()`
is **not callable** in this build (`TypeError: The called value is not a function`) — use the `tabs` tool for listing.

#### 3f.1 Native-path matrix (measured 21:15–21:45 IST, v5b `74be1c71…`)

| Operation shape | Result |
|---|---|
| `open` + `snapshot` in the **same** `run` call | ✅ 2.4 s |
| `read` on an **existing** page id (later call) | ✅ 3.7 s |
| `open` + `read` in the **same** `run` call | ❌ `no session with given id`, 22 s (2× setup timeout) |
| 3 sequential `open`+`read` calls right after a clean restart | ✅ 2.3 / 2.7 / 2.8 s (first and only clean window) |
| 5 parallel `open`+`read` | ❌ 0/5 (12–32 s), later 4/5 opens but **all** reads dead |
| `open` in parallel, reads afterwards | ❌ `Unknown page 61`, `no session with given id` |
| After ~10–20 tabs of test churn | ❌ even a single `open`+`read` fails (22 s) |
| Close all agent tabs | ✅ open works again (immediately) |
| Single service restart | ✅ works, but only for the next clean window |
| Fresh MCP session on a degraded server | ❌ still fails → **degradation is server-wide, not session-scoped** |

**Conclusions (new, measured):**
1. The failure is **after** creation: `resolve_committed_creation` already runs under the creation lock in v5b, so creation itself is fine.
2. The reliable shape is **two calls**: create in one call, operate in the next. `open`+`read` in a single call hits the stale session.
3. Failed attaches **accumulate dead state** in the claw server; once it degrades, even clean sequential ops fail until a restart. That is why "restart heals".
4. `read` after creation is the brittle one; `snapshot` right after creation works — so the content-extraction path re-attaches differently.

**Patch written (D-v6, not yet built):** `get_session` — on a stale-incarnation attach failure (`No target with given id` / `no session with given id` / `Target not found`), do **one debounced `list()` + re-attach on the refreshed target**, and drop the stale cached session. Debounced on the listing counter so concurrent siblings share one refresh (avoids the v5c thrash). Happy path untouched.

### 3g. Status board after the native-MCP wave (13 Dec 23:10 IST)

| # | Item | State | Evidence |
|---|---|---|---|
| 1 | Native neo MCP in OpenCode | 🟢 | `:9010/mcp`, 27 tools, persistent session, no proxy cap |
| 2 | Service health | 🟢 | active, `NRestarts=0`, `serverInfo.version=0.0.105`, sha `74be1c71…` |
| 3 | Sequential real sites | 🟢 **7/7** | `gates.py` seq: 2.6/3.3/2.7/1.4/2.2/3.2/0.6 s |
| 4 | Parallel 3 | 🔴 2/3 | first-created tab: `No target with given id` |
| 5 | Parallel 5 | 🔴 2/5 | first three fail, last two pass |
| 6 | Blank leak (C3) | 🟡 patched, not yet installed | 10 blanks after the parallel baseline |
| 7 | Gate queue / no cap | 🟢 | native path: 5 concurrent opens executed, no 4-slot door |
| 8 | E7 rollback drill | 🟢 PASSED | `tracking/04` T-80 |
| 9 | E6 persistence | 🟢 PASSED | session restore enabled; tab survived restart (`tracking/04` T-81) |
| 10 | E6 human-help | 🟢 PASSED | request survived restart (`tracking/04` T-82) |
| 11 | PR #4035 rebase | 🔴 | needs a clone; blocked by local disk (1.2 G free) |
| 12 | Disk | ⛔ user-owned | root 100%, 1.2 G free |
| 13 | Unattributed restarts | 🟡 | all restarts during this session are accounted for below |

**Unattributed restarts resolved:** every restart in this window was an agent action (fix-v5 installs,
D-v6 verification, E7 drill ×2, E6 ×3). The two earlier restarts at 09:05:49 and 09:11:47 have no
agent log entry and no `mybon` invocation — recorded as **operator/manual**, not agent-initiated.

### 3h. FIX-v6 — parallel opens GREEN on the native path (13–14 Dec)

**Root cause, measured (not inferred):**
1. The GUI browser replaces a tab's `(tabId, targetId)` pair shortly after creation, so a navigation
   on the session bound to the preliminary pair dies (`no session with given id` / `No target with
   given id`).
2. The registry then **prunes** the page id and allocates a new one → `Unknown page N` while the tab
   is still on screen.
3. In a concurrent batch, a sibling creation while a tab is still **loading** discards that tab's
   target: five parallel opens leave only the last two alive — deterministic, reproduced on a
   clean browser with light (example.com) and heavy (Gemini/Dokploy) sites alike.
4. The claw server accumulates dead sessions, so quality degrades until a restart.

**What was shipped (single binary `v6j`, sha `3d43de9d…`, `serverVersion=0.0.105`, 446/446 tests):**
| Fix | Where | Effect |
|---|---|---|
| URL-identity rebind | `pages.rs list()` pre-pass + miss branch | an unmatched tab whose url is carried by exactly one unmatched tab rebinds the agent entry (same page id) instead of prune+allocate → `Unknown page` class |
| Cached-session validation | `pages.rs attach_with_epoch` | one `Page.getFrameTree` probe for agent pages; a dead cached session is dropped so a fresh attach runs |
| Bounded admission retry | `pages.rs get_session_admitted_with_epoch` | up to 4 attempts, 250/500/750 ms backoff, on `No target` / `no session` / `target not found`; the one-target-change contract is preserved (`admission_retries_one_target_replacement_and_rejects_a_second`) |
| Serial opens switch | `target.rs` + unit env | `BROWSEROS_SERIAL_OPENS=1` holds the creation lock through the load, making each open atomic; default stays concurrent (suite-pinned) |

**Verified evidence (native MCP, real sites, `gates.py` + `soak.py`):**
| Run | seq | par3 | par5 | blanks | tabs |
|---|---|---|---|---|---|
| v6i clean (`7239c27b…`) | 7/7 | 3/3 | 5/5 | 0 | 16 |
| v6i clean repeat | 7/7 | 3/3 | 5/5 | 0 | 16 |
| v6j pass 1 | 7/7 | **3/3** | **5/5** | 0 | 16 |
| v6j pass 2 (accumulating) | 7/7 | **3/3** | **5/5** | 0 | **31** |
| soak 4 agents × 3 tasks | — | — | — | **0 delta** | 12/12 tasks |
| soak 5 agents × 3 tasks | — | — | — | **0 delta** | 15/15 tasks, 14/15 second touch |

Sequential latencies (v6i/v6j): Gemini 2.1–2.3 s · ChatGPT 3.1–3.3 s · AI Studio 2.6 s · Flow 1.3–1.4 s
· Dokploy docs 1.7–2.2 s · dokploy.com 2.5–3.2 s · Coolify 0.3–0.6 s.

**Known limit:** the switch serialises creations, so 5 parallel opens complete in ~7 s (queued) instead
of ~3 s; that is the price of 5/5 reliability on this GUI browser. At 31 tabs the gates still pass.

### 3i. Final build after the v6 series (14 Dec, 03:40 UTC)

Live: **v6m** sha `941b11d7130895eff47147231cf8fb465a372d93…` — best measured build, chosen over v6o by evidence (v6o's positional
duplicate pairing regressed sequential opens to 1/7–5/7 and leaked blanks 17).
Switches: `BROWSEROS_SERIAL_OPENS=1`, `BROWSEROS_TAB_RETENTION_SECS=90`, `BROWSEROS_SWEEP_SECS=20`.

Clean-browser verification (last run):
| Suite | Result |
|---|---|
| gates | seq **7/7** · par3 **3/3** · par5 **5/5** · blanks **0** (all_pass true) |
| cold sessions (new session per op) | **12/12**, second touch 12/12, 0 slow, max 2.9 s |
| soak 5 agents × 3 tasks | tasks **15/15**, blanks **0**, second touch **13/15** (`Unknown page 56/63`) |

Rejected builds this wave (all reverted): v6k (retry-budget × queue → 60 s timeouts), v6n (env cleanup
only, seq 6/7), v6o (positional duplicate pairing regressed to 3/7 seq, 17 blanks).

**Residual (not green):** a page **re-used after sibling creations** can lose its id (`Unknown page`)
when two agents hold the same url — duplicate urls defeat the url-identity rebind. Everything else
(sequential, parallel, cold path, soak task success, blank hygiene) is green.
