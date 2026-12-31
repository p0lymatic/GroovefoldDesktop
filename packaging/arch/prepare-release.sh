#!/usr/bin/env bash
# Run from the repository root with a package version and staging directory.
set -euo pipefail

version=${1:?missing package version}
output=${2:?missing staging directory}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
name="groovefold-$version"

mkdir -p "$output"
archive="$output/$name.tar.gz"
git archive --format=tar --prefix="$name/" HEAD | gzip -n > "$archive"
read -r checksum _ < <(sha256sum "$archive")
sed -e "s/@VERSION@/$version/g" -e "s/@SHA256@/$checksum/g" \
    packaging/arch/PKGBUILD.in > "$output/PKGBUILD"
