#!/usr/bin/env bash
# Manually install a built claw-server binary into the 0.0.108 version slot.
# The launcher requires embedded version == versions/<ver> directory name.
# Stop the service, swap the binary, start ONCE, verify sha.
set -euo pipefail

BIN="${1:?usage: install.sh /path/to/browseros-claw-server-rs}"
VER="${NEO_VERSION:-0.0.108}"
B="${NEO_VERSIONS_DIR:-$HOME/.config/browser-claw/.browseros/BrowserClawServer/versions}"

if [ ! -d "$B/$VER/resources/bin" ]; then
  echo "missing $B/$VER/resources/bin" >&2; exit 1
fi

WANT="$(sha256sum "$BIN" | awk '{print $1}')"
echo "installing $BIN -> $B/$VER/resources/bin/browseros-claw-server ($WANT)"

systemctl --user stop browseros-neo.service
for _ in $(seq 1 30); do
  [ "$(systemctl --user show browseros-neo.service -p ActiveState --value)" = "inactive" ] && break
  sleep 5
done

cp "$BIN" "$B/$VER/resources/bin/.browseros-claw-server.tmp"
chmod +x "$B/$VER/resources/bin/.browseros-claw-server.tmp"
mv -f "$B/$VER/resources/bin/.browseros-claw-server.tmp" "$B/$VER/resources/bin/browseros-claw-server"

systemctl --user start browseros-neo.service
GOT="$(sha256sum "$B/$VER/resources/bin/browseros-claw-server" | awk '{print $1}')"
[ "$GOT" = "$WANT" ] || { echo "sha mismatch: $GOT" >&2; exit 1; }
echo "installed OK; waiting for initialize..."
for _ in $(seq 1 25); do
  code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 -X POST \
    -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' \
    -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}' \
    http://127.0.0.1:9010/mcp || true)"
  [ "$code" = "200" ] && { echo "initialize 200"; exit 0; }
  sleep 4
done
echo "initialize did not return 200" >&2; exit 1
