# neo v2 benches

Fresh benches for the daily-driver complaints, deliberately separate from
`scripts/neo/harness` (the old open/read gates). Each bench talks to the live MCP
endpoint (`NEO_MCP_URL`, default `http://127.0.0.1:9010/mcp`), uses its own MCP
session(s), and closes every page it opens — a finished task's tabs are retained by
design, so leaks crowd the shared window.

| Bench | Complaint it measures | Pass means |
|---|---|---|
| `bench_background.py` | Agent-opened tabs stay `about:blank` while the browser window is in the background; they load only when the human visits it. | Every page returns real content, and no page is still sitting at `about:blank`. Recovery (content only after retries) is reported as `recovered` — degraded, not a pass. |
| `bench_parallel.py` | Several agents opening/reading at the same time in one window. | Every page read has content, zero blanks, no leaked tabs, the window set is unchanged. |
| `bench_groups.py` | Agents cannot trust groups: membership, title, colour, joining a group, and parallel agents not contaminating each other. | Every agent's own group lists exactly its pages, its title is honoured, no other group contains its pages, and the extra page joined its group. Colour mismatches are reported separately. |
| `bench_windows.py` | "Sometimes it triggers a new window". | Sequential opens, group creation, and a parallel open+group race leave the window id set exactly as it was, and cleanup closes no window. |
| `bench_ids.py` | Create replies hand back page ids that stop resolving after the ~20 ms `(tabId, targetId)` pair swap (`Unknown page N`), and a group id minted on one changes within a second. | Every id resolves immediately, reads succeed, still resolves after a sibling creation, and the returned group id is present with the requested members one second later. |
| `bench_all.py` | Runs the suite in order (background, parallel 3, parallel 5, groups 3, windows, ids) and prints one summary with per-bench reports. | All of the above. |

## Run

```bash
cd /media/yash/UbuntuData/Github/BrowserOS-Neo
python3 scripts/neo/bench/bench_all.py --out-dir /tmp/opencode/bench-run
# or individually
python3 scripts/neo/bench/bench_background.py --pages 6 --recover 60 --out bg.json
python3 scripts/neo/bench/bench_groups.py --agents 3 --pages 2 --out groups.json
python3 scripts/neo/bench/bench_parallel.py --agents 5 --pages 2 --out par5.json
python3 scripts/neo/bench/bench_windows.py --opens 6 --out windows.json
python3 scripts/neo/bench/bench_ids.py --rounds 6 --out ids.json
```

Exit code is 0 only when the bench passes, so the suite can gate a release build.

## Bench hygiene

- A bench never closes or navigates a tab it did not open; `tabs action="list"`
  labels the user's own tabs separately.
- `bench_groups` and `bench_windows` ungroup/close their groups before closing pages.
- Reports are JSON (`--out`), one per bench; `bench_all` keeps them in one directory.
- Run the suite while the window is **not** crowded. More than ~30 retained tabs is
  itself a degradation signal (see the harness-hygiene note in `AGENTS.md`).
