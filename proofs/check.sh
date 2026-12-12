#!/bin/sh
set -eu

proof_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
lean_bin=${LEAN_BIN:-lean}

cd "$proof_dir"
if ! "$lean_bin" -DwarningAsError=true --run Checkout.lean > "$work/checkout.csv"; then
    cat "$work/checkout.csv" >&2
    exit 1
fi
cd ..
WASO_LEAN_CASES="$work/checkout.csv" cargo test --offline --lib domain::lean_tests::lean_cases_match_rust -- --ignored --exact
