#!/bin/sh
set -eu
cd "$(dirname "$0")"
PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
export PATH
if [ -x ./jade-facet ]; then
  if [ -x ./tools/z3 ]; then
    export PATH="$PWD/tools:$PATH"
  fi
  exec ./jade-facet studio --open
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/.facet-build}"
cargo build --locked --bin jade-facet
exec "$CARGO_TARGET_DIR/debug/jade-facet" studio --open
