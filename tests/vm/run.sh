#!/usr/bin/env bash
# Run the session VM test of a host configuration against the revision of alpheus in this checkout.
# See tests/vm/README.md.
set -eu
set -o pipefail

usage() {
  cat <<'U'
usage: run.sh <host flake path> [--name <config>] [--alpheus <flake ref>] [--on <ssh host>]
              [--out <dir>] [--interactive]

  <host flake path>  a flake with nixosConfigurations (read, never written or copied here)
  --name <config>    the nixosConfiguration to test (default x230t)
  --alpheus <ref>    use this flake instead of the checkout (e.g. path:/tmp/copy)
  --on <ssh host>    build and run on that host: --eval-store auto --store ssh-ng://<host>
  --out <dir>        keep the screenshots and reports here (default: a fresh mktemp -d)
  --interactive      build the interactive VM instead of running the test
U
}

die() { echo "run.sh: $*" >&2; exit 2; }

host=
name=x230t
alpheus=
on=
out=
interactive=0
while [ $# -gt 0 ]; do
  case $1 in
    -h|--help) usage; exit 0 ;;
    --name) [ $# -ge 2 ] || die "--name needs a value"; name=$2; shift 2 ;;
    --alpheus) [ $# -ge 2 ] || die "--alpheus needs a value"; alpheus=$2; shift 2 ;;
    --on) [ $# -ge 2 ] || die "--on needs a value"; on=$2; shift 2 ;;
    --out) [ $# -ge 2 ] || die "--out needs a value"; out=$2; shift 2 ;;
    --interactive) interactive=1; shift ;;
    -*) usage >&2; die "unknown option $1" ;;
    *) [ -z "$host" ] || die "one host flake path only"; host=$1; shift ;;
  esac
done

if [ -z "$host" ]; then usage >&2; exit 2; fi
[ -e "$host/flake.nix" ] || die "no flake at $host"

here=$(cd "$(dirname "$0")" && pwd)
host=$(cd "$host" && pwd)
[ -n "$out" ] || out=$(mktemp -d)
mkdir -p "$out"

if [ "$interactive" = 1 ]; then
  attr="legacyPackages.x86_64-linux.interactiveFor.$name"
else
  attr="legacyPackages.x86_64-linux.sessionFor.$name"
fi

args=(build "$here#$attr" --no-write-lock-file -L --print-out-paths --no-link
  --override-input host "path:$host")
[ -z "$alpheus" ] || args+=(--override-input alpheus "$alpheus")
[ -z "$on" ] || args+=(--eval-store auto --store "ssh-ng://$on")

# --print-out-paths goes to stdout, the build log to stderr.
result=$(nice -n 19 nix "${args[@]}" | tail -n 1)
[ -n "$result" ] || die "the build printed no output path"

if [ "$interactive" = 1 ]; then
  echo "interactive VM: $result"
  if [ -z "$on" ]; then
    echo "start it with: $result/bin/run-*-vm"
  else
    echo "built on $on: run it there, or copy it with nix copy --from ssh-ng://$on"
  fi
  exit 0
fi

# The test's screenshots and reports, copied out of the (possibly remote) store.
if [ -z "$on" ]; then
  cp -r "$result"/. "$out"/
else
  ssh "$on" tar -C "$result" -cf - . | tar -C "$out" -xf -
fi
chmod -R u+w "$out"
echo "screenshots and reports: $out"
if [ -f "$out/target-changes.txt" ]; then cat "$out/target-changes.txt"; fi
