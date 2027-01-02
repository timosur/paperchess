#!/bin/sh
# `scripts/package.sh <armv7|aarch64>` (`make package` runs both): build the AppLoad folder
# dist/<arch>/paperchess/ (multi-device, design decision 2).
# Downloads happen only here, once, into the gitignored build/cache/; `make check` never gets here.
set -eu
cd "$(dirname "$0")/.."
root=$(pwd)
QT_BIN=${QT_BIN:-/usr/lib/qt6/bin}
PATH="$QT_BIN:/usr/lib/qt6/libexec:$PATH"

# ---- what is downloaded, pinned ----
SF_TAG=sf_19
SF_COMMIT=edb0d9db6731067ec50ce619ff372b463bc4dd5d
SF_URL=https://github.com/official-stockfish/Stockfish.git
NET_NAME=nn-1a298aa575a0.nnue
NET_SHA256=1a298aa575a085434d29027978dc36867fe9c5bcea9376654b7a8eba1e52dfc2
NET_URL=https://media.githubusercontent.com/media/official-stockfish/networks/master/$NET_NAME
# ---- per CPU: the Rust target, the cross compiler, Stockfish's ARCH ----
arch=${1:-}
case "$arch" in
    armv7)   TABLET=armv7-unknown-linux-gnueabihf; CROSS_CXX=arm-linux-gnueabihf-g++; SF_ARCH=armv7
             TARGET_TEXT="32-bit ARM (ARMv7, hard float)" ;;
    aarch64) TABLET=aarch64-unknown-linux-gnu; CROSS_CXX=aarch64-linux-gnu-g++; SF_ARCH=armv8
             TARGET_TEXT="64-bit ARM (AArch64, ARMv8 baseline with NEON, no dotprod)" ;;
    *) echo "usage: scripts/package.sh armv7|aarch64" >&2; exit 2 ;;
esac
# -static: the engine does not depend on the tablet's libc or libstdc++ (the sandbox's toolchain
# is newer than the tablet's, see docs/packaging.md).
SF_BUILD_ARGS="ARCH=$SF_ARCH CXX=$CROSS_CXX EXTRALDFLAGS=-static"

cache=$root/build/cache
src=$cache/stockfish-src
out=$root/dist/$arch/paperchess
mkdir -p "$cache"

die() { echo "make package: $*" >&2; exit 1; }

command -v git >/dev/null || die "git is needed to fetch Stockfish"
command -v rcc >/dev/null || die "rcc (Qt 6, $QT_BIN or /usr/lib/qt6/libexec) is needed"
command -v "$CROSS_CXX" >/dev/null || die "$CROSS_CXX is needed to build Stockfish for the tablet"

# ---- Stockfish sources: the tag, checked against the pinned commit ----
if [ ! -d "$src/.git" ]; then
    echo "== fetching Stockfish $SF_TAG from $SF_URL"
    rm -rf "$src"
    git clone -q --depth 1 --branch "$SF_TAG" "$SF_URL" "$src" \
        || die "cannot download the Stockfish source: git clone --branch $SF_TAG $SF_URL (is github.com reachable?)"
fi
[ "$(git -C "$src" rev-parse HEAD)" = "$SF_COMMIT" ] \
    || die "the Stockfish source in $src is not commit $SF_COMMIT (delete $src to fetch it again)"
[ -z "$(git -C "$src" status --porcelain --untracked-files=no)" ] || die "the Stockfish source in $src is modified"

# ---- the network, checked against its sha256 (its name is the start of the hash) ----
net=$cache/$NET_NAME
if [ ! -f "$net" ]; then
    echo "== fetching the network $NET_NAME"
    curl -sSfL --max-time 900 -o "$net.part" "$NET_URL" \
        || { rm -f "$net.part"; die "cannot download the Stockfish network: $NET_URL"; }
    mv "$net.part" "$net"
fi
[ "$(sha256sum "$net" | cut -d' ' -f1)" = "$NET_SHA256" ] \
    || { rm -f "$net"; die "the network $NET_NAME does not have the pinned sha256 $NET_SHA256; deleted, run again"; }

# ---- one network only: a source that names a second one (a small net, say) needs a new pin ----
nets=$(scripts/one-net.sh "$src/src")
[ "$nets" = "$NET_NAME" ] \
    || die "the Stockfish source defines networks other than $NET_NAME (found: $(echo $nets)); pin and fetch each one in scripts/package.sh"

# ---- build Stockfish for the tablet (cached by the build command and the commit) ----
engine=$cache/stockfish-$arch
stamp="$SF_COMMIT $NET_SHA256 $SF_BUILD_ARGS"
if [ ! -x "$engine" ] || [ "$(cat "$engine.stamp" 2>/dev/null)" != "$stamp" ]; then
    echo "== building Stockfish ($SF_BUILD_ARGS)"
    cp "$net" "$src/src/$NET_NAME"
    # shellcheck disable=SC2086
    (cd "$src/src" && make clean >/dev/null && make -j"$(nproc)" build $SF_BUILD_ARGS) \
        || die "the Stockfish build failed"
    cp "$src/src/stockfish" "$engine"
    printf '%s' "$stamp" > "$engine.stamp"
fi

# ---- the backend for the tablet: statically linked, like the engine ----
# crt-static only here, in a target directory of its own: `make check` builds the same crate
# dynamically and must not be rebuilt each time the other one is.
echo "== building the backend ($TABLET, release, static)"
(cd backend && RUSTFLAGS="-C target-feature=+crt-static" CARGO_TARGET_DIR="$root/build/target-package" \
    cargo build --release --target "$TABLET")
backend_bin=build/target-package/$TABLET/release/paperchess

# ---- the compiled QML: only the app's own files ----
build=$root/build
mkdir -p "$build"
scripts/make-qrc.sh "$build" > "$build/resources.qrc"
rcc --binary -o "$build/resources.rcc" "$build/resources.qrc"

# ---- the folder ----
rm -rf "$out"
mkdir -p "$out/backend" "$out/stockfish" "$out/puzzles"
cp package/manifest.json package/icon.png "$out/"
cp "$build/resources.rcc" "$out/resources.rcc"
cp backend/entry "$out/backend/entry"
cp "$backend_bin" "$out/backend/paperchess"
cp "$engine" "$out/stockfish/stockfish"
cp "$src/Copying.txt" "$out/stockfish/Copying.txt"
# The bundled puzzles: the same bytes for both CPUs.
[ -s puzzles/bundled.tsv ] || die "puzzles/bundled.tsv is missing or empty"
[ -s puzzles/SOURCE ] || die "puzzles/SOURCE is missing or empty"
cp puzzles/bundled.tsv puzzles/SOURCE "$out/puzzles/"
puzzles_date=$(sed -n 's/^Downloaded: *//p' puzzles/SOURCE)
[ -n "$puzzles_date" ] || die "puzzles/SOURCE has no Downloaded: line"
chmod 755 "$out/backend/entry" "$out/backend/paperchess" "$out/stockfish/stockfish"
chmod 644 "$out/manifest.json" "$out/icon.png" "$out/resources.rcc" "$out/stockfish/Copying.txt" "$out/puzzles/bundled.tsv" "$out/puzzles/SOURCE"

cxx_version=$($CROSS_CXX --version | head -1)
cat > "$out/stockfish/SOURCE" <<EOF
Stockfish in this package
=========================

stockfish          the Stockfish chess engine, a GPL-3.0 program (Copying.txt, next to this file),
                   built unmodified from the source below.

Version            tag $SF_TAG, commit $SF_COMMIT
Source             $SF_URL
                   (git clone --branch $SF_TAG $SF_URL; the commit above is the tag's)
Network (NNUE)     $NET_NAME, embedded in the binary; sha256 $NET_SHA256
                   from https://github.com/official-stockfish/networks (the file is named after
                   the start of its sha256)
Build command      cd Stockfish/src && make build $SF_BUILD_ARGS
Compiler           $cxx_version
Target             $TARGET_TEXT, statically linked

The corresponding source of this exact binary is public: the commit above, together with the
network named above, at the addresses above.

Stockfish is copyright the Stockfish developers (see AUTHORS in the source). This package does
not change it.
EOF
chmod 644 "$out/stockfish/SOURCE"

# ---- the licence and the source of Paperchess itself, and the third-party notices ----
cp LICENSE "$out/LICENSE"
commit=$(git rev-parse HEAD 2>/dev/null || echo unknown)
[ -z "$(git status --porcelain --untracked-files=no 2>/dev/null)" ] || commit="$commit-dirty"
REPO_URL=${PAPERCHESS_REPO_URL:?set by the Makefile (PAPERCHESS_REPO_URL); run make package}
cat > "$out/SOURCE" <<EOF
Paperchess
==========

This folder was built from the Paperchess source (GPL-3.0, see LICENSE):

Repository   $REPO_URL
Commit       $commit
Built with   make package (scripts/package.sh $arch)
Backend      RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target $TABLET
             (in backend/, with $(rustc -V))

The engine in stockfish/ has its own SOURCE file.
EOF

pkgv() { dpkg-query -W -f='${Version}' "$1" 2>/dev/null || echo unknown; }
{
cat <<'EOF'
# Third-party software in this folder

Both binaries (`backend/paperchess` and `stockfish/stockfish`) are statically linked with the
libraries below, which come from the cross toolchain that built them (Debian
`gcc-14-arm-linux-gnueabihf` for the `armv7` folder, `gcc-14-aarch64-linux-gnu` for the `aarch64`
folder; this file is the same in both). The corresponding source is the source of the Debian packages of
the same versions (`apt-get source <source package>=<version>`, or <https://sources.debian.org>).

| Library | Licence | Version (Debian binary package): `armv7`; `aarch64` | Source package |
|---|---|---|---|
EOF
printf '| GNU C Library (glibc) | LGPL-2.1-or-later | %s (libc6-dev-armhf-cross); %s (libc6-dev-arm64-cross) | glibc |\n' "$(pkgv libc6-dev-armhf-cross)" "$(pkgv libc6-dev-arm64-cross)"
printf '| GNU C++ library (libstdc++) | GPL-3.0-or-later with the GCC Runtime Library Exception | %s (libstdc++-14-dev-armhf-cross); %s (libstdc++-14-dev-arm64-cross) | gcc-14 |\n' "$(pkgv libstdc++-14-dev-armhf-cross)" "$(pkgv libstdc++-14-dev-arm64-cross)"
printf '| GCC support library (libgcc) | GPL-3.0-or-later with the GCC Runtime Library Exception | %s (libgcc-14-dev-armhf-cross); %s (libgcc-14-dev-arm64-cross) | gcc-14 |\n' "$(pkgv libgcc-14-dev-armhf-cross)" "$(pkgv libgcc-14-dev-arm64-cross)"
cat <<'EOF'

glibc is under the GNU Lesser General Public License 2.1 or later (the full text is `licenses/LGPL-2.1.txt`, glibc's copyright notice `licenses/glibc-copyright.txt`): you may relink the program
with another version of the library; the object files and the build commands are reproducible from
the sources named in `stockfish/SOURCE` and `SOURCE`. The Runtime Library Exception lets
programs be linked with libstdc++ and libgcc under their own licence.

The backend (`backend/paperchess`) is also linked with the Rust standard library (MIT or
Apache-2.0) and with the Rust crates below (from `backend/Cargo.lock`, at the commit named in
`SOURCE`). Each crate's licence files are in `licenses/rust-crates.txt`; where several crates share a
text it is printed once. `shakmaty` is GPL-3.0-or-later like Paperchess itself (`LICENSE`).

The TLS code is `rustls` with the `ring` crypto crate (licence `Apache-2.0 AND ISC`: new code under
ISC, code from BoringSSL under Apache-2.0 or ISC, and a copy of `once_cell` under MIT or Apache-2.0;
the `LICENSE` files of `ring` 0.17.14 hold no OpenSSL or SSLeay licence text) and the root
certificates of `webpki-roots` (the Mozilla CA list, CDLA-Permissive-2.0).

| Rust crate | Version | Licence |
|---|---|---|
EOF
scripts/crate-licenses.sh "$TABLET" table
cat <<'EOF'

Stockfish (GPL-3.0) is described in `stockfish/SOURCE`; its licence is `stockfish/Copying.txt`.

## Chess pieces

The pictures of the pieces in `resources.rcc` are the `cburnett` set by Colin M.L. Burnett,
licensed GPL-2.0-or-later and used here under GPL-3.0 (`LICENSE`). They were rendered to PNG from
the SVG files in `public/piece/cburnett/` of <https://github.com/lichess-org/lila> at commit
`63d3e5025b18497003f2590959d7f00e48ebbd89`; those files are in `assets/pieces/` of the repository
named in `SOURCE`.
Both sizes of the pictures (the board pieces at 140 px and the captured pieces of the player bars at
36 px) come from those files. The same pictures are drawn as vector paths (`backend/src/export/pieces.rs`, converted from those
SVG files, and a test compares them) in the PDFs the app exports, under the same licence.

## Icons

The button icons, the avatars and `icon.png` are from Tabler Icons v3.65.0
(<https://github.com/tabler/tabler-icons>, npm package `@tabler/icons` 3.65.0,
<https://registry.npmjs.org/@tabler/icons/-/icons-3.65.0.tgz>), licensed MIT (see
`assets/icons/LICENSE` in the repository): Copyright (c) 2020-2026 Paweł Kuna. Only the used SVG
files are kept in `assets/icons/` of the repository named in `SOURCE`, and
`scripts/make-icons.sh` renders them to the PNGs the app ships.

## Opening catalogue

The names, ECO codes and move lines of the opening catalogue (`backend/data/openings.json`, inside
`backend/paperchess`) were taken, for the chosen entries only, from the Lichess opening dataset
`lichess-org/chess-openings` (<https://github.com/lichess-org/chess-openings>) at commit
`468fab651fdf9d85683f1536b60a90c069b45c32`. The dataset is released under CC0 1.0 Universal (public
domain dedication), which is compatible with the GPL-3.0. The texts on the ideas of the openings
were written for this project and are GPL-3.0-or-later like the app.
EOF
# The puzzles (the date comes from puzzles/SOURCE, so it is not in the quoted text above).
printf '\n## Puzzles\n\nThe bundled puzzles in `puzzles/bundled.tsv` are a selection from the Lichess puzzle database,\n<https://database.lichess.org/#puzzles>, downloaded on %s and released under CC0 (a public\ndomain dedication). `puzzles/SOURCE` says how the selection was made.\n' "$puzzles_date"
} > "$out/THIRD_PARTY.md"

# The LGPL-2.1 text and glibc's copyright notice, from the toolchain that linked it in.
mkdir -p "$out/licenses"
lgpl=/usr/share/common-licenses/LGPL-2.1
glibc_doc=/usr/share/doc/libc6-dev-armhf-cross/copyright
[ -r "$lgpl" ] || die "no $lgpl (package base-files)"
[ -r "$glibc_doc" ] || die "no $glibc_doc (package libc6-dev-armhf-cross)"
cp "$lgpl" "$out/licenses/LGPL-2.1.txt"
cp "$glibc_doc" "$out/licenses/glibc-copyright.txt"
scripts/crate-licenses.sh "$TABLET" texts > "$out/licenses/rust-crates.txt"
chmod 644 "$out/licenses/LGPL-2.1.txt" "$out/licenses/glibc-copyright.txt" "$out/licenses/rust-crates.txt"

chmod 644 "$out/LICENSE" "$out/SOURCE" "$out/THIRD_PARTY.md"

echo "== testing the package"
scripts/package-test.sh "$out" "$arch"
echo "== the package is in $out"
du -sh "$out"
ls -l "$out/stockfish/stockfish" "$out/backend/paperchess"
