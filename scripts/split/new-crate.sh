#!/usr/bin/env bash
# scripts/split/new-crate.sh <crate> <charter> [dep...]
#
# Builds the skeleton of a split crate (split-in-place §d.1): its Cargo.toml from the template
# below (workspace package keys, the workspace lints), a `lib.rs` whose first line is the charter,
# the root's `[workspace.dependencies]` row, and the daemon's dependency on it. A dep is a
# workspace dependency name (`alpheus-common`, `libc`, ...). The `alpheus-arch` table line and the
# `[workspace] members` line are a separate judge commit. Modules come with `move.sh`.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

crate=$1; charter=$2; shift 2
dir="crates/$crate"
test ! -e "$dir" || { echo "new-crate: $dir exists" >&2; exit 1; }

manifest() {
    printf '[package]\nname = "%s"\n' "$crate"
    printf 'version.workspace = true\nedition.workspace = true\nrust-version.workspace = true\nlicense.workspace = true\n'
    printf 'description = "%s"\n\n[dependencies]\n' "$charter"
    for d in "$@"; do printf '%s.workspace = true\n' "$d"; done
    printf '\n[lints]\nworkspace = true\n'
}

mkdir -p "$dir/src"
manifest "$@" > "$dir/Cargo.toml"
printf '//! %s\n' "$charter" > "$dir/src/lib.rs"

# The root's row, after the last `alpheus-*` path row of `[workspace.dependencies]`.
last=$(grep -n '^alpheus-[a-z-]* = { path = "crates/' Cargo.toml | tail -1 | cut -d: -f1)
sed -i "${last}a $crate = { path = \"$dir\" }" Cargo.toml
# The daemon names it: its code is what moves there.
sed -i "/^\[dependencies\]/a $crate.workspace = true" crates/alpheus-daemon/Cargo.toml
echo "new-crate: $dir"
