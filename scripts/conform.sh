#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --example driver
"${TENKEI:-tenkei}" conform facet.settlement --trace specs/settlementTest.itf.json -- "${CARGO_TARGET_DIR:-target}/debug/examples/driver"
