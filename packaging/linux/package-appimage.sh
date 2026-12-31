#!/usr/bin/env bash
set -euo pipefail

version=${1:?missing package version}
output=${2:?missing output directory}
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
appdir="$work/Groovefold.AppDir"
id=io.github.p0lymatic.Groovefold

fetch_tool() {
    local file=$1 url=$2 checksum=$3
    curl --fail --silent --show-error --location --retry 3 "$url" -o "$file"
    printf '%s  %s\n' "$checksum" "$file" | sha256sum --check
    chmod +x "$file"
}

fetch_tool "$work/linuxdeploy" \
    https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage \
    c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
fetch_tool "$work/appimagetool" \
    https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0

mkdir -p "$output"
make install-files PREFIX=/usr DESTDIR="$appdir"
install -Dm644 LICENSE "$appdir/usr/share/doc/groovefold-desktop/LICENSE"
export APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
"$work/linuxdeploy" --appdir "$appdir" \
    --executable "$appdir/usr/bin/groovefold-desktop" \
    --desktop-file "$appdir/usr/share/applications/$id.desktop" \
    --icon-file "$appdir/usr/share/icons/hicolor/scalable/apps/$id.svg"
ARCH=x86_64 VERSION="$version" "$work/appimagetool" --no-appstream \
    "$appdir" "$output/Groovefold-$version-x86_64.AppImage"
