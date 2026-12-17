# BrowserOS neo — 0.0.108 patched build backup (30-subagent fix wave)

**Created:** 2026-12-16 (IST)
**Live binary:** `bin/browseros-claw-server` — sha256 `79f05ef5246ef92696093299948f9000e01c7a39…`
**Version marker:** `browseros-claw-server-version=0.0.108;`
**Source HEAD:** `0de14d003` on top of `c44669322` (local stack over upstream main `8748f36cc`)
**Rollback:** `versions/0.0.105` binary sha `941b11d7130895ef…` (v6m) — untouched by this backup; flip `current_version` + `config.json` resources while stopped to roll back.

## Test evidence at backup time

| Suite | Result |
|---|---|
| browseros-core lib | 486 passed |
| browseros-mcp lib | 272 passed |
| claw-server lib | 1052 passed |
| canonical_routes | 53 passed |
| routes | 56 passed |
| Live gates (native MCP) | seq 7/7 · par3 3/3 · par5 5/5 |
| Restart survival | sentinel tabs survived two restarts (restore pref) |
| Auto-grouping | fresh tab landed in session group (grouping=auto) |

## Contents

| Path | Contents |
|---|---|
| `bin/browseros-claw-server` | exact installed 0.0.108 binary |
| `patches/wave-0de14d003.patch` | fix-wave diff vs `c44669322` (the 30-subagent wave) |
| `patches/full-local-stack.patch` | total local diff vs upstream main `8748f36cc` (rebases + fix-v6 port + wave) |
| `src/` | every file changed by the wave, repo-relative paths preserved |
| `config/` | systemd unit + drop-ins, `neo.toml`, extracted Preferences keys |
| `scripts/build-local.sh` | local build/test recipe (rustup 1.99 on data disk, no VPS) |
| `tests/` | gates.py / soak.py / cold.py acceptance harnesses |
| `docs/AGENTS.md` | workspace record incl. neo build notes |

## Live configuration that matters

systemd drop-in (`config/override.conf` + `config/timeout.conf`):
`BROWSEROS_SERIAL_OPENS=1`, `CLAW_SESSION_SWEEP_INTERVAL_MS=20000`,
`NEO_OPEN_QUEUE_TIMEOUT_MS=180000`, `KillMode=mixed`, `TimeoutStopSec=120s`.
Dead in 0.0.108 prod (do not re-add): `BROWSEROS_TAB_RETENTION_SECS`, `BROWSEROS_SWEEP_SECS`.

`config/neo.toml`: `grouping = "auto"` (must stay auto — `explicit` silently disables
default session groups), `close_after_minutes = 1440`, `[run] wall_timeout_seconds = 180`.

Preferences (`config/prefs-extract.json`): `session.restore_on_startup = 1` so tabs
survive restarts; edit only while the service is stopped.

## Restore / install (manual — do NOT use /tmp/opencode/install-v6.sh, it targets 0.0.105)

```bash
B=~/.config/browser-claw/.browseros/BrowserClawServer/versions
systemctl --user stop browseros-neo.service
cp bin/browseros-claw-server "$B/0.0.108/resources/bin/.t.tmp"
chmod +x "$B/0.0.108/resources/bin/.t.tmp"
mv -f "$B/0.0.108/resources/bin/.t.tmp" "$B/0.0.108/resources/bin/browseros-claw-server"
systemctl --user start browseros-neo.service   # exactly once
sha256sum "$B/0.0.108/resources/bin/browseros-claw-server"   # must print 79f05ef5…
```

## Known residuals

- Cold-session opens can still time out (`Page.enable`) when many other agents hammer
  the same GUI browser concurrently; needs a quiet browser to re-gate.
- Tab-group colour off-by-one lives in the Chromium CDP handler (outside this tree);
  a live contract test pins it.
- C3 (close on failed bound open) remains parked by safety-test contract; orphan sweep
  (20 s, retention 1440 min) reaps leaks.
- MCP `download` tool: use link click / navigate instead (see AGENTS.md downloads note).
