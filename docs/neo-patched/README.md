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
  session groups), `close_after_minutes = 1440`, `blank_close_after_minutes = 10`
  (failed-open residue; `0` disables), `[run] wall_timeout_seconds = 180`.
- Chromium `Preferences`: `session.restore_on_startup = 1` so tabs survive restarts
  (edit only while the service is stopped).

## Known residuals

- **Background-tab dormancy**: fixed 2026-12-19. A background-created tab's renderer
  starts only on a real WebContents **Show**, and `Browser.activateTab` is the only lever
  in this fork (a no-op when the tab is already active, which grouping often leaves it).
  Attach now re-reads for a fresh tab id, activates agent-created pages only, confirms
  `isActive`, forces a neighbour→ours switch when already active, retries `Page.enable`
  once after a Show and caps the budget at 3 enables. Measured: `Page.enable` in 3 ms
  after a Show vs 8–25 s+ timeouts before. Adopted/user tabs are never activated.
- **Blank failure residue**: failed opens used to leave `about:blank` tabs for the full
  24 h retention; `tabs.blank_close_after_minutes` (default 10, `0` off) closes them
  after a short grace. Live-owned, active and real-page tabs are never candidates.
- **Page ids across the pair swap**: `tabs new` used to hand back ids that became
  `Unknown page N` after the ~20 ms `(tabId,targetId)` swap. Blank tabs now rebind to
  the original id through a window-partitioned, count-equal, in-grace pairing; ambiguity
  always allocates. Group ids are re-read and re-resolved by unique title + members.
- **Parallel agents**: `BROWSEROS_SERIAL_OPENS=1` still holds the creation lock across the
  load, so creations remain serialized (a structural cap of 1). The 25–41 s stalls that
  used to hold that lock are gone (fast Shows + no failed-open residue), and the open gate
  is still keyed by profile rather than transport session, so fairness across agents is
  FIFO. Measure with `scripts/neo/bench/bench_parallel.py`.
- **Stray windows**: raw `Target.createTarget {newWindow:true}` is refused; a
  momentarily ineligible profile window answers `window_unavailable` instead of creating
  one; creation is profile-keyed single-flight and the reply names the window; closing
  the last window of a profile with foreign tabs is refused.
- **C3** (close tab on failed bound open) stays parked by design: safety tests pin
  "nothing is closed"; the blank-residue pass handles the leak instead.
- **Tab-group colours** are exact on the current build: all nine colours round-trip
  through create and update (9/9 sequential, 3/3 concurrent creates). Create resolves the
  live group id first, verifies each update against a fresh listing instead of trusting
  the update reply, and the host prefers an explicit stored colour over the agent-slug
  default when it adopts a group. An earlier "shift" report came from a bench that
  compared a colour it never sent. The contract test's exact-colour assertions remain a
  guard (older fork builds did map blue→grey).
- MCP `download` tool: prefer clicking the link or navigating to the file URL; the tool's
  event-stream path is fixed here but the UI path is still the more reliable one.

