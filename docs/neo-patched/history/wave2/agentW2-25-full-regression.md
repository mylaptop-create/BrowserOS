# Agent W2-25 — Full regression: Agent31 suite vs fixed semantics (+ landed patches)

- **Folder:** `wave2/agentW2-25-full-regression/` (this report, suite copy in
  `suite/`, results JSONs, `patch-tests/`, poll + VPS logs)
- **Safety:** No local neo used at any point. Local runs = in-memory fakes,
  stdlib only. VPS contact only via the canonical alias below, sequential
  single sessions, writes only under `/tmp/neo-test-w2-25` (now cleaned up).
- **Suite identity (verified by sha256):**
  `run_tests.py ab201c6452a9b4ad854575ed4530a93ee0644bb78ce711bda9c6c1a4b0251b34`,
  fixture `dc729f79f215805d1d45c4f4a416753380744169c64c5b6c6681ee765ee728f1`
  (614,400 B) — byte-identical to `agent31-test-suite/`.

## 1. Local determinism — `--fake both` ×2

| Run | buggy fake | fixed fake | Exit | Evidence |
|---|---|---|---|---|
| local 1 | **0/9** (all FAIL, contracted reasons) | **9/9 PASS** | 0 | `results-local-run1.json`, `suite/local-run1.log` |
| local 2 | **0/9** | **9/9 PASS** | 0 | `results-local-run2.json`, `suite/local-run2.log` |

Deterministic: the two runs are identical in every field except `seconds`
(verified programmatically); both also match Agent31's original local results
except seconds. Local Python 3.12.3. Failure reasons on buggy are exactly the
contracted ones (T1/T8 goto budget, T2 10>cap2, T3 truncation unflagged,
T4 no restart signal, T5/T5b no handoff, T6 bare 504, T7 profile_id=None).

## 2. VPS rerun + T-12 discrepancy resolved independently

**Exact access path used by W2-25** (this is the canonical tasked-box path,
per W2-01/W2-04, *not* bare `instabox`):

```
ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=20 instabox-mylaptop …
# alias → [REDACTED-HOST]:2222, user [REDACTED-USER]
# hostname verified in-session: instabox-mylaptop-free-vps, Python 3.13.5
```

Readiness polling (local FS only): W2-01 `report.md` landed 22:53Z (SSH works,
Python 3.13.5, `/tmp` 1.3G free, neo absent); W2-03 evidence showed the same
SSH_OK + verdict (harness deploy aborted on its ≥3GB `/tmp` gate — our
stdlib suite needs ~640KB and no neo/ports, so it was unaffected; formal
W2-03 `report.md` never landed, evidence dir only).

**W2-25 VPS run** (single session, 2026-12-12T22:54:36Z, stdin-transferred
`run_tests.py`, fixture auto-regenerated hash-identical):
buggy **0/9**, fixed **9/9**, exit 0 (`results-vps-w225.json`, `vps-run.log`).

**T-12 verdict (independent + W2-04 corroboration):**
- On the tasked box, `/tmp/neo-test-agent31` **did not exist** at 22:52Z
  (W2-01), 22:54Z (W2-25 pre-check, no `/tmp/neo-test-*` at all), or in
  W2-04's checks — and Agent31's files are timestamped 20:47–20:48Z, inside
  this box's documented cooldown (until 22:50:11Z). So the *original claimed
  run on this box* is refuted.
- W2-04 (H2, supported): bare alias `instabox` in `~/.ssh/config` is a
  **different sandbox** (different box-id user/host, different cooldown wake
  2026-12-13T00:01:43Z, probed still-blocked at 22:54:25Z). Agent31's
  `instabox:/tmp/...` spelling matches that alias — it most plausibly ran
  there in an awake window. Near-identical timings prove nothing either way
  (sleep-dominated suite; W2-04 measured claimed-vs-rerun jitter ==
  rerun-vs-rerun jitter).
- **Result content is not in doubt:** claimed results are reproduced
  independently on the tasked box 3× (W2-25 ×1, W2-04 ×2, all exit 0,
  canonical-identical except seconds). The discrepancy was provenance, not
  outcomes. Do not cite Agent05's `oracle-vps` runs or Agent31's bare-alias
  run as evidence about the tasked box.

**Cleanup:** 2026-12-13T02:44:35Z, one sequential session (hostname verified
`instabox-mylaptop-free-vps` before acting): removed only
`/tmp/neo-test-w2-25`, verified absent (`vps-cleanup.log`). This closes the
leftover W2-30 flagged. `/tmp/neo-test-w2-04` (W2-04's, left for inspection)
and W2-08's `/data/home/neo-test-w2-08` tree (2.3G) were **not** touched.

## 3. Wave2 builds W2-07..14 — what actually landed

Polling: 22:54:52Z–23:09:52Z (15 × 60s, `poll-builders.log`), re-checked
2026-12-13T02:43Z. **No W2-07..14 agent ever landed a `report.md`.** State:

| Builder | Landed artifact | Tests landed? |
|---|---|---|
| W2-07 (I2) | `gateway-config.fragment.yaml`; neo-guard staged in `upstream-clone` (4 files); `sandbox/` live+mock outputs **ALL PASS** (residual: hung queued calls can still bare-504 at the gateway boundary) | sandbox/mock outputs only |
| W2-08 (I9) | agent21 patch copy; clone modified (15 files, +649/−164, `result_stamp.rs` untracked); 21MB tarball; `remote-run.sh` prepared | **No** — no cargo log landed |
| W2-09 (I1+7) | `integrated-issue1-7.patch` + staged repo (15 files, +1310/−42) | **No** test output |
| W2-10 (I3) | working tree only, 5 files +496/−17 | **No** |
| W2-11 (I4) | prototype-py only (agent11 copy; `demo_restart.py` fixed) | 13/13 (rerun by W2-25) |
| W2-12 (I5) | work tree only, 5 files +343/−61 + untracked `large_page.rs` | **No** |
| W2-13 (I8) | clean clone, zero changes | **No** |
| W2-14 (I12) | standalone rust logs PASS (core 438/438, neo-server 648/648+3 ign.); conflict trials vs W2-09/W2-10 patches **FAIL** | standalone only |

Patch's-own-tests rerun cheaply by W2-25 (logs in `patch-tests/`):
agent17 14/14, agent19 17/17, agent13 15/15 (node), agent07 40/40 (node),
agent21 standalone rustc 3/3, agent34 python fake PASS (23→0 leaks),
agent11/W2-11 13/13 (note: pre-pause rerun was 12/13 — the one failure was a
`demo_restart.py` unreachable-print harness bug, since fixed by W2-11; the
persistence assertions themselves passed in both runs).

## 4. Final regression matrix (input to W2-29 FINAL-REPORT)

Suite column is identical for I1–I9: **fixed PASS / buggy FAIL as contracted,
local ×2 deterministic + VPS (W2-25 + W2-04×2), exit 0.**

| Issue | Suite test(s) | Patch-test result | Live / harness result | Status |
|---|---|---|---|---|
| 1 page_target_changed | T2 | agent05 Rust (oracle-vps, recorded): 2 new tests pre-fail/post-pass, suites PASS; agent07 guard 40/40 rerun | W2-16 soak **SIM PASS** (15 opens, 0 PTC fixed ×3); real integrated build **pending** | patch-test PASS / live pending |
| 2 bare 504 chain | T6 | agent07 40/40 rerun; W2-07 sandbox live+mock ALL PASS (boundary residual noted) | W2-24 **SIM** 15/15 + scaled 5/5; real litellm VPS leg **BLOCKED** (not installed; disk gate) | patch-test PASS / live pending |
| 3 SPA settle / Unknown page | T1, T8 | agent09 prototype 11/11 recorded; W2-17 combined 08+09 extension 8/8 (agent09 alone insufficient under registry-prune) | real binary **pending** (W2-10 tree untested) | sim PASS (combined) / live pending |
| 4 restart / session loss | T4 | agent11 prototype 13/13 rerun PASS; agent21 boot-id 3/3 rerun | W2-20 **SIM** 14/14; real restart unverified (no neo binary on VPS) | prototype PASS / live pending |
| 5 large-page caps | T3, T8 | agent13 JS prototype 15/15 rerun PASS (hash-exact 600,128 ch) | W2-18 15/15 PASS (JS/sim); native Rust in W2-12 tree **uncompiled** | prototype PASS / native live pending |
| 6 GitHub heavy pages | T8 | agent15 fastpath wave1 live: API route PASS run1 (exact stars), then quota-degraded (flagged) | W2-19 fastpath routes PASS; rendered neo **SIM PASS / REAL UNVERIFIED** | fastpath live (quota caveat) / rendered pending |
| 7 concurrency cap/guidance | T2 | agent17 gate 14/14 rerun PASS; agent16 docs apply-check recorded | W2-16 soak SIM PASS (with I1); integrated server cap pending | patch-test PASS / live pending |
| 8 human-help lifecycle | T5, T5b | agent19 prototype 17/17 rerun PASS | W2-21 **SIM**: 17/17×2 + 70/70 walkthrough PASS; W2-13 Rust port **not landed** | prototype PASS / live pending |
| 9 profile divergence | T7 | agent21 prototype 3/3 rerun PASS; in-tree tests uncompiled (recorded) | W2-23 scenario 13/13 + `w223_tests` 3/3 SIM PASS; W2-08 cargo log never landed | prototype PASS / integrated live pending |
| 10 search routing | — (out of suite scope) | agent22 `discover.py` recorded live (HN/GitHub API PASS) | wave1 only | out of scope |
| 11 empty-subagent forensics | — | agent23 diagnosis only, no patch | — | out of scope / no patch |
| 12 about:blank leak | — (adjacent T2) | agent34 python fake PASS rerun; Rust standalone 438/438 + 648/648 (W2-14 logs) | W2-22 soak SIM PASS ×3; **integration conflicts open** (W2-14 trials vs agent05/17/09 FAIL); real-mode pending | standalone PASS / integration open |

**Bottom line for FINAL-REPORT:** the executable spec is fully verified
(9/9 fixed vs 0/9 buggy, deterministic, local + tasked VPS). Every Wave-1
prototype/patch passes its own tests (mostly re-run here). **Nothing has
been verified live against an integrated build**: no canonical tree was
frozen by W2-06, W2-07..14 left no reports and mostly untested working
trees, neo is absent on the VPS and the harness `/tmp` gate blocked
real-mode runs — so W2-16..24 are all honestly labelled simulation. Claims
must be quoted at prototype/simulation level until an integrated binary is
built (on `/data`, per W2-01) and W2-16..24 are re-run real-mode.

## Deliverables in this folder

`report.md` (this), `results-local-run1.json`, `results-local-run2.json`,
`results-vps-w225.json`, `results-summary.json` (machine-readable matrix),
`suite/` (Agent31 copy + local logs), `patch-tests/` (7 rerun logs),
`poll-builders.log/.py`, `vps-run.log`, `vps-remote-script.sh`,
`vps-cleanup.log`.
