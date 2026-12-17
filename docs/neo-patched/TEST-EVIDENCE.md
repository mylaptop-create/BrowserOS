# Test evidence — patched `0.0.108`

Binary under test: `browseros-claw-server` sha256 `79f05ef5246ef92696093299948f9000e01c7a39…`
Version marker: `browseros-claw-server-version=0.0.108;`

## Rust suites (local, 2026-12-16)

| Suite | Result |
|---|---|
| `cargo test -p browseros-core --lib` | **486 passed**, 0 failed |
| `cargo test -p browseros-mcp --lib` | **272 passed**, 0 failed |
| `cargo test -p claw-server --lib` | **1052 passed**, 0 failed |
| `cargo test -p claw-server --test canonical_routes` | **53 passed**, 0 failed |
| `cargo test -p claw-server --test routes` | **56 passed**, 0 failed |

## Live acceptance gates (native MCP, real websites)

Harness: `scripts/neo/harness/gates.py`. Sites: Gemini, ChatGPT, Google AI Studio,
Google Flow, Dokploy docs + site, Coolify docs.

| Gate | Result |
|---|---|
| Sequential (7 real sites) | **7/7** |
| Parallel ×3 | **3/3** |
| Parallel ×5 | **5/5** |

## Behavioural checks

| Check | Result |
|---|---|
| `tabs action="list"` | returns all pages, ownership sections, `[group …]` markers |
| Auto-grouping | fresh tab landed in group `D68F4FC943FA3FD406EA33B744B3AF8D` under "Your tabs"; startup log `tab_grouping="auto"` |
| Restart survival | sentinel tabs `?sentinel=1` / `?sentinel=2` survived **two** service restarts |
| Rollback build | `versions/0.0.105` intact, sha `941b11d7130895ef…` |
| Stock 0.0.104 comparison | reproduced `page_target_changed` (the bug this branch fixes) |

## Stress (known residual)

`scripts/neo/harness/cold.py --n 12` (12 brand-new sessions, sequential):

- Quiet browser: pass.
- Under heavy multi-agent contention (other agents creating tabs, 40+ tabs open):
  **1/12**, failures `read failed: CDP request timed out: Page.enable` (~22 s).

This is the tracked residual #13 in `STATUS.md`; gates above still pass in the same
conditions.

## How to re-run

```bash
python3 scripts/neo/harness/gates.py --gates seq,par3,par5 --out gates.json
python3 scripts/neo/harness/soak.py --agents 5 --out soak.json
python3 scripts/neo/harness/cold.py --n 12 --out cold.json
```

All three talk to the live agent endpoint at `http://127.0.0.1:9010/mcp`
(override with `NEO_MCP_URL=http://host:port/mcp` if your proxy port differs).
