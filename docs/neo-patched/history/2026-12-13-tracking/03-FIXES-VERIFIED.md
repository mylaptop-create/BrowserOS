# Fixes verified — register

Verification levels:
- **V0** agent-reported only
- **V1** parent-verified files exist (ls/read/head) in this session
- **V2** tests executed by agent with saved output (test-output files read/verified to exist)
- **V3** parent independently re-ran/re-checked (hash, live probe, gh view)
- **V4** integrated into final tree + VPS/live soak — **nothing is V4 yet** (integration wave pending; VPS asleep til 2026-12-12T22:50:11Z)

| Issue | Fix | Level | Evidence |
|---|---|---|---|
| I-01 | Agent 17 concurrency gate | V2 | 14/14 tests (test-output saved); parent verified files exist. 10 opens @cap2 → max2, 0 corruption |
| I-01 | GitHub issue #4027 | **V3** | Parent: `gh issue view 4027` → OPEN, correct title/URL |
| I-03 | Agent 09 settle fix | V2 | 11/11 tests; patch applies clean to fresh baseline; parent verified report+patch exist |
| I-05 | Agent 13 sliced-read prototype | V2 | 15/15 tests; 600,128-char fixture hash-exact reconstruction (13 chunks); parent verified deliverables incl. prototype tree |
| I-06 | Agent 15 fast-path script | V2→**V3-ish** | Live runs saved (out/, manifests): 7 URLs ~4.1s; quota-exhaustion path exercised honestly. Parent verified files; live re-run is Wave-2 work |
| I-07 | Agent 16 guidance patch | V2 | `git apply --check` clean on pristine upstream HEAD by agent; local SKILL md5 unchanged (`4b30e99…`). Rust tests not run (docs-only) |
| I-08 | Agent 19 human-help prototype | V2 | 17/17 fake-clock tests; patch applies to empty tree; parent verified folder contents |
| I-10 | Agent 22 discover.py | V2 | Live subcommand tests both hosts (exit codes incl. clean challenge-stop); parent verified files |
| I-11 | Agent 23 forensics + template | V1 | DB evidence quoted in report; parent verified report exists (12K). Template adoption = process, not testable code |
| I-02 | (config proposal) | V0 | Agent 06 file:line evidence; no config changed anywhere — verification = Wave-2 gateway-config test on VPS |
| I-04 | (persistence fix) | — | Agent 11 running |
| I-09 | (stamping fix) | — | Agent 21 running |

| I-02 | Agent 07 neo-guard patch | V2 | 40/40 (26 existing + 14 new) ×3 runs in clone + E2E wrapper-vs-fake 6/6; `git apply --check` clean, 40/40 pristine. Real bug caught (AbortError evading patterns). Parent verified report exists; patch itself not re-applied by parent yet |
| I-03 | Agent 09 settle fix (+08 correction) → **W2-10 Rust build** | **V2-build** | Agent09 alone insufficient (pinned W2-17). Combined fix implemented in real tree: core 448/448 + mcp 262/262 on VPS rustc1.99 under build-lock; 1 regression caught+fixed. Live patched-binary dogfood still owed (no server binary run yet) |
| I-08 | Agent 18 trace (no fix) | V1 | Source @claw-server/v0.0.104 + audit-DB timeline (69.5s/160.1s gaps, still Bitwarden login); verdict: human absent/missed one-shot notification most likely; 75s chunk vs 60s gateway contributing |

| I-01 | Agent 05 upstream patch | V2 (VPS-executed, path caveat) | New tests fail pre/pass post; core 439/439, mcp 261/261, playwright 639 pass on VPS rustc 1.100.1 (agent-reported; parent verified files exist). Live-browser dogfood pending W2-16. VPS access path discrepancy (alternate exec vs cooled ssh gateway) to resolve in Wave 2 |

| I-12 | Agent 34 close_created/sweep patch | V2 | Rust regressions pass; core 438/438, neo-server 648/648 (agent-run, rustup-in-folder then removed); python fake buggy23→fixed0 leaks; apply-check clean. Live cleanup separately parent-verified V3 (90→0 blanks, real pages intact) |

| I-01/I-07 | W2-16 soak (simulation) | V2-sim | Buggy 15/15 PTC → fixed caps 15/15 clean, ×3 runs, JS cross-check. Live-build soak still owed (W2-03/W2-09) |
| I-09 | Agent 21 stamp/reclaim via W2-23 | V2-sim | Prototype 3/3 pristine rerun + extended 6/6; live baseline confirms pre-patch absence of stamps. In-tree compile still pending (toolchain) |

| I-02 | Gateway config (timeout120+semaphore4) via W2-07/W2-24 → **E1 applied + E4 live soak** | **V3-live** | Applied config parent-verified (sha f66b0422…, backup e7cd13be…). E4 LIVE: 6 parallel tabs PASS (queue), 65s slow run → structured neo timeout @60045ms (not bare 504), parallel mixed clean. Residual 120s-tie case noted |

| ALL integrated | W3-02b whole-tree (pin+20+fixes) | **V3-build** | Full suites green on VPS rustc1.99 (2508/0): core444, mcp290, claw1031, playwright743. Remaining for V4: real-mode binary soak (W3-03) + deploy smoke (permission-gated) |

## Explicitly NOT verified yet
- Any patch against the real upstream Rust build (no cargo compile of upstream tree yet — Agent 13/17/19 prototypes are reference implementations; Agent 17 cargo-check vs tokio passed, linked test blocked by local root FS 100%).
- Any behavior on the test VPS beyond Agent 31's suite run (flagged discrepancy — see 04) and Agent 22's Oracle-VPS runs (different box).
- Agent 31 VPS column (results-vps.json) — re-verify via Agent 27 harness after wake.

## Wave-3 integration levels (W2-29, 2026-12-13 — appended; rows above are the wave-1 snapshot)

V4 still requires integrated + live soak against a patched binary — **nothing is V4** (no patched binary was built/deployed; soaks were simulations/fakes). V3 below = builder VPS cargo suites on builder-integrated bases + integrator apply-checks/series verification on the final tree. The final tree as ONE tree has not been compiled end-to-end (follow-up in FINAL-REPORT §8).

| Issue | Final level | Basis (evidence pointers) |
|---|---|---|
| I-01/I-07 code | **V3** | W2-09 VPS: core 454, mcp 261, playwright 639, claw-server 1025 (+ulimit fix), fmt/clippy clean; integrated 0003+0003b apply-clean |
| I-02 gateway config | **V3** (proof) | W2-07 VPS live litellm v1.102.0 both-phase PASS + mock 12/12; config itself NOT applied live (operator action) |
| I-02 JS guard | V2–V3 | 40/40 x3 reruns (W2-07/W2-25 patch-tests) on separate JS repo |
| I-03 | **V3** | W2-10 VPS run2: core 448/448, mcp 262/262, fmt clean; 0004b 3-way merge apply-checked |
| I-04 | **V3** (builder-integrated) | W2-11 run6: full claw-server 1037/1037 on stamp+agent11 tree; targeted I-04 suites pass in run3–6; dual boot-id gap + no-global-reconcile remain |
| I-05 | **V3** | W2-12 VPS: browseros-mcp 282 + output_store 14 + other 4; 0006 run.rs hand-merge is the only uncompiled-by-builder hunk |
| I-06 | V2 | Router live runs (agent15, W2-19); no in-tree hook exists to verify |
| I-08 | V2 (pending) | Prototype 17/17 + W2-21 70/70 simulation; Rust port integrated (0008) but builder compile/golden-bless still pending at W2-29 close |
| I-09 | **V3** | W2-08 run4: claw-server 1031/1031 on verified patch (synced 0002c) |
| I-10/I-11 | V2/V1 | Guidance/process only (by design); live-probe evidence in agent22/23 |
| I-12 | V2 integrated (V3 alone) | W2-14 VPS reproduces agent34-alone 438/648; integrated hand-merge (0009/0009b) follows W2-14 3-site guidance but merged tree uncompiled |

Series self-check (W2-29): series 01–16 applied onto baseline archive reproduces final HEAD tree byte-identical (pre-0005c-e/0009b regeneration; regenerated series 01–20 at close-out). Pin-check vs true pin 66070e0: logged in agentW2-29-final/logs/pincheck-66070e0.log (cascading failures enumerated in FINAL-REPORT §1).

### Addendum (W2-29 close-out, same day): I-08 → V3 (builder tree)
W2-13 VPS run landed after the table above: engine 17/17, takeover 67, claw compile ✓, help-lib 61, routes 54/54, full lib ulimit re-run 1027 passed / 2 failed (both sparse-snapshot NotFound outside packages: neo.toml + root skills SKILL.md). Integrated-tree goldens still need a bless run on the combined stack. I-12 integrated merge remains V2 (agent34-alone V3). No V4 anywhere.

## Wave-4 final levels (W3-05 close-out, 2026-12-13 — appended; tables above are the v1 snapshot)

Basis: W3-01 rebase verification (tree-identity, blob audit) → W3-02 whole-tree NOT GREEN (3 defects) → W3-02b fixes + **final unblessed whole-tree run GREEN at pin** (core 444/0/2ign, mcp 290/0/3ign, claw `--lib` 1031/0/0, playwright 743/0/16ign; total 2508/0) incl. legitimately blessed goldens → W3-03 binary build + MCP smoke PASS, browser scenarios blocked before any patched path. **V4 still requires live soak vs BrowserOS Chromium — nothing is V4.** "V3-integrated" = combined rebased+fixed tree compiled and passed whole-tree suites on VPS (stricter than v1 builder-base V3).

| Issue | Final level (v2) | Basis / cap |
|---|---|---|
| I-01 / I-07 code | **V3-integrated** | Whole-tree green incl. restored gate test; W3-03 parallel opens never reached gate. Guidance text V2 |
| I-02 gateway | **V3 proof** (config not applied) | W2-07 live litellm proof stands; operator action (§7A v2) |
| I-02 JS guard | V2–V3 | Separate repo; 40/40×3 |
| I-03 | **V3-integrated** | Whole-tree green; forever-mutating live scenario blocked at createTab |
| I-04 | **V3-integrated** | Claw 1031 green incl. bindings suites; dual boot-id gap remains |
| I-05 | **V3-integrated** | Stale-code fails caught (W3-02) → builder-final sync → mcp 290/0 |
| I-06 | V2 | Wrapper router live runs only; no in-tree hook exists |
| I-08 | **V3-integrated** | Claw 1031 incl. help suites + blessed goldens green unblessed; live lifecycle unproven |
| I-09 | **V3-integrated** | `owner_before_close` restoration + claw green; stamp≠token residual |
| I-10 / I-11 | V2 / V1–V2 | Guidance/process by design |
| I-12 | **V3-integrated-compile** (↑ from v1 V2-integrated) | Whole-tree suites green incl. 0009 merge; **live leak soak still owed** — W3-03 blank delta 0 is trivial (no tab created), explicitly not evidence |

Pending upgrades: W3-03b BrowserOS-Chromium soak (per-scenario V4 candidates: I-01 parallel, I-03 partial, I-05 slice, I-12 failed-open census, I-08 lifecycle); I-04 live restart-recovery vs patched binary.

## Wave-5 final levels (E9, 2026-12-13 ~13:52 IST — appended; tables above are the v2 snapshot)

Rule applied literally: **deployed + soaked = V4**. In Wave 5 the only path satisfying both halves locally is the I-02 **gateway config** (deployed by E1, live-verified by E4). No neo-binary path earns deployed-V4: the pin binary was never built/installed (E2c stalled on cooled VPS), and the actually-deployed HEAD binary **failed** its local soak (wedged open path, E5c persistent+control proof). W3-03b's "V4-candidate" therefore remains a *candidate for the pin lineage*, carried forward pending E2c-resume → E3d → E5e — it is not upgraded, and the HEAD-local failures below are recorded against the HEAD lineage specifically, not as a refutation of the pin soak.

| Issue | Final level (Wave-5) | Basis / cap |
|---|---|---|
| I-02 gateway config | **V4-deployed-live** ↑ (was V3 proof) | E1 applied to real LiteLLM (timeout 120/sem 4, backup+restart verified); E4 live end-to-end: 6-way burst queued 6/6 ≤210 ms no 504, slow run surfaces neo structured 60 s timeout @60045 ms. Residual: exact-boundary queue60+run60 tie at 120 s (unchanged, needs >120 s to cover) |
| I-02 JS guard | V2–V3 (unchanged) | Separate repo; wrapper not applied — gateway keys are the deployed fix |
| I-01 / I-07 code | **V4-candidate (pin VPS) / FAIL (HEAD local)** — no deployed-V4 | Pin: W3-03b 3-parallel PASS both modes. HEAD serving binary: E5b T4 FAIL + E5c persistent T4 FAIL (dead-target class, 0 literal `page_target_changed`, 0 fetches — different error class, honestly not the I-01 string). Pin local retest pending (E5d BLOCKED-BY-E3C) |
| I-03 | **V4-candidate (pin VPS)** + local HEAD single-open PASS | Pin W3-03b forever-partial PASS; HEAD E5b T3 PASS pre-wedge (12:26:00, no throw, snapshot OK). Further local settle proof blocked by wedge |
| I-05 | **V4-candidate (pin VPS)**; HEAD schema-live / execution-FAIL | Pin W3-03b sliced PASS. HEAD: tools/list exposes `maxChars/from/to`+flags live (E5b schema PASS) but goto/navigate timed out 60/120 s with zero fetches (E5b/E5c execution FAIL) |
| I-12 | **V4-candidate (pin VPS)**; **FAIL on serving HEAD binary** | Pin W3-03b failed-open blank delta 0. HEAD: E5b T5 verified +1 permanent blank per dead open (0→11, peak 12), E5c +8 same-session, E7b +5 — every dead open leaked. Interim janitor required while HEAD serves |
| I-04 | V3-integrated (unchanged) | Local persistence/restart retest NOT RUN (E6/E6b BLOCKED-BY-E2C; restart budget 0/1 preserved). Dual boot-id gap remains |
| I-08 | V3-integrated (unchanged) | HEAD live tools/list includes `poll_human_help`/`list_human_help` (E6 incidental); lifecycle create→poll→resolve NOT RUN locally. No upgrade |
| I-09 | V3-integrated + **local-live stamp PASS (HEAD)** | E6b incidental persistent-direct: `neoStamp` in structured content + `_meta` with full field set on tabs-list/tabs-new/snapshot-error. Capped below deployed-V4: pin binary undeployed, reclaim/persistence untested (E6 NOT RUN on pin) |
| I-06 | V2 (unchanged) | Wrapper router live runs only; no in-tree hook exists. E5b T7 FAIL is neo-render, not the fastpath |
| I-10 / I-11 | V2 / V1–V2 (unchanged) | Guidance/process by design |

Pending upgrades (unchanged path, now explicit): E2c resume (post-14:26 IST VPS wake) → E2c pin binary → E3d install → E5e T4-first persistent retest → only then E6c (I-04/I-08/I-09 pinned tests) and E7c endurance on pin. E7d outcome section PENDING at E9 cap (gate flags blocked/wedge-fail true; brief logic makes its expected verdict BLOCKED-BY-E3C-class, but E9 records it as unwritten, not asserted).
