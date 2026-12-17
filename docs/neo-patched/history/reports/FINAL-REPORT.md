# BrowserOS neo fixes — final report (2026-12-13)

**Integrator:** W2-29 (Wave 3 resume). **Integrated tree:** `../final/` (this
report's sibling `2026-12-13/final/`), git history `776ab6c..01829b4` (21
commits incl. baseline), series `final/patches/series/01–20`, squash
`final/patches/integrated-squash.patch` (derived, vs baseline commit `776ab6c`).
**Local BrowserOS neo: untouched throughout** (read-only; service active,
MainPID 1560636 per W2-03/W2-05/W2-30 checks).

> **Read §1 before trusting any "DONE" below.** The stack is integrated and
> apply-clean vs upstream HEAD `43eee94`, and most steps carry builder VPS
> cargo evidence on their own bases. It is **not** rebased onto the proven
> binary pin, and **no patched binary was ever built or live-soaked** — so
> nothing below is V4, and the integrated tree as a whole has not been
> compiled end-to-end by anyone. Per-issue levels say exactly what is proven.

## 0. Verdict table

| Issue | Step(s) | Fix (short) | Verification | GitHub | Verdict |
|---|---|---|---|---|---|
| I-01 `page_target_changed` | 0003, 0003b | creation_lock + stable-tab identity + open_gate (cap 3) | **V3** builder VPS suites green; soak = simulation | [#4027](https://github.com/browseros-ai/BrowserOS/issues/4027) + comment | INTEGRATED (rebase to pin pending) |
| I-02 504 chains | 0001, 0001b*, 0011 | gateway fragment (120s/semaphore 4) + JS neo-guard | **V3** VPS live litellm proof (gateway); JS 40/40 | [#4029](https://github.com/browseros-ai/BrowserOS/issues/4029) | INTEGRATED as config proposal + wrapper patch; operator must apply gateway keys |
| I-03 SPA settle/`Unknown page` | 0004, 0004b | settle modes+partial; prune grace/restore; fresh_during_load | **V3** builder VPS core 448/mcp 262 | [#4030](https://github.com/browseros-ai/BrowserOS/issues/4030) | INTEGRATED |
| I-04 restart/session loss | 0005, 0005b–e | GroupPage persistence in ClawTargetStore; `server_restarted` typed error | **V3** builder integrated tree full claw-server 1037/1037 | [#4028](https://github.com/browseros-ai/BrowserOS/issues/4028) | INTEGRATED (dual boot-id gap remains, §3 I-04) |
| I-05 large-page limits | 0006, 0006b | sliced read/grep, spill-whole 2M, read_output by-id (server half) | **V3** builder VPS browseros-mcp 282+14+4 | — none filed — | INTEGRATED; GH issue PENDING |
| I-06 GitHub pages | 0007, 0011 | fetch_docs router (API/raw/.md first) | **V2** live router runs; no in-tree hook | — none dedicated — | WRAPPER-LEVEL only; in-tree hook PENDING |
| I-07 Promise.all guidance | 0003 (+docs) | open_gate cap + corrected guidance text | **V3** code (as I-01); guidance V2 | folded into #4027/#4029 | INTEGRATED |
| I-08 human-help | 0008 | Rust port: durable `hh_` id store + help adapter | **V3** builder VPS: engine 17/17, takeover 67, claw compile+help 61, routes 54; full lib 1027/2 (both sparse-env NotFound) | [#4031](https://github.com/browseros-ai/BrowserOS/issues/4031) | INTEGRATED+builder-verified (integrated goldens bless pending) |
| I-09 profile divergence | 0002, 0002b, 0002c | neoStamp + server_boot_id + reclaim-on-list | **V3** builder VPS claw-server 1031/1031 | — none filed — | INTEGRATED; GH issue PENDING |
| I-10 search bot-challenge | docs (in 0004b) | discovery routing rules + discover.py (wrapper) | V2 live probes | none (by design) | DONE as guidance |
| I-11 empty subagent | docs (in 0004b) | deliverable-first verification protocol | V1–V2 (process; this programme is the evidence) | none (by design) | DONE as process |
| I-12 about:blank leak | 0009 | close_created pre-handout; intent; janitor sweep | **V2** builder-alone VPS suites; integrated merge uncompiled [PENDING-W2-14] | follow-up candidate on #4027 | INTEGRATED (hand-merged), compile pending |

\* 0001b is a patch artifact against a *separate* repo
(`browserclaw-claude-desktop @474c7ff`), applied and tested in W2-07's clone;
it does not stack into the Rust tree. Wrapper-pack (0011) is the fallback
assembly for all unlandable parts.

Verification levels (tracking/03): V0 agent-reported → V1 parent-verified
files → V2 agent tests with saved output → V3 independently re-run/checked
(incl. builder VPS cargo suites + integrator apply-checks) → V4 integrated +
live soak. **Nothing is V4.**

## 1. Baseline — the pin correction (load-bearing)

W2-06 proved (evidence/pin-proof.txt): tag `claw-server/v0.0.104` →
`8182a536`; Cargo `0.0.104` first at **`66070e03602c`** (code identical to tag
except version bumps); binary strings carry `0.0.104` and **no** `jevFind`,
while HEAD `43eee94` (52 commits later, Jev merged) does contain jevFind
literals. **The installed binary is not HEAD.** True pin = `66070e0`.

Every Wave-1/2 builder patch was authored vs HEAD `43eee94`, so the
integrated stack in `final/` is based on a `43eee94` snapshot
(`packages/browseros-agent` + `skills/browseros-neo/SKILL.md`, via W2-13's
tracked snapshot `5e8e1b7`; baseline commit `776ab6c`). W2-06's canonical
pin tree lives separately at `wave2/final/` (untouched by this integration).

Rebase readiness (integrator pin-check, `logs/pincheck-66070e0.log` —
series applied onto a pin copy; failures cascade after the first):
0001 ✓, 0003 ✓, 0007 ✓, 0006b ✓, 0009 ✓, 0011 ✓, 0003b ✓;
0002 fails **only** the two free-path golden fixtures
(`tools.txt`, `tools-ultrafast-without-pursue.txt` — code files apply, per
W2-06 independent checks too); 0004 fails `target.rs` import-context;
0006 fails `run.rs` description context; 0005/0005b/0004b/0002b/0002c
failures are downstream cascades + pin↔HEAD context drift in
app/tabs_list_view/settle/page_access. **Rebase to `66070e0` is pending
work with enumerated sites; golden fixtures must be regenerated at pin by
running the tests there, not hand-edited.** Until then this tree is a
HEAD-based fork candidate, and `wrapper-pack/` (0011) is the shippable
mitigation against the installed binary.

## 2. Integration method

- Agent30 order: 0000 baseline → 0001 I-02 → 0002 I-09 → 0003 I-01+07 →
  0004 I-03 → 0005 I-04 → 0006 I-05 → 0007 I-06 → 0008 I-08 → 0009 I-12 →
  docs/wrapper. History order differs where builders landed late
  (0002b/0002c/0003b/0004b/0005b/0006b fixup syncs, 0009 before 0008,
  docs file rode into 0004b, 0011 wrapper-pack) — `patches/series/` is in
  git-history order and `patches/manifest.tsv` maps step→commit.
- Inputs were **frozen early** (`patches/src/`, sha-recorded) because
  Wave-3-resumed builders were still editing their clones; each builder's
  final artifact (verified patch/report) then superseded the freeze via
  explicit sync commits (0002b/c, 0003b, 0004b, 0005b, 0006b). Two whole
  drafts were superseded this way (0004 5-file → 0004b 11-file;
  0005 TabGroupStore → 0005b target_bindings design).
- Builder reports W2-06..15 all landed during this integration
  (11/13/14 closed out after their VPS runs; poll log
  `logs/poll-wave3.log`, 120 s checks, ALL-PRESENT 09:50 IST).
- Discarded iterations (kept honest in git messages/log): final v1
  (rsync `--exclude target` dropped `crates/browseros-core/src/target/`
  sources — W2-09 hit the same trap and recorded it) and v2 (`cp -a`
  leaked W2-13's then-untracked I-08 port into the baseline; v3 uses
  `git archive` tracked-only).

### Conflict resolutions (by file)

| ID | File(s) | Conflict | Resolution |
|---|---|---|---|
| R-0006-runrs | browseros-mcp run.rs | W2-12 output-text hunk vs 0003 guidance paragraph (same region) | Applied other 7 hunks; hand-merged the spill sentence, guidance verbatim |
| R-0009-target | browseros-core target.rs | agent34 vs 0003 creation_lock/open_gate (both orders fail — W2-14 trials) | Hand-merged both open paths; close_created on every pre-handoff failure; `creation_guard` drop-at-registration preserved |
| R-0009-pages-test | pages.rs tests | EOF context gone (0003 tests appended after) | Test appended at mod-tests EOF verbatim |
| R-0004b-pages | pages.rs | frozen-0004 vs builder-final (fmt + test inserts) | 3-way merge vs pin: fmt→builder, **both** test sets kept |
| R-0004b-target | target.rs | builder `open_page_with_options` vs 0003/0009 body | 3-way merge; `settle_opts` plumbed through 0009 setup closure; `fresh_after_load` exit adoption kept |
| R-0005-dispatch | dispatch.rs | builder registers `server-restarted-notice` after `result-stamp` | Kept registration; integrator added it to pipeline-names expectation (builder tree lacked it) |
| R-0005-redesign | app.rs, tabs_list_view.rs, ownership_claims.rs, sessions/mod.rs, tab_group_store.rs | builder abandoned TabGroupStore design | app/tabs_list reverted to stamp-base; store deleted; ownership_claims = builder final; mod.rs = builder final |

## 3. Per issue

### I-01 — `page_target_changed` / `Unknown page` under parallel agents
- **Root cause:** no open gate anywhere (gateway semaphore unset; neo tracked
  opens but never gated) → concurrent CDP target races; plus creation-local
  full-placement checks throwing on incomplete listings. Sites:
  `browseros-core/src/error.rs:157` (def), `pages.rs` refresh/prune paths,
  `target/page_access.rs` admission. Reproducible solo amid ~90 zombie tabs
  (agent20) and on GitHub pages in 86–385 ms (agent14).
- **Fix (0003/0003b):** agent05 `creation_lock` serializing
  create→register→readback + `same_tab_incarnation` stable-identity checks +
  `fresh_as_of` stamps; agent17 `OpenGate` (core, default cap 3, typed
  `queue_timeout`, fairness; permit→creation-lock order, never twice per
  logical open); agent16 guidance text. Builder-verified final
  `open_gate.rs` synced in 0003b (cancelled-waiter dequeue fix).
- **Tests:** W2-09 VPS — core 454 ✓, mcp 261 ✓, playwright 639 ✓,
  claw-server 1025 ✓, fmt/clippy clean. W2-16 soak: simulation only
  (15/15 fixed vs 0/15 buggy across 3 runs) — **not** a live patched-binary
  soak. **V3.**
- **GitHub:** [#4027](https://github.com/browseros-ai/BrowserOS/issues/4027)
  (+ W2-28 evidence comment).
- **Residual:** `queue_timeout` is a `CoreError::Message` string, not a
  structured retryable field; session fairness coarse (core lacks transport
  session id; unbound keys on "default"); telemetry-tab third creation path
  bypasses both locks (pre-existing); agent04's residual sites
  (`refresh_with_epoch` rebind, Admission fail-fast, EpochGuard conflation)
  are mitigated by the lock/gate, not individually restructured.

### I-02 — opaque 504 / timeouts
- **Root cause:** minted at LiteLLM gateway, not neo:
  `mcp_server_manager.py:6058-6067` (litellm v1.102.0) `asyncio.wait_for`
  → HTTP 504; three coincident 60 s timers (gateway `constants.py:176` =
  SDK client = neo run budget 60000 ms), gateway fires first; semaphore
  opt-in unset → collide-don't-queue; ceiling ≈4–6 fresh navigations.
- **Fix (0001/0001b):** gateway config fragment `timeout: 120` +
  `max_concurrent_requests: 4` (proposal, disposable — **not applied** to
  any live gateway); JS `neo-guard.js` typed stage timeouts + FIFO gate
  (separate repo patch, in wrapper-pack 01-gate).
- **Tests:** W2-07 VPS live disposable litellm (real v1.102.0 + fake slow
  MCP): old chain bare-504 pre-empts ✓ reproduced; new chain typed neo
  error surfaces, burst queues, cap honored ✓. Mock 12/12; JS guard 40/40
  ×3. W2-24: queued *hung* calls can still bare-504 at the deadline
  (queue wait eats the same budget) — documented boundary. **V3** (gateway
  proof) / guard **V2–V3**.
- **GitHub:** [#4029](https://github.com/browseros-ai/BrowserOS/issues/4029).
- **Residual:** operator must merge the two keys into the real gateway
  config (never done by this programme); 120 s tie-boundary for hung queued
  calls; server-side structured `retryable` mapping still follow-up (see I-01).

### I-03 — SPA never settles → `Unknown page`
- **Root cause (agent08 correction):** settle timeout never throws
  (`wait_for_load` returns Ok at 1500 ms ceiling, `navigation.rs:343`);
  chain is `load_opened` returning id with `loadError` (`target.rs:1515`)
  → per-100 ms `access.fresh()` re-admission (`navigation.rs:321`) ×
  registry prune/rebind (`pages.rs:237`, `page_access.rs:28`) →
  `page_target_changed` → `UnknownPage` (`target.rs:1119`). Never-quiet
  DOMs stretch the race window ~15 re-admissions.
- **Fix (0004/0004b):** agent09 settle modes (`quiet|dom-ready|none`) +
  `maxSettleMs`, timeout→`partial:true` with valid handle, constants wired
  to shipped 100 ms/1500 ms; agent08 correction — prune grace for young
  `agent_created` entries, `fresh_during_load` (record, don't propagate,
  Unknown/TargetChanged; scope loss still propagates), exit
  `fresh_after_load`+`restore_incarnation` adoption reported via
  `settle.target_changed`. MCP surfacing: `settleMode`/`maxSettleMs` on
  tabs-new/navigate; partial fields only when they occur.
- **Tests:** W2-10 VPS run2 — core 448/448 ✓ mcp 262/262 ✓ fmt clean
  (run1 caught+fixed a scope-propagation regression). W2-17 simulation
  combined 08+09 PASS. **V3.**
- **GitHub:** [#4030](https://github.com/browseros-ai/BrowserOS/issues/4030).
- **Residual:** `run` JS prelude `page.goto(url, opts)` options plumbing
  still TODO (tabs/navigate carry options; run uses defaults);
  websocket DOM churn blocks `quiet` by design (use `dom-ready`);
  no live-browser dogfood of patched binary.

### I-04 — apparent mid-task "server restart"
- **Root cause:** not watchdog/OOM/crash (agent10: ExecMainStart + PIDs
  unchanged through the window; watchdog never fired). Session/transport
  loss + ownership loss on reconnect; no boot signal, no durable reattach.
- **Fix (0005/0005b):** persisted group→page/target records in the existing
  ClawTargetStore (`target_bindings.rs` GroupPage + `storage.rs`), recorded
  from ownership/tab-activity/tab-groups effects, forgotten on close;
  new `server_restarted_notice` effect rewrites bare `Unknown page` for
  pre-boot handles into typed `server_restarted` (boot id + group to
  reattach). ⚠️ Two boot ids coexist (W2-11 gap #1): agent21's UUID
  `AppState.server_boot_id` (in `neoStamp`) vs agent11's
  `"{atMs}-{pid}-{counter}"` minted in `TargetBindings::load` (in typed
  errors/records) — a client comparing them sees different strings.
  Unification (mint once in app.rs, inject) is follow-up work, recorded
  here rather than rushed uncompiled.
- **Tests:** prototype 13/13 (W2-11 evidence); W2-20 simulation 14/14 +
  VPS process-kill fake-transport 6/6 (**not** real neo). Builder
  integrated runs on VPS: run1/run2 compile failures diagnosed (stamp
  PageId typing — already fixed in final via 0002b/c — plus
  `server_restarted_notice` split misuse, fixed in 0005d); run3 targeted
  I-04 suites all PASS (target_bindings 14, server_restarted_notice 1,
  tab_ownership 12, tabs_list_view 6, ownership_claims 3, tab_activity 4,
  tab_groups 48) while full-suite dispatch/db failures trace to VPS
  environment (`database or disk is full` code 13 on tmpfs tempdirs) and
  the pipeline-names expectation (already fixed in final tree, 0002c+R-0005).
  Run6 final (`ulimit -n 65536`, TMPDIR on /data, neo.toml fetched):
  **full claw-server lib 1037/1037 PASS**, dispatch 59/59, fmt clean on
  patch files (whole-crate fmt still diffs pre-existing agent21
  `tabs_list_view.rs` hunks). Builder tree = stamp+agent11 only (not the
  whole final stack). **V3.**
- **GitHub:** [#4028](https://github.com/browseros-ai/BrowserOS/issues/4028).
- **Residual:** dual boot-id gap (above); no startup global reconcile
  (reconcile on groupId reattach only; builder's independent
  observe/reclaim supplement in `fix-ours-independent.patch` not landed);
  live restart-recovery against a patched binary still owed (W2-20
  real-mode was blocked: no neo binary on VPS, /tmp gate).

### I-05 — large-page truncation / grep timeouts / lost values
- **Root cause:** server caps in `browseros-mcp` (read 15k inline/150k
  clamp, run 30k→150k, **2M hard ceiling errors and loses the value**);
  grep limit applied post-scan over whole `innerText`;
  `contentLength` missing on grep; `read_output` dead via gateway
  (session-scoped spill store, gateway doesn't pin MCP session).
- **Fix (0006/0006b):** `large_page.rs` sliced read (`maxChars/from/to`,
  always `contentLength/truncated/hasMore`, `selector_not_found`), capped
  grep (`maxScanChars`, `totalMatches` pre-limit, `grepTruncated`),
  run return >2M spills whole (preview+output.id) instead of erroring,
  `read_output` resolves by output-id across sessions (UUID is the
  capability; friendly unavailable, no `os error 2` leak).
- **Tests:** W2-12 VPS — browseros-mcp lib 282 ✓ + output_store
  integration 14 ✓ + other 4 ✓, incl. 600,128-char exact reconstruction
  and late-needle >550k cases. W2-18 simulation PASS. **V3.**
- **GitHub:** none filed — **PENDING** (no draft existed in agent26 set).
- **Residual:** extraction still materialises the whole page string
  (scan cap bounds regex+return, not extraction); gateway session-pinning
  half still deployment-side (server half makes pinning optional, not
  required); `run` spill embeds value+display (~2× quota, pre-existing).

### I-06 — GitHub pages least reliable
- **Root cause:** breaks at target creation (I-01) in 86–385 ms before
  settle/size engage (agent14 3/3 probes); exact values exist only in
  embedded JSON/API.
- **Fix (0007/0011):** `prototypes/fastpath/fetch_docs.py` router
  (GitHub API/raw + `.md`/`llms.txt` before rendered HTML, honest
  `degraded:true` on quota exhaustion) + wrapper-pack router. **No
  in-tree Rust fastpath hook was built by any Wave-2 builder** — the
  server-side `read_fast` hook remains a proposal (agent15 integration note).
- **Tests:** agent15 live runs (API mappings, quota path exercised);
  W2-19 re-profile (curl sizes stable, fetch_out successes, quota 57 left).
  **V2.**
- **GitHub:** none dedicated (symptoms covered via #4027/#4029/#4030
  cross-links) — dedicated fastpath issue **PENDING** if pursued upstream.
- **Residual:** HTML fallback again loses exact stars (trap reproduced);
  unauthenticated GitHub API quota shared-IP-bound.

### I-07 — `Promise.all` guidance backfires multi-agent
- **Root cause:** tool docs recommend ~5-page fan-out (correct solo);
  ×3–4 subagents = 15–20 concurrent opens on one Chromium → manufactures
  I-01/I-02. Text at `browseros-mcp run.rs:91` + service/prompt/SKILL sites.
- **Fix (0003 + docs):** server cap (open_gate, as I-01) + agent16 guidance
  insertions at all 11 sites (≤5 total-across-agents + sequential fallback);
  `docs/orchestration-rules.md` codifies client rules matching shipped
  defaults (gate cap 3 / gateway semaphore 4 / wrapper cap 2).
- **Tests:** W2-09 suites (above); agent16 patch apply-clean at HEAD and
  at pin (W2-06). Guidance text itself docs-only. **V3** code / **V2** text.
- **GitHub:** folded into #4027 (comment) + #4029; no separate issue.
- **Residual:** wording must be re-frozen if operators change cap envs.

### I-08 — `request_human_help` silent / no handoff
- **Root cause:** in-memory session-keyed registry (`claw-server help.rs`
  HashMap<SessionId,_>), `await_human_help` ignores `requestId`
  (`service.rs` lookup by session only), 75 s/call chunk vs 1200 s cap,
  one-shot notification (errors swallowed), zero audit logging
  (agent18 trace; incident verdict: human absent/missed alert most likely).
- **Fix (0008):** W2-13 Rust port — `neo-takeover/src/human_help.rs`
  durable requestId-keyed store (any session may poll/list/await, ≤120 s
  bounded waits, resumable `waiting`, terminal `expired` with
  `legacyStatus`, lifecycle tracing) + claw-server `help.rs` adapter +
  service/playwright wiring. Client poller in wrapper-pack 05.
- **Tests:** agent19 prototype 17/17; W2-21 independent walkthrough 70/70
  + cross-session adoption over shared store (simulation). Builder VPS
  (W2-13): engine 17/17 ✓, takeover full 67 ✓, `cargo check claw-server`
  ✓, help-lib 61 ✓, routes 54/54 ✓; full lib first run EMFILE-env fail
  (331), ulimit re-run **1027 passed / 2 failed** — both NotFound for files
  outside the sparse snapshot (`neo.toml`, root `skills/.../SKILL.md`),
  untouched by the patch. Goldens blessed in builder tree (pin-based);
  integrated-tree goldens (stamp+guidance+port) still need their own bless
  run. **V3** (builder tree; integrated goldens pending).
- **GitHub:** [#4031](https://github.com/browseros-ai/BrowserOS/issues/4031).
- **Residual:** builder port keeps legacy 1200 s server cap as default
  (explicit `ttlMs` clamped ≤900 s — W2-21's TTL reconciliation concern
  addressed in port design); golden fixtures in integrated tree are
  pre-bless (builder blessed pin-based goldens in its final patch —
  integrated goldens PENDING a bless run on the combined stack);
  live lifecycle test owed.

### I-09 — profile/session divergence
- **Root cause:** one neo profile (`Default`); named sessions share its
  cookie jar (label only); in-app browser is a separate WebView store;
  session handle withheld on legacy transport (`session_handle.rs`);
  `browser_target`/`browser_profiles` not exposed via gateway → silent
  Default binding; ownership lost on reconnect/restart (agent20).
- **Fix (0002/0002b/0002c):** agent21 stamp — `neoStamp` (serverBootId,
  session/convo, profile, page, group, ownership) in structured content +
  `_meta`, additive-only; `AppState.server_boot_id`; tabs-list
  groupId pre-correlation + owns_group-gated reclaim. Builder compile
  fixes (PageId typing ×5 + non-Copy ×3 + test closure) synced.
- **Tests:** W2-08 VPS run4 — targeted 47 ✓, **full claw-server lib
  1031/1031 ✓**, golden fixtures pass unblessed, fmt clean; prototype 3/3.
  (Runs 1–2 compile failures diagnosed and fixed en route — see §2.)
  W2-23: design-complete/not-deployed verdicts on live server. **V3.**
- **GitHub:** none filed — **PENDING**.
- **Residual:** stamp is attribution, not a continuation token (session
  *handle* still withheld on legacy path); per-call sessions-snapshot walk
  cost for foreign-page stamps; `tabGroupTitle` null until title re-sync
  after restart; `tabs new` alone still doesn't reclaim (by design).

### I-10 — search bot challenge
External anti-bot burst pattern (agent22: DDG first-shot-pass-then-challenge;
HN/GitHub APIs clean). **Fix:** guidance only — `docs/orchestration-rules.md`
(discovery routing) + `discover.py` in wrapper-pack. **V2.** No GitHub
issue (not a neo defect, by design).

### I-11 — subagent returned empty
Not neo (agent23 DB forensics: zero browser calls, premature empty stop
accepted as success). **Fix:** process — deliverable-first verification
protocol in `docs/orchestration-rules.md`; this programme's own
verify-on-disk discipline is the working evidence. **V1–V2.** No GitHub
issue (not proven neo-caused, by design).

### I-12 — `about:blank` zombie leak
- **Root cause (agent34):** five leak paths — post-createTab `?` exits leave
  tab open (`pages.rs:565-610`, `target.rs:1477-1498` at HEAD); dropped
  futures/gateway abandon teardown closes ops never tabs
  (`run_service.rs:337-344,465`); cancel-after-opened
  (`context_op.rs:202→playwright_ops.rs:623`); raw `Target.createTarget`
  with no intent claim (`cdp_policy.rs:960`). Measured 84→90 blanks.
- **Fix (0009):** incarnation-guarded `close_created` pre-handout on all
  post-create errors (pages `finish_new_page` split; target unbound/bound
  setup paths; adopt-refused close by exact targetId), raw-create intent
  claim, janitor orphan sweep (untouched ownerless still-blank Found tabs
  after `tabs.idleCloseSeconds`, default 1800 s, URL recheck, last-tab
  guard). Hand-merged with 0003 (R-0009-*).
- **Tests:** W2-14 VPS run2 reproduces agent34 exactly (sparse clone,
  apply clean, core 438/438 + neo-server 648/648, both regressions, python
  fake 23→0, ~3 min wall); W2-22 simulation PASS + live baseline
  4 tabs/0 blanks (parent cleanup 90→0 separately verified). Integrated
  hand-merge itself uncompiled (builder compiles were agent34-alone;
  merge follows W2-14's 3-site guidance incl. guard-drop refinement
  0009b). **V2** integrated (V3 for agent34-alone patch).
- **GitHub:** flagged as separate follow-up candidate in #4027 comment
  (W2-28); no dedicated issue yet — **PENDING**.
- **Residual:** lost-reply case is sweep-only after idle window; genuine
  old ownerless user blanks reaped by design (configurable).

## 4. Fallback (binary-only) — wrapper-pack

`final/wrapper-pack/` (0011, from W2-15; smoke 8/8 suites per its report):
01 gate (JS guard + python open-gate), 02 retry ladder, 03 read/GitHub
router (+discover, read_slice), 04 groupId recorder, 05 human-help poller,
06 config snippets (text only, NOT APPLIED). This is the mitigation that
works against the installed 0.0.104 binary today, for the parts that
cannot land without a rebuilt server (in-tree fastpath hook, structured
retryable fields, gateway-side pinning). DONE-WRAPPER ≠ DONE for those.

## 5. Environment results

- **VPS (instabox test box):** awake from 2026-12-12T22:50:11Z (agent33);
  inventoried by W2-01 (no neo binary on box; builds on `/data` 20G).
  All builder compiles ran there under serialized `wave2/.build-lock`,
  system rustc 1.99, `/data/home/neo-test-w2-*`, cargo-cleaned after.
  Local disk pinned ~95% throughout — no local builds, no fresh clones
  by this integrator (reuse/worktree/archive only; `df` checked before
  each copy; workspace free stayed 4.6–5.3G, above the 2G stop).
- **Harness:** agent27 deploy via W2-03 — mock mode PASS on VPS /data
  (11/11, cleanup proven); **real mode blocked** (no neo build on VPS;
  /tmp 1.3G gate). Agent31 suite T-12 discrepancy explained+reproduced
  by W2-04 (alternate oracle-vps path; instabox results stand as claimed
  on that other box — see W2-04).
- **Computer-use:** W2-02 — XFCE on DISPLAY :1 via instabox-native stack
  usable conditionally (preflight required); cua-driver absent.
- **Live soak:** none against a patched binary (none exists). Simulations:
  W2-16 parallel (I-01/07), W2-17 SPA (I-03), W2-18 giant page (I-05),
  W2-19 GitHub pages via router (I-06), W2-20 restart fake-transport
  (I-04), W2-21 human-help walkthrough (I-08), W2-22 blank soak (I-12),
  W2-23 profile fakes (I-09), W2-24 gateway fake-clock+scaled-live (I-02;
  live litellm leg completed by W2-07 instead), W2-25 full regression
  (agent31 suite vs fixed fakes + patch-test reruns).

## 6. Orchestration rules adopted

`final/docs/orchestration-rules.md`: whole-browser ≤5-open budget with
1–2 share under contention; record groupId + stamp/boot-id reattach;
verify-on-disk deliverables; .md/API-first reading order; settle-mode
usage for never-quiet SPAs; durable human-help poll-by-id; discovery
routing (HN/GitHub APIs first, DDG one spaced shot max).

## 7. Artifact index

- Integrated tree: `../final/` (git; baseline `776ab6c`, HEAD at close-out).
- Series: `final/patches/series/01–16-*.patch` + `final/patches/manifest.tsv`;
  squash (derived): `final/patches/integrated-squash.patch`.
- Builder frozen inputs + logs: `wave2/agentW2-29-final/patches/src/`,
  `logs/` (poll, integration, pincheck).
- Tests evidence: `tracking/04-TESTING-LOG.md` + per-builder `outputs/logs`
  in wave2/agentW2-*/ folders (cited per issue above).
- GitHub: #4027 (+comment), #4028, #4029, #4030, #4031 — `tracking/05`.
- W2-06 pin tree (separate): `wave2/final/` @ `66070e0`.

## 8. Residual risks & open items

1. **Rebase stack 43eee94 → pin 66070e0** (enumerated sites §1; fixtures
   regenerated at pin via test runs). Until then, do not claim the tree
   matches the installed binary's source.
2. **Integrated-tree end-to-end compile** never run as one tree (builders
   compiled per-step bases; 0004b/0005b/0009 merges are hand-resolved).
   Next build should be the full stack on VPS `/data` under `.build-lock`,
   then W2-16..22 real-mode soaks against the built binary (V4 gate).
3. **Builder compiles closed:** W2-11 (I-04 full 1037/1037), W2-13 (I-08
   engine/help/routes pass; full lib 1027/2 sparse-env), W2-14 (I-12
   reproduces agent34 exactly). Still pending: integrated-tree whole
   compile, integrated golden bless (I-08), live soaks (V4).
4. **GitHub issues not filed:** I-05, I-09, I-12 (dedicated), I-06 fastpath
   hook — drafts/proposals ready in agent folders; file when maintainers'
   direction is known (avoid duplicates vs #4027 family).
5. **Operator actions (never done by agents):** merge gateway fragment
   keys into live LiteLLM config; decide cap envs
   (`NEO_MAX_CONCURRENT_OPENS`, queue timeout); session-id threading into
   core for fair queueing; structured-retryable MCP mapping.
6. **Environment:** instabox /tmp tmpfs small (use /data), fd limit 1024
   (raise ulimit for full suites), sparse-clone traps (`resources/`,
   `contracts/`, bare-`target` excludes) — all recorded by builders.
7. **Local neo safety:** untouched; W2-30 final audit PASS (secrets scan
   of public artifacts clean; posted GitHub bodies re-scanned clean).
   Re-audit after Wave-3 close-out still owed (W2-30 redo).

## Appendix A. Verbatim error strings (gold)

`page_target_changed`, `Unknown page`, `MCP tool call timed out after 60s`
(bare 504), `queue_timeout: …; retry the call`, `server_restarted`,
`selector_not_found`, `grepTruncated`, `partial:true` settle objects.

## Appendix B. Scrub log

GitHub posts (W2-26/27/28) re-scrubbed per agent29 §e and re-verified on
live bodies (0 banned hits). This report + final tree contain no secrets;
local paths/hosts appear only in agent-folder provenance, never in
`final/` docs/patches beyond upstream file paths.

## Appendix C. Clone inventory & dedup record

≥5 full upstream clones existed across agent folders; this integration
used **no new clone**: baseline from W2-13 tracked snapshot (git archive),
builder diffs extracted read-only from their clones, pin tree reused for
pin-check scratch (deleted after). Final tree = one curated copy
(5086 files at baseline, +patch deltas), clones in agent folders remain
frozen provenance.
