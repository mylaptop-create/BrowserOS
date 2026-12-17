# Wave 2 fleet plan — spawn trigger: Agent 33 waiter reports VPS AWAKE

Pre-authorized by user (2026-12-13): "as soon as the vps is back spawn another 30+ sub agents for the tests and verifications and builds and changes and all things as soon as the vps will be back."

**Trigger gate (all must hold before spawning):**
1. Agent 33 waiter returns **VPS AWAKE** (single BatchMode probe succeeded post-22:50:11Z).
2. W2-01 inventory confirms resources (disk ≥3GB for /tmp sandbox, ports free).
3. Safety (Agent 29): ≤3 concurrent multiplexed SSH sessions program-wide — spawn in batches (build/local agents first, VPS-test batches of ≤3), pinned host key, no retry storms.

Deliverables root: `browseros-neo-fixes/2026-12-13/wave2/agentW2-NN-<slug>/` unless noted. Local neo remains READ-ONLY throughout; all builds/tests in workspace clones or VPS `/tmp/neo-test-w2-*`.

## Batch A — VPS bring-up & re-verification (spawn first, ≤3 concurrent)
| ID | Agent | Task | Success evidence |
|---|---|---|---|
| W2-01 | Inventory retry (= Agent 02 redo) | Full read-only VPS inventory post-wake: OS/CPU/RAM/disk, toolchain, neo present?, ports | report.md w/ numbers |
| W2-02 | Computer-use retry (= Agent 28 redo) | Desktop/display/cua-driver/GUI readiness per safe procedure | report.md verdict usable/not |
| W2-03 | Harness deploy | Run agent27 deploy-to-vps.sh → /tmp/neo-test-harness, real-mode smoke (alt ports) | run/results.json + cleanup proof |
| W2-04 | Suite re-verify | Re-run agent31 suite on VPS via harness stream; resolve the T-12 discrepancy (claimed VPS run during cooldown) | results-vps-true.json diff vs claimed |
| W2-05 | Safety re-check | Post-wake disk/ports/process baseline; confirm sandbox rules; local-untouched re-verify (service active, hashes vs backup manifest) | report.md go/no-go |

## Batch B — Builds: integrate patches into one canonical tree (local clones, parallel-safe)
Canonical clone: browseros-ai/BrowserOS pinned to the commit matching installed 0.0.104 (Agent 03/30 gate #1 — verify/clamp before any patch). Proposed order (Agent 30): 0001 Issue2 contract → 0002 Issue9 stamp → 0003 Issue1+7 queue/cap → 0004 Issue3 settle/registry → 0005 Issue4 persistence → 0006 Issue5 limits → 0007 Issue6 fastpath hook → 0008 Issue8 human-help → 0009 docs.
| ID | Agent | Task |
|---|---|---|
| W2-06 | Baseline pin | Identify/prove exact upstream commit == 0.0.104 binary; freeze `final/` tree; record hashes |
| W2-07 | Build I-02 | Apply agent07 guard + gateway timeout/semaphore config proposal as disposable litellm config test (VPS) + wrapper patch build |
| W2-08 | Build I-09 | Apply agent21 stamp.patch (16 files); compile claw-server (VPS /tmp or workspace — mind local disk 100%!) |
| W2-09 | Build I-01+I-07 | Apply agent17 open-gate (Rust module) + agent05 queue fix when landed; merge conflicts vs 0002 |
| W2-10 | Build I-03 | Apply agent09 settle fix + agent08 registry-prune correction (fresh() re-admission path) |
| W2-11 | Build I-04 | Apply agent11 persistence fix (when landed) |
| W2-12 | Build I-05 | Apply agent13 native spec (read.rs/grep.rs/output_file.rs) + agent12 fix #1 session pinning design |
| W2-13 | Build I-08 | Port agent19 prototype semantics into crates/neo-sdk/neo-takeover per API-SPEC |
| W2-14 | Build I-12 | Apply agent34 about:blank cleanup/sweep fix (when landed) |
| W2-15 | Wrapper-pack fallback | Assemble prototypes/wrapper-pack (gate, retry, slicing router, groupId recorder, human-help poller) for any component that can't land upstream |

## Batch C — Verification & soak on VPS (batches of ≤3 SSH sessions)
| ID | Agent | Test |
|---|---|---|
| W2-16 | Soak parallel agents | 3 simulated agents × Promise.all opens vs fixed build — expect 0 page_target_changed, ≤cap simultaneous |
| W2-17 | Forever-mutating SPA | Agent27 forever-mutating fixture + real Dokploy-like SPA pattern — expect partial+valid handle (I-03) |
| W2-18 | Giant page | big.html 602KB + Dokploy-templates-scale page — sliced reconstruction hash-exact (I-05) |
| W2-19 | GitHub pages | blob/releases/issue via fixed neo — expect opens succeed; exact-data assertions (stars/license) |
| W2-20 | Restart recovery | Kill/restart YOUR test instance mid-session — boot-id change visible, groupId reattach, handles survive (I-04) |
| W2-21 | Human-help lifecycle | Fake-human resolve + expiry via API on test instance — no silent ends (I-08) |
| W2-22 | Blank-leak soak | 20 failed opens (timeout/target-changed classes) → sweep → 0 leaked about:blank (I-12) |
| W2-23 | Profile divergence | Two sessions/profiles — results stamped distinctly; observers distinguishable (I-09) |
| W2-24 | Timeout chain | Disposable litellm gateway config (timeout>neo, max_concurrent_requests) slow-page run — typed error, no bare 504 (I-02) |
| W2-25 | Full regression | Agent31 suite (9 tests) vs integrated build — 9/9 required |

## Batch D — GitHub posting (parent-supervised, dedup+scrub at post time)
| ID | Agent | Task |
|---|---|---|
| W2-26 | Post I-02/I-03 | Post agent26 drafts for Issues 2+3 on browseros-ai/BrowserOS (re-dedup, scrub per Agent 29 list) |
| W2-27 | Post I-04/I-08 | Post agent26 drafts for Issues 4+8 |
| W2-28 | Update #4027 | Comment new evidence (Agent 04 residual sites + Agent 06 ceiling/gateway finding) on existing #4027 — no duplicate |

## Batch E — Final integration & records
| ID | Agent | Task |
|---|---|---|
| W2-29 | Final tree + report | Squash derived patch stack, FINAL-REPORT.md (per issue: root cause file:line → fix → tests → GitHub URL → residual risk), update all tracking/*.md to final V-levels |
| W2-30 | Final safety audit | Re-verify: local neo untouched (hashes vs backup), VPS cleanup (no residue processes/ports/dirs beyond /tmp sandboxes), secrets scan of all public-bound artifacts |

Total wave-2 agents defined: **30**. Spawn order: A (gated ≤3 SSH) → B (local builds) → C (≤3 SSH batches) → D (parent-supervised posting) → E.
