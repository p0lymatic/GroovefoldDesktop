#!/usr/bin/env bash
set -euo pipefail

version=${1:?missing package version}
output=${2:?missing output directory}
root=$(mktemp -d)
trap 'rm -r -- "$root"' EXIT

make install-files PREFIX=/usr DESTDIR="$root"
install -Dm644 LICENSE "$root/usr/share/doc/groovefold-desktop/copyright"
mkdir -p "$root/DEBIAN" "$output"
cat > "$root/DEBIAN/control" <<CONTROL
Package: groovefold-desktop
Version: $version
Section: sound
Priority: optional
Architecture: amd64
Maintainer: Groovefold <p0lymatic@users.noreply.github.com>
Homepage: https://github.com/p0lymatic/GroovefoldDesktop
Depends: libc6 (>= 2.39), libgcc-s1, libcurl4t64, libglib2.0-0t64, libmpv2, libxcb1, libxkbcommon-x11-0, libxkbcommon0, fontconfig, libvulkan1, ca-certificates
Recommends: xdg-desktop-portal
Description: Native music player for Navidrome and Groovefold
 Browse your collection and play music with a native Rust and GPUI client.
CONTROL

dpkg-deb --root-owner-group --build "$root" "$output/groovefold-desktop_${version}_amd64.deb"
