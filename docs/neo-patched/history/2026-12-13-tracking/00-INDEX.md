# BrowserOS neo fix program — tracking index

Created 2026-12-13 on user request: keep the record in multiple markdown files.
Source of truth for agent assignments/status: `../MASTER-TRACKER.md`. This `tracking/` folder is the durable record of issues, fixes, verification, and tests.

| File | Records |
|---|---|
| `01-ISSUES-FOUND.md` | Every issue (I-01…I-11) with root cause, evidence, sub-findings |
| `02-FIXES-IMPLEMENTED.md` | Per issue: fix agent, patch/prototype path, implementation status |
| `03-FIXES-VERIFIED.md` | Verification level per fix (V0 agent-reported → V4 integrated+live) with evidence pointers |
| `04-TESTING-LOG.md` | Every test run: what, where, result, evidence file |
| `05-GITHUB-ISSUES.md` | Upstream issues opened/drafted, dedup results, scrub rules |
| `06-VPS-TESTING-LOG.md` | Test-VPS (instabox) status: cooldown, waiter, blocked/pending runs |
| `07-BACKUP-AND-SAFETY.md` | Local backup archive/hash/dry-run, no-touch list, disk warnings, STOP conditions |
| `../MASTER-TRACKER.md` | Agent registry (32 wave-1 + waiter), session IDs, progress log |

## Status snapshot (2026-12-13, wave-1 in progress)
- Agents: **29 of 32 done ✅ · 2 VPS-blocked (02/28, post-wake retry) · 1 running (11 Issue-4 fix) · 1 waiter (33)** · Agent 34 (Issue 12) done as extra.
- ⭐ Live cleanup done: **90 about:blank zombies closed, manually verified 94→4 tabs (Issue 12)** — prevention fix (Agent 34) implemented+tested, pending integration soak (W2-22).
- GitHub: **1 opened** (#4027, Issue 1) · 4 drafted (Issues 2/3/4/8)
- VPS tests: **pending wake** (2026-12-12T22:50:11Z); local/mock tests passing (see 04)
- Local BrowserOS neo: **untouched** (backup taken, service active — see 07)

## Update discipline
Parent updates these files as each agent result is parent-verified (files exist → tracker tick → issues/fixes/testing rows updated same turn). Nothing is marked verified on agent prose alone.

## Wave-3 integration close-out (W2-29, 2026-12-13 — appended; snapshot above is wave-1)

- **Final tree:** `../final/` integrated in Agent30 order (0001 I-02 → 0002 I-09 → 0003 I-01+07 → 0004 I-03 → 0005 I-04 → 0006 I-05 → 0007 I-06 → 0008 I-08 → 0009 I-12 → docs/wrapper-pack), with builder-verified syncs (0002b/c, 0003b, 0004b, 0005b–e, 0006b, 0009b). Series+squash+manifest in `../final/patches/`.
- **FINAL-REPORT:** `../FINAL-REPORT.md` (+ `wave2/FINAL-REPORT.md` copy). Baseline correction: true binary pin is 66070e0 (W2-06); stack is vs HEAD 43eee94 — rebase pending with enumerated sites.
- **GitHub:** #4027 (+comment), #4028, #4029, #4030, #4031 OPEN. Not filed: I-05, I-09, I-12-dedicated, I-06-hook.
- **Verification:** nothing V4 (no patched binary live soak). V3: I-01/I-02(gateway proof)/I-03/I-04/I-05/I-09. Pending at close: I-08 port compile (W2-13 queued/running), integrated-tree whole compile, pin rebase.
- Local neo untouched; VPS builds serialized on /data under wave2/.build-lock; disk watched (workspace 4.6–5.3G free throughout integration; no new clones by W2-29).

## Wave-4 close-out — FINAL-REPORT v2 (W3-05, 2026-12-13 — appended; history above unchanged)

- **FINAL-REPORT-v2:** `../FINAL-REPORT-v2.md` (+ `wave2/FINAL-REPORT-v2.md`, byte-identical). Supersedes v1 (W2-29) as the current verdict; v1 retained for provenance.
- **Pin rebase DONE (W3-01):** stack cherry-picked `43eee94`→pin `66070e0`, tree `bb4c2932…` (HEAD `ab6c202`), 1 conflict site (0002 fixtures, delta-transplanted). **Whole-tree compile GREEN after W3-02b fix patch** (initially NOT GREEN, W3-02: 3 defects) — 2508 passed/0 failed at pin; goldens blessed legitimately. Candidate tree `4ffdad26…` = rebased tree + `agentW3-02b-compile-fix/fix-compilation.patch` (not yet landed as series step 21).
- **Binary built (W3-03, debug 229M sha `74f4b334…`): MCP smoke PASS both modes; browser soak REAL-MODE-BLOCKED** — plain Chromium 154 lacks `Browser.createTab/getTabs/getWindows`. **Nothing V4.** W3-03b (ship BrowserOS Chromium to VPS, rerun soak) spawned by parent — pending at v2 write; its verdict may upgrade per-scenario levels.
- **GitHub complete for defect issues:** #4027(+comment), #4028, #4029, #4030, #4031, #4032 (I-05), #4033 (I-09), #4034 (I-12) — all OPEN. Unfiled: I-06 in-tree hook (proposal), I-10/I-11 (by design).
- **Final levels:** V3-integrated-compile I-01/I-03/I-04/I-05/I-07-code/I-08/I-09/I-12; I-02 V3 gateway proof (config NOT applied); I-06/I-10 V2; I-11 V1–V2. Deploy: gateway keys operator-applicable now (§7A of v2); patched-binary install gated on user permission + release build + BrowserOS-Chromium soak (§7B). Interim: wrapper-pack + R3 janitor + rc hygiene (§8 of v2).
- Safety latest completed = W2-30 (secrets PASS; 09:05/09:11 restarts actor evidence-missing; VPS tmpfs cleaned). W3-06 re-audit pending at v2 write. Local neo still stock 0.0.104, nothing installed.

## Wave-5 close-out — FINAL snapshot (E9, 2026-12-13 ~13:52 IST — appended; history above unchanged)

- **Gateway DEPLOYED+LIVE ✅:** E1 applied `timeout:120` + `max_concurrent_requests:4` to the real LiteLLM `browseros_neo` (config sha `f66b0422…`, backup `e7cd13be…`, litellm-only restart healthy); E4 live-verified (6-way burst queued 6/6 ≤210 ms no 504; 65 s slow run surfaces neo structured `run exceeded 60000ms` @60045 ms, no bare gateway 504). **I-02 gateway path = only deployed-V4 in Wave 5.**
- **Patched binary DEPLOYED but WEDGED ⚠️:** E2/E2b built release binaries from the HEAD-integrated tree (E2 `a442d2bb…` embedded 0.0.104 → launcher pruned staged `versions/0.0.105/` ×3 in E3; E2b version-bumped `993bd1d4…` embedded 0.0.105) and E3b installed the HEAD binary 12:17 IST (PID 137957). E5b T1–T3 PASS pre-wedge, then the open path wedged (~12:26: dead-target fulfilments ~60–250 ms, 0 fetches, +1 leaked blank/open); E5c persistent+control proved **REGRESSION/WEDGE, not session churn** (T4–T7 FAIL both modes). E7b endurance is **SUPERSEDED-BY-WEDGE**; rollback flip mechanism PASS both directions, navigate-serve FAIL on both binaries. Serving at E8 final check 13:33 IST: **HEAD-integrated 0.0.105, sha `993bd1d4…`, MainPID 198033** (@12:40:13), stock 0.0.104 (`ac9bbfab…`) untouched as rollback.
- **Pin binary NOT built ❌ (critical path):** E2c (pin-tree rebuild, tree-hash verified `bb4c2932…→4ffdad26…`) stalled after reconstruction — VPS sandbox froze mid-build (cooldown; E8 probe refused 13:35 IST, wake **14:26 IST**); build-lock held since 12:41 IST with no release marker. E3c BLOCKED-BY-E2C (60-min poll, no flip), E5d BLOCKED-BY-E3C (no tests), E6b/E6c BLOCKED-BY-E2C (pin tests NOT RUN; incidental HEAD stamps PASS). E2c resume follow-up sent post-wake; E3d/E5e/E6c/E7c to be re-issued by parent. **E7d outcome PENDING at E9 cap** (poll flags `e3c_blocked`+`e5d_wedge_or_fail` true at 13:51:40; section unwritten).
- **Upstream PR OPEN:** #4035 (E10, squashed pin stack + fix-compilation, tree `4ffdad26…`, head `b38dc57`, 104 files +15510/−628) — **CONFLICTING/DIRTY vs current `main`** (61 commits past pin); rebase owed, disclosed in PR body. Issues #4027(+comment)–#4034 unchanged OPEN.
- **Final levels (see 03):** deployed-V4 **only** for I-02 gateway config. I-01/I-03/I-05/I-12 retain **V4-candidate (pin-lineage VPS soak W3-03b)** pending pin-binary local retest — explicitly NOT deployed-V4 (HEAD deploy is a different lineage and soak-failed). I-04/I-08/I-09 V3-integrated (+HEAD-live incidental evidence for I-09 stamps / I-08 tool surface). I-06/I-10 V2, I-11 V1–V2.
- **Safety (E8, latest):** local PASS-stable vs current baseline (198033; 7/8 hashes, config delta = install selector + ports re-roll), secrets PASS (exact 0/3,939; E10 PR texts clean), disk MIXED (workspace 2.6G PASS-declining, root 99%/2.1G FAIL-amber), VPS **EVIDENCE-MISSING** (cooldown). Rollback readiness intact (full backup tar sha-verified pre-install by E3/E3b; drill PASS flip-mechanism).
- **Do-not-do:** do not treat the wedged HEAD binary as a healthy deploy, do not spend E6's restart budget or run endurance on it, and do not claim V4 for any neo-binary path until the pin binary (E2c resume → E3d → E5e T4-first) passes locally.
