#!/bin/sh
# Builds the slate for a server with no desktop: the commands without the
# app, one static binary that needs no libraries, with the sw plugin beside
# it, in target/server/slate-server-linux-<arch>.tar.gz.
# Usage: scripts/build-server.sh. Needs musl's C compiler (Debian's
# `musl-tools`) and the Rust target it prints.
set -eu
cd "$(dirname "$0")/.."

case "$(uname -m)" in
  x86_64) target=x86_64-unknown-linux-musl arch=x64 ;;
  aarch64 | arm64) target=aarch64-unknown-linux-musl arch=arm64 ;;
  *) echo "build-server: no server build for $(uname -m)" >&2; exit 1 ;;
esac
echo "build-server: $target"

cargo build --release --locked -p slate --no-default-features --target "$target"

out=target/server
rm -rf "$out/slate"
mkdir -p "$out/slate"
cp "target/$target/release/slate" "$out/slate/slate"
cp -R plugin "$out/slate/plugin"
strip "$out/slate/slate" 2>/dev/null || true
tar -czf "$out/slate-server-linux-$arch.tar.gz" -C "$out" slate
ls -l "$out/slate-server-linux-$arch.tar.gz"
