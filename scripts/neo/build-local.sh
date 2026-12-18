#!/usr/bin/env bash
# Local build + test recipe for the patched 0.0.108 claw-server.
# Toolchain: rustup 1.99+ (edition 2024 workspace; system 1.75 is too old).
# Override the paths below via environment before running.
set -euo pipefail

: "${RUSTUP_HOME:=/media/yash/UbuntuData/Github/_neo/rustup}"
: "${CARGO_HOME:=/media/yash/UbuntuData/Github/_neo/cargo}"
: "${CARGO_TARGET_DIR:=/media/yash/UbuntuData/Github/_neo/target}"
: "${TMPDIR:=/media/yash/UbuntuData/Github/_neo/tmp}"
export RUSTUP_HOME CARGO_HOME CARGO_TARGET_DIR TMPDIR
export PATH="$CARGO_HOME/bin:$PATH"
export CARGO_INCREMENTAL=0
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"
ulimit -n 65536 2>/dev/null || true

cd "$(dirname "$0")/../../agent"

cargo fmt -p browseros-core -p browseros-mcp -p claw-server -p browseros-cdp
cargo test -j 2 -p browseros-core --lib                                    # 486
cargo test -j 2 -p browseros-mcp --lib                                     # 272
cargo test -j 2 -p claw-server --lib                                       # 1052
cargo test -j 2 -p claw-server --test canonical_routes --test routes       # 53 + 56
cargo build -j 2 --release -p claw-server
sha256sum "$CARGO_TARGET_DIR/release/browseros-claw-server-rs"
