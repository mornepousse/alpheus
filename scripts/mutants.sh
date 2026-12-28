#!/usr/bin/env bash
# Mutation testing of a branch's changed lines: every mutant cargo-mutants makes in the lines the
# branch changed against BASE must be caught by a test. A mutant that survives is a line no test
# protects: a test to write, or a line to delete.
#
# Heavy: run it on the build machine, never on the owner's machine.
#   scripts/mutants.sh <base-ref> <crate>...     e.g. scripts/mutants.sh main alpheus-common alpheus-center
# The report is in mutants.out/ (missed.txt lists the survivors).
set -euo pipefail

if [ $# -lt 2 ]; then
  echo "usage: scripts/mutants.sh <base-ref> <crate>..." >&2
  exit 2
fi
base=$1
shift

diff=$(mktemp)
trap 'rm -f "$diff"' EXIT
git diff "$base"...HEAD -- 'crates/*/src/*' > "$diff"
if [ ! -s "$diff" ]; then
  echo "no source line changed against $base" >&2
  exit 0
fi

packages=()
for crate in "$@"; do
  packages+=(--package "$crate")
done

exec nice -n 19 nix shell nixpkgs#cargo-mutants --command \
  nix develop --command cargo mutants --in-diff "$diff" "${packages[@]}" \
  --jobs 4 --timeout-multiplier 3 --no-shuffle
