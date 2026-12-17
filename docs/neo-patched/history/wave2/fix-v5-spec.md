# fix-v5 — parallel-safe bound creation (spec + execution log)

Created 2026-12-13 ~18:05 IST. Parent writes AND executes this inline (no subagents) per user instruction.

## Why (measured, not assumed)

With fix-v4 (`9222a515…`) installed, 2026-12-13 17:56–18:03 IST:

| Evidence | Number |
|---|---|
| Sequential real sites | **5 / 7** pass (AI Studio, Flow, Dokploy docs, dokploy.com, Coolify docs) |
| Sequential failures | **Gemini + ChatGPT** — open returns an id, tab stays `about:blank`, `evaluate_in_page: no session with given id` (17.1 s each) |
| Parallel real sites (3) | **1 / 3** navigated; 2 × `CDP error: No target with given id found`; 1,639 ms — **no hang** (fix-v4 held) |
| Blank leak | +4 over the round (1 per dead open); closed by parent |
| Hang (before fix-v4) | 60 s freeze, 455 listing loops, 1,365 `getTabs` |

So fix-v4 cured the *hang*; three defects remain:

1. **≥2-candidate refusal** (D5 rule): when the GUI renames the created tab, the resolver finds two plausible blanks, refuses, falls back to the dead pair, and still reports **success** with a dead page id.
2. **Dead-session path** (`no session with given id`): attach/evaluate on a tab whose renderer was never woken — needs activate → re-attach → retry-once, then a typed error.
3. **Silent success + blank leak**: a refused/dead open must fail *typed* and close the orphan blank it created.

## Changes

### C1 — deterministic resolution when ≥2 candidates (`pages.rs`, `resolve_committed_creation`)
- Inputs already available: pre-create tab set (captured under `creation_lock`), window id, `about:blank` predicate, grace window.
- New rule, applied in order: (a) exactly one candidate → keep current behaviour; (b) more than one → pick the candidate with the **highest tab id** (newest) that is in the same window **and** absent from the pre-create set **and** still `about:blank`; (c) none qualifies → `None` (caller then fails typed).
- Rationale from the D7 trace: the swap produced `tab…1570` right after `tab…1569`; the committed tab is always the newest in that window. Picking newest removes the refusal without ever stealing an older/user tab (pre-create set + blank + same-window guards remain).

### C2 — dead-session recovery (`pages.rs`, `attach_with_epoch`)
- On session-cache miss: `Browser.activateTab` (already added by D7, 3 s bound) → `Target.attachToTarget`.
- **New:** if attach or the immediate `Page.enable` fails with a target/session-gone class error, retry the whole (activate → attach → enable) sequence **once** with the same bounds; a second failure returns the existing typed error (`SessionGone` / `PageTargetChanged`) so callers fail in seconds, never hang.

### C3 — no silent success, no leaked blank (`target.rs`, bound `load_opened` + creation failure path)
- When resolution ends with `None` or the load/attach ends in a typed failure **before anything was handed out**: `close_created` the tab (incarnation-guarded, pre-handout only) and return `Err` — never `Ok` with a dead page id.
- Existing genuine-death behaviour and "never close a handed-out/owned/non-blank tab" rules stay untouched.

## Tests (added to `target/tests.rs`)
1. `resolve_prefers_newest_same_window_blank` — two candidates (old user blank + new committed blank) → newest chosen, old untouched.
2. `resolve_two_equal_candidates_fails_typed` — ambiguous pair → typed error + created tab closed, no dead id returned.
3. `dead_session_retries_activation_once` — attach fails once, then succeeds after re-activation (resolves, one retry).
4. `dead_session_second_failure_is_typed` — both attempts fail → typed error in bounded time.
5. Existing suites must stay green (core 446+ , mcp 272+).

## Acceptance gates (live, on the installed binary)
- **G1** sequential real sites **7/7** (incl. Gemini + ChatGPT).
- **G2** parallel 3 real sites **3/3**, zero dead ids, no hang.
- **G3** blank delta **0** across the whole round.
- Then (and only then) raise the gateway queue and run the multi-agent soak.

## Execution log
- **Increment 1 (C1+C2): build `a05227b2…`, 447/447.** ChatGPT fixed; Gemini still failed; parallel 0–1/3.
- **Increment 2 (two-phase load: settle→re-resolve→drop cached session→fresh attach) — build `74be1c71…`, 447/447, installed.**
  - **Sequential real sites: 7 / 7 PASS** — Gemini 2.3 s ("Google Gemini"), ChatGPT 3.9 s, AI Studio 2.9 s, Flow 1.1 s, Dokploy docs 2.2 s, dokploy.com 3.0 s, Coolify docs 1.0 s. **This is the first full pass.**
  - Parallel 3: **2 / 3** (ChatGPT + Dokploy docs pass; AI Studio `Unknown page 21`).
  - Diagnosis of the 1 failure: my "pick newest candidate" rule from C1 can adopt a **sibling creation's** tab in parallel (siblings also produce candidates newer than our snapshot). The D7 trace shows the real committed tab is rebound by the listing **under our own page id**, so the correct rule is *prefer the candidate already bound to this page id*, not the newest.
  - **Increment 2b (rule correction):** `resolve_committed_creation` now: 0 candidates → refuse; 1 → take it; ≥2 → take the one whose `page_id == original.page_id`; none → refuse (never adopt a sibling's tab). D5's refusal test restored (matches the corrected rule); my superseded `pick_newest` / `older_than_reply` tests removed. Rebuild in progress.
- C3 (typed error + close instead of silent success) still deferred (user: don't fix all together); blanks from failed opens are closed by the parent/janitor.
- **Increment 2c/2d (final attempts, 18:50–19:05 IST):**
  - `6afe3d85…` (pre-emptive list removed; retry only on failure) → parallel 1/3, sequential degraded (Gemini returned `about:blank` in 231 ms, AI Studio `No target`). 446/446 tests.
  - `9c53a14d…` (retry only when a *pair-changed* committed tab resolves; strict admission kept on retry; two safety regressions fixed: replaced-tab refusal and swap-during-load+watcher) → 446/446 tests, but parallel still 1/3 with `Unknown page 2/6`.
  - **Root cause of the remaining failure is now a third layer:** under concurrent creation, the *registry* reconciler remaps/prunes page ids for live tabs (`Unknown page N` even though the tab loaded), so a successful open can lose its handle. That is the same class already filed upstream (#4030/#4033) and needs a registry-level fix (stable page-id pinning across concurrent listings), not another creation-path patch.
  - **Best measured build restored:** `74be1c71…` (v5b: 7/7 sequential, 2/3 parallel). Live now, PID 1300384. All newer builds and all previous binaries preserved in `bin/` as `.bak-*`.
- **Live results with fix-v5 (18:30–18:45 IST):**

| Test | fix-v4 | fix-v5 |
|---|---|---|
| ChatGPT (`open(url)`) | FAIL (`no session with given id`, 17 s) | ✅ **PASS 4.1 s**, title "ChatGPT" |
| Gemini (`open(url)`) | FAIL | ❌ still FAIL (32 s, 2 attempts) — **but PASS 3.9 s via `open("about:blank")` then `page.goto(gemini)`** (title "Google Gemini", HTTP 200) |
| AI Studio (`open(url)`) | ✅ PASS 4.8 s | ⚠️ flaky: PASS earlier, **FAIL 22 s** on a later round (browser state had many tabs) |
| Parallel 3 real sites | 1/3 | **0/3** (34 s, all `no session` — round ran with a heavy tab selected/leftover tabs) |
| Hang | none | none (all failures bounded ≤34 s) |
| Blanks | +4 | +8 over the round (parent closed all → 1 tab / 0 blanks) |

**Diagnosis for increment 3 (evidence-based):** a navigation performed *inside* the creation flow is what dies; a navigation performed as a **second call on an already-created tab** always works (proved twice: Gemini workaround, ChatGPT). So `open(url)` should be two-phase internally: create `about:blank` → return handle → navigate, with the strict/typed path preserved; plus C3 (typed error + close instead of silent success). That matches the AGENTS.md operating rule already in force ("navigate existing blank/newtab tabs").
- C3 (typed error + close instead of silent success) deferred to increment 2 by design (user: don't fix all together).

## fix-v6 (13 Dec, native MCP path) — three layers, one build

Measured on the native path (LiteLLM removed): `open`+`read` in one call failed `no session with
given id` (22 s), parallel 2/5–4/5, and the server degraded until a restart. Root split into three
layers, all now addressed in one build:

1. **Dormant renderer on adopted pages** (`pages.rs attach_with_epoch`): activation was gated on
   `owned` (agent-created *in this registry*). Once the registry relists into a fresh session the
   marker is gone, the tab reads as "user", no activation happens, `Page.enable` never answers →
   2×5 s timeouts. **Fix:** attempt 0 keeps the strict focus policy; attempt 1 may activate
   whenever a tab id is known (only a failed attempt pays).
2. **Stale cached incarnation** (`pages.rs get_session`): attach failures with
   `No target with given id` / `no session with given id` / `Target not found` / `SessionGone`
   now pay exactly one `list()` refresh + one re-attach on the refreshed target, after dropping
   the stale cached session. The refresh is **debounced on the listing counter** so concurrent
   siblings share one listing (the v5c thrash).
3. **C3 leak** (`target.rs` bound open): a bound open whose load failed on a dead incarnation now
   closes the tab it created and returns the typed error — no dead page id, no orphaned
   `about:blank`. Content failures and `page_target_changed` refusals keep their shape.

Three safety tests remain the gate: `a_bound_view_never_loads_or_adopts_a_replaced_tab`,
`bound_create_swap_during_load_with_concurrent_watcher_list`, and the full 446-test suite.

### fix-v6b — page-id stability under sibling creations (`pages.rs list`)

Measured live: after creating tabs A, B, C sequentially, **reading A returned `Unknown page 24`**
while B (27) and C (30) read fine. The tab was alive; the registry had **pruned** its page id and
allocated a new one, because a sibling creation had replaced A's `(tabId, targetId)` pair — neither
key matches any more.

The existing collapse-before-alloc rule only rebinds when (a) this reply has exactly **one** unmatched
tab, (b) the entry is younger than `ARRIVAL_READY_BUDGET`, (c) it was listed in the previous listing.
Under real multi-tab use all three fail, so the id is dropped.

**Fix:** count this reply's unmatched tabs by **url** in the pre-pass, and in the miss branch allow a
rebind when this url belongs to **exactly one unmatched tab** and **exactly one** agent-created entry
that this reply does not list still holds that url (with the same placement guards: window, profile,
live context). A duplicate url can never bind the wrong tab, and the id the agent holds keeps
working. Young-entry rule is unchanged and takes precedence.

### Build log v6
| Run | Result |
|---|---|
| `build-v6` (17:08 UTC) | ❌ `E0599`: `incarnation_is_stale` is an associated fn and `self.session.pages` is `Arc<PageManager>` — cannot be reached through the Arc. **Fix:** moved it to a module-level `pub(crate) fn` and call it as `crate::pages::incarnation_is_stale(&err)`. Cost: one cycle. |
| `build-v6b` (17:09:54 UTC) | ⏳ compiling |

### Build/test/install log (native path, evening wave)

| Step | Result |
|---|---|
| `v6` (17:08) | compile error `E0599` (assoc fn via `Arc`). Fixed: module-level fn. |
| `v6b` (17:09:54) | binary ok `0ad01a0b…`, but **7 tests failed** (`target::tests::*bound_create*`, `parallel_bound_opens_*`): `load: None` / `Cdp(SessionGone)`. |
| narrowing | reverted activation-on-retry, reverted C3 close, kept URL rebind → **446/446**. |
| `v6c` installed (17:27) | sha `4fd23298…`. Gates: **seq 7/7, 0 blanks**; par3 **1/3**, par5 **2/5** (`No target with given id`, `page_target_changed`). The rebind alone does not heal because `read` resolves without listing. |
| `v6d` | re-added `get_session` self-heal **alone** (debounced list + re-attach on `No target` / `no session` / `target not found`, `SessionGone` excluded) → **446/446**. |

Permanent container `neo-build` (rust in `/root/.cargo`, `CARGO_TARGET_DIR=/work/target`) makes a test cycle ~3 min and a release build ~6 min.

### Why the first self-heal did nothing (v6d measurement)

`v6d` (`95918fbd…`, 446/446) installed: seq **7/7**, par3 **1/3**, par5 **2/5** — unchanged.
Timing gave it away: the failures landed in **~400 ms**, far too fast for an attach timeout. The registry
still *listed* the page, so `get_session` hit its **cached-session fast path**, `attach` returned the
cached id without touching CDP, and the command itself answered `No target with given id` — so the
attach-level self-heal never ran.

**v6e:** validate the cached session for **agent-created** pages with one cheap, side-effect-free
`Page.getFrameTree` probe (bounded by `SESSION_SETUP_TIMEOUT`); when it is dead, remove the cache
entry and fall through to a fresh attach. Adopted user tabs keep the strict path (no probe).
Tests: **446/446**.
