#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
law=${1-settlement}
case "$law" in
  book|history|audit|checkpoint|rule_diff)
    cargo build --locked --bin jade-facet
    exec "${TENKEI:-tenkei}" conform "facet.$law" --trace "specs/${law}Test.itf.json" -- python3 scripts/book_driver.py "${CARGO_TARGET_DIR:-target}/debug/jade-facet" "$law"
    ;;
  settlement) driver=driver ;;
  confirmation) driver=confirmation_driver ;;
  suggestions) driver=suggestions_driver ;;
  *) echo "usage: $0 [settlement|suggestions|confirmation|book|history|audit|checkpoint|rule_diff]" >&2; exit 2 ;;
esac
cargo build --locked --example "$driver"
"${TENKEI:-tenkei}" conform "facet.$law" --trace "specs/${law}Test.itf.json" -- "${CARGO_TARGET_DIR:-target}/debug/examples/$driver"
