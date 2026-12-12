#!/bin/sh
set -eu

proof_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
cd "$proof_dir"

toolchain=$(cat lean-toolchain)
version=${toolchain##*:}
cache_root=${XDG_CACHE_HOME:-"$HOME/.cache"}
cached_lean="$cache_root/grocery-order-domain/$version/bin/lean"
elan_lean="${ELAN_HOME:-"$HOME/.elan"}/bin/lean"

# Pass an explicit executable, or use the pinned toolchain already on this computer.
if [ -n "${LEAN_BIN:-}" ]; then
    lean_bin=$LEAN_BIN
elif [ -x "$cached_lean" ]; then
    lean_bin=$cached_lean
elif [ -x "$elan_lean" ]; then
    lean_bin=$elan_lean
else
    lean_bin=lean
fi

if ! command -v "$lean_bin" >/dev/null 2>&1; then
    printf '%s\n' "Lean ($toolchain) was not found. Install it with elan or set LEAN_BIN to its executable." >&2
    exit 127
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if ! "$lean_bin" -DwarningAsError=true --run Checkout.lean > "$work/checkout.csv"; then
    cat "$work/checkout.csv" >&2
    exit 1
fi
cd ..
WASO_LEAN_CASES="$work/checkout.csv" cargo test --offline --lib domain::lean_tests::lean_cases_match_rust -- --ignored --exact
