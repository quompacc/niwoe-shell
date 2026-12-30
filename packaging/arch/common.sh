# packaging/arch/common.sh: what all PKGBUILDs share. Sourced by them.
#
# The source is the tree build.sh unpacked from a commit (NIWOE_SRC), not a
# download, so a package always is one commit. The version is the one of the
# workspace. Programs share one target folder; the environment is build.sh's.
# shellcheck shell=bash disable=SC2034,SC2154 # PKGBUILD variables
: "${NIWOE_SRC:?run packaging/arch/build.sh}"

pkgver=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$NIWOE_SRC/Cargo.toml")
pkgrel=${NIWOE_PKGREL:-1}
arch=(x86_64)
url=https://github.com/quompacc/niwoe-shell
license=(GPL-3.0-or-later)
# No LTO flags for the C code of crates: rustc's linker cannot read them.
options=(!lto !debug)
_v=$pkgver-$pkgrel
_bin=${CARGO_TARGET_DIR:-}/release

# _cargo CRATE...: the programs and the licences of what is built into them.
_cargo() {
	local crate args=()
	for crate; do args+=(-p "$crate"); done
	cargo auditable build --release --frozen "${args[@]}"
	sh "$NIWOE_SRC/packaging/licenses.sh" "$srcdir/THIRD-PARTY.txt" "$@"
}

# _put MODE FOLDER FILE...: files of the source tree into the package.
_put() {
	local mode=$1 dir=$2
	shift 2
	install -Dm"$mode" -t "$pkgdir/$dir" "$@"
}

# _put_licenses: ours, and those of the crates.
_put_licenses() {
	_put 644 "usr/share/licenses/$pkgname" "$NIWOE_SRC/LICENSE" "$srcdir/THIRD-PARTY.txt"
}
