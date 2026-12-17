# BrowserOS neo — patched build `0.0.108` (branch `neo/0.0.108-patched`)

This branch is the **working, publicly tracked** patched build of the BrowserOS neo agent
(`agent/` Rust workspace, `claw-server` binary) that fixes parallel-open races, session
poisoning, tab listing/grouping, blank-tab leaks, lazy session waste, and the download
event stream.

It is **not** an upstream release. It is a local stack on top of upstream `main`
`8748f36cc` (15 Dec 2026) with these rebased upstream PRs and local fixes applied:

| Layer | What |
|---|---|
| Upstream base | `browseros-ai/BrowserOS` `main` @ `8748f36cc` (includes merged #4048) |
| Rebased PRs | #4043, #4049, #4050, #4051, #4052, #4053 |
| Local port | fix-v6 series: pages/target/app, `open_gate`, D7 timeouts, `PageAccess` during-load admission |
| Fix wave | 30-subagent wave (commit `0de14d003`): session re-attach, list projection, grouping receipts, lazy sessions, download events, cockpit filtering |
| Version | `browseros-claw-server-version=0.0.108;` (custom bump over release feed `0.0.107`) |

## Where the work lives

| Doc | Contents |
|---|---|
| [`STATUS.md`](STATUS.md) | issue board — what is fixed, verified, or still open |
| [`TEST-EVIDENCE.md`](TEST-EVIDENCE.md) | suite counts, live acceptance gates, restart/grouping evidence |
| [`CHANGELOG.md`](CHANGELOG.md) | every commit in this branch with a one-line summary |

## Build (Linux, no VPS required)

Rust **1.99+** (edition 2024 workspace; system 1.75 is too old). Example with a toolchain on
a data disk:

```bash
export RUSTUP_HOME=/path/to/rustup
export CARGO_HOME=/path/to/cargo
export PATH="$CARGO_HOME/bin:$PATH"
export CARGO_TARGET_DIR=/path/to/target
ulimit -n 65536

cd agent
cargo test -j 2 -p browseros-core --lib
cargo test -j 2 -p browseros-mcp --lib
cargo test -j 2 -p claw-server --lib
cargo test -j 2 -p claw-server --test canonical_routes --test routes
cargo build -j 2 --release -p claw-server
# binary: $CARGO_TARGET_DIR/release/browseros-claw-server-rs
```

`scripts/neo/build-local.sh` wraps the above.

## Install (manual binary swap only)

The launcher requires the binary version to match the `versions/<ver>` directory name.
**Do not use the old `install-v6.sh` helper** — it hardcodes the `0.0.105` path.

```bash
B=~/.config/browser-claw/.browseros/BrowserClawServer/versions
systemctl --user stop browseros-neo.service
cp browseros-claw-server-rs "$B/0.0.108/resources/bin/.t.tmp"
chmod +x "$B/0.0.108/resources/bin/.t.tmp"
mv -f "$B/0.0.108/resources/bin/.t.tmp" "$B/0.0.108/resources/bin/browseros-claw-server"
systemctl --user start browseros-neo.service   # exactly once
sha256sum "$B/0.0.108/resources/bin/browseros-claw-server"
```

Rollback: keep `versions/0.0.105` intact and flip `current_version` +
`config.json` resources back while the service is stopped, then start once.

## Live configuration that matters

- `BROWSEROS_SERIAL_OPENS=1` — holds the creation lock through page load. On a single GUI
  window this makes parallel opens atomic (queueing, not a cap: 5 parallel opens ≈ 7 s).
  Without it, a sibling creation discards a still-loading tab.
- `CLAW_SESSION_SWEEP_INTERVAL_MS=20000`, `NEO_OPEN_QUEUE_TIMEOUT_MS=180000`.
- `KillMode=mixed`, `TimeoutStopSec=120s` (survives Chromium child processes on restart).
- `neo.toml`: `grouping = "auto"` (must stay `auto`; `explicit` silently disables default
  session groups), `close_after_minutes = 1440`, `[run] wall_timeout_seconds = 180`.
- Chromium `Preferences`: `session.restore_on_startup = 1` so tabs survive restarts
  (edit only while the service is stopped).

## Known residuals

- **Cold-session opens under heavy multi-agent contention** can still hit
  `CDP request timed out: Page.enable` (~22 s) for the first navigation of a brand-new
  session. Gates pass; this needs a quiet browser to reproduce/fix. Tracked in `STATUS.md`.
- **Tab-group colour off-by-one** (blue→grey, red→blue, green→red) lives in the Chromium
  CDP handler, outside this tree; a contract test pins the behaviour so it cannot regress
  silently.
- **C3** (close tab on failed bound open) is parked by design: safety tests pin
  "nothing is closed"; the orphan sweep (20 s interval, 1440 min retention) reaps leaks.
- MCP `download` tool: prefer clicking the link or navigating to the file URL; the tool's
  event-stream path is fixed here but the UI path is still the more reliable one.
