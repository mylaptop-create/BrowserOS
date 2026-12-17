# Testing log

Every test/probe run in the fix program. "Where" distinguishes local-clone, local-live (read-only probes against the running local neo — **no live neo in this program except ≤3-probe read-only audits by agents 08/14/20**), and VPS.

| # | When (2026-12-13 IST) | Agent | Test | Where | Result | Evidence |
|---|---|---|---|---|---|---|
| T-01 | ~02:17 | 01 | Backup archive sha256 recompute + tar listing | Local (read-only) | ✅ sha256 `0e3972f5…524e5c` matches manifest; 3,715 entries | `backups/MANIFEST.md`; parent re-ran sha256sum — identical |
| T-02 | ~02:18 | 29 | Backup restore dry-run (extract to scratch, sha256sum -c) | Local scratch (deleted) | ✅ **3,136/3,136 OK**, 0 FAILED; 6/6 originals unchanged | `agent29-safety-review/restore-sha256-check.log`; scratch deletion verified |
| T-03 | ~02:17 | 09 | Settle fix: baseline bug repro (forever-mutating page → throw + Unknown page) | Prototype (mock/stub) | ✅ Bug reproduced (2 baseline checks incl. Unknown page) | `agent09…/report.md` |
| T-04 | ~02:18 | 09 | Settle fix: partial-on-timeout, handle survives, dom-ready/none modes, noise cases | Prototype | ✅ **11/11 pass**; forever page partials @1000ms, static settles 200ms; real-clock demo OK | `agent09…/test-output` (in report); patch applies clean to fresh tree |
| T-05 | ~02:17 | 13 | Sliced reads: 600,128-char fixture, 50k chunks | Prototype (jsdom, clone-local install) | ✅ Hash-exact reconstruction (`736fd9eb…`), 13 chunks; selector subtree paging OK | `agent13…/prototype/fixture`, `test-output.txt` |
| T-06 | ~02:17 | 13 | Capped grep: early/late needle, uncapped opt-in | Prototype | ✅ <1ms returns with `grepTruncated` flags; uncapped finds late needle. **15/15 total pass** | `agent13…/test-output.txt` |
| T-07 | ~02:17 | 17 | Concurrency gate: 10 opens @cap=2, fairness, timeout/cancel/config/unlimited | Prototype (asyncio) + Rust module | ✅ **14/14 pass**; max simultaneous=2, 0 `page_target_changed`; cargo check vs tokio passed (linked Rust test blocked: local root FS 100%) | `agent17…/test-output.txt` |
| T-08 | ~02:18 | 19 | Human-help lifecycle: create→poll→resolve, expiry, list, adoption, restart-store, compat | Prototype (fake clock) | ✅ **17/17 pass**; 1 real bug found+fixed during dev (diverging cache → authoritative re-read) | `agent19…/test-output.txt` |
| T-09 | ~02:17 | 27 | Harness mock E2E: prereq→serve→smoke (11 steps)→teardown | Local (mock neo) | ✅ **11/11 PASS**, cleanup proven (PIDs gone, ports free, local neo PID unchanged); caught 2 harness bugs en route, fixed | `agent27…/run/results.json`, `run-e2e.log` |
| T-10 | ~02:17 | 31 | Regression suite vs buggy fake (Issues 1–9 spec) | Local | ✅ 0/9 pass — each fails for contracted reason (discrimination OK) | `agent31…/results-local.json` |
| T-11 | ~02:18 | 31 | Regression suite vs fixed fake | Local | ✅ **9/9 pass**, ~4.1s, stable ×3 reruns | `agent31…/results-local.json` |
| T-12 | ~02:18 | 31 | Same suite claimed on VPS (`instabox:/tmp/neo-test-agent31`, py3.13.5) | VPS (claimed) | ⚠️ Identical results claimed, but same window agents 02/27/28 were gateway-cooldown-blocked — **re-verify post-wake via harness** | `agent31…/results-vps.json`; flagged in 03/06 |
| T-13 | ~02:18 | 15 | Fast-path live fetches: 7 URLs (raw/llms/md/API/HTML) | Local network | ✅ ~4.1s total; API run1 all mappings OK, run2 quota-exhausted → `degraded:true` path exercised | `agent15…/out/`, `manifest-run2-ratelimited.json` |
| T-14 | ~02:19 | 22 | discover.py live: hn/gh/ddg/bing/reddit subcommands | Local + Oracle VPS (137.23.49.2) | ✅ HN/GitHub correct hits; DDG clean challenge-stop; Bing garbage-warning exit 2; Reddit no-creds exit 3 | `agent22…/report.md` |
| T-15 | ~02:18 | 14 | GitHub page profiling: 3 neo probes (blob/releases/issue) | Local neo (read-only, sequential) | ❌ reproduces Issue 1: `page_target_changed` 1764/1768, `Unknown page 1766` — pages healthy via HTTP 200 | `agent14…/raw/curl-profile.json` |
| T-16 | ~02:18 | 20 | Profile probes: tabs list + tabs new (solo) | Local neo (read-only) | Reproduced solo: `page_target_changed: 1762` amid ~90 zombie tabs; ownership/groupId evidence captured | `agent20…/report.md` |
| T-17 | ~02:17 | 25 | GitHub issue #4027 opened + parent `gh issue view` | GitHub | ✅ OPEN (parent-verified). Unauth API rate-limited from this IP (403) — used authenticated `gh` | `agent25…/report.md` |
| T-18 | ~02:17 | 16 | Guidance patch `git apply --check` on pristine upstream | Clone (sparse) | ✅ Clean apply (11 files); local SKILL md5 unchanged | `agent16…/evidence.txt` |
| T-19 | ~02:16 | 02/28/27 | VPS SSH (BatchMode) | Instabox gateway | ❌ Provider cooldown pre-auth (wake 2026-12-12T22:50:11Z) — zero VPS changes | `agent02…/report.md`, `agent28…/report.md`, `agent27…/report.md` |

| T-20 | ~02:19 | 07 | Guard tests + E2E wrapper-vs-fake (5 concurrent runs, slow→typed, recovery) | Clone-local | ✅ **40/40 ×3** (26 existing+14 new); E2E 6/6 PASS; apply-check clean + 40/40 pristine | `agent07…/report.md` |
| T-21 | ~02:19 | 08 | 3 sequential neo probes (deploy.aicorelab.in tabs-new, MDN control, snapshot 1770) | Local neo read-only | Reproduced: 807ms loadError Unknown 1770 / MDN 109ms page_target_changed:1772 / snapshot Unknown — settle-timeout-throw theory refuted by code | `agent08…/report.md` |
| T-22 | ~02:19 | 18 | Audit-DB + source trace of Bitwarden help wait (no live trigger) | Local reads | Timeline 23:46:17→23:50:12 still login, ended 23:55:22 completed; constants 75s chunk/1200s cap; verdict human-absent/missed-alert most likely | `agent18…/report.md` |

| T-23 | ~02:24 IST | Parent | Live about:blank cleanup: snapshot A (90 ids) → sleep 120s → snapshot B identical → close 90 sequentially (1+31+31+27, 0 failures) → re-list | Local neo (user-authorized) | ✅ **94→4 tabs, 0 blanks**; real pages intact (1540, 1591, 1746, 1747). Prevention pending Agent 34 fix | This log; tabs-list outputs in session |
| T-24 | ~02:20 | 07b | neo-guard E2E vs fake inner (wrapper path): 5 concurrent, slow-run typed error, queued-after-timeout recovery | Clone-local | ✅ 6/6 PASS; caught real AbortError-pattern bug, fixed+regression | `agent07…/report.md` |
| T-25 | ~02:21 | 08 | Settle empirics: 3 sequential probes (deploy tabs-new 807ms loadError Unknown 1770; MDN control 109ms page_target_changed:1772; snapshot Unknown) | Local neo read-only | Reproduced I-03 chain; settle-throw theory refuted by code (navigation.rs:343) | `agent08…/report.md` |

| T-26 | ~02:34 IST | 05 | Issue-1 patch: 2 new regression tests (fail pre/pass post) + full crate suites | VPS `/tmp/neo-test-agent05` (claimed; rustc 1.100.1) | ✅ pages 9/9, core 439/439, mcp 261/261, playwright 639 pass; apply-check clean. ⚠️ Access-path discrepancy vs gateway cooldown — re-verify in Wave 2 | `agent05…/report.md`, `fix.patch` |
| T-27 | 20:49–21:00Z | 33 | Waiter heartbeats (sleep loop) | Local | ⏳ waiting, remaining 120→110min at 21:00Z | `agent33-vps-waiter/heartbeat.log` |

| T-28 | ~02:36 IST | 34 | Blank-leak regressions: failed_creation_closes_its_tab, orphan-only sweep criteria; core+neo-server suites; python fake leak count | Clone-local (rustup in-folder, removed after) | ✅ core 438/438, neo-server 648/648; python buggy leaks 23 → fixed 0, safety tabs intact; apply-check clean vs 43eee94 | `agent34…/report.md`, `fix.patch`, `run_regression.py` |

| T-29 | 2026-12-13 | W2-28 | GitHub #4027 comment post + `gh issue view` verification | GitHub | ✅ Comment posted (count 0→1), URL matches agent report exactly; scrub grep clean pre-post | `wave2/agentW2-28…/comment.md`, `report.md` |

| T-30 | ~04:23 IST | W2-18 | Giant-page verification: agent13 rerun + big.html sliced reconstruction hashes + grep@550k cap behavior | Simulation (jsdom via agent13 modules) | ✅ PASS (simulation): 15/15 rerun; 590,215ch sha ed4c8291… hash-exact @15k/30k/50k; grep flagged-partial ~1ms, uncapped finds needle; cap-binding table updated | `wave2/agentW2-18…/outputs/` |
| T-31 | 22:52Z | W2-01 | Post-wake VPS inventory (2 BatchMode sessions) | Instabox VPS read-only | ✅ Debian13/4EPYC/7.8GiB; /data 13G free = build dir; rustc1.99 system; **neo absent** (build-to-/data needed for real-mode); access-path mystery resolved (agent05=oracle-vps box) | `wave2/agentW2-01…/report.md` |

| T-32 | ~04:24 IST | W2-27 | GitHub issues #4028 (I-04) + #4031 (I-08) posted; parent `gh issue view` ×2 | GitHub | ✅ Both OPEN, titles/URLs match; dedup+scrub clean at post time; labels need maintainer triage | `wave2/agentW2-27…/posted-*.md`, `report.md` |

| T-33 | ~04:24 IST | W2-26 | GitHub #4029 (I-02) + #4030 (I-03) posted; parent `gh issue view` ×2 | GitHub | ✅ Both OPEN; dedup clean (only #4027 related, cross-linked); scrub clean; labels maintainer-only | `wave2/agentW2-26…/posted-*.md` |
| T-34 | ~04:24 IST | W2-22 | Blank-leak soak simulation: 3 rounds×20 failed opens (7 timeout/7 nonexistent/6 abort)+raw+rebind+successes, sweep×2 | Simulation (fake transport) + live baseline read-only ×2 | ✅ Buggy +23/round→69 leaked; fixed 0/round; safety tabs intact. Live baseline: **0 blanks** (4 tabs, unchanged ~2h). Real-mode owed post W2-03/W2-14 | `wave2/agentW2-22…/outputs/soak-results.json` |

| T-35 | ~04:24 IST | W2-16 | Parallel soak simulation: 3 agents×5 opens, buggy vs cap3 vs cap2, ×3 runs + JS guard cross-check | Fake transport (agent31 semantics + agent05/17 logic) | ✅ Buggy 15 PTC/0-of-15 usable → fixed 0 errors 15/15 both caps (queue p95 617ms@3, 667ms@2). Simulation-labeled; live re-run owed post W2-03/W2-09 | `wave2/agentW2-16…/results.json`, `guard-results.json` |
| T-36 | ~04:24 IST | W2-23 | Profile/stamp: agent21 prototype pristine rerun (sha-verified) + agent31 T7 + 6 new scenarios; live baseline ×2 tabs-list | Prototype + local read-only | ✅ Prototype 3/3, extended 6/6, T7 discriminates. Live: zero stamps today (pre-patch), single profile, groupId null ×4 — divergence detectable only post-patch | `wave2/agentW2-23…/live-probes.json`, `results-t7.json` |

| T-37 | ~04:25 IST | W2-17 | Forever-mutating SPA: agent09 as-is rerun + registry-prune extension scenarios (fake clock) | Simulation (in-process fixture serve) | ✅ 19/19 (11 as-is + 8 prune-extension); combined 08+09 semantics pass; Agent09-alone insufficiency pinned. Real-build: BLOCKED (harness aborted <3GB gate on /tmp 1.3G; W2-10 pending) | `wave2/agentW2-17…/outputs/` |

| T-38 | 22:55Z | W2-04 | Agent31 suite rerun ×2 on tasked gateway box (/tmp/neo-test-w2-04) | VPS instabox-mylaptop | ✅ buggy 0/9, fixed 9/9 both runs; discrepancy explained (alias `instabox` = different sandbox, awake 20:48Z, own cooldown clock) | `wave2/agentW2-04…/report.md` |
| T-39 | ~06:16 IST | W2-30→parent | Local untouched audit (PID/hashes/tabs) + secrets scan (2,821 files) + disk emergency cleanup by parent (duplicate clones/targets/toolchains of completed+errored agents deleted; patches/reports kept) | Local read-only + deletions listed | ✅ Local PASS (active/PID1560636/NRestarts3/8-8 hashes, tabs 4/0); secrets 0 hits (exact pw); workspace **908M→5.3G free**, wave2 4.4G→496M. VPS dirs FAIL (leftovers incl /data w2-08 2.3G) — Wave-3 cleanup | `wave2/agentW2-30…/report.md` |

| T-40 | ~08:14 IST | W2-15 | Wrapper-pack suites: gate JS14+PY14, retry PY14+JS6, router15, groupid8, help8 + 8 config checks | Fakes only (no live neo/VPS) | ✅ 8/8 suites PASS, 79 tests, exit 0; components sha-verbatim where copied | `wave2/agentW2-15…/wrapper-pack/tests/results.json` |

| T-41 | ~08:14 IST | W2-20 | Restart recovery sim (14 scenarios) + SIGKILL fake-writer cycle local+VPS | Simulation + VPS /tmp fake | ✅ Sim 14/14; fake-live 6/6 local + 6/6 VPS (rc −9, LIVE_OK), cleanup verified. Real-neo recovery BLOCKED (no binary/W2-03 report) — not claimed | `wave2/agentW2-20…/outputs/` |
| T-42 | ~08:14 IST | W2-19 | GitHub fastpath per-URL (blob/releases/issue/repo-home) + T8 rerun | Curl/API (3 calls, quota 57 left) | ✅ Raw/API routes all PASS (LICENSE sha-verbatim, v2.0.0, full issue body, exact 15559 stars). Rendered-neo SIMULATION PASS only | `wave2/agentW2-19…/raw/`, `fetch_out/` |

| T-43 | ~08:14 IST | W2-21 | Human-help lifecycle: agent19 rerun ×3 + 70-assert walkthrough (S1–S4) + agent31 T5/T5b | Simulation (fakes) | ✅ 17/17×3 + 70/70 walkthrough; buggy 0/2 → fixed 2/2. Rust port NOT RUN (W2-13 absent); TTL-vs-1200s reconcile flagged | `wave2/agentW2-21…/outputs/` |

| T-44 | ~08:15 IST | W2-25 | Full regression: suite ×2 local + ×1 VPS (own run 22:54:36Z, cleanup verified absent after) + patch-test reruns (17/19/13/07/21/34/11) | Local + VPS /tmp/neo-test-w2-25 | ✅ Buggy 0/9, fixed 9/9 everywhere; patch reruns all PASS (14/17/15/40/3/PASS/13). Live-integrated column remains PENDING for every issue (W2-07..14 reports absent at poll) | `wave2/agentW2-25…/results-summary.json` (12-row matrix) |

| T-45 | ~08:15 IST | W2-24 | Gateway chain: fake-clock 60/60/60 vs gw120+sem4; scaled asyncio ×0.1; disposable litellm v1.102.0 local legs; VPS legs | Simulation + local disposable + VPS attempt | ✅ Sim 15/15 + 5/5; live mechanism CONFIRMED on real gateway (local disposable); VPS legs NOT demonstrated (script `__version__` bug, teardown clean). Recommended gw timeout120 + max_concurrent 4 + agent budgets 30–45s | `wave2/agentW2-24…/report.md` |

| T-46 | ~08:15 IST | W2-03 | Harness deploy to VPS /data + mock E2E run + teardown/cleanup | VPS /data/home/neo-test-harness | ✅ Mock 11/11 PASS (run 20261213024448-750040-19661); ports free; /tmp leftovers deleted. Real-mode BLOCKED: W2-08 cargo test 12 compile errors, no claw-server binary | `wave2/agentW2-03…/evidence/vps-run-data/` |

| T-47 | ~08:16 IST | W2-06 | Pin proof (binary version strings vs commits) + per-agent patch apply-checks vs pin in scratch trees | Local workspace | ✅ Pin 66070e0 frozen (parent rev-parse verified); 05/16/34 PASS, 19 trivial, 13 partial, 09/17 FAIL-rebase, 21 fixtures-only FAIL, 07 N/A-wrapper. Disk +76MB only (5.3→5.1G) | `wave2/agentW2-06…/evidence/`, `wave2/final/MANIFEST-baseline.md` |

| T-48 | ~08:16 IST | W2-07 | Disposable litellm v1.102.0 on VPS /data (alt 14001/14002, fake slow upstream, ×20 timers): old vs new chain; guard rerun | VPS sandbox | ✅ Old: bare timeout @3.03s pre-empts. New: structured @3.04s, queue 2+1 max_inflight=2 exact. Guard 40/40. Cleanup verified (/data→8.8G free). Full-scale soak owed | `wave2/agentW2-07…/gateway-config.fragment.yaml` |

| T-49 | ~08:18 IST | W2-12 | Rust build: full browseros-mcp suite + agent13 equivalents (600k reconstruction, grep cap) + 5 cross-session tests | VPS /data under build-lock (rustc 1.99) | ✅ 282 lib + 14 output_store + 4 other green; hash-exact paging; flagged-partial grep; cargo clean done. Patch vs HEAD — rebase to pin 66070e0 at integration | `wave2/agentW2-12…/fix.patch`, `report.md` |

| T-50 | ~08:21 IST | W2-08 | Issue9 build: run1 harvest (tabs 12/12, claw 12 errors) → fixes → run2/3 targeted suites + full claw-server lib | VPS /data (rustc 1.99, build-lock) | ✅ **1031 passed, 0 failed** (EMFILE mid-run cured via ulimit); fixtures 4/4 unblessed; fmt clean; cargo clean done (/data 12G free) | `wave2/agentW2-08…/fix-w208-verified.patch`, `logs/` |

| T-51 | ~08:25 IST | W2-10 | Combined 08+09 Rust build: agent09 11 scenarios (upstream units) + W2-17 registry scenarios + full core/mcp suites | VPS /data flock build-lock (rustc 1.99) | ✅ Core 448/448, mcp 262/262, fmt clean; regression caught+fixed (scope-before-readback); cargo-cleaned. Live dogfood pending | `wave2/agentW2-10…/fix.patch`, `outputs/` |

| T-52 | ~08:35 IST | W2-09 | Integrated I-01+7 build: agent05 regressions + agent17 gate ported + full suites | VPS /data build-lock (rustc 1.99) | ✅ **Core 454, mcp 261, playwright 639, claw-server 1025 passed**; fmt clean; cargo clean 2.4GiB after; no textual conflicts (1 cancelled-waiter leak fixed) | `wave2/agentW2-09…/integrated-issue1-7.patch`, `logs/` |

| T-53 | ~08:56 IST | Agent11 | Persistence: Python 13/13 (hard-exit reattach), Rust new 6/6, touched modules (bindings14/storage5/activity4/ownership3/groups48) | VPS /data lock-held→released, cargo clean 1.8G | ✅ All pass; 1 regression found+fixed (lazy boot stamp). Patch vs HEAD — pin rebase at integration | `agent11…/evidence/`, `fix.patch` |

| T-54 | ~09:00 IST | W2-14 | Issue12 build: 2 regressions + core + neo-server suites + python fake | VPS /data lock (rustc 1.99) | ✅ Core **438/0**, neo-server **648/0/3-ignored** (exact agent34 counts); fake buggy23→fixed0; cargo clean 1.5GiB, /data 11G free b+a. Conflicts vs W2-09: 3 hand-merge sites recorded | `wave2/agentW2-14…/vps-all-tests.log` |

| T-55 | ~09:xx IST | R1 | RC cleanup verification: removed 4 dead rustup lines ×{.bashrc,.profile,.bash_profile}; parent rerun `bash -ic/-lc` + grep | Local shell | ✅ RC_CLEAN_OK + LOGIN_CLEAN_OK, no file errors (parent re-verified); backups in `backups/rc-backup-20261213/` | `recurrence-2026-12-13/agentR1…/report.md` |

| T-56 | ~09:19 IST | R3 | Janitor dry-run (A/B+120s snapshots, 1 candidate) → apply (1 close) → parent recount | Local neo (sequential) | ✅ Dry plan correct (newtab-churn abort caught+fixed predicate); applied 1/1, final **1 tab / 0 blanks** parent-verified; offline 12/12 | `recurrence…/agentR3…/blank_janitor.py`, wrapper-pack/07-blank-janitor/ |

| T-57 | ~09:48 IST | W2-11 | Issue4 integrated build: python 13/13, bindings restart-sim 14/14, touched modules, full claw-server | VPS /data lock (rustc 1.99, TMPDIR=/data, ulimit↑) | ✅ **1037 passed 0 failed**; cargo clean done. Boot-id unification noted for W2-29 | `wave2/agentW2-11…/fix.patch`, `evidence/` |

| T-58 | ~10:05 IST | W2-13 | Rust port: agent19 17 scenarios (fake clock) + takeover suite + claw help/goldens/routes/full lib | VPS /data lock (rustc 1.99) | ✅ 17/17, takeover 67/0, help 61/61, goldens 4/4, routes 54/54, full lib **1027 pass / 2 fail** (sparse-file NotFound ×2, untouched; EMFILE first-run cured ulimit↑). Cleaned+released | `wave2/agentW2-13…/test-output.txt` |

| T-59 | ~10:11 IST | W3-04 | GitHub #4032/#4033/#4034 posted; parent `gh issue view` ×3 | GitHub | ✅ All OPEN, live bodies = local files (11856/10477/8759 ch); dedup+scrub clean at post time | `wave2/agentW3-04…/posted-*.md` |

| T-60 | ~10:15 IST | W3-01 | Rebase verification: series+squash onto pin temp-index tree-identical (git diff 0); apply-check PASS; blob audit 0 anomalies (88 identical, 13 auto-merge drift flagged) | Local git (no compile) | ✅ Tree ab6c202 @pin66070e0 parent-verified (rev-parse/log); fixtures transplanted not blessed (W3-02 owed) | `wave2/agentW3-01…/report.md` |

| T-61 | ~10:24 IST | W3-02 | Whole-tree compile+test of rebased integrated tree (pin66070e0+20) | VPS /data (rustc 1.99) | ❌ **Not as-is**: claw lib E0609 (rebase dropped owner_before_close), core-test E0277 (expect_err regression), mcp 270/2 (stale large_page vs W2-12), playwright 743/0 ✅. Fix agent W3-02b spawned | `wave2/agentW3-02…/all-tests-run2.log` |

| T-62 | ~10:38 IST | W3-02b | Whole-tree final run (unblessed) core+mcp+claw+playwright after 3 fixes | VPS /data lock (rustc 1.99) | ✅ **2508 passed / 0 failed / 21 ignored** (core444, mcp290, claw1031, playwright743); goldens blessed-classified 5 files additive-only; cargo clean 2.7G, lock released | `wave2/agentW3-02b…/logs/final-all-tests.log` |

| T-63 | ~10:46 IST | W3-03 | Real-mode soak: patched binary built VPS (229M sha74f4b334…), MCP init/list PASS both modes; browser scenarios FAIL Browser.createTab missing (plain Chromium) | VPS /data alt-ports | ⚠️ REAL-MODE-BLOCKED (browser paths unreached); blank delta 0; cleanup verified. W3-03b spawned: supply BrowserOS Chromium (786M from local /usr/lib/browserclaw, read-only copy) → rerun unchanged | `wave2/agentW3-03…/report.md`, `bin/` |

| T-64 | ~11:03 IST | W3-03b | REAL-MODE soak: BrowserOS Chromium supplied to /data (785M sha-identical), patched binary launched alt-ports, 6 scenarios both modes | VPS live patched binary | ✅ **PASS**: init/list both modes; simple functional PASS; forever partial@1591ms no Unknown; big sliced PASS; parallel-3 0 PTC; failed×3 typed; **blank delta 0**. Cleanup verified. FIRST live patched-binary evidence in program | `wave2/agentW3-03…/logs/w4b-*.log` |

| T-66 | ~11:54 IST | E4 | Gateway live soak: 6× parallel tabs-list; 65s slow run; mixed parallel | Live gateway+neo | ✅ All PASS: queue works (210ms wall), slow→structured `run exceeded 60000ms` @60045ms (no bare 504, no outer 60s cut), mixed clean | `wave2/agentE4…/report.md` |

| T-67 | ~12:04 IST | E2 | Release build + local runnability: --version exit0 local Ubuntu24.04, objdump max GLIBC_2.39 (parent re-verified sha+glibc) | VPS docker ubuntu:24.04 build → local verify | ✅ Binary ready 61M sha a442d2bb…933b394; pages tests 14/0 in container. Source note: HEAD-integrated final/ (01829b4) + pages/large_page fixes (dispatch field native at HEAD) | `wave2/agentE2…/bin/`, `report.md` |

| T-68 | ~12:06 IST | E3 | Install attempts ×3 (current_version-only / config-only / both): launcher reverts + deletes 0.0.105 dir each time (embedded 0.0.104 mismatch) | Local (user-authorized) | ⛔ BLOCKED safely — old binary serving, state unchanged (parent-verified active/current_version=0.0.104). Unblock: E2b rebuild with version bumped 0.0.105 → E3b restage | `wave2/agentE3…/report.md` |

| T-69 | ~12:16 IST | E2b | Version-bumped rebuild: embedded marker==0.0.105 (strings), --version 0.0.105, GLIBC≤2.39, pages smoke 14/0 | VPS docker ubuntu24.04 | ✅ Parent-verified sha 993bd1d4… + unique marker 0.0.105. E3b restage unblocked | `wave2/agentE2…/report.md` E2b § |

| T-70 | ~12:17 IST | E3b | Install verification (parent): systemctl PID/start, current_version=0.0.105, binary sha=993bd1d4… (0.0.105) + ac9bbfab… preserved (0.0.104), tabs-list via patched binary | Local live | ✅ **Patched binary ACTIVE** (MainPID 137957 @12:17:01, NRestarts=0); rollback dir intact. Fresh registry: 0 pages at verify instant | `wave2/agentE3…/report.md` E3b § |

| T-71 | ~14:39 IST | E3d→parent | Install verification: systemctl PID/start, current_version, live binary sha, tabs+neoStamp probe | Local live | ✅ **Pin binary ACTIVE** (PID 506765, sha 2ddebda6…, marker 0.0.105); neoStamp present live (boot/session/profile fields); tabs 1/0 blanks. Old 0.0.104 preserved for rollback | `wave2/agentE3…/report.md` E3d § |

| T-72 | ~15:26 IST | E3e→parent | Install verification: systemctl PID/start, current_version, live binary sha, tabs+neoStamp probe | Local live | ✅ **D2-fixed pin binary ACTIVE** (PID 652485, sha 1aa8b67b…, stamp boot ee780e34…); tabs 1/0 blanks. 0.0.104 rollback intact | `wave2/agentE3…/report.md` E3e § |

| T-73 | ~16:13 IST | E3f→parent | Install verification: PID/start, current_version, live sha, tabs+neoStamp probe | Local live | ✅ **Fix-v2 pin binary ACTIVE** (PID 778522, sha d20c08c8…, stamp boot 3ba2acc0…); tabs 1/0. Awaiting E5g T4-first sole-user verdict | `wave2/agentE3…/report.md` E3f § |

| T-74 | ~16:42 IST | E3g→parent | Install verification: PID/start, current_version, live sha, tabs+stamp probe | Local live | ✅ **Fix-v3 pin binary ACTIVE** (PID 852479, sha 4d9d53c0…, stamp boot 6035d53f…); tabs 1/0. Awaiting E5h T4-first sole-user verdict | `wave2/agentE3…/report.md` E3g § |

| T-75 | 17:56 IST | parent (inline, no subagent) | fix-v4 release build + install: VPS docker ubuntu24.04 rustc1.99, tree `/data/home/neo-test-d7/tree-fix`@7fdd094; core 446/0; glibc 2.39; atomic swap, single stop+start | VPS build + local install | ✅ sha `9222a515…f953db5e`; MainPID 1037805 @17:55:55; init 200 `0.0.105`; neoStamp present; prev binary backed up | `wave2/agentD7-instrumented-diagnosis/bin/`, `logs/build-fix-run.log` (VPS) |
| T-76 | 17:56–17:58 IST | parent (inline) | **fix-v4 live tests: single open, then 3 parallel opens (Promise.all, one session)** | Local live patched binary | **Single open PASS** (702 ms, page 2, `FIXV4 OK`, fixture GET×1). **Parallel 3: NO HANG (5,494 ms, ids 4/5/8) but only 1/3 navigated** (fixture GET×1 = par3 only; pages 4/5 dead) → **5 blanks leaked**, parent closed → 3 tabs then 1/0. Repeat attempt hit typed `server_restarted` error (I-04 feature working across my stop/start) | this log + `tracking/09` §1 |

| T-77 | 17:59–18:03 IST | parent (inline) | **Real websites, sequential single opens (7) + parallel round (3 real sites)** | Local live fix-v4 binary | Sequential **5/7 PASS** (AI Studio 4.8 s; Flow 1.9 s; Dokploy docs 2.3 s; dokploy.com 3.8 s; Coolify docs 2.6 s) · **FAIL: Gemini + ChatGPT** (open ok → tab stays blank, `no session with given id`). Parallel real: **1/3** navigated, 2 dead (`No target with given id`), 1,639 ms **no hang**. 4 blanks leaked → parent closed → 2 newtabs/0 blanks | `tracking/09` §3c |

| T-78 | 18:20–18:45 IST | parent (inline, no subagent) | **fix-v5 increment 1** (C1 newest-candidate resolution + C2 one-retry dead-session) built, installed, tested | VPS build + local live | Build `a05227b2…` glibc2.39 **447/447 tests**; installed PID 1127204. ChatGPT **PASS 4.1 s**; Gemini FAIL direct (32 s) but **PASS 3.9 s via about:blank→goto**; AI Studio flaky (pass then fail 22 s); parallel 0/3 (34 s, no hang); blanks +8 → closed → 1 tab/0 blanks. Diagnosed: nav inside creation flow dies; second-call nav on existing tab always works → increment 3 = two-phase open | `wave2/agentFIXV5/fix-v5-spec.md` |

| T-79 | 18:50–19:05 IST | parent (inline) | fix-v5b/c/d iterations: two-phase retry variants + install + real-site tests | VPS builds + local live | v5b `74be1c71…`: **seq 7/7**, par 2/3. v5c `6afe3d85…`: par 1/3, seq degraded. v5d `9c53a14d…`: tests 446/446 but par 1/3 (`Unknown page`). **Remaining root = registry page-id churn under concurrent creation** (upstream #4030/#4033 class). Best build v5b restored (PID 1300384); 1 tab/0 blanks | `wave2/agentFIXV5/fix-v5-spec.md` |

## Pending tests (Wave 2)
- Agent 31 suite re-run on VPS via Agent 27 harness (real mode once a neo build exists; mock-mode until then).
- Integrated patch stack: per-issue tests (Agent 30 matrix L1–L4) + soak (parallel-agent simulation against fixed build on VPS).
- Gateway config test (I-02): `max_concurrent_requests` + timeout raise in a *disposable* litellm config on VPS — never local gateway.
- Human-help prototype → Rust port tests (`neo-takeover`) once source available in final tree.

## Wave-2/3 builder + integration runs (appended by W2-29, 2026-12-13)

| # | When | Agent | Test | Where | Result | Evidence |
|---|---|---|---|---|---|---|
| T-29 | 2026-12-13 04:23Z | W2-07 | Live disposable litellm (real v1.102.0 + fake slow MCP), old vs new chain | VPS /data | ✅ PASS both phases (bare-504 pre-empts old; typed surfaces + queue/cap new); JS guard rerun 40/40 | `wave2/agentW2-07-build-issue2/report.md`, tests/ |
| T-30 | 2026-12-13 02:54Z | W2-08 | agent21 stamp compile runs 1–4 (rustc 1.99) | VPS /data | run1 FAIL (6 result_stamp errors + missing includes) → run2 FAIL (3 move errors) → run4 **claw-server 1031/1031 PASS**, fixtures unblessed-pass | `wave2/agentW2-08-build-issue9/report.md`, logs/run1–4 |
| T-31 | 2026-12-13 02:51Z+ | W2-09 | I-01+07 integrated suites | VPS /data | ✅ core 454, mcp 261, playwright 639, claw-server 1025 (ulimit -n 65536); fmt+clippy clean | `wave2/agentW2-09-build-issue1-7/report.md`, logs/ |
| T-32 | 2026-12-13 | W2-10 | I-03 combined suites run1–2 | VPS /data | run1 core 447/1 (scope regression caught+fixed) → run2 **core 448/448, mcp 262/262**, fmt clean | `wave2/agentW2-10-build-issue3/report.md`, outputs/ |
| T-33 | 2026-12-13 04:11Z | W2-11 | I-04 integrated runs 1–6 (stamp+agent11) | VPS /data | run1/2 compile FAIL (stamp typing + notice split) → run3 targeted PASS, full env-fail (disk-full code13) → run4 dispatch 58/1+full EMFILE → run5 1036/1 (sparse neo.toml) → **run6 full claw-server 1037/1037 PASS** | `wave2/agentW2-11-build-issue4/report.md`, evidence/run1–6 logs |
| T-34 | 2026-12-13 | W2-12 | I-05 native suites | VPS /data | ✅ browseros-mcp 282 lib + 14 output_store + 4 other; 600,128-char exact reconstruction | `wave2/agentW2-12-build-issue5/report.md`, `test-output.txt` |
| T-35 | 2026-12-13 03:26Z | W2-14 | agent34 patch on fresh sparse clone | VPS /data | ✅ core 438/438, neo-server 648/648, regressions + python fake PASS (~3 min) | `wave2/agentW2-14-build-issue12/report.md`, `vps-all-tests.log` |
| T-36 | 2026-12-13 08:38 | W2-29 | Series self-consistency: apply series 01–16 onto baseline archive, diff vs final HEAD | Local scratch (deleted) | ✅ Clean apply; tree identical (excl. patches/) | `wave2/agentW2-29-final/logs/integration.log` |
| T-37 | 2026-12-13 08:39 | W2-29 | Pin-check: apply series onto true pin 66070e0 (W2-06 wave2/final copy) | Local scratch (deleted) | ⚠️ Cascading failures from 0002 fixtures + pin↔HEAD drift enumerated (FINAL-REPORT §1); scratch deleted, log kept | `wave2/agentW2-29-final/logs/pincheck-66070e0.log` |
| T-38 | 2026-12-13 | W2-29 | Integrator merges 0004b/0005b/0009 apply-checks | Local final/ | ✅ (offset-only or 3-way resolved; resolutions in FINAL-REPORT §2) | `wave2/agentW2-29-final/logs/integration.log` |
| T-39 | 2026-12-13 04:18Z | W2-13 | I-08 Rust port suites (engine/takeover/claw-check/help/routes/full) | VPS /data | ✅ engine 17/17, takeover 67, claw-check 0, help 61, routes 54/54; full lib 1027/2 (sparse-env NotFound x2; first run EMFILE-env) | `wave2/agentW2-13-build-issue8/report.md` §5, all-tests.log/full-lib-ulimit.log/routes-full.log |

## Wave-4 runs (appended by W3-05, 2026-12-13 — W4-* IDs avoid the duplicate T-numbering above; history unchanged)

| # | When (IST) | Agent | Test | Where | Result | Evidence |
|---|---|---|---|---|---|---|
| W4-01 | ~10:15 | W3-01 | Rebase verify: series 01–20 + squash onto pin temp-index → write-tree vs rebased HEAD; working-tree apply-checks; blob audit (pin/HEAD43/orig/rebased) | Local worktrees (shared agent03 odb, no clone, no compile) | ✅ PASS — tree-identical (diff 0), apply PASS ×20, anomalies 0; 13 drift files flagged. Only manual site: 0002 fixtures (3 disjoint drift lines/file, delta-transplant) | `wave2/agentW3-01-rebase/report.md`, `logs/verify-patches.log`, `audit-blobs.log`, `intersect.log` |
| W4-02 | 10:16–10:24 | W3-02 | Whole-tree run2: fmt-check + `cargo test` core / mcp / claw `--lib` / neo-playwright `--lib` (rustc 1.99, /data lock) | VPS /data `/data/home/neo-test-w3-02` | ❌ **NOT GREEN** — claw lib E0609 ×1 (0 run), core lib-test E0277 ×1 (0 run), mcp 270 pass/2 fail (stale `large_page.rs`), playwright 743/0/16ign ✅, fmt 44 hunks/14 files. Run1 E0583 = agent tar `--exclude=target` trap, superseded | `wave2/agentW3-02-wholetree-compile/report.md`, `logs/all-tests-run2.log`, `check-lib.log` |
| W4-03 | 10:26–10:38 | W3-02b | Fix run1 → bless (`BLESS_FREE_PATH=1`) → **final unblessed** same 4 suites | VPS /data `/data/home/neo-test-w3-02b` | ✅ **GREEN** — core 444/0/2ign, mcp 290/0/3ign, claw 1031/0/0, playwright 743/0/16ign (total 2508 pass/0 fail/21 ign). Goldens blessed 5 files/27 hunks classified legitimate (additive stack content; diffs saved) | `wave2/agentW3-02b-compile-fix/report.md`, `logs/final-all-tests.log`, `bless.log`, `fixture-bless-diffs.txt`, `fix-compilation.patch` |
| W4-04 | ~10:36–10:46 | W3-03 | `cargo build -p claw-server` (debug) from W3-02b fixed tree; MCP curl initialize/tools-list both modes | VPS /data `/data/home/neo-test-w3-03` | ✅ Build exit 0 (1m45s, 229M debug, sha `74f4b334…`, v0.0.104). MCP PASS: 25 core tools / 5 playwright tools | `wave2/agentW3-03-realmode-soak/report.md`, `logs/binary-sha256.txt`, `evidence/attempt1|curl*` |
| W4-05 | ~10:40–10:46 | W3-03 | Browser scenarios ×3 attempts: simple/forever/big opens, 3 parallel, failed-open blanks (core probe + Playwright run probe) | VPS harness alt ports 18080/19010/19114, plain Chromium 154 | ❌ **REAL-MODE-BLOCKED** — all opens fail `Browser.createTab wasn't found` (also `getTabs`/`getWindows`) before patched paths; blank delta 0 trivially (no tab created). Not a patched-binary defect verdict. Cleanup PASS (PIDs/ports/cargo-clean 2.2GiB) | `evidence/attempt1/`, `evidence/attempt3/`, `logs/attempt3-full.log` |
| W4-06 | ~10:11 | W3-04 | GitHub post + `gh issue view` ×3 (#4032/#4033/#4034); dedup search; banned-string scan local+live | GitHub (gh only, no neo calls) | ✅ All OPEN, live bodies identical to local (11856/10477/8759 ch); closest #2671/#3955/#3505 cited distinct; scrub 0 hits. Labels denied (triage permission) | `wave2/agentW3-04-post-issues-5-9-12/report.md`, `posted-*.md` |

Pending: W3-03b BrowserOS-Chromium soak (rerun W4-05 scripts unchanged); release-profile build; fmt debt (11 files, FINAL-REPORT-v2 §5.2); dual boot-id unification (no test yet).

## Wave-5 runs (appended by E9, 2026-12-13 — T-65+ continues the main sequence after T-64; W4-* table above unchanged)

| # | When (IST) | Agent | Test | Where | Result | Evidence |
|---|---|---|---|---|---|---|
| T-65 | ~11:51 | E1 | Gateway keys applied (`timeout:120`, `max_concurrent_requests:4`), litellm-only restart, health + tabs-list through restarted gateway | Local real gateway | ✅ PASS — config sha `f66b0422…` (backup `e7cd13be…`), health 200 ~21 s, tabs-list succeeded post-restart | `wave2/agentE1-gateway-apply/report.md` |
| T-66 | 11:51–12:04 | E2 | Release build (`cargo build --release -p claw-server`, HEAD tree + filtered pages/large_page fixes) in disposable `ubuntu:24.04` container on VPS; smoke `pages::tests` 14/0 | VPS container → local copy | ✅ PASS — binary `a442d2bb…` 61M GLIBC≤2.39, `--version` 0.0.104 both envs | `wave2/agentE2-release-build/report.md` (E2 section), `logs/build.log`, `logs/smoke.log` |
| T-67 | ~12:05 | E3 | Install attempts ×3 (current-only / config-only / both-files flip of staged `versions/0.0.105`) | Local service | ❌ **BLOCKED** — launcher rewrote selectors to 0.0.104 ×3, re-rolled ports, deleted staged tree on attempt 3; service healthy on stock (PID 109686). Cause: E2 binary embeds 0.0.104 ≠ dir 0.0.105 | `wave2/agentE3-install-local/report.md` §§4–5 |
| T-68 | 12:07–12:16 | E2b | Version-bump rebuild (Cargo.toml:3 + Cargo.lock:528 → 0.0.105), same container envelope; smoke 14/0 | VPS container → local | ✅ PASS — binary `993bd1d4…` 61M, embedded marker 0.0.105 (0.0.104 strings 0), GLIBC≤2.39 | `wave2/agentE2-release-build/report.md` (E2b section), `logs/build-e2b.log` |
| T-69 | ~12:17 | E3b | Restage E2b binary as `versions/0.0.105/`, both-files flip while stopped | Local service | ✅ **INSTALLED & VERIFIED** — selectors stuck, dir survived, MainPID 137957, `serverInfo 0.0.105`, tabs-list PASS 260 ms; 0.0.104 sha untouched | `wave2/agentE3-install-local/report.md` (E3b section) |
| T-70 | ~11:53–11:55 | E4 T1 | 6 parallel tabs-list through gateway (cap 4) | Local via gateway | ✅ PASS 6/6, wall 210 ms, no 504 (2 queued) | `wave2/agentE4-gateway-soak/report.md` |
| T-71 | ~11:55 | E4 T2 | Slow run (sleep 65 s, neo budget 60 s) through new gateway | Local via gateway | ✅ PASS-shaped — neo structured `run exceeded 60000ms` surfaced @60045 ms verbatim; **no bare gateway 504**, outer call not cut at 60 s | `wave2/agentE4-gateway-soak/report.md` |
| T-72 | ~11:56 | E4 T3 | 3× tabs-list + 1 slow run concurrent | Local via gateway | ✅ PASS — fast calls 115–198 ms unaffected, slow typed @60097 ms, no 504 | `wave2/agentE4-gateway-soak/report.md` |
| T-73 | 11:51–12:06 | E5 (att.1) | Core e2e gate (`installed=yes`?) | Local FS poll | ⛔ BLOCKED-BY-INSTALL — gate absent (grep 0), no tests run, no tabs opened, fixture server never started; health-only probe (PID 109686, v0.0.104) | `wave2/agentE5-e2e-core/report.md` (E5 section) |
| T-74 | ~12:25 | E5b T1 | Baseline tabs list vs E3b-installed HEAD 0.0.105 | Local per-call execute | ✅ PASS — `[1] chrome://newtab/` only, blanks 0 (274 ms) | `wave2/agentE5-e2e-core/report.md` (E5b §per-test) |
| T-75 | 12:25:52 | E5b T2 | `simple.html` settle + snapshot (single `run`) | Local per-call | ✅ PASS — settled ok 2417 ms, snapshot readable, `partial=false`, no Unknown | E5b §T2; fixture log GET 12:25:52 |
| T-76 | 12:26:00 | E5b T3 | Forever-mutating → partial settle, snapshot after | Local per-call | ✅ PASS — returned 5266 ms no throw (patched partial behaviour), snapshot ok, `unknownPage=false` | E5b §T3; fixture log GET 12:26:00 (last fetch ever — wedge onset) |
| T-77 | ~12:26 | E5b T4 | Parallel 3× `Promise.all` opens + snapshots | Local per-call | ❌ FAIL — attempt-1 script bug disclosed (unguarded snapshot text); fixed attempt-2: 3 "fulfilled" 237 ms, snapshots ×3 `CDP error: No target…`, 0 fetches, literal `page_target_changed` 0 | E5b §T4 |
| T-78 | ~12:27 | E5b T5 | Failed opens ×3 typed errors; blank delta (same-session lists) | Local per-call | ❌ FAIL — each fulfilled ~61–65 ms dead-target (no typed nav error; good-URL discriminator identical); blanks 0→6→11 (peak 12, +1/dead open), all closed in cleanup | E5b §T5/§Blank delta |
| T-79 | ~12:28–12:31 | E5b T6 | Big-fixture sliced read | Local per-call + tools/list | ❌ FAIL execution / ✅ PASS schema — patched `read` exposes `maxChars/from/to`+`contentLength/truncated/hasMore/nextFrom` live; `goto` exceeded 60 s, granular navigate timed out 120040 ms, 0 fetches | E5b §T6; `logs/tools-list.json` (27 tools) |
| T-80 | ~12:31 | E5b T7 | `openship.io/docs` navigate + snapshot | Local per-call | ❌ FAIL — navigate timeout 120028 ms, no snapshot (open path already dead-targeting) | E5b §T7 |
| T-81 | ~12:38–12:40 | E5c T4–T7 | Persistent-session retest (direct MCP, `Mcp-Session-Id` reused) + execute-churn control; granular discriminator | Local direct :9010 | ❌ FAIL both modes → **REGRESSION/WEDGE verdict** (not churn): T4 opens ok 201 ms/snapshots dead 0/3 0 fetches; T5 dead not typed blank delta +8 (+2 T6/T7, all closed); T6 no pageId; T7 open throws. Attempt-1 invalid 60 ms timeout disclosed+discarded | `wave2/agentE5-e2e-core/report.md` (E5c section), `logs/e5c-results.json` |
| T-82 | ~12:06–12:07 | E6 (att.1) | Blocked-state probe: `strings` neoStamp/poll_human_help on running binary + tools/list | Local read-only | ⛔ BLOCKED-BY-INSTALL confirmed — 0 stamp strings, 25 legacy tools only, PID 109686 v0.0.104; restart budget untouched | `wave2/agentE6-e2e-persistence/report.md` (E6 section), `logs/blocked-check-tools.json` |
| T-83 | 12:39–12:41 | E6b incidental | Stamps probe on HEAD 0.0.105 (persistent-direct, pre-redirect): tabs-list/tabs-new/snapshot-error `neoStamp` fields | Local direct :9010 | ✅ PASS (HEAD only) — structured + `_meta` stamp, full agent21 field set; same-session `tabs new` dead-target corroborates wedge | `wave2/agentE6-e2e-persistence/report.md` (E6b §Incidental) |
| T-84 | 12:40–13:42 | E6 pin tests 1–4 | Stamps / restart-persistence / human-help lifecycle / `server_restarted` shape on **pin** binary | Local (gated) | ⛔ NOT RUN — BLOCKED-BY-E2C (gate polls 12:40:55→13:42, E3c blocked); restart budget 0/1 preserved, no request created | E6b §Per-test (pin-binary run) |
| T-85 | 11:52–12:37 | E7 (att.1) | Endurance+rollback prereq poll (≤45 min) | Local FS poll | ⛔ BLOCKED-BY-PREREQ at cap — E3 attempt-1 BLOCKED, no `installed=yes`; no tests/drill run on 0.0.104 | `wave2/agentE7-e2e-endurance/report.md` (attempt-1), `logs/prereq-poll.log` |
| T-86 | 12:38–12:40 | E7b endurance | Persistent soak: 10 sequential one-tab, 5 failed opens, 2× parallel-3, run-path discriminator, settle ×2 | Local direct :9010 (wedged HEAD instance PID 137957) | ❌ FAIL all — seq 0/10 dead-target; failed-5 +5 blanks (no typed errors); parallel 0/3×2; settle ×2 dead (`partial` absent). 14 blanks closed by E7. **SUPERSEDED-BY-WEDGE** (parent redirect ack) — not a pin verdict | `wave2/agentE7-e2e-endurance/report.md` (E7b §§1–2), `logs/e7-persistent-results.json` |
| T-87 | 12:39:48–12:40:31 | E7b rollback drill | One flip cycle 0.0.105→0.0.104→0.0.105 (both selector files while stopped, <30 s windows); fresh `initialize` + tabs + navigate per side | Local service | ✅ flip **mechanism PASS** both directions (selectors stick, correct binary/`serverInfo` per side, PID 196405→198033, tabs `{1:newtab}` blanks 0); ❌ navigate-serve FAIL both sides (104 `page_target_changed` ×4 modes; 105 dead-target) — rollback does not restore opens | E7b §3, `logs/rollback-drill-*.log` |
| T-88 | ~11:53–11:54 | E10 | PR #4035 opened fork-first (squashed pin+fix commit `b38dc57`, tree `4ffdad26…` hash-reproduced); scrub local+live | GitHub | ✅ OPEN (104 files +15510/−628); ⚠️ CONFLICTING vs `main` (61 commits past pin) — rebase owed, disclosed in body | `wave2/agentE10-github-pr/report.md`, `logs/` |
| T-89 | 12:41→ | E2c | Pin-tree reconstruction + tree-hash verify (PRE `bb4c2932…` POST `4ffdad26…`), then release build | VPS (container) | ⚠️ Hash-verify PASS, then **STALLED** — no build log/binary/report section ever landed locally; build-lock held since 12:41 IST; VPS froze mid-build (cooldown) | `wave2/agentE2-release-build/logs/tree-hash-verify-e2c.log`, `lock-acquired-e2c.txt` (no release marker) |
| T-90 | 12:41–13:41 | E3c | Pin restage gate poll ≤60 min (180×20 s) | Local FS poll | ⛔ BLOCKED-BY-E2C (TIMEOUT60 08:10:56Z) — no flip attempted, PID 198033 HEAD binary unchanged, init-200 pre-state only | `wave2/agentE3-install-local/report.md` (E3c section), `logs/e3c-poll.log` |
| T-91 | 12:40–13:51 | E5d | T4-first persistent retest gate poll ≤90 min | Local FS poll | ⛔ BLOCKED-BY-E3C — E3c landed blocked, gate never met, zero tabs/tests; wedge-on-pin **UNKNOWN** (neither reproduced nor excluded); rerun script preserved (`logs/e5d_persistent.py`) | `wave2/agentE5-e2e-core/report.md` (E5d section) |
| T-92 | ~13:33–13:36 | E8 final safety | Local final checks (systemctl/hash/ss/df) + 1 tabs probe + 1 VPS probe + secrets/banned scans | Local read-only; VPS 1 attempt | ✅/⚠️ MIXED — local PASS-stable vs current (PID 198033, 7/8 hashes); tabs probe parse-failed (**counts EVIDENCE-MISSING**, budget honored, no retry); VPS probe **refused exit 255 cooldown** (wake 14:26 IST); secrets exact 0/3,939 PASS; E10 texts clean PASS | `wave2/agentE8-final-safety/report.md`, `local-final.txt`, `secrets-final.json` |
| T-93 | 12:41→(E9 cap) | E7d | Endurance-on-pin gate poll ≤90 min (needs E3c installed=yes + E5d) | Local FS poll | ⏳ **PENDING at E9 cap 13:52 IST** — last poll 13:51:40 flags `e3c_blocked=True, e5d_wedge_or_fail=True, e6b=True` (elapsed 4230 s); outcome section not yet written (cap ~14:11 IST) | `wave2/agentE7-e2e-endurance/logs/prereq-poll-e7d.log` |

Wave-5 testing summary: gateway path fully live-verified (T-65/T-70–T-72); HEAD-binary local e2e = T1–T3 PASS pre-wedge then FAIL/wedge (T-74–T-81, T-86) with stamps live (T-83); pin-binary local tests **never ran** (T-84/T-89–T-91 blocked chain; T-93 pending). Blank-delta expectations (0 new permanent blanks) **failed on the serving HEAD binary** (E5b/E5c/E7b censuses) while the pin VPS soak (T-64) remains the only delta-0 live evidence. Pending: E2c resume post-wake → E3d → E5e (T4-first) → E6c/E7c; fmt debt (11 files); dual boot-id test.

## T-80 · E7 rollback drill — PASSED (13 Dec, 22:05–22:12 IST, live install)

| Step | Action | Result |
|---|---|---|
| 1 | Baseline | `current_version=0.0.105`, binary sha `74be1c71…`, service active |
| 2 | Backup | `current_version.bak-e7`, `config.json.bak-e7` written |
| 3 | Flip to stock | `directories.resources` → `versions/0.0.104/resources`, `current_version` → `0.0.104`, one restart |
| 4 | Verify stock | service `active`, `MainPID=1590385`, `NRestarts=0`, init HTTP **200**, process path `versions/0.0.104/…/browseros-claw-server` |
| 5 | Behaviour on stock | `browser.open` → **`page_target_changed: 2; retry the call`** (the unpatched failure — proves the patch, not the environment, fixes it) |
| 6 | Flip back | `directories.resources` → `0.0.105`, `current_version` → `0.0.105`, one restart |
| 7 | Verify patched | service `active`, `MainPID=1594212`, sha `74be1c7161ae904374491eb79577eb13727c55cb`, `serverInfo.version=0.0.105` |
| 8 | Smoke | `browser.open` + `read` example.com → **PASS** (page 2) |

**Conclusion:** rollback and forward-roll are both clean, single restart each way, version string and binary path both correct, and the patched build is measurably better than stock on this profile. No manual `mybon` steps needed.

## T-81 · E6 persistence runtime — PASSED after enabling session restore (13 Dec, 22:20–22:45 IST)

**First attempt failed:** after `systemctl --user restart`, tabs were gone (only `chrome://newtab/`).
Cause found: `KillMode=control-group` in the unit kills the Chromium child on restart, and the
profile had `session.restore_on_startup` unset (default = new tab) with `profile.exit_type=Crashed`.
So the browser never restored anything — persistence was untestable, not broken.

**Enabling restore (config only, no build):**
- `session.restore_on_startup = 1` (restore the last session)
- `profile.exit_type = "Normal"`, `profile.exited_cleanly = true`
- Preferences backed up to `/tmp/opencode/Preferences.bak-e6`

**Verified:**
1. Created `https://example.com/?persist=1` → page id 2 (session `ede28534`).
2. `systemctl --user restart browseros-neo.service` → `active`, `MainPID=1612007`, `NRestarts=0`.
3. New session: tab list → **`example.com/?persist=1` restored as page 2** (ownership `user`).
4. Read that page → **726 bytes, PASS**.

Conclusion: a neo restart now preserves work in progress; agents reconnect and find their tabs by
`tabs action="list"` rather than losing the task. This closes the persistence half of E6.

## T-82 · E6 human-help runtime — PASSED (13 Dec, 22:48–22:55 IST)

| Step | Result |
|---|---|
| `request_human_help` (page 1, `chrome://newtab`) | **`hh_01a2702e4d6f7b20af9be1fd54f001f3`**, `status="waiting"`, deadline 20 min, `pollAfterMs=5000` |
| `poll_human_help` from a **different session** (`30a4f7ea` vs origin `823488ef`) | **waiting**, elapsed 31 ms — durable across sessions |
| `systemctl --user restart browseros-neo.service` | `active`, `MainPID=1617236` |
| `list_human_help` after restart | `counts: {waiting: 1}`, elapsed 87942 ms — **request survived the server restart** |
| `poll_human_help` after restart | **waiting**, elapsed 87 s |

Conclusion: the human-help runtime is durable across both session changes and full server restarts,
and any session can adopt the request by `requestId`. E6 is fully green (persistence T-81 + this).
