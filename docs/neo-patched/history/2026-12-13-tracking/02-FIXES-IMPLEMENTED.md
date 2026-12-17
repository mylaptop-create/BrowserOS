# Fixes implemented — register

Status key: **Prototype** = working code/tests in agent folder, not upstream · **Patch** = git diff vs upstream tree, applies-checked · **Pending** = agent still running · **Proposal** = design/config only (needs upstream or gateway change)

| Issue | Fix agent | Deliverable | Status |
|---|---|---|---|
| I-01 | 05 (queue/typed errors) + **W2-09 integration** | `wave2/agentW2-09-build-issue1-7/integrated-issue1-7.patch` (15 files +1340/−42) | **Integrated Rust patch** — creation_lock (inner) + OpenGate cap3 (outer, typed queue_timeout) + guidance; deadlock-safe layering. Rebase to pin at W2-29. (Agent 17 prototype row superseded by W2-09 integration) |
| I-02 | 07 (typed timeouts + queue) | `agent07-issue2-fix/fix.patch` (1,154 lines vs browseros-ai/browserclaw-claude-desktop @474c7ff) + `upstream-clone/` patched | Prototype+Patch — `neo-guard.js`: typed NEO_TIMEOUT w/ stage+requestId+retryable, FIFO gate cap2, `NEO_RUN_BUDGET_MAX_MS` raise. Caveat: per-wrapper gate (true fix server-side); wrapper raise ≠ inner binary 60s max |
| I-02 | (from 06) | Config proposal: gateway timeout 90–120s > neo 60s max + `max_concurrent_requests: 4–6` in litellm config; neo blank-target sweep; watchdog probe budget raise | Proposal (not applied anywhere) |
| I-03 | 09 prototype + **W2-10 combined Rust build** | `wave2/agentW2-10-build-issue3/fix.patch` (11 files vs 43eee94 — rebase to pin) | **Rust patch** — 08+09 combined: partial-on-ceiling, prune-grace+restore_incarnation, fresh_during/after_load re-resolve, settleMode/maxSettleMs additive. Constants wired (100ms/1500ms); network-counter + run-prelude opts honestly stubbed |
| I-04 | 11 (session persistence) + **W2-11 verified build** | `wave2/agentW2-11-build-issue4/fix.patch` (10 files +906/−81 sha f6c4f4bb…, on agent21-stamped base) | **Rust patch builds green** — group_pages+fsync+lazy reconcile+typed server_restarted; full claw-server 1037/0 on VPS. Integration TODO: unify two boot-id systems (stamp UUID vs BootRecord) |
| I-05 | 13 (sliced reads/capped grep) + **W2-12 Rust build** | `agent13…/prototype/` + **`wave2/agentW2-12-build-issue5/fix.patch` (9 files, vs 43eee94 — rebase to pin at integration)** | **Rust patch** — all 4 items: sliced read w/ flags, capped grep + totalMatches, 2M spill-preserves-value, read_output by-ID server half (gateway pinning now optional) |
| I-05 | (from 12) | Gateway session pinning for `read_output` (fix #1 of 7 in agent12 report) | Proposal |
| I-06 | 15 (fast-path extractor) | `agent15-issue6-fastpath/fetch_docs.py` (stdlib-only, live-tested) | **Implemented script** — raw/API/md-mirror routing, `degraded:true` honesty |
| I-07 | 16 (guidance patch) | `agent16-issue7-guidance/issue7-guidance.patch` (11 files vs upstream HEAD `43eee94`, applies clean) + orchestration template | Patch — docs-only insertions |
| I-08 | 19 prototype + **W2-13 Rust port** | `wave2/agentW2-13-build-issue8/fix.patch` (22 files +3142/−247 vs 43eee94) | **Rust patch builds green** — neo-takeover human_help.rs engine + HelpRegistry rewire + MCP poll/list ops; TTL default reconciled to legacy 1200s (explicit ≤900s). Rebase to pin at W2-29 |
| I-09 | 21 (stamping/ownership) | — | ⏳ Running |
| I-09 | 21 (stamp/reclaim) + **W2-08 verified build** | `wave2/agentW2-08-build-issue9/fix-w208-verified.patch` (16 files vs 43eee94 — rebase to pin; supersedes agent21 original) | **Rust patch builds+passes** — neoStamp + boot-id + groupId reclaim; full claw-server 1031/1031 on VPS |
| I-10 | 22 (discovery routing) | `agent22-issue10-search/discover.py` + routing guide in report | **Implemented script** |
| I-11 | 23 (hardening template) + 32 (guide §6) | Templates inside agent23 report.md + agent32 GUIDE.md | Implemented as guidance (no code) |

| I-12 | 34 (close_created + intent + sweep) + **W2-14 VPS build** | `wave2/agentW2-14-build-issue12/applied-agent34.patch` (byte-identical, md5 a20750e9…) | **Patch builds green on VPS** — core 438/neo-server 648; vs W2-10 clean, vs W2-09 3 hand-merge sites (land 09 first, then hand-merge 34) |

## Integration state
- Nothing is integrated into a single tree yet — that is Wave 2 (Agent 30 plan: baseline pin 0000 → … → 0009 docs; one canonical `patches/integrated/`; clones contribute diffs only).
- Upstream pin **PROVEN (W2-06)**: frozen pin = `66070e03602c…` (tag v0.0.104→8182a53/Cargo0.0.102 + version-bump commits; HEAD 43eee94 rejected — binary lacks HEAD-only neo.jevFind). **REBASE DONE (W3-01)**: integrated stack cherry-picked onto pin → `wave2/agentW3-01-rebase/final-pin66070e0/` HEAD ab6c202 (20 picks, 1 conflict site = 0002 golden fixtures delta-transplanted, bless owed at compile); squash tree-identical verified, blob audit 0 anomalies. Agent 07 = separate wrapper repo (expected FAIL vs BrowserOS tree).
- Binary-only fallbacks defined by Agent 30 (`prototypes/wrapper-pack/`, label DONE-WRAPPER) if a patch can't land upstream.

## Wave-3 integration (W2-29, 2026-12-13 — appended, history above unchanged)

Integrated tree: `../final/` (git `776ab6c..HEAD`, baseline = 43eee94 snapshot via W2-13 tracked archive; true binary pin 66070e0 per W2-06 — rebase pending, see FINAL-REPORT §1). Series: `../final/patches/series/01–20` + `manifest.tsv`; squash: `../final/patches/integrated-squash.patch` (derived vs baseline).

| Step | Issue | Source (builder final) | Integrated status |
|---|---|---|---|
| 0001 (+0001b artifact) | I-02 | W2-07 gateway fragment + JS guard patch (separate repo) | Patch — config proposal + wrapper; not applied live |
| 0002/0002b/0002c | I-09 | W2-08 `fix-w208-verified.patch` (agent21 + compile fixes) | **Integrated+verified** (builder VPS claw-server 1031/1031) |
| 0003/0003b | I-01/I-07 | W2-09 integrated (agent05+agent17 port+agent16) | **Integrated+verified** (core 454/mcp 261/playwright 639/claw 1025) |
| 0004/0004b | I-03 | W2-10 final `fix.patch` (agent08+09 combined, 11 files) | **Integrated+verified** (core 448/mcp 262); pages/target 3-way merged |
| 0005/0005b–e | I-04 | W2-11 `ef82d50`→`e431fba` (agent11-final on stamp base; TabGroupStore design abandoned) | **Integrated+verified** (builder full claw-server 1037/1037); dual boot-id gap remains |
| 0006/0006b | I-05 | W2-12 final `fix.patch` (9 files) | **Integrated+verified** (mcp 282+14+4); run.rs R-0006 hand-merge |
| 0007 | I-06 | agent15 `fetch_docs.py` (canonical) | Prototype hook only; in-tree Rust hook PENDING (no builder existed) |
| 0008 | I-08 | W2-13 `fix.patch` (17 files, frozen 08:35) | Integrated; builder compile/golden-bless PENDING at integration |
| 0009/0009b | I-12 | agent34 via W2-14 (hand-merged R-0009) | Integrated; agent34-alone VPS-verified (438/648), merged tree compile pending |
| docs (in 0004b) | I-07/10/11 | `docs/orchestration-rules.md` | Integrated |
| 0011 | fallback | W2-15 wrapper-pack (verbatim) | Integrated as fallback (not applied) |

Superseded drafts kept in history for provenance: 0004 5-file draft, 0005 TabGroupStore design, final v1/v2 baseline discards (rsync `--exclude target` trap; cp-a untracked leak). See FINAL-REPORT §2.

## Wave-4 close-out (W3-05, 2026-12-13 — appended; rows above unchanged)

Candidate tree now at **pin `66070e0`** (not HEAD): `wave2/agentW3-01-rebase/final-pin66070e0/` (HEAD `ab6c202`, tree `bb4c2932…`; series+squash+manifest in its `patches/`, squash 101 files +15228/−542) **plus** `wave2/agentW3-02b-compile-fix/fix-compilation.patch` (10 files +321/−125) = tree `4ffdad26…`. The fix patch is **not yet landed as series step 21** — apply onto the W3-01 tree to reproduce the green tree.

| Step/Issue | Wave-4 change | Integrated status at v2 |
|---|---|---|
| All 0001–0011 | Cherry-picked onto pin (W3-01); only conflict = 0002's 2 golden fixtures (3 disjoint drift lines/file; line-level 3-way delta-transplant, PIN+delta verified) | Rebased; series/squash tree-identical onto pin; blob audit 0 anomalies (88/101 byte-identical to orig final; 13 drift auto-merges flagged) |
| I-09 (0002) via Fix 1 | Rebase auto-merge had dropped `owner_before_close` (field/init/capture + test) in `dispatch.rs` while `result_stamp.rs:292` used it → E0609. W3-02b transplanted W2-08 verbatim + 2 same-family restorations (mock closeTab arm, ownership-notice hunk) | **Fixed; claw compiles** |
| I-01 (0003b) via Fix 2 | Gate test regressed to `expect_err` on non-Debug `PageCreation` (`pages.rs:2066`, E0277) → W2-09 `match` form restored | **Fixed; core suite runs** |
| I-05 (0006b) via Fix 3 | Integrated `large_page.rs` stale vs W2-12 builder-final (2 fails) → whole-file sync (newline-pop + cap-14 test) | **Fixed; mcp 290/0** |
| I-08 (0008) goldens | Pre-bless in v1 → blessed in W3-02b (5 fixtures/27 hunks, all additive stack content, classified legitimate) | **Blessed; final run green unblessed** |
| I-12 (0009) | Hand-merge survived rebase; whole-tree suites now include it green | **Integrated-compile green** (live leak soak still blocked, see 03) |
| fmt | 44 hunks/14 files measured (W3-02); touched files formatted by W3-02b | 11 files remain formatting debt (list in FINAL-REPORT-v2 §5.2) |

Unchanged: I-02 = config proposal + JS guard (separate repo); I-06 = wrapper router only, no in-tree hook built; I-10/I-11 = docs/process. Nothing above is installed locally.

## Wave-5 final fix states (E9, 2026-12-13 ~13:52 IST — appended; rows above unchanged)

Deployed binaries (the load-bearing Wave-5 distinction is **two lineages**):

| Binary | Lineage / embedded version | sha256 | State at E9 cap |
|---|---|---|---|
| Stock 0.0.104 | upstream release | `ac9bbfab00f555a6…` (65,392,760 B) | **Rollback target, untouched** in `versions/0.0.104/`; not serving (E7b drill flipped to it 12:39:49 and back 12:40:13, both stuck) |
| E2 release | HEAD-integrated (`final @01829b4`), embedded **0.0.104** | `a442d2bb715b8e0c…` (61M, GLIBC≤2.39) | Workspace only (`bin/…bak-0.0.104embedded`); **never served** — launcher pruned `versions/0.0.105/` ×3 (E3) because dir name ≠ embedded version |
| E2b release (HEAD 0.0.105) | HEAD-integrated + Cargo version bump (2 spots: claw-server `Cargo.toml:3`, `Cargo.lock:528`) | `993bd1d411f7ff67…` (61M, GLIBC≤2.39) | **INSTALLED + SERVING** since E3b 12:17 IST; PID 198033 @13:33 (E8); **open path wedged since ~12:26** (E5c) |
| Pin release (E2c) | pin `66070e0` + series + fix-compilation (tree `4ffdad26…`) + version bump (planned) | — none — | **NOT BUILT**: tree-hash verified, then stalled/frozen mid-build on cooled VPS sandbox; lock held since 12:41 IST; resume after 14:26 IST wake |

| Issue | Wave-5 final state |
|---|---|
| I-02 | Gateway fragment **applied live** by E1 (only keys `timeout:120`/`max_concurrent_requests:4`; config sha `f66b0422…`) and live-verified by E4. JS neo-guard unchanged (separate repo, wrapper-pack only, not applied). |
| I-01/I-07 code | In both HEAD (serving, wedged at parallel opens) and pin (VPS-soak PASS, undeployed) lineages. Local pin retest pending E2c→E3d→E5e. |
| I-03 | HEAD: T3 single-open partial PASS locally pre-wedge (E5b 12:26). Pin: W3-03b PASS. Serving-wedge blocks further local proof. |
| I-04 | HEAD/pin code present; local restart/persistence retest **NOT RUN** (E6/E6b blocked; restart budget 0/1 unspent). Dual boot-id gap unchanged. |
| I-05 | HEAD: sliced-read **schema live** (`maxChars/from/to` + flags in tools/list, E5b) but execution FAIL (goto timeout/dead-target). Pin: W3-03b sliced PASS. |
| I-06 | Unchanged: wrapper router only (`fetch_docs.py`); in-tree Rust hook still **not built**, dedicated issue still unfiled. T7 docs-render FAIL (E5b) is the neo path, not the fastpath script. |
| I-08 | HEAD: `poll_human_help`/`list_human_help` present in live tools/list (E6 incidental); lifecycle NOT RUN (E6 blocked). Pin: V3-integrated as before. |
| I-09 | HEAD: `neoStamp` **observed working locally** (E6b incidental, persistent-direct: structured + `_meta`, full agent21 field set). Pin retest pending. |
| I-10/I-11 | Docs/process only, unchanged. |
| I-12 | HEAD serving binary **fails** locally (E5b T5: every dead open leaked +1 blank, 0→11; E7b +5 → 14, all closed by agents). Pin lineage W3-03b PASS stands; pin local retest pending. Interim janitor still required while HEAD binary serves. |

Series-21 bookkeeping: `fix-compilation.patch` is landed **only** as part of E10's single squashed PR commit `b38dc57` (tree `4ffdad26…`); it is still not a committed step 21 in the local `final-pin66070e0` series. E2/E2b HEAD lineage ≠ pin lineage — do not conflate their binaries or verdicts.
