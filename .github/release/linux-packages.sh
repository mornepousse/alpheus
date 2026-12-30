#!/usr/bin/env bash
# Build the .deb and the .rpm of a release from the release binaries, then
# rewrite SHA256SUMS over every file of OUT_DIR (tarball, .deb, .rpm).
# Usage: linux-packages.sh VERSION BIN_DIR OUT_DIR
#
# The packages install the programs of .github/release/programs and the scripts of .github/release/scripts in /usr/bin, the
# lock's PAM service in /etc/pam.d (a conffile: the Debian or the Red Hat flavour,
# crates/guard/alpheus-lock/pam), the polkit agent's user unit in /usr/lib/systemd/user
# (installed, never enabled: no maintainer script), the keyring prompter's D-Bus
# services as examples only (installed, they would take gcr's prompts from every
# user) and the license and readme in /usr/share/doc/alpheus. They require only the
# libraries the binaries link (glibc, libgcc_s, libdbus, libxkbcommon, libpam); they
# Recommend DejaVu Sans Mono, the fallback font, so a fresh system draws text (the
# Nerd Font of the icons is in no distribution's archive: docs/install.md says so);
# the tools of optional modules (upower for the battery, polkitd for the agent)
# are Suggests, so nothing is installed that a bar without those modules would not use. Run on Ubuntu with dpkg-deb and rpmbuild
# (package `rpm`).
set -euo pipefail
version=${1:?usage: linux-packages.sh VERSION BIN_DIR OUT_DIR}
bindir=${2:?usage: linux-packages.sh VERSION BIN_DIR OUT_DIR}
out=${3:?usage: linux-packages.sh VERSION BIN_DIR OUT_DIR}
epoch=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct 2>/dev/null || echo 0)}
export SOURCE_DATE_EPOCH=$epoch
mapfile -t bins < .github/release/programs
mapfile -t scripts < .github/release/scripts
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
for s in "${scripts[@]}"; do install -Dm755 "$s" "$root/usr/bin/$(basename "$s")"; done
sed 's|@bindir@|/usr/bin|' crates/guard/alpheus-polkit/alpheus-polkit.service > "$stage/alpheus-polkit.service"
install -Dm644 "$stage/alpheus-polkit.service" "$root/usr/lib/systemd/user/alpheus-polkit.service"
for svc in crates/guard/alpheus-keyring-prompt/*.service.in; do
  name=$(basename "$svc" .in)
  sed 's|@bindir@|/usr/bin|' "$svc" > "$stage/$name"
  install -Dm644 "$stage/$name" "$root/usr/share/alpheus/examples/$name"
done
install -Dm644 README.md "$root/usr/share/doc/alpheus/README.md"
install -Dm644 NOTICE "$root/usr/share/doc/alpheus/NOTICE"
install -Dm644 LICENSE "$root/usr/share/doc/alpheus/copyright"
find "$root" -exec touch -h -d "@$epoch" {} +

# .deb
deb=$stage/deb
cp -a "$root" "$deb"
install -Dm644 crates/guard/alpheus-lock/pam/alpheus-lock.debian "$deb/etc/pam.d/alpheus-lock"
touch -h -d "@$epoch" "$deb/etc" "$deb/etc/pam.d" "$deb/etc/pam.d/alpheus-lock"
mkdir -p "$deb/DEBIAN"
echo /etc/pam.d/alpheus-lock > "$deb/DEBIAN/conffiles"
cat > "$deb/DEBIAN/control" <<EOF
Package: alpheus
Version: $version
Architecture: amd64
Maintainer: $maintainer
Installed-Size: $(du -sk --apparent-size --exclude=DEBIAN "$deb" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libdbus-1-3, libxkbcommon0, libpam0g
Recommends: fonts-dejavu-core
Suggests: foot, pipewire-bin, wireplumber, network-manager, bluez, power-profiles-daemon, brightnessctl, upower, polkitd
Section: x11
Priority: optional
Homepage: $homepage
Description: $summary
 alpheus is a light Wayland desktop shell for layer-shell compositors:
 a bar daemon with a launcher, notifications, an on-screen display and
 quick settings, and a terminal control center.
EOF
touch -d "@$epoch" "$deb/DEBIAN" "$deb/DEBIAN/control" "$deb/DEBIAN/conffiles"
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/alpheus_${version}_amd64.deb"

# .rpm: Requires come from the binaries' sonames (rpmbuild's AutoReq).
top=$stage/rpm
rpmroot=$stage/rpmroot
cp -a "$root" "$rpmroot"
install -Dm644 crates/guard/alpheus-lock/pam/alpheus-lock.redhat "$rpmroot/etc/pam.d/alpheus-lock"
touch -h -d "@$epoch" "$rpmroot/etc" "$rpmroot/etc/pam.d" "$rpmroot/etc/pam.d/alpheus-lock"
mkdir -p "$top/SPECS"
cat > "$top/SPECS/alpheus.spec" <<EOF
Name: alpheus
Version: $version
Release: 1
Summary: $summary
License: MIT
URL: $homepage
BuildArch: x86_64
Recommends: dejavu-sans-mono-fonts
Suggests: foot
Suggests: pipewire-utils
Suggests: wireplumber
Suggests: NetworkManager
Suggests: bluez
Suggests: power-profiles-daemon
Suggests: brightnessctl
Suggests: upower
Suggests: polkit
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
alpheus is a light Wayland desktop shell for layer-shell compositors: a bar
daemon with a launcher, notifications, an on-screen display and quick
settings, and a terminal control center.

%install
cp -a $rpmroot/. %{buildroot}/

%files
%license /usr/share/doc/alpheus/copyright
%doc /usr/share/doc/alpheus/README.md
%doc /usr/share/doc/alpheus/NOTICE
/usr/share/alpheus/examples
%config(noreplace) /etc/pam.d/alpheus-lock
$(printf '/usr/bin/%s\n' "${bins[@]}")
$(printf '/usr/bin/%s\n' "${scripts[@]##*/}")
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
