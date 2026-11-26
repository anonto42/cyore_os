#!/usr/bin/env bash
# Build cyore-{core,shell,ctl,btbridge,gnss} for aarch64-unknown-linux-musl -> build/rust/aarch64/ (+ sizes.txt).
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=build/rust/aarch64
scripts/rust.sh build --release --target aarch64-unknown-linux-musl -p cyore-core -p cyore-shell -p cyore-ctl -p cyore-btbridge -p cyore-gnss -p cyore-device-detect
mkdir -p "$OUT"
for b in cyore-core cyore-shell cyore-ctl cyore-btbridge cyore-gnss cyore-device-detect; do cp "target/aarch64-unknown-linux-musl/release/$b" "$OUT/$b"; done

( cd "$OUT" && ls -l cyore-* | awk '{print $5, $9}' > sizes.txt; cat sizes.txt )
