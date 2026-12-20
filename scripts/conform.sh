#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
law=${1-settlement}
case "$law" in
  settlement) driver=driver ;;
  confirmation) driver=confirmation_driver ;;
  suggestions) driver=suggestions_driver ;;
  *) echo "usage: $0 [settlement|suggestions|confirmation]" >&2; exit 2 ;;
esac
cargo build --locked --example "$driver"
"${TENKEI:-tenkei}" conform "facet.$law" --trace "specs/${law}Test.itf.json" -- "${CARGO_TARGET_DIR:-target}/debug/examples/$driver"
