#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
law=${1-settlement}
target=${CARGO_TARGET_DIR:-target}/debug

case "$law" in
  refresh|selection)
    set -- node "scripts/${law}_driver.mjs"
    ;;
  all)
    for trace in specs/*Test.itf.json; do
      name=${trace##*/}
      ./scripts/conform.sh "${name%Test.itf.json}"
    done
    exit 0
    ;;
  decision|policy|studio|recipe|interchange|concurrency|book|history|audit|checkpoint|rule_diff|table_diff)
    script=scripts/book_driver.py
    case "$law" in
      recipe|interchange) script=scripts/studio_driver.py ;;
      decision|policy|studio|concurrency) script=scripts/${law}_driver.py ;;
    esac
    cargo build --quiet --locked --bin jade-facet
    set -- python3 -B "$script" "$target/jade-facet" "$law"
    ;;
  settlement|balances|transform|confirmation|suggestions|layout|allocation)
    case "$law" in
      settlement) driver=driver ;;
      transform) driver=query_driver ;;
      *) driver=${law}_driver ;;
    esac
    cargo build --quiet --locked --example "$driver"
    set -- "$target/examples/$driver"
    ;;
  *) echo "unknown specification: $law (run ./scripts/conform.sh all)" >&2; exit 2 ;;
esac
if [ -n "${TENKEI_BASE:-}" ] && [ -f "$TENKEI_BASE/$law.json" ]; then
  set -- --coverage-base "$TENKEI_BASE/$law.json" -- "$@"
else
  set -- -- "$@"
fi
exec "${TENKEI:-tenkei}" conform "facet.$law" --trace "specs/${law}Test.itf.json" --timeout-ms "${TENKEI_TIMEOUT_MS:-120000}" "$@"
