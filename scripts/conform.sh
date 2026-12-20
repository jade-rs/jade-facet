#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
law=${1-settlement}
case "$law" in
  decision|book|history|audit|checkpoint|rule_diff|table_diff)
    script=scripts/book_driver.py
    if [ "$law" = decision ]; then script=scripts/decision_driver.py; fi
    cargo build --locked --bin jade-facet
    exec "${TENKEI:-tenkei}" conform "facet.$law" --trace "specs/${law}Test.itf.json" -- python3 "$script" "${CARGO_TARGET_DIR:-target}/debug/jade-facet" "$law"
    ;;
  settlement) driver=driver ;;
  balances) driver=balances_driver ;;
  confirmation) driver=confirmation_driver ;;
  suggestions) driver=suggestions_driver ;;
  *) echo "usage: $0 [settlement|balances|suggestions|confirmation|decision|book|history|audit|checkpoint|rule_diff|table_diff]" >&2; exit 2 ;;
esac
cargo build --locked --example "$driver"
"${TENKEI:-tenkei}" conform "facet.$law" --trace "specs/${law}Test.itf.json" -- "${CARGO_TARGET_DIR:-target}/debug/examples/$driver"
