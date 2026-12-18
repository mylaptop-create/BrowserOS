# Test evidence — patched `0.0.108`

Installed binary (2026-12-19): `5e8f44773d51211a08e8e90a9b6f2937db18a4df46de59816726054799ff8903`
(branch `main-update`, release built from the working tree after the five fixes below).
Previous binary `7983ecd3…` backed up at `/tmp/opencode/bin-108-prev-7983`; rollback
`0.0.105` sha `941b11d71308…` untouched. Live evidence below was produced on
`5e8f4477…` unless it says otherwise.

## Rust suites (local, 2026-12-18)

| Suite | Result |
|---|---|
| `cargo test -p browseros-core --lib` | **507 passed**, 0 failed |
| `cargo test -p browseros-cdp --lib` | **30 passed**, 0 failed |
| `cargo test -p browseros-mcp --lib` | **280 passed**, 0 failed |
| `cargo test -p claw-server --lib` | **1075 passed**, 0 failed |
| `cargo test -p claw-server --test canonical_routes` | **53 passed**, 0 failed |
| `cargo test -p claw-server --test routes` | **56 passed**, 0 failed |

`cargo fmt --check` clean for `browseros-core`, `browseros-mcp`, `browseros-cdp`,
`claw-server`; the release build has no `dead_code`/`private_interfaces` warnings.

## Live download check (2026-12-18, binary `7983ecd3…`)

Real-site file download through the MCP `download` tool, no workaround, clean window:

| Step | Result |
|---|---|
| `tabs action=new` `https://the-internet.herokuapp.com/download` | opened page `127` (no `Page.enable` timeout on the clean window) |
| `snapshot(page=127)` | 33 links; links listed with text + url |
| `download(page=127, ref=e6)` ("Images.txt") | **1.9 s**, `Downloaded "Images.txt" (1145 bytes) … to /media/yash/UbuntuData/BrowserOs-neo/Images.txt` |
| files in the download dir | exactly one new file (`Images.txt`, 1145 bytes) — no duplicate, no `USER_CANCELED`, no "event stream lost" |
| `tabs action=close` page 127 | closed page 127 |

This closes the download fixes' last evidence gap (start 60 s / completion 30 min bounds,
pre-click queue drain, tentative-GUID replacement, mirrored events), previously unit-pinned
only. An earlier check on `6a8343c1…` also passed (AI.txt, 664 bytes, 3.6 s) while the window
was crowded — see the cold-stress note below.

## Live acceptance gates (native MCP, real websites)

Harness: `scripts/neo/harness/gates.py`. Sites: Gemini, ChatGPT, Google AI Studio,
Google Flow, Dokploy docs + site, Coolify docs.

| Gate | Result |
|---|---|
| Sequential (7 real sites) | **7/7** (2026-12-18, `7983ecd3…`) |
| Parallel ×3 | **3/3** (2026-12-18, `7983ecd3…`) |
| Parallel ×5 | **5/5** (2026-12-18, `7983ecd3…`) |

The harness closes each page it opens (a task's tabs are *retained* after its session ends,
by design), so the shared window stays clean between runs.

## Behavioural checks

| Check | Result |
|---|---|
| `tabs action="list"` | returns all pages, ownership sections, `[group …]` markers |
| Auto-grouping | fresh tab landed in group `D68F4FC943FA3FD406EA33B744B3AF8D` under "Your tabs"; startup log `tab_grouping="auto"` |
| Restart survival | sentinel tabs `?sentinel=1` / `?sentinel=2` survived **two** service restarts |
| Rollback build | `versions/0.0.105` intact, sha `941b11d7130895ef…` |
| Stock 0.0.104 comparison | reproduced `page_target_changed` (the bug this branch fixes) |

## Cold-session stress (was the headline residual)

`scripts/neo/harness/cold.py --n 12` — 12 brand-new sessions, each `browser.open` +
`read`, sequential:

| Run | Result | Max | Slow |
|---|---|---|---|
| 2026-12-16 (before fix, contended) | 1/12 | 22,188 ms | 11 |
| 2026-12-17 (after fix, contended) | 11/12 | 43,272 ms | 1 |
| 2026-12-17 (after fix, quieter) | **12/12** | **2,887 ms** | **0** |
| 2026-12-18 `7983ecd3…` (crowded ~42-tab window) | 0/12, then 4/12, then 0/3 | 43,273 ms | all |
| 2026-12-18 `7983ecd3…` (clean window, leak-free harness) | **12/12** | **3,697 ms** | **0** |

The fix in the binary: one admission-level `Page.enable`/`DOM.enable` timeout retry (activate +
attach re-run; only idempotent enables ran) plus detaching the failed attachment.

The 2026-12-18 failures above were **not** a binary regression: the harness escalated them.
`cold.py` closed its tab only on success and `gates.py` never closed its pages, so earlier runs
left **25 `about:blank` orphans plus 15 gate pages** in the shared window (~42 tabs). Each
failed cold open leaked another tab, so the window stayed crowded and cold opens kept timing out
at ~43 s on `Page.enable` (and showed `page_target_changed` / `Unknown page` replacement races).
Closing the orphans and fixing the harness to close its tab on failure and its pages after each
gate gave **12/12, max 3.7 s, second-read 12/12** and gates 7/7 · 3/3 · 5/5 with zero leaked
tabs. `gates.py` also now parses tab counts from the listing text (its old `.get("pages")`
stat always read 0). Residual #2 on the status board (opens racing while *another agent* is
actively creating tabs in the same window) still exists; a clean window is reliable.

## Daily-driver benches (v2, 2026-12-19)

`scripts/neo/bench/` — fresh benches for the complaints that the open/read gates never
covered: background-blank tabs, parallel agents in one window, group ownership and
membership, stray windows, and page-id liveness. They are deliberately separate from
`scripts/neo/harness` and close every page they open.

### After (installed `5e8f4477…`, clean window)

| Bench | Result |
|---|---|
| background (4 pages: example.com, httpbin, wikipedia, MDN) | **4/4**, max **4.6 s**, immediate 4/4, stuck blanks 0, slow 0 |
| parallel 3 agents × 2 pages | **6/6** pages read with content, blank 0, 7.1 s, window set unchanged, 0 leaked |
| parallel 5 agents × 2 pages | **10/10** pages, blank 0, 9.3 s, window set unchanged, 0 leaked |
| groups 3 agents × 2 pages | **3/3** exact membership + title, **0 colour mismatches**, **0 cross-contamination**, 3.3 s |
| windows (4 sequential + group + parallel open/group race) | window set identical before/after, no window closed by cleanup |
| ids (4 rounds + sibling swap + group) | 8/8 ids resolve immediately and after the swap, reads OK, group id stable with requested members, 0 leaked |

### Stress: 19–25 concurrent tabs (the old degradation point)

One session held **12 `about:blank` tabs** while three benches ran in the same window
(so 19 tabs at rest and 25 during the parallel phase):

| Bench | Result |
|---|---|
| background (4 real pages) | **4/4**, max **1.38 s**, no stuck blanks |
| parallel 3 × 2 | **6/6** pages, blank 0, 8.7 s total, 0 leaked |
| ids (3 rounds) | 6/6 ids live, reads OK, group stable, 0 leaked |

Held tabs were closed afterwards. On the old binary this range is where opens took
**25–41 s** and failed on `Page.enable`; the new attach path answers after a Show
(measured 3 ms) and holds its whole budget to ≤ 3 enables.

### Before (old binary `7983ecd3…`, same benches)

On a **clean 2-tab window** the old binary also passed background (4/4, 1–3.9 s), ids
(4/4) and windows — which is exactly why the failures were so confusing: they are
**state-dependent**. In the contended state measured on the same binary, a blank
`tabs new` took **25,194 ms**, `read` failed with `Page.enable` timeouts, 5 concurrent
opens took **70 s** (with `No tab with given id` and two `Page.enable` timeouts),
two sessions × 3 opens took **124.7 s**, and 12 of 15 tabs were `about:blank` residue
that persisted for the 24 h retention.

The first bench pass compared group colours without passing a colour (bench bug, now
fixed); `tab_groups create` with a colour is verified exact in the 9-colour sequential
probe and 3/3 concurrent creates above.

## How to re-run

```bash
python3 scripts/neo/harness/gates.py --gates seq,par3,par5 --out gates.json
python3 scripts/neo/harness/soak.py --agents 5 --out soak.json
python3 scripts/neo/harness/cold.py --n 12 --out cold.json
```

All three talk to the live agent endpoint at `http://127.0.0.1:9010/mcp`
(override with `NEO_MCP_URL=http://host:port/mcp` if your proxy port differs).
