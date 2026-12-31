# Build the checked-out sources with makepkg -si.
source "$startdir/packaging/arch/PKGBUILD.in"

pkgver=$(awk -F '"' '/^version = "/ { print $2; exit }' "$startdir/Cargo.toml")
source=()
sha256sums=()
_source_dir=$startdir

# The default makepkg build directory would overlap the Rust src/ directory.
if [[ $BUILDDIR -ef $startdir ]]; then
    BUILDDIR="$startdir/target/makepkg"
fi
