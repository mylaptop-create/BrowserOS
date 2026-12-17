# GitHub issues — register

Upstream repo (confirmed by Agents 16/25/26): **`browseros-ai/BrowserOS`** (local server 0.0.104 / BrowserOS 0.53.0.2; Rust crates `browseros-mcp`, `browseros-core`, `claw-server`).

## Opened
| Issue | Title | URL | Status | Verified |
|---|---|---|---|---|
| #4027 (I-01) | `page_target_changed` / `Unknown page` under parallel agents sharing one neo browser | https://github.com/browseros-ai/BrowserOS/issues/4027 | **OPEN** + 1 evidence comment (W2-28) | ✅ Parent: `gh issue view 4027` OPEN; comment verified count=1, https://github.com/browseros-ai/BrowserOS/issues/4027#issuecomment-7661491351 (15 sites, residual mechanisms, ceiling, L1–L5 leak as follow-up candidate, PR offer, scrub clean). Dedup: 0 prior; residual vs merged PR #3409 |

| #4028 (I-04) | [neo] Session/tab-group loss after restart or reconnect is silent and unrecoverable — no boot/incarnation signal or durable reattach | https://github.com/browseros-ai/BrowserOS/issues/4028 | **OPEN** | ✅ Parent `gh issue view` verified. Posted by W2-27 (agent26 draft rewritten w/ agent10 correction); dedup clean; scrub clean |
| #4031 (I-08) | [neo] request_human_help: session-keyed wait has no usable durable handle, no pending list, and no audit trail — unattended requests vanish silently | https://github.com/browseros-ai/BrowserOS/issues/4031 | **OPEN** | ✅ Parent `gh issue view` verified. Posted by W2-27 (agent26 draft rewritten w/ agent18 constants); dedup clean; scrub clean |

| #4029 (I-02) | [neo] Opaque 504 / run timeouts under parallel load — no request id, stage, or Retry-After | https://github.com/browseros-ai/BrowserOS/issues/4029 | **OPEN** | ✅ Parent `gh issue view` verified. Posted W2-26 (agent26 draft + agent06 mechanism: 3×60s stack, ceiling 4–6); dedup clean; scrub clean |
| #4030 (I-03) | [neo] Page-registry incarnation race during load: open returns an already-dead page id ("Unknown page" / page_target_changed) | https://github.com/browseros-ai/BrowserOS/issues/4030 | **OPEN** | ✅ Parent `gh issue view` verified. Posted W2-26 rewritten to agent08 corrected chain (fresh() re-admission + prune, settle Ok); cross-links #4027 |

| #4032 (I-05) | [neo] Large-page limits: inconsistent truncation signals, lossy 2 MB run ceiling, and session-scoped read_output ENOENT via gateway | https://github.com/browseros-ai/BrowserOS/issues/4032 | **OPEN** | ✅ Parent `gh` verified. Posted W3-04; dedup clean (#2671/#3955 distinct); scrub clean |
| #4033 (I-09) | [neo] Results lack profile/session/group/boot stamps; legacy-transport handle withheld and ownership lost on reconnect | https://github.com/browseros-ai/BrowserOS/issues/4033 | **OPEN** | ✅ Parent `gh` verified. Posted W3-04; #3505 inspected distinct; scrub clean |
| #4034 (I-12) | [neo] about:blank tab leak on failed/abandoned creation (L1-L5) - Found-born tabs invisible to the idle janitor | https://github.com/browseros-ai/BrowserOS/issues/4034 | **OPEN** | ✅ Parent `gh` verified. Posted W3-04; cross-links #4027 (flagged there as follow-up); notes manual cleanup until patched build deployed; scrub clean |

## Pull request
| PR #4035 | [neo] Fix parallel-open races, settle handling, blank-tab leaks, persistence, human-help, stamps and read limits | https://github.com/browseros-ai/BrowserOS/pull/4035 | **OPEN** (CONFLICTING vs main — rebase needed, disclosed) | ✅ Parent `gh pr view` verified: 104 files +15510/−628, 1 squashed commit b38dc57 on pin 66070e0+fix-compilation. Fork-first by E10; scrub clean |

## Drafted, ready to post (Agent 26 — ALL FOUR now posted: #4029/#4030/#4028/#4031; W3-04 added #4032/#4033/#4034 — GitHub filing COMPLETE for I-01…I-12 except guidance-only I-10/I-11)
| Draft | Maps to | Dedup result | File |
|---|---|---|---|
| Issue 2 — 504/timeouts | I-02 | No duplicates (3–9 hits all closed PRs/distinct) | `agent26-github-drafts/draft-issue2-504-timeouts.md` |
| Issue 3 — SPA settle/`Unknown page` | I-03 | No exact; related #2778/#438 closed + PRs #3063/#2958 merged — draft distinguishes goto-budget + handle-invalidation | `draft-issue3-spa-settle.md` |
| Issue 4 — restart/session loss | I-04 | No exact; related PR #3641, #2435 open — framed as session durability/visibility | `draft-issue4-restart-sessions.md` |
| Issue 8 — `request_human_help` | I-08 | No exact; related PRs #2800/#3095, #3799 open — unattended-wait/durable-id angle uncovered | `draft-issue8-human-help.md` |

Agent 30 plan: post as GH-01…08 in 3 waves after dedup re-check at post time; **no issues for I-10/I-11** (not upstream neo bugs).

## Scrub rules before posting (Agent 29 §e — binding)
- NO hostnames/subdomains from user's infra, NO `/home/yash` paths, NO local ports/IPs, NO gateway username/token, NO page-ids tied to user's sessions, NO screenshots with private content.
- Drafts in agent26 were privacy-scanned clean at draft time — re-scan at post time.
- Version/build fields: confirm at post time (Issue 3 build vs merged PRs #2958/#3063).
- Unauthenticated GitHub API from this IP is quota-exhausted (60/h, shared egress) — posting via existing `gh` auth (as Agent 25 did) is the working path; record issue URLs here immediately after posting.

## Wave-2 postings (2026-12-13, W2-26/W2-27/W2-28 — appended by W2-29)

| Issue | Title | URL | Status | Verified |
|---|---|---|---|---|
| #4029 (I-02) | `[neo] Opaque 504 / run timeouts under parallel load — no request id, stage, or Retry-After` | https://github.com/browseros-ai/BrowserOS/issues/4029 | **OPEN** | W2-26: `gh issue view` OPEN; cross-link comment 7661509628. Scrub re-verified on live body (clean) |
| #4030 (I-03) | `[neo] Page-registry incarnation race during load: open returns an already-dead page id ("Unknown page" / page_target_changed)` | https://github.com/browseros-ai/BrowserOS/issues/4030 | **OPEN** | W2-26: OPEN; comment 7661509909 → #4029. Mechanism corrected per agent08 |
| #4028 (I-04) | `[neo] Session/tab-group loss after restart or reconnect is silent and unrecoverable — no boot/incarnation signal or durable reattach` | https://github.com/browseros-ai/BrowserOS/issues/4028 | **OPEN** | W2-27: `gh issue view` OPEN; body-length match (6954 ch) |
| #4031 (I-08) | `[neo] request_human_help: session-keyed wait has no usable durable handle, no pending list, and no audit trail — unattended requests vanish silently` | https://github.com/browseros-ai/BrowserOS/issues/4031 | **OPEN** | W2-27: OPEN; body-length match (7208 ch) |
| #4027 comment (I-01) | Enrichment: 15 generation sites G1–G13, residual mechanisms, ceiling ≈4–6, blank-leak flagged as follow-up candidate | https://github.com/browseros-ai/BrowserOS/issues/4027#issuecomment-7661491351 | **POSTED** | W2-28: comment_count 0→1, scrub-clean |

Not filed (pending, recorded in FINAL-REPORT §8): I-05, I-09, I-12 dedicated, I-06 fastpath hook. Labels (`bug`/`neo`) could not be applied by the posting account (maintainer-permission) on #4028–#4031 — issues are OPEN regardless.

## Wave-4 postings (2026-12-13, W3-04 — appended by W3-05; rows above unchanged)

| Issue | Title | URL | Status | Verified |
|---|---|---|---|---|
| #4032 (I-05) | `[neo] Large-page limits: inconsistent truncation signals, lossy 2 MB run ceiling, and session-scoped read_output ENOENT via gateway` | https://github.com/browseros-ai/BrowserOS/issues/4032 | **OPEN** | W3-04: `gh issue view` OPEN, live body identical (11,856 ch); dedup clean (closest closed #2671/#3955 cited distinct); scrub 0 hits pre+post. Cross-links #4029 |
| #4033 (I-09) | `[neo] Results lack profile/session/group/boot stamps; legacy-transport handle withheld and ownership lost on reconnect` | https://github.com/browseros-ai/BrowserOS/issues/4033 | **OPEN** | W3-04: OPEN, identical (10,477 ch); dedup clean (closed #3505 inspected-distinct; framed as attribution layer under #4028); scrub clean |
| #4034 (I-12) | `[neo] about:blank tab leak on failed/abandoned creation (L1-L5) - Found-born tabs invisible to the idle janitor` | https://github.com/browseros-ai/BrowserOS/issues/4034 | **OPEN** | W3-04: OPEN, identical (8,759 ch); only hit #4027 (flags leak as follow-up — this is that follow-up, cross-linked); scrub clean. Notes manual cleanup needed until patched build deployed |

Labels (`bug` attempted ×3) did not stick — posting account lacks triage permission, same as #4028–#4031; issues OPEN regardless, labels are maintainer triage.

**Filing now complete for defect issues:** #4027(+comment, I-01/I-07), #4028 (I-04), #4029 (I-02), #4030 (I-03), #4031 (I-08), #4032 (I-05), #4033 (I-09), #4034 (I-12).

**Still unfiled:** I-06 in-tree fastpath hook (proposal only — dedicated issue pending a pursue-upstream decision; symptoms cross-linked on #4027/#4029/#4030); I-10 and I-11 intentionally unfiled (not neo defects per Agent 30). Bodies: `wave2/agentW3-04-post-issues-5-9-12/body-*.md` + live copies `posted-*.md`.

## Wave-5 PR status (E10, 2026-12-13 — appended by E9; history above unchanged)

| PR | Title | URL | Status | Verified |
|---|---|---|---|---|
| #4035 | `[neo] Fix parallel-open races, settle handling, blank-tab leaks, persistence, human-help, stamps and read limits` | https://github.com/browseros-ai/BrowserOS/pull/4035 | **OPEN, CONFLICTING/DIRTY vs `main`** | E10 live-verified at open (state OPEN, 1 squashed commit `b38dc574…` parent=pin `66070e0`, base `main` ← fork `fix/parallel-open-settle-blanks`, 104 files +15510/−628, no binary blobs, live file list byte-matched local); parent re-verified via `gh pr view` (MASTER-TRACKER E10 line). Scrub: PR body + commit message 0 banned hits (E10 scan + E8 re-scan PASS); patch 7 hits all the upstream-public loopback default endpoint present verbatim in 12 unpatched pin files (disclosed exception, E8-verified) |

Blocker to merge (not to opening): the squashed commit is based on pin `66070e0`; upstream `main` has 61 further commits touching overlapping neo files, so GitHub reports CONFLICTING/DIRTY. Rebasing the stack onto current `main` was out of E10's brief (pin tree `4ffdad26…` + fix-compilation was the specified source of truth, tree-hash reproduced exactly) and is disclosed in the PR body as the natural next step. E10 ran no cargo/fmt (tree byte-identical to the W3-02b-tested tree); the 11-file fmt debt remains untouched.

Issues unchanged in Wave 5: #4027(+comment), #4028, #4029, #4030, #4031, #4032, #4033, #4034 all OPEN (no Wave-5 agent re-posted or closed any issue). Still unfiled: I-06 in-tree hook, I-10, I-11 (by design). Note for the PR thread: the Wave-5 local wedge evidence (HEAD lineage) is **not** in the PR body — the PR carries the pin-lineage tree whose VPS soak passed (W3-03b); if maintainers ask for local-deploy evidence, the honest answer is E5c/E7b (HEAD) + pending pin retest (E5e).
