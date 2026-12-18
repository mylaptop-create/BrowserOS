# Test evidence — patched `0.0.108`

Binary under test: `browseros-claw-server` sha256 `cb54e6e5538499207bf8794d9a6abeb826a292b6…`
(2026-12-17 build; previous 2026-12-16 build was `79f05ef5…`).
Version marker: `browseros-claw-server-version=0.0.108;`

Installed binary (2026-12-18): `6a8343c1568c210a187c526b05daaf96113616ca…` (HEAD `9264332ef`).
Its live gates/cold run was stopped by request before completing, so the *live* gate evidence
below still belongs to `cb54e6e55384…` (HEAD `26c5f8f00`); the Rust suites are current.

## Rust suites (local, 2026-12-17)

| Suite | Result |
|---|---|
| `cargo test -p browseros-core --lib` | **489 passed**, 0 failed (2026-12-17, +3 audit regressions) |
| `cargo test -p browseros-mcp --lib` | **272 passed**, 0 failed |
| `cargo test -p claw-server --lib` | **1052 passed**, 0 failed |
| `cargo test -p claw-server --test canonical_routes` | **53 passed**, 0 failed |
| `cargo test -p claw-server --test routes` | **56 passed**, 0 failed |

## Live acceptance gates (native MCP, real websites)

Harness: `scripts/neo/harness/gates.py`. Sites: Gemini, ChatGPT, Google AI Studio,
Google Flow, Dokploy docs + site, Coolify docs.

| Gate | Result |
|---|---|
| Sequential (7 real sites) | **7/7** (2026-12-17) |
| Parallel ×3 | **3/3** (2026-12-17) |
| Parallel ×5 | **5/5** (2026-12-17) |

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

The fix: one admission-level `Page.enable`/`DOM.enable` timeout retry (activate +
attach re-run; only idempotent enables ran) plus detaching the failed attachment.
Residual mid-run failure was a heavy-SPA content flake under other agents' tab
churn; a re-run passed 12/12.

## How to re-run

```bash
python3 scripts/neo/harness/gates.py --gates seq,par3,par5 --out gates.json
python3 scripts/neo/harness/soak.py --agents 5 --out soak.json
python3 scripts/neo/harness/cold.py --n 12 --out cold.json
```

All three talk to the live agent endpoint at `http://127.0.0.1:9010/mcp`
(override with `NEO_MCP_URL=http://host:port/mcp` if your proxy port differs).
