#!/usr/bin/env bash
# Package the programs of .github/release/programs and the scripts of .github/release/scripts (with the polkit agent's user unit,
# the keyring prompter's D-Bus services and the lock's PAM services) into alpheus-VERSION-x86_64-linux.tar.gz
# and write SHA256SUMS next to it. The tarball is reproducible: sorted entries,
# numeric root owner, mtime from SOURCE_DATE_EPOCH (default: the HEAD commit
# time, else 0) and no gzip timestamp. The binaries are already stripped by the
# release profile, so they are not stripped again.
# Usage: package.sh VERSION BIN_DIR OUT_DIR   (run from the repository root)
set -euo pipefail
version=${1:?usage: package.sh VERSION BIN_DIR OUT_DIR}
bindir=${2:?usage: package.sh VERSION BIN_DIR OUT_DIR}
out=${3:?usage: package.sh VERSION BIN_DIR OUT_DIR}
name=alpheus-$version-x86_64-linux
epoch=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct 2>/dev/null || echo 0)}

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$name" "$out"
chmod 755 "$stage/$name"
while read -r b; do
  install -m755 "$bindir/$b" "$stage/$name/$b"
done < .github/release/programs
# The scripts of .github/release/scripts (paths from the repository root), beside the programs.
while read -r s; do
  install -m755 "$s" "$stage/$name/$(basename "$s")"
done < .github/release/scripts
# The agent's unit, for /usr/bin as the packages do; a tarball user adjusts ExecStart to where the binary goes.
sed 's|@bindir@|/usr/bin|' crates/guard/alpheus-polkit/alpheus-polkit.service > "$stage/$name/alpheus-polkit.service"
chmod 644 "$stage/$name/alpheus-polkit.service"
for svc in crates/guard/alpheus-keyring-prompt/*.service.in; do
  sed 's|@bindir@|/usr/bin|' "$svc" > "$stage/$name/$(basename "$svc" .in)"
  chmod 644 "$stage/$name/$(basename "$svc" .in)"
done
mkdir -p "$stage/$name/pam"
install -m644 crates/guard/alpheus-lock/pam/alpheus-lock.debian crates/guard/alpheus-lock/pam/alpheus-lock.redhat "$stage/$name/pam/"
install -m644 LICENSE NOTICE README.md "$stage/$name/"
install -m644 .github/release/INSTALL "$stage/$name/INSTALL"

tar -C "$stage" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" \
  -cf - "$name" | gzip -n > "$out/$name.tar.gz"
(cd "$out" && sha256sum "$name.tar.gz" > SHA256SUMS)
