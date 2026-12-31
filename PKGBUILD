# Build the checked-out sources with makepkg -si.
_repo_dir="${startdir:-$PWD}"
source "$_repo_dir/packaging/arch/PKGBUILD.in"

pkgver=$(awk -F '"' '/^version = "/ { print $2; exit }' "$_repo_dir/Cargo.toml")
source=()
sha256sums=()
_source_dir="$_repo_dir"

# The default makepkg build directory would overlap the Rust src/ directory.
if [[ -z ${BUILDDIR:-} || $BUILDDIR -ef $_repo_dir ]]; then
    BUILDDIR="$_repo_dir/target/makepkg"
fi
