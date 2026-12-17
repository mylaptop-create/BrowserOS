# BrowserOS neo fixes — final report v2 (2026-12-13)

**Integrator (v2):** W3-05 (Wave 4). **Supersedes:** `FINAL-REPORT.md` (W2-29,
Wave-3 integration report) — v1 history is not rewritten; changes are marked
as v2 deltas. **Candidate tree:** true pin `66070e03602c9d766fa4527c9d0dff8315212759`
(W3-01 rebased tree `bb4c2932…`, HEAD `ab6c202`) + W3-02b
`fix-compilation.patch` (10 files, +321/−125) = patched tree `4ffdad26…`,
reproduced in `wave2/agentW3-02b-compile-fix/tree/`. **Local BrowserOS neo:
not modified or installed by any agent in this programme** (read-only;
see §6 safety note for the 09:05/09:11 restarts whose actor is
evidence-missing per W2-30).

> **Read first.** Since v1: the stack **is rebased onto the proven pin**,
> **does compile and test green whole-tree at pin** (after one fix patch),
> a patched binary **does build**, GitHub filing **is complete** for the
> defect issues, and — per the W3-05 follow-up amendment (§5.3) — the
> patched binary **has now passed a real-mode soak on the VPS against
> BrowserOS Chromium** (W3-03b: parallel opens 0 `page_target_changed`,
> forever-mutating `partial` with no `Unknown page`, sliced big read,
> failed-open blank delta 0, both tool surfaces). Live-path issues are
> therefore **V4-candidate** (wording §0/§1) — **but nothing is deployed
> locally**, local neo is still stock 0.0.104, and the install gates in
> §7B (land fix as series 21 → release build → user permission + fresh
> backup → install window → local soak) all still stand. Do not install
> from the debug soak binary. (Original W3-03 plain-Chromium BLOCKED
> attempt is retained as history in §5.3.)

Poll disclosure (W3-05 brief): local-FS poll, 120 s interval, started
10:11:37 IST (`wave2/agentW3-05-final-report/poll.log`). W3-04 present at
start; W3-01 landed ~10:15, W3-02 at 10:24, W3-03 at 10:46 IST —
ALL-PRESENT inside the 2 h budget, no timeout labelling needed for the
four briefed reports. W3-02b and W3-03b were spawned mid-poll by the
parent after W3-02's NOT-GREEN verdict; W3-02b folded in (§5.2). W3-03b
landed after the original v2 write and is folded in by this follow-up
amendment (§5.3 PASS), together with the W2-30 redo verdicts (§6;
parent Errata appended at the end of this report — referenced, not
duplicated).

## 0. Executive verdict

| Claim | v2 verdict |
|---|---|
| Pin rebase (43eee94 → `66070e0`) | **DONE** — W3-01 clean cherry-pick, 1 conflict site (0002 fixtures) resolved; series+squash tree-identical onto pin; blob audit 0 anomalies |
| Whole-tree compile+test at pin | **GREEN after W3-02b fix patch** — initially NOT GREEN (W3-02: 3 patch-caused defects); final unblessed run 2508 passed / 0 failed / 21 ignored (core 444, mcp 290, claw `--lib` 1031, playwright 743) |
| Golden fixtures | **Blessed, legitimately** — 5 files / 27 hunks, all additive stack prose/schema; final run green unblessed (W3-02b classification) |
| Patched binary builds | **YES** — `cargo build -p claw-server` VPS rustc 1.99, exit 0 in 1m45s, debug 229M, sha256 `74f4b334…aec30a`, `--version` 0.0.104 (W3-03). Debug artifact only — not an install candidate as-is; release build still owed (§7B) |
| MCP smoke vs patched binary | **PASS** — initialize + tools/list both modes (25 core tools; 5 Playwright-run tools) |
| Real-mode browser soak | **PASS (W3-03b)** — BrowserOS Chromium 158 supplied to VPS `/data` (785M, sha-identical); simple PASS, forever-mutating `partial`@1591ms no `Unknown page`, big sliced read PASS, 3 parallel opens 0 `page_target_changed`, failed-open×3 typed errors, **blank delta 0 both modes**; cleanup verified (§5.3). First W3-03 attempt on plain Chromium was BLOCKED (environment) and is superseded |
| GitHub filing | **Complete for defect issues** — #4027(+comment) #4028 #4029 #4030 #4031 #4032 #4033 #4034 OPEN. Unfiled by design: I-06 in-tree hook (proposal only), I-10, I-11 (§5.4) |
| Deployed locally | **NO** — local neo still stock 0.0.104; permission gate (§7) not executed by any agent |
| Verification ceiling | **Nothing deployed; V4-candidate for live-soaked paths only.** I-01/I-07-code, I-03, I-05-sliced-read, I-12-failed-open: **V4-candidate** (integrated at pin + live soak PASS on VPS alt ports with BrowserOS Chromium, binary sha `74f4b334…` — **not deployed locally**). Others: V3-integrated (I-04/I-08/I-09), I-02 V3-proof, I-06/I-10 V2, I-11 V1–V2 |

Verification levels (tracking/03): V0 agent-reported → V1 parent-verified
files → V2 agent tests with saved output → V3 independently re-run/checked
(incl. builder VPS cargo suites + integrator apply-checks) → V4 integrated +
live soak. "V3-integrated" below means the *combined rebased tree* compiled
and passed suites whole-tree (W3-02b), a stricter bar than v1's
builder-base V3. **"V4-candidate"** (amendment wording, exact scope): the
issue's live path passed the W3-03b real-mode soak against the patched
binary built from the fixed pin tree on VPS alt ports — it does **not**
mean deployed, release-built, or locally soaked; local install + local
soak (§7B) remain the deployment gate, and scenarios outside the W3-03b
matrix (I-08 lifecycle, I-04 restart recovery, I-09 stamps, over-cap
queue timeout) take no upgrade from it.

## 1. Per-issue verdict table (I-01…I-12)

Root-cause file:line are at upstream HEAD `43eee94` unless stated; at pin
`66070e0` most files are identical (W3-01 blob audit: 88 of 101 touched
files pin==HEAD43; 13 drift-carrying auto-merges listed in W3-01 report).
Deploy status shorthand: **CANDIDATE** = in patched pin tree `4ffdad26…`,
not installed; **WRAPPER** = binary-only fallback only; **PROPOSAL** =
operator config not applied.

| Issue | Root cause (file:line) → Fix patch | Verification (honest) | Tests (key) | GitHub | Residual risk → Deploy |
|---|---|---|---|---|---|
| I-01 `page_target_changed` | `error.rs:157`; pages refresh/prune; `page_access.rs` admission; no open gate → 0003/0003b creation_lock+stable identity+OpenGate cap3; W3-02b Fix 2 restores gate test form | **V4-candidate (live parallel-open path PASS, not deployed)** (was V3-integrated) | W2-09 core454/mcp261/pw639/claw1025; W3-02b whole-tree green; **W3-03b: 3 parallel opens 0 `page_target_changed` both modes** (core wall 1683ms pages [7,5,6]; PW wall 457ms all ok) | [#4027](https://github.com/browseros-ai/BrowserOS/issues/4027)+comment | queue_timeout is Message string not structured; coarse session fairness; telemetry 3rd path bypasses locks; >cap queue-timeout path not in soak matrix → CANDIDATE, not deployed |
| I-02 opaque 504 | LiteLLM `mcp_server_manager.py:6058-6067`, `constants.py:176`; 3×60s timers, semaphore unset → 0001 gateway fragment (120s/sem4) + 0001b JS neo-guard (separate repo, wrapper 01-gate) | **V3 proof** (gateway); guard V2–V3 | W2-07 VPS live litellm v1.102.0 both-phase PASS, guard 40/40×3; W2-24 boundary documented | [#4029](https://github.com/browseros-ai/BrowserOS/issues/4029) | Operator must apply keys (§7A); hung-queued tie at 120s → PROPOSAL (not applied anywhere) |
| I-03 SPA settle/`Unknown page` | `navigation.rs:343,321`; `target.rs:1515,1119`; `pages.rs:237`; `page_access.rs:28` → 0004/0004b settle modes+partial, prune grace/restore, fresh_during/after_load | **V4-candidate (live settle-partial path PASS, not deployed)** | W2-10 core448/mcp262; W3-02b whole-tree green; **W3-03b core: forever-mutating `partial=True` settle `{elapsedMs:1591, mutations:29, reason:'timeout-still-mutating', targetChanged:False}`, snapshot-after PASS, no `Unknown page`; PW run PASS 460ms no hang** | [#4030](https://github.com/browseros-ai/BrowserOS/issues/4030) | `run` prelude goto opts still unplumbed; quiet blocked by ws churn by design → CANDIDATE, not deployed |
| I-04 restart/session loss | Session/transport+ownership loss, no boot signal/durable reattach (agent10: PIDs unchanged) → 0005b–e GroupPage persistence in ClawTargetStore; typed `server_restarted` | **V3-integrated** | W2-11 full claw 1037/1037 (builder base); W3-02b claw 1031/1031; sims 14/14+6/6 fake | [#4028](https://github.com/browseros-ai/BrowserOS/issues/4028) | **Dual boot-id still ununified** (stamp UUID vs TargetBindings mint); no startup global reconcile → CANDIDATE |
| I-05 large-page limits | mcp caps: read 15k/150k clamp, run 2M ceiling loses value (`MAX_RETURN_VALUE_BYTES`), grep post-scan cap, `read_output` session-scoped dead via gateway → 0006/0006b sliced read/grep, spill-whole, by-id read_output; **W3-02b Fix 3 syncs stale `large_page.rs` to W2-12 builder-final** | **V4-candidate (live sliced-read path PASS, not deployed)** (W3-02 caught 2 stale-code fails; fixed+green) | W2-12 mcp 282+14+4; W3-02 mcp 270/2 → W3-02b mcp 290/0; 600,128-char exact reconstruction; **W3-03b core: big slice `contentLength=591873 truncated=True hasMore=True nextFrom=2000`, slice2 from=2000 consistent; PW evaluate len=591873 head/tail intact** | [#4032](https://github.com/browseros-ai/BrowserOS/issues/4032) **← new in Wave 4** | Extraction still whole-page; gateway pinning now optional not required; grep/spill sub-paths not separately soaked live → CANDIDATE, not deployed |
| I-06 GitHub pages | Breaks at target creation (I-01) 86–385ms; exact values only in API/JSON → 0007/0011 `fetch_docs.py` router (API/raw/.md first) | **V2** | agent15 live runs; W2-19 (exact 15559 stars via API); W3-03b soak matrix had no GitHub-page scenario (no upgrade) | none dedicated (cross-linked #4027/#4029/#4030) | HTML fallback loses exact values; API quota shared-IP → WRAPPER; in-tree hook **unfiled** |
| I-07 Promise.all guidance | Docs recommend ~5-page fan-out (`browseros-mcp run.rs:91` +10 sites) ×agents → 0003 OpenGate cap3 + agent16 guidance insertions; `docs/orchestration-rules.md` | **V4-candidate code (parallel-open surface soaked, not deployed) / V2 text** | As I-01 incl. W3-03b 3-parallel PASS; guidance apply-clean HEAD+pin | folded into #4027 comment + #4029 | Re-freeze wording if caps env-changed → CANDIDATE (code), not deployed |
| I-08 human-help silent | Session-keyed in-memory registry (`help.rs` HashMap<SessionId>), await ignores requestId, 75s chunk vs 1200s cap, swallowed notify, no audit → 0008 durable hh_ store + adapter + poll/list ops | **V3-integrated** (builder V3 in v1; **integrated goldens now blessed** W3-02b) | engine 17/17, takeover 67, help 61, routes 54; W3-02b claw 1031 incl help/goldens green unblessed; walkthrough 70/70 sim | [#4031](https://github.com/browseros-ai/BrowserOS/issues/4031) | TTL default reconciled (1200s legacy; explicit ≤900s); live lifecycle unproven (not in W3-03b scenario matrix — no upgrade) → CANDIDATE, not deployed |
| I-09 profile divergence | One `Default` profile; session handle withheld legacy (`session_handle.rs`); stamp fields missing per-result → 0002c neoStamp+server_boot_id+reclaim; **W3-02b Fix 1 restores `owner_before_close` capture dropped by rebase** (`dispatch.rs`→`result_stamp.rs:292`) | **V3-integrated** | W2-08 claw 1031/1031; W3-02 E0609 caught rebase loss → W3-02b transplant+onion fixes green | [#4033](https://github.com/browseros-ai/BrowserOS/issues/4033) **← new** | Stamp ≠ continuation token; per-call walk cost; dual boot-id (I-04) → CANDIDATE |
| I-10 search bot-challenge | External anti-bot burst (agent22 probes) | **V2** guidance | Live probes both hosts | none, by design | N/A (not a neo defect) → guidance shipped in docs+wrapper 03 |
| I-11 empty subagent | Not neo: zero browser calls, premature empty stop (agent23 DB forensics) | **V1–V2** process | This programme's verify-on-disk discipline | none, by design | N/A → process shipped in docs |
| I-12 about:blank leak | L1 `pages.rs:565-610`; L2 `target.rs:1477-1498`; dropped-future `run_service.rs:337-344,465`; cancel `context_op.rs:202→playwright_ops.rs:623`; raw create `cdp_policy.rs:960` → 0009/0009b close_created+intent+janitor sweep (1800s) | **V4-candidate (live failed-open path PASS, not deployed)** (v1: V2 integrated/V3 alone → V3-integrated-compile → soak PASS) | agent34/W2-14 core438/neo-server648, fake 23→0; W3-02b suites green; **W3-03b: failed-open×3 typed errors, blank delta 0 both modes** (core blanks 1→1, tabs 7→10 all fixture/error pages; PW `ERR_NAME_NOT_RESOLVED`×3, CDP blanks 1→1) — supersedes W3-03's trivial delta-0 (no tab created) | [#4034](https://github.com/browseros-ai/BrowserOS/issues/4034) **← new dedicated** | Lost-reply sweep-only after idle; old ownerless user blanks reaped by design; already-leaked stock tabs still need manual/janitor cleanup until patched build deployed → CANDIDATE, not deployed; interim janitor (§8) |

## 2. Per-issue notes (v2 deltas only)

Full root-cause/fix narratives remain in FINAL-REPORT v1 §3 (unchanged
except below). v2-relevant changes:

- **I-01/I-07:** rebased clean (0003 auto-merged). W3-02 found the
  integrated gate test (`pages.rs:2066`) had regressed to `expect_err`
  on non-`Debug` `PageCreation`; W3-02b restored W2-09's `match` form.
  Core suite then green (444).
- **I-04:** rebased clean (0005b redesign auto-merged — TabGroupStore
  deletion preserved). Dual boot-id gap explicitly **not** closed by
  Wave 4; remains the top I-04/I-09 unification follow-up.
- **I-05:** two mcp failures at W3-02 were stale integrated
  `large_page.rs` (cap-8 test; phantom trailing line). Synced to W2-12
  builder-final verbatim; both pass. This was an integrated-sync defect
  present already in the HEAD stack — v1's V3 for I-05 was builder-tree
  truth, not integrated-tree truth. Now integrated truth matches.
- **I-08:** integrated goldens pending in v1 → blessed in W3-02b with
  legitimate classification (every hunk additive stack content:
  human-help v2, settle params, read caps; no sections removed;
  0002 reclaim clause intact ×25). Final unblessed claw run green.
- **I-09:** the rebase auto-merge dropped all three `owner_before_close`
  hunks in `dispatch.rs` (+ its test) while `result_stamp.rs:292` kept
  the use — sole reason claw-server didn't compile at pin. W3-02b
  transplanted W2-08 verbatim hunks plus two same-family restorations
  the transplanted test forced (mock `Browser.closeTab` arm;
  `page_ownership_notice` captured-owner read). Flagged honestly in
  W3-02b §Fix 1 as beyond the literal brief scope.
- **I-12:** hand-merge (R-0009) survived rebase (0009 byte-clean pick)
  and now compiles/tests in the whole tree. Live proof landed with
  W3-03b: failed opens leak 0 against the patched binary in both modes
  (W3-03 plain-Chromium attempt created no tabs and proved nothing).
- **W3-03b live-soak surfaces (amendment):** with BrowserOS Chromium
  supplied, the scenarios that pass are exactly: simple open/snapshot
  (both modes; core probe `open_simple` stringency artifact noted —
  functionally PASS via explicit snapshot + PW `SIMPLE_OK`), I-03
  forever-mutating partial (core `partial@1591ms`, PW PASS), I-05 big
  sliced read (`contentLength=591873`, `nextFrom=2000`; PW len match),
  I-01/I-07 3× parallel opens (0 `page_target_changed`), I-12 failed
  opens (typed errors, blank delta 0). Not exercised live: I-08
  human-help lifecycle, I-04 restart recovery, I-09 stamp assertions,
  over-cap queue timeout, gateway chain (I-02 proof stays W2-07's).

## 3. What changed since v1 (Wave-4 summary)

| # | v1 state | v2 state (evidence) |
|---|---|---|
| 1 | Stack vs HEAD 43eee94; pin rebase pending, cascades feared | **Rebased clean to pin 66070e0** (W3-01): 20/20 picks, 1 conflict site; pincheck cascades were apply-only artifacts |
| 2 | Golden fixtures pre-bless (I-08), transplant-only (I-09) | **Blessed legitimately + green unblessed** (W3-02b) |
| 3 | Integrated tree never compiled as one | **Compiled+tested whole-tree GREEN** after fix patch (W3-02 NOT-GREEN → W3-02b GREEN 2508/0) |
| 4 | No patched binary existed | **Binary built + soak-proven on VPS** (W3-03 debug `74f4b334…`; MCP smoke PASS both modes; W3-03b live scenarios PASS §5.3) — release build still owed |
| 5 | I-05/I-09/I-12 GitHub pending | **Filed**: #4032, #4033, #4034 OPEN, dedup+scrub clean local+live (W3-04) |
| 6 | Real-mode soak absent (simulations only) | **PASS (W3-03b)** with BrowserOS Chromium on VPS alt ports; first plain-Chromium attempt (W3-03) BLOCKED-environment, superseded (§5.3) |
| 7 | I-12 integrated V2 | **V4-candidate** (failed-open live path; not deployed) |
| 8 | fmt debt noted on some files | 44 hunks/14 files measured; touched files formatted; **11 files remain** (§5.2) |

## 4. Artifacts index (v2)

- v1 stack (HEAD-based, provenance): `final/` @ `01829b4`, series 01–20.
- Rebased stack: `wave2/agentW3-01-rebase/final-pin66070e0/` (HEAD
  `ab6c202`, tree `bb4c2932…`) + `patches/{series,integrated-squash.patch,manifest.tsv}`
  (identical copy in agent folder).
- Compile-fix patch: `wave2/agentW3-02b-compile-fix/fix-compilation.patch`
  (131K, 10 files +321/−125; temp-index validated; patched tree `4ffdad26…`).
  **Not yet landed as series step 21** — apply onto W3-01 tree to reproduce.
- Built binary (debug, evidence/soak only): `wave2/agentW3-03-realmode-soak/bin/browseros-claw-server-rs`
  (229M, sha256 `74f4b334976421d378f7b919480611ad621801599383d62674ba338c05aec30a`).
  W3-03b soak evidence: same folder `logs/w4b-core-full.log`,
  `logs/w4b-playwright-full.log`, `evidence/w4b-playwright/`,
  `logs/browseros-local-sha256.txt` (BrowserOS Chromium main-binary
  sha `e8079bac…fa84a`, 785M VPS copy sha-identical, retained on VPS
  `/data/home/neo-test-w3-03/browseros/` by design).
- Reports: `wave2/agentW3-01-rebase/report.md`,
  `…/agentW3-02-wholetree-compile/report.md`,
  `…/agentW3-02b-compile-fix/report.md`,
  `…/agentW3-03-realmode-soak/report.md`,
  `…/agentW3-04-post-issues-5-9-12/report.md` (+ posted body copies).
- FINAL-REPORT v1: fixes-root `FINAL-REPORT.md` (+ `wave2/FINAL-REPORT.md`).

## 5. What is NOT done (honest pending list)

### 5.1 Pin rebase — done, with one carry-over
Rebase itself is complete and verified (W3-01). Carry-over: W3-02b's
`fix-compilation.patch` lives as a patch-on-rebased-tree, not yet a
committed series step. Anyone building from `final-pin66070e0/patches/`
alone gets the NOT-GREEN tree W3-02 measured. Land it (+ regen
series/squash, verify tree `4ffdad26…`) before any build-for-install.

### 5.2 Whole-tree compile — green, with named debt
Fixed order (W3-02b): (1) `owner_before_close` restoration, (2) core
`match` test form, (3) `large_page.rs` builder-final sync, (4) fmt.
Remaining: `cargo fmt` debt on 11 untouched files (claw
`tabs_list_view.rs`, `service.rs`, `help.rs`, `hosted.rs`,
`service/playwright.rs`, `service/playwright/surface.rs`,
`tests/playwright/browser_target_wire.rs`; core `target.rs`; mcp
`output_store.rs`, `tools/run.rs`, `tools/grep.rs`, `tools/read.rs`) —
formatting only, non-blocking. Onion risk noted by W3-02 for claw is
retired for the tested suites (full `--lib`/suite runs green), but
doc/integration test binaries beyond the four suites were not all
re-exercised at pin.

### 5.3 Real-mode soak — PASS (W3-03b, amendment supersedes BLOCKED)

History: first attempt (W3-03, plain Chromium 154) was
**REAL-MODE-BLOCKED** — every scenario failed at the first CDP call
(`Browser.createTab`/`getTabs`/`getWindows` not implemented by stock
Chromium; no evidence about any patched path; blank delta 0 trivial).
That verdict was environment-only and is **superseded** by W3-03b:

**Unblock:** local `/usr/lib/browserclaw` (786M) read-only copied to
VPS `/data/home/neo-test-w3-03/browseros/` (785M, main-binary sha256
`e8079bac…fa84a` identical local↔VPS; profile **not** copied; local
tree never executed locally). Same patched binary (sha `74f4b334…`,
rebuilt: no — VPS `bin/` copy reused unchanged), same harness/ports
(static 18080, MCP 19010, CDP 19114) and probes; only change:
`CHROMIUM_BIN` parameterization + BrowserOS launch flags
(`--disable-browseros-server{,-updater,-extensions}`) in
`remote-run-soak.sh`. VPS verify: `browserclaw --version` →
`BrowserOS neo 158.0.8127.18`; CDP `Chrome/158.0.8127.18` live.

| Scenario | Core-tools mode (25 tools) | Playwright-run mode (5 tools) |
|---|---|---|
| initialize / tools-list | PASS (`browseros-neo 0.0.104`, `2025-06-18`) | PASS (`run` advertised) |
| Open simple fixture | **PASS\*** — page 2, no error/`Unknown`; explicit snapshot PASS (832 ch); PW body has `SIMPLE_OK` | **PASS** 279ms, body `SIMPLE_OK`, title `simple fixture` |
| Forever-mutating (I-03) | **PASS** — `partial=True`, settle `{elapsedMs:1591, mutations:29, reason:'timeout-still-mutating', settled:False, targetChanged:False}`; snapshot-after PASS, no `Unknown page` | **PASS** 460ms, counter returned, no hang/`Unknown page` |
| Big page sliced read (I-05) | **PASS** — `contentLength=591873 truncated=True hasMore=True nextFrom=2000`; slice2 from=2000 consistent | **PASS** 410ms — `len=591873`, head/tail intact |
| 3 parallel opens (I-01/I-07) | **PASS** — wall 1683ms, pages [7,5,6] distinct, `any_page_target_changed=False` | **PASS** — wall 457ms, all ok, no `page_target_changed` |
| Failed open ×3 (I-12) | **PASS** — error-URL handouts (non-blank); blanks 1→1, tabs 7→10, **0 new blanks** | **PASS** — typed `website/navigation_failed: net::ERR_NAME_NOT_RESOLVED` ×3; CDP blanks 1→1 |
| Probe exit | 1 — solely `open_simple` probe-stringency artifact\* (`core_failed=['open_simple']`) | **0** (`core_failed=[]`) |

\* Core `open_simple` probe-FAIL is a probe artifact, honestly
recorded: its strict `SIMPLE_OK`-in-tabs-new-text check missed the
marker-wrapped/truncated return text; the explicit snapshot on the
opened page passed and the PW surface returned the marker verbatim.
Functionally PASS; probe stringency fix is cosmetic follow-up.

**Establishes (V4-candidate scope, §0 wording):** first live
patched-binary browser soak — I-03 settle-partial, I-01/I-07
parallel-open behaviour at ≤cap, I-05 sliced read, I-12 failed-open
blank census — in both tool surfaces, against BrowserOS 158 +
patched claw-server 0.0.104 built from pin+20+fix patch, on VPS alt
ports. **Does not establish:** I-08 human-help lifecycle, I-04 restart
recovery, I-09 stamp assertions, over-cap queue-timeout, or anything
local/deployed (binary is debug, VPS-only, alt-port sidecar config).
**Cleanup PASS:** both attempt teardowns verified (own PIDs by
environ/cmdline-profile, all alt ports free, temp profiles/state
deleted); BrowserOS tree (785M), binary, repo, logs retained on VPS
`/data` (8.2G free) by design; build-lock released; local neo
untouched (MainPID 3831583, read-only `show` only). Evidence:
`wave2/agentW3-03-realmode-soak/report.md` Wave-4b section,
`logs/w4b-{core,playwright}-full.log`, `evidence/w4b-playwright/`.

### 5.4 Unfiled items
- **I-06 in-tree Rust fastpath hook**: proposal only (agent15 note);
  no dedicated GitHub issue filed. Decide upstream-first vs keep
  wrapper router; symptoms already cross-linked on #4027/#4029/#4030.
- **I-10, I-11**: intentionally unfiled (not neo defects, Agent 30).
- Labels on #4028–#4034 could not be applied (posting account lacks
  triage permission); issues OPEN regardless — maintainer triage owed.

### 5.5 Other open work
- Dual boot-id unification (I-04/I-09, §1).
- Structured `retryable` MCP mapping for `queue_timeout` (I-01/I-02).
- Gateway session pinning half of `read_output` (now optional, I-05).
- Session-id threading into core for fair queueing (I-01).
- Release-profile build + install soak (§7) — debug binary is evidence, not a candidate.
- W3-06 final safety re-audit: **still pending** (sibling session;
  no report at amendment check ~11:03 IST). Latest completed safety is
  the **W2-30 redo** (§6; parent Errata at end of this report governs).

## 6. Safety status (W2-30 redo, latest completed audit — see Errata)

Parent Errata appended at the end of this report (post-v2) is the
governing correction for the v1/v2-original "untouched/PASS" claims
and is **referenced here, not duplicated**. Incorporated redo
verdicts (W2-30 redo report, probe ~11:00–11:01 IST):

- **Secrets: PASS** — redo exact-value scan 0 hits / 3,121 files
  (incl. wave2/final trees); posted bodies incl. W3-04 #4032–#4034
  re-scanned 0 hits. Internal files remain publish-unsafe by design;
  nothing banned reached GitHub.
- **Local: NO vs original Agent-01 baseline / YES-stable vs current
  baseline** — two deliberate restarts (09:05:49 PID 3814780;
  09:11:47 PID **3831583**, NRestarts=0, stable at redo probe);
  watchdog exonerated (#1 journal OK 09:04:46; #2 journal vacuumed);
  **actor unattributed** (no agent report claims either). Hashes vs
  MANIFEST 7/8; `config.json` = `29ed28c2…` (only `/ports/cdp` +
  `/ports/server` ints — re-baseline owed). Tabs at redo probe:
  total 2 / blank 0. W3-03/W3-03b corroborate PID 3831583 untouched
  before/during/after (read-only `show`; local BrowserOS tree copied
  read-only for VPS supply, never executed locally).
- **VPS: processes/ports PASS; `/tmp/neo-test-*` none (PASS); tmpfs
  FAIL-improved** — redo probe measured 70% used / 603M avail after
  the earlier parent cleanup (see Errata for chronology; sweep
  +30min dirs again before the next VPS test batch; `TMPDIR=/data`
  rule stands and held for W3-02/02b/03/03b). `/data` retains ~12
  sandboxes ≈3.0G by design (8.2G avail, root Δ0). W3-03b cleanup
  verified (§5.3); retained 785M BrowserOS tree on VPS is by design.
- **Disk (redo):** workspace PASS 4.3G; local root FAIL-amber 99% /
  2.3G. No local builds in Wave 4.

## 7. Operator deploy checklist

### 7A. Gateway config — operator action, independent, reversible (do first)
Merge these two keys into the real LiteLLM `mcp_servers.browseros_neo`
entry (fragment: `final/config/gateway/browseros-neo.fragment.yaml`):
```yaml
    timeout: 120                  # seconds; > neo 60s max so neo typed errors win
    max_concurrent_requests: 4    # outbound semaphore; ship WITH timeout (queue wait eats same budget)
```
- Verify field names/units against your installed LiteLLM (proof used
  v1.102.0; mint site `manager:6058-6067`, `constants.py:176`).
- Reconcile deliberately with wrapper-pack snippet, which ships
  sem=2 to match the 01-gate open cap — one enforced number, chosen
  with queue-depth evidence; never raise concurrency without timeout.
- Prefer agent `run` budgets 30–45s. Hung-queued-call tie at exactly
  120s can still bare-504 (W2-07/W2-24 boundary); raise above 120
  (e.g. 150) only if that case must be covered.
- Verify any outer OpenCode MCP client cap exceeds the gateway timeout.
- Rollback: remove the two keys and reload gateway per its own
  procedure (operator's gateway — not the neo service). No agent has
  applied this anywhere; a disposable-config live proof exists (W2-07).

### 7B. Patched-build install — gated on explicit user permission
**Gate 0 (blocking):** local install/replacement/restart requires the
user's explicit approval of (i) deploying a locally built claw-server
over stock 0.0.104 and (ii) the restart window (session tabs lost).
No agent may self-authorize (Agent 29 §a, R4 Gate 0). Scope decision
for the gate: full candidate stack (compiled+green, §5) vs
blanks-minimal I-12-only (smaller blast; not separately built).

**Deploy readiness (amended):** the patched binary is now
**soak-proven on the VPS** (W3-03b, §5.3 — debug build `74f4b334…`,
BrowserOS Chromium, alt ports; **not deployed locally**, local neo
still stock). Remaining gates, in order: **land
`fix-compilation.patch` as series 21 onto the `final-pin66070e0`
tree → release build → user permission + fresh backup → install
window (§7B steps 5–6) → local soak.** Until all five clear, do not
install; interim mitigations (§8) remain in force.

1. **Land the fix:** apply `fix-compilation.patch` onto W3-01 rebased
   tree, regen series+squash (step 21), verify tree `4ffdad26…`;
   optionally fmt the 11 debt files (§5.2). Re-run four suites if any
   fmt/content changes land with the patch.
2. **Gate 1 — fresh backup:** re-verify agent01 tar
   (`backups/local-browseros-neo-20261213.tar.gz`, sha256
   `0e3972f5ea1f23664d4c387ef37738faab2e0241ebe683cf60dc8ef926424e5c`,
   3,715 entries; dry-run restore PASS 3,136/3,136) **and** take a
   fresh timestamped snapshot of the exact 0.0.104 binary
   (`…/versions/0.0.104/resources/bin/browseros-claw-server`, MANIFEST
   sha256 `ac9bbfab…`). Tar is PRIVATE — never copy to VPS/GitHub.
   Note: tar excludes the 554MB dpkg main binary and all
   Cookies/Login stores (re-login after full restore).
3. **Release build on VPS `/data` only:** sandbox `/data/home/neo-test-<deploy>`,
   system rustc 1.99 (no rustup-init), `.build-lock` serialized,
   `CARGO_HOME`/`CARGO_TARGET_DIR`/`TMPDIR` inside sandbox,
   `ulimit -n 65536`. Build **release** profile from the landed
   series-21 tree (W3-03's 229M debug binary `74f4b334…` is soak
   evidence for the same tree, not the install artifact), record sha256.
4. **Re-soak the release binary before touching local:** rerun the
   W3-03b scripts unchanged against BrowserOS Chromium on VPS alt
   ports — same matrix must PASS (failed opens leak 0,
   forever-mutating `partial`+handle, parallel opens 0
   `page_target_changed`, big sliced read consistent). Any miss = fix
   on VPS, not locally. (Live human-help lifecycle / restart-recovery /
   stamp assertions were not in the W3-03b matrix; add them to this
   rerun if V4-candidate coverage for I-04/I-08/I-09 is wanted pre-install.)
5. **Install window (approved only, exact sequence — R4 Step 5):**
   `df` check → stop watchdog timer+service → **verify launcher
   mechanism** (`current_version` pointer vs in-place path; prefer new
   version dir + pointer flip, reversible; do not guess) → swap binary
   (bump version string deliberately; record sha) → daemon-reload only
   if units changed (they should not) → start service+timer. Never run
   `/usr/bin/browserclaw` by hand. Chromium dpkg binary untouched.
6. **Acceptance soak (bounded, pre-agreed):** new PID + `is-active`,
   MCP handshake shows new binary sha, tabs baseline recorded, fixed
   count of deliberate failed opens leak 0 blanks, successful opens
   Agent-marked. Any failure → rollback (§7C) immediately, no live debugging.

### 7C. Rollback
- **Fast (binary):** flip `current_version` back / restore the Gate-1
  0.0.104 binary, restart service+timer, verify version + sha256
  (`ac9bbfab…`) + tabs list. Keep old binary until soak passes **and**
  user signs off.
- **Full profile (agent01 MANIFEST sketch):** verify tar sha → scratch
  extract/`sha256sum -c` → stop timer+service → move current
  `~/.config/browser-claw` aside timestamped (never delete) → copy
  staged tree + systemd units/drop-in + watchdog script + `mybon` →
  ensure dpkg `browserclaw 158.0.8127.18` present (main binary not in
  tar) → `daemon-reload` → start → verify MCP probe → re-login sites
  (cookie/login stores excluded by design; clear stale Singleton* if
  needed). Baseline note: PID baseline is now 3831583 (09:11:47 start),
  not the backup-era 1560636; update MANIFEST `config.json` hash for
  the post-restart ports ints before using hashes as a touch detector.

## 8. Interim mitigations in force (until §7B deploys)

1. **Wrapper-pack** (`final/wrapper-pack/`, steps 0011 + R3 janitor):
   01 open-gate (JS neo-guard + Python gate, cap 2), 02 retry ladder,
   03 router (`fetch_docs.py`/`discover.py`/`read_slice.py` —
   API/raw/.md before rendered HTML), 04 groupId recorder, 05
   human-help poller, 06 config snippets (**text only, not applied**),
   07 blank janitor. Smoke: 8/8 suites, 79 fake-transport tests
   (W2-15). Label honestly: DONE-WRAPPER ≠ DONE for server-side
   queue/settle/persistence/stamps. Operating rules: ≤1 open per agent
   at a time, reuse one tab sequentially (no Promise.all fan-out),
   curl/API/local-file first, neo only for known URLs needing render,
   max 3 attempts per shape then record verbatim error, record
   `groupId` on first call, close own group at task end.
2. **Blank janitor (R3):** `blank_janitor.py` — two-snapshot 120 s
   stability rule, dry-run default (`--dry-run` → inspect plan →
   `--apply --plan-file`), chunked closes ≤35/batch with verify,
   last-tab protection, never override/shorten settle. Proved live:
   1 closed → 0 blanks (09:19 IST); offline 12/12. Cosmetic while
   unpatched: each failed open leaks ≈1 Found-born blank on stock
   0.0.104 (`tabs list` leaks 0). Run after every research round.
3. **RC hygiene (R1/R4, binding):** dead rustup lines removed from
   `.bashrc`/`.profile`/`.bash_profile` (backup-first,
   `backups/rc-backup-20261213/`; `bash -ic`/`bash -lc` clean,
   parent-verified ×3). Rules: never `rustup-init` with homes in a
   workspace/per-agent folder; use system cargo (`/usr/bin/cargo`
   local, `/opt/rust` 1.99 VPS) or `rustup-init --no-modify-path`
   sourced only inside agent scripts; one shared guarded env line if
   ever needed; parent rc-grep + backup **before** deleting any
   toolchain dir; `df` gate before campaigns (workspace <2–3G or root
   >97% = stop/escalate).
4. **Orchestration rules** (`final/docs/orchestration-rules.md`):
   whole-browser ≤5-open budget (1–2 agents share under contention),
   record groupId/stamp, verify deliverables on disk, .md/API-first
   read order, settle-mode for never-quiet SPAs, poll human-help by id,
   discovery routing (HN/GitHub APIs first; DDG one spaced shot max).

## Appendix A. Verbatim error strings (unchanged from v1)
`page_target_changed`, `Unknown page`, `MCP tool call timed out after 60s`
(bare 504), `queue_timeout: …; retry the call`, `server_restarted`,
`selector_not_found`, `grepTruncated`, `partial:true` settle objects,
`Browser.createTab wasn't found` (W3-03 plain-Chromium blocker).

## Appendix B. Scrub log (v2)
W3-04 re-scanned #4032/#4033/#4034 bodies pre-post and on live bodies:
zero banned-pattern hits (Agent 29 §e). W2-26/27/28 posts re-verified
clean by W2-30. This report contains no secrets; internal identifiers
remain confined to agent-folder provenance, never in `final/` docs or
posted bodies beyond upstream file paths.

## Appendix C. v2 closeout bookkeeping
Tracking appends by W3-05 (dated, history preserved): `tracking/00,02,03,04,05,06,07`
+ MASTER-TRACKER progress-log final lines. 01/08 untouched per brief.
W3-03b's soak verdict was the first post-v2 amendment owed; it is
**discharged by the W3-05 follow-up amendment to this report**
(§5.3 PASS, V4-candidate rows §0/§1), which also folds the W2-30
redo verdicts into §6 by reference to the parent Errata appended
below (pre-amendment sha `841694d2…`; errata text untouched).
W3-06 safety re-audit remains the one known pending amendment owed.

— W3-05, 2026-12-13 (Wave 4 closeout; poll ALL-PRESENT ~10:47 IST)

## Errata (parent append, 2026-12-13 ~11:05 IST — supersedes v1 §7 untouched claim)

W2-30 redo audit (report v2, 748 lines) establishes: the local service was **deliberately restarted twice** — stop 09:05:43 IST → start 09:05:49 (PID 3814780), then start 09:11:47 (PID **3831583**, current, NRestarts=0). Watchdog exonerated for #1 (probes OK 09:04:46); **actor for both restarts is unattributed in evidence** (no agent report claims one; user GUI relaunch plausible, unproven). Vs Agent-01 baseline: **7/8 hashes match**; `config.json` changed (`29ed28c2…`, only `/ports/cdp`+`/ports/server` ints post-restart). Current baseline for all future untouched-checks: **PID 3831583 @09:11:47, config 29ed28c2…**. Tabs at redo probe: total 2 / blank 0 (parent recount after R3: 1 tab/0 blanks; newtab churns ids).

VPS at redo probe (~11:00 IST): processes/ports PASS; `/tmp/neo-test-*` none remain (PASS); W2-08 cleanup re-verified (86M retained, no procs); **tmpfs 70% / 603M avail — FAIL-improved** (parent's ~09:27 cleanup brought 38%; refilled by subsequent test-instance temp profiles ~1,600→residual dirs, W2-11 attributes filler to its run4 sqlite temp — sweep +30min dirs again before next VPS test batch; TMPDIR=/data rule stands); /data retains 12 sandboxes ≈3.0G by design (8.2G avail, root Δ0 PASS); oracle-vps + alias-box residues still unverified. Secrets PASS (exact password 0 hits / 3,121 files incl. wave2/final; posted bodies clean). Disk: workspace PASS 4.3G, local root FAIL-amber 99%/2.3G.

Accordingly v1 §7's "local neo untouched; W2-30 PASS" is **superseded**: correct verdict is NO-vs-original-baseline / YES-stable-vs-current-baseline (3831583), with the restart actor recorded as unknown. — Parent, 2026-12-13

## Post-install addendum — Wave 5 (E9, 2026-12-13 ~13:52 IST; appends to v2, history above unchanged)

E9 poll disclosure: local-FS poll 11:52:43→13:52 IST (≤2 h cap; `wave2/agentE9-final-docs/poll.log`, 168 checks). Landed inside the window: E1, E2, E2b, E3 (attempt-1 + E3b + E3c sections), E4, E5 (attempt-1 + E5b + E5c + E5d), E6 (attempt-1 + E6b/E6c), E7 (attempt-1 + E7b), E8, E10. **Not landed by cap:** E2c report section (build stalled/frozen on cooled VPS; resume sent for post-14:26 IST wake) and the E7d outcome section (gate poll still running at cap; flags blocked/wedge-fail already true — recorded PENDING, not asserted). Mid-poll parent redirects (E2b/E3b unblock, E5c wedge proof, E3c pin restage, E2c resume) are folded in below as dated sections; nothing above in v2/Errata is rewritten.

### Install outcome (version active, PID)

**Two lineages must not be conflated.** The binary §7B contemplated (pin `66070e0` + series + fix-compilation, tree `4ffdad26…`) has **never been built locally-installed**: E2c verified that tree's hash then stalled/froze mid-build on the VPS sandbox (provider cooldown; lock held since 12:41 IST, no build log/binary/report). What actually installed is the **HEAD-integrated lineage** (`final @01829b4`, baseline `43eee94` + 20 commits + E2's filtered pages/large_page hunks), via a version-bump rebuild:

| Step | Result |
|---|---|
| E2 release (HEAD, embedded 0.0.104, sha `a442d2bb715b8e0c…`, 61M, GLIBC≤2.39) | Built ✅ (docker `ubuntu:24.04` on VPS, smoke 14/0) — but staging it as `versions/0.0.105/` was pruned by the launcher ×3 (E3): it validates dir name vs embedded `CARGO_PKG_VERSION`. Service left healthy on stock 0.0.104 (PID 109686). E2 binary kept workspace-only as `…bak-0.0.104embedded` |
| E2b rebuild (HEAD, embedded **0.0.105**, sha `993bd1d411f7ff67…`, 61M, GLIBC≤2.39; bump = claw-server `Cargo.toml:3` + `Cargo.lock:528` only) | Built ✅ (6m10s, smoke 14/0, marker 0.0.105 present / 0.0.104 strings 0) |
| E3b install (stage `versions/0.0.105/` differing only in the binary; both selector files flipped while stopped) | **INSTALLED & VERIFIED** 12:17 IST — selectors stuck, dir survived, MainPID 137957, `serverInfo 0.0.105`, tabs-list PASS; stock `versions/0.0.104/` (`ac9bbfab…`) untouched |
| E2c pin rebuild (pin tree `4ffdad26…` + bump planned) | ❌ **STALLED** — hash-verify PASS, then frozen mid-build (VPS cooldown, wake 14:26 IST); E3c BLOCKED-BY-E2C (60-min poll, no flip); resume follow-up sent |
| **Serving at addendum write** (E8 final check 13:33 IST; E3c/E5d/E6b pre-states concur) | **HEAD-integrated patched 0.0.105, sha `993bd1d4…`, MainPID 198033** (started 12:40:13 IST by E7b's drill forward-flip, NRestarts=0, `current_version=0.0.105`, :9010+:9212) — **with a wedged open path since ~12:26 IST** (below). This is a deployed-but-not-healthy state, not the §7B-clean install |

### E5/E6/E7 results

| Agent | Verdict | Substance (evidence pointers) |
|---|---|---|
| E5 att.1 | BLOCKED-BY-INSTALL | Gate absent; no tests/tabs (correct refusal to fake patched evidence on stock) |
| E5b (HEAD 0.0.105, per-call execute) | **PARTIAL — T1/T2/T3 PASS; T4/T5/T6-exec/T7 FAIL** | Baseline 0 blanks PASS; simple settle+snapshot PASS (2417 ms); forever-mutating partial PASS (5266 ms, no throw/Unknown). Then wedge: T4 parallel "fulfilled" 237 ms/snapshots dead-target/0 fetches (attempt-1 script bug disclosed); T5 failed opens fulfilled dead (~61 ms, not typed), blanks 0→11 peak 12 (+1/dead open, all closed by agent); T6 schema PASS live (`maxChars/from/to`+flags, 27 tools) but goto/navigate timeouts 60/120 s; T7 docs navigate timeout 120 s |
| E5c (persistent retest + control) | **T4–T7 FAIL both modes → REGRESSION/WEDGE, not churn** | Persistent direct session (one `Mcp-Session-Id`) reproduces E5b identically across `run#browser.open` and granular `tabs#new` (dead-target ~60–250 ms, zero fetches, +8 blanks same-session T5, +2 T6/T7 — all closed); execute control identical. Wedge onset correlates with first parallel attempt on long-lived PID 137957; fresh-instance vs accumulated-state vs HEAD-lineage causes not separable from this evidence (invalid 60 ms attempt-1 disclosed/discarded) |
| E5d (pin T4-first) | **BLOCKED-BY-E3C** | ~70-min poll; E3c never installed (no pin binary exists); wedge-on-pin **UNKNOWN** (neither reproduced nor excluded); zero tabs; rerun script preserved for E5e |
| E6 att.1 / E6b–E6c (pin) | **BLOCKED-BY-INSTALL → BLOCKED-BY-E2C** (pin tests 1–4 NOT RUN; restart budget 0/1 preserved) | Incidental pre-redirect HEAD evidence (persistent-direct): `neoStamp` PASS everywhere (structured + `_meta`, full field set), 27 tools incl. `poll_human_help`/`list_human_help`; its own `tabs new` dead-target corroborates wedge. Persistence/human-help/`server_restarted` flows **not** completed on any binary locally |
| E7 att.1 | BLOCKED-BY-PREREQ (45-min cap) | No endurance/drill spent on stock |
| E7b (HEAD, wedged instance) | **Endurance SUPERSEDED-BY-WEDGE; settle FAIL ×2** | Seq 0/10, failed-5 delta +5 blanks (14 total closed by E7), parallel 0/3 ×2, run-path FAIL 113 ms — all dead-target on already-wedged PID 137957 with concurrent E5c/E6b activity; explicitly not a pin verdict |
| E7d (pin endurance) | **PENDING at addendum write** | Gate poll (≤90 min from 12:41) flags at 13:51:40: `e3c_blocked=True, e5d_wedge_or_fail=True, e6b=True`; outcome section unwritten (cap ~14:11 IST). Recorded pending, not asserted |

Net local-e2e picture: single-open paths passed on the HEAD binary **before** the wedge (E5b T2/T3, fixture fetches 12:25:52/12:26:00 — the last fetches that server ever made); every open after the first parallel attempt failed dead-target with +1 leaked blank, in both session modes, granular and run. The pin lineage's clean W3-03b VPS soak (T-64/§5.3 above) is **not** contradicted for the pin tree — it was never installed locally — and the HEAD failures do not transfer to it; equally they cannot be waived. The discriminator is exactly E2c-resume → E3d → E5e (T4-first, sole browser user).

### E4 gateway results (with E1)

**Gateway fix LIVE end-to-end.** E1 applied `timeout: 120` + `max_concurrent_requests: 4` to the real LiteLLM `browseros_neo` entry (only those keys; backup sha `e7cd13be…` → live sha `f66b0422…`; only `litellm-litellm-1` restarted, healthy, siblings untouched). E4 then proved, through the real gateway/tool surface (against the then-stock binary — gateway behaviour is binary-independent): (T1) 6 parallel tabs-list **6/6 succeed, wall 210 ms, no 504** (cap-4 queueing works); (T2) 65 s slow run → neo's structured `error: run exceeded 60000ms` surfaces verbatim @60045 ms — **not** a bare gateway 504 at 60 s, and the outer call was not client-cut at 60 s; (T3) concurrent slow+fast clean (fast 115–198 ms, slow typed @60097 ms). Residual unchanged: a call that queues ~60 s then runs ~60 s can still tie at the 120 s gateway deadline (needs `timeout > 120` to cover; outside the applied values). This is the sole **deployed-V4** path in Wave 5 (tracking/03).

### Rollback drill result (E7b, one cycle)

**Flip mechanism PASS both directions; navigate-serve FAIL on both sides.** With both selector files (`current_version` + `config.json` resources) flipped while stopped (<30 s windows, watchdog-safe): 0.0.105→0.0.104 stuck (claw pid from `versions/0.0.104/…`, fresh `serverInfo 0.0.104`, tabs `{1:chrome://newtab/}` blanks 0) and forward→0.0.105 stuck (claw from `versions/0.0.105/…`, `serverInfo 0.0.105`, tabs OK, PID 198033). But `example.com` navigate then failed on **stock** 0.0.104 (`page_target_changed` ×4 across granular/run/persistent/per-call; blanks closed in-session) and on patched 0.0.105 (dead-target) — restart does not unwedge first-open behaviour in either version in this environment/state, so rollback restores the stock *binary/version* faithfully but does **not** restore working opens here, and the failure cannot be condemned as patch-only from this evidence. Exactly one cycle, no flip failed, no stop-and-restore needed. Rollback readiness otherwise intact: stock binary sha `ac9bbfab…` untouched throughout, full backup tar sha-verified pre-install (E3/E3b), Gate-1 fast path = both-files flip back + restart (§7C).

### Final deployed-state checklist (at addendum write, ~13:52 IST)

- [x] Gateway config deployed + live-verified (E1/E4 above); rollback = restore backup config + restart litellm only.
- [x] A patched binary is installed and serving — **HEAD-integrated 0.0.105 `993bd1d4…`, PID 198033** — with the explicit caveat that its open path is **wedged** (E5c/E7b). Treat as a failed soak, not a healthy deploy; interim mitigations (§8: janitor after research rounds, ≤1 open/agent sequential, wrapper rules) remain mandatory while it serves, since every dead/failed open leaks ≈1 blank on it.
- [ ] Pin-tree binary (the §7B/W3-03b-proven lineage) built + installed + locally soaked — **not done**: E2c frozen (resume post-14:26 IST wake), E3c/E5d/E6b blocked, E7d pending. No V4 claim for any neo-binary path until E5e passes on it.
- [x] Rollback target + backups intact and drill-proven (above); stock 0.0.104 untouched; E6 restart budget (0/1) preserved for the pin run — do not spend it on the wedged HEAD binary.
- [x] Upstream PR #4035 OPEN (pin squashed commit, tree `4ffdad26…`); **conflicting vs current `main`** — rebase owed before merge (E10, tracking/05).
- [ ] VPS post-wake re-probe (E8 RED#2): E2c frozen-build disposition, build-lock release, `/tmp` tmpfs + `.tmp*` sweep, `/data` inventory, w3-03 `browseros/` disposition. State at write: EVIDENCE-MISSING (cooldown).
- [ ] Re-baseline note: current baseline is PID 198033@12:40:13, `current_version=0.0.105`, config `cdfa552d…` (selector + ports drift per launch — baseline the selector, not the full hash). E8 tracking/07 records this; parent MANIFEST successor owed.

### Remaining known gaps

1. **I-06 in-tree hook pending upstream decision** (carried): wrapper router only (`fetch_docs.py`); no in-tree Rust fastpath hook built and no dedicated issue filed. PR #4035 does not add one (0007 stays prototype-hook). Decide upstream-first vs keep-wrapper; symptoms cross-linked on #4027/#4029/#4030.
2. **Boot-id unification** (carried): dual systems (agent21 stamp UUID vs agent11/TargetBindings mint) still coexist in both lineages; no local test of unification exists (E6 pin run never happened). Top I-04/I-09 follow-up.
3. **Fail-compilation fmt debt — 11 files** (carried): `tabs_list_view.rs`, `service.rs`, `help.rs`, `hosted.rs`, `service/playwright.rs`, `service/playwright/surface.rs`, `tests/playwright/browser_target_wire.rs`, core `target.rs`, mcp `output_store.rs`, `tools/run.rs`, `tools/grep.rs`, `tools/read.rs` (FINAL-REPORT-v2 §5.2 list). Also carried: fix-compilation landed only inside E10's squashed PR commit, not as local series step 21.
4. **New in Wave 5 — wedge root cause unknown:** why the HEAD-integrated binary's open path wedges after the first parallel attempt in the long-lived local instance (dead-target fulfilments, zero fetches, +1 blank/open, both session modes, both tool surfaces; first-opens after fresh restarts also failing in the drill on both binaries) vs the pin lineage's clean fresh-VPS soak. Discriminator queued: E2c resume → E3d pin install → E5e T4-first persistent (sole user) → E7c endurance-on-pin; E7d section still pending at write.
5. **New — lineage divergence:** E2/E2b proved the HEAD tree and pin tree are not interchangeable deploy candidates (different merge histories in creation regions; HEAD hand-merges were never whole-compiled as one binary pre-E2 per parent hypothesis in MASTER-TRACKER — hypothesis, not established root cause). Future builds must state lineage + embedded version; the embedded-version/dir-name launcher rule is now a hard install constraint.
6. **New — PR #4035 rebase:** conflicting vs `main` (61 commits past pin); rebase + re-verify (incl. wedge-relevant creation regions) owed before merge. E7d pin-endurance verdict and E6c pin tests (I-04/I-08/I-09 pinned) likewise owed.

— E9 (Wave-5 docs closeout), 2026-12-13 ~13:52 IST; poll log `wave2/agentE9-final-docs/poll.log`.
