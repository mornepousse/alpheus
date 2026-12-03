#!/usr/bin/env bash
# Build the .deb and the .rpm of a release from the release binaries, then
# rewrite SHA256SUMS over every file of OUT_DIR (tarball, .deb, .rpm).
# Usage: linux-packages.sh VERSION BIN_DIR OUT_DIR
#
# The packages install the five programs in /usr/bin, the polkit agent's user unit
# in /usr/lib/systemd/user (installed, never enabled: no maintainer script) and the
# license and readme in /usr/share/doc/alpheus. They require only the libraries the
# binaries link (glibc, libgcc_s, libdbus, libxkbcommon); the tools of
# optional modules are Suggests, so nothing is installed that a bar without
# those modules would not use. Run on Ubuntu with dpkg-deb and rpmbuild (package `rpm`).
set -euo pipefail
version=${1:?usage: linux-packages.sh VERSION BIN_DIR OUT_DIR}
bindir=${2:?usage: linux-packages.sh VERSION BIN_DIR OUT_DIR}
out=${3:?usage: linux-packages.sh VERSION BIN_DIR OUT_DIR}
epoch=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct 2>/dev/null || echo 0)}
export SOURCE_DATE_EPOCH=$epoch
bins=(alpheus alpheus-demon alpheus-launch alpheus-polkit alpheus-polkit-prompt)
summary="Light Wayland desktop shell: bar, launcher, notifications, control center"
homepage=https://github.com/mornepousse/alpheus
maintainer="Mae PUGIN <48982737+mornepousse@users.noreply.github.com>"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$out"

# The highest glibc symbol version the binaries use: the .deb's libc6 floor.
glibc=$(for b in "${bins[@]}"; do objdump -T "$bindir/$b"; done |
  grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -1)
test -n "$glibc"

# One tree for both formats.
root=$stage/root
for b in "${bins[@]}"; do install -Dm755 "$bindir/$b" "$root/usr/bin/$b"; done
sed 's|@bindir@|/usr/bin|' crates/alpheus-polkit/alpheus-polkit.service > "$stage/alpheus-polkit.service"
install -Dm644 "$stage/alpheus-polkit.service" "$root/usr/lib/systemd/user/alpheus-polkit.service"
install -Dm644 README.md "$root/usr/share/doc/alpheus/README.md"
install -Dm644 NOTICE "$root/usr/share/doc/alpheus/NOTICE"
install -Dm644 LICENSE "$root/usr/share/doc/alpheus/copyright"
find "$root" -exec touch -h -d "@$epoch" {} +

# .deb
deb=$stage/deb
cp -a "$root" "$deb"
mkdir -p "$deb/DEBIAN"
cat > "$deb/DEBIAN/control" <<EOF
Package: alpheus
Version: $version
Architecture: amd64
Maintainer: $maintainer
Installed-Size: $(du -sk --apparent-size "$root" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libdbus-1-3, libxkbcommon0
Suggests: foot, pipewire-bin, wireplumber, network-manager, bluez, power-profiles-daemon, brightnessctl
Section: x11
Priority: optional
Homepage: $homepage
Description: $summary
 alpheus is a light Wayland desktop shell for layer-shell compositors:
 a bar daemon with a launcher, notifications, an on-screen display and
 quick settings, and a terminal control center.
EOF
touch -d "@$epoch" "$deb/DEBIAN" "$deb/DEBIAN/control"
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/alpheus_${version}_amd64.deb"

# .rpm: Requires come from the binaries' sonames (rpmbuild's AutoReq).
top=$stage/rpm
mkdir -p "$top/SPECS"
cat > "$top/SPECS/alpheus.spec" <<EOF
Name: alpheus
Version: $version
Release: 1
Summary: $summary
License: MIT
URL: $homepage
BuildArch: x86_64
Suggests: foot
Suggests: pipewire-utils
Suggests: wireplumber
Suggests: NetworkManager
Suggests: bluez
Suggests: power-profiles-daemon
Suggests: brightnessctl
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
alpheus is a light Wayland desktop shell for layer-shell compositors: a bar
daemon with a launcher, notifications, an on-screen display and quick
settings, and a terminal control center.

%install
cp -a $root/. %{buildroot}/

%files
%license /usr/share/doc/alpheus/copyright
%doc /usr/share/doc/alpheus/README.md
%doc /usr/share/doc/alpheus/NOTICE
/usr/bin/alpheus
/usr/bin/alpheus-demon
/usr/bin/alpheus-launch
/usr/bin/alpheus-polkit
/usr/bin/alpheus-polkit-prompt
/usr/lib/systemd/user/alpheus-polkit.service
EOF
rpmbuild -bb --quiet \
  --define "_topdir $top" \
  --define "use_source_date_epoch_as_buildtime 1" \
  --define "clamp_mtime_to_source_date_epoch 1" \
  --define "build_mtime_policy clamp_to_source_date_epoch" \
  --define "_buildhost reproducible" \
  "$top/SPECS/alpheus.spec"
cp "$top/RPMS/x86_64/alpheus-$version-1.x86_64.rpm" "$out/"

(cd "$out" && sha256sum alpheus-*.tar.gz alpheus_*.deb alpheus-*.rpm > SHA256SUMS)
