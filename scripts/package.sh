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
# ---- lc0 (Maia) and its pinned sources ----
LC0_TAG=v0.32.1
LC0_COMMIT=fd71a2d921b689c5f479d3227c3806c8e272d9c5
LC0_URL=https://github.com/LeelaChessZero/lc0.git
LCZERO_COMMON_COMMIT=b326b154221a6eb91977bdccf11d6f89e8547875
# The meson wrap sources lc0's eigen backend needs, pinned by sha256 (the zlib download is
# plain http, as in lc0's own zlib.wrap; the pin is what makes that acceptable).
EIGEN_FILE=eigen-3.4.0.tar.bz2
EIGEN_SHA256=b4c198460eba6f28d34894e3a5710998818515104d6e74e5cc331ce31e46e626
EIGEN_URL=https://gitlab.com/libeigen/eigen/-/archive/3.4.0/eigen-3.4.0.tar.bz2
EIGEN_PATCH_FILE=eigen_3.4.0-2_patch.zip
EIGEN_PATCH_SHA256=cb764fd9fec02d94aaa2ec673d473793c0d05da4f4154c142f76ef923ea68178
EIGEN_PATCH_URL=https://wrapdb.mesonbuild.com/v2/eigen_3.4.0-2/get_patch
ABSEIL_FILE=abseil-cpp-20240722.0.tar.gz
ABSEIL_SHA256=f50e5ac311a81382da7fa75b97310e4b9006474f9560ac46f54a9967f07d4ae3
ABSEIL_URL=https://github.com/abseil/abseil-cpp/releases/download/20240722.0/abseil-cpp-20240722.0.tar.gz
ZLIB_FILE=zlib-1.2.11.tar.gz
ZLIB_SHA256=c3e5e9fdd5004dcb542feda5ee4f0ff0744628baf8ed2dd5d66f8ca1197cb1a1
ZLIB_URL=http://zlib.net/fossils/zlib-1.2.11.tar.gz
ZLIB_PATCH_FILE=zlib-1.2.11-4-wrap.zip
ZLIB_PATCH_SHA256=f733976fbfc59e0bcde01aa9469a24eeb16faf0a4280b17e9eaa60a301d75657
ZLIB_PATCH_URL=https://wrapdb.mesonbuild.com/v1/projects/zlib/1.2.11/4/get_zip
# ---- the five shipped Maia weights (CSSLab/maia-chess, release v1.0) ----
MAIA_RELEASE_TAG=v1.0
MAIA_URL=https://github.com/CSSLab/maia-chess/releases/download/$MAIA_RELEASE_TAG
MAIA_1100_SHA256=e1cf1cd0c96b8a4fa6a275f4b9fd54ed1ffebf9fe44641b9fceded310e9619c4
MAIA_1300_SHA256=36195f87bf4761834baa0bf87472b18509a7261a9d7d6f1a8443261369a733f2
MAIA_1500_SHA256=35ab6f20421d59e1df3b17c5a5016947af4c6761368ef84044a9a9c7619a9a00
MAIA_1700_SHA256=d277eacd792d340a30abb464dc65127254e65cac57abca17facc469889b96478
MAIA_1900_SHA256=e2f565f42d7cd9f122557e6dc4eb84e5bbaedceda1d404dc485d3611c7c97a12
MAIA_LEVELS="1100 1300 1500 1700 1900"
# ---- per CPU: the Rust target, the cross compiler, Stockfish's ARCH ----
arch=${1:-}
case "$arch" in
    armv7)   TABLET=armv7-unknown-linux-gnueabihf; CROSS_CXX=arm-linux-gnueabihf-g++; CROSS_CC=arm-linux-gnueabihf-gcc
             CROSS_STRIP=arm-linux-gnueabihf-strip; SF_ARCH=armv7; LC0_CPU_FAMILY=arm; LC0_CPU=armv7
             TARGET_TEXT="32-bit ARM (ARMv7, hard float)" ;;
    aarch64) TABLET=aarch64-unknown-linux-gnu; CROSS_CXX=aarch64-linux-gnu-g++; CROSS_CC=aarch64-linux-gnu-gcc
             CROSS_STRIP=aarch64-linux-gnu-strip; SF_ARCH=armv8; LC0_CPU_FAMILY=aarch64; LC0_CPU=aarch64
             TARGET_TEXT="64-bit ARM (AArch64, ARMv8 baseline with NEON, no dotprod)" ;;
    *) echo "usage: scripts/package.sh armv7|aarch64" >&2; exit 2 ;;
esac
# -static: the engine does not depend on the tablet's libc or libstdc++ (the sandbox's toolchain
# is newer than the tablet's, see docs/packaging.md).
SF_BUILD_ARGS="ARCH=$SF_ARCH CXX=$CROSS_CXX EXTRALDFLAGS=-static"
# lc0 is built with meson, statically, for the baseline of the CPU (no -march=native).
LC0_BUILD_ARGS="-Dnative_arch=false -Ddefault_library=static -Db_pie=false -Db_lto=false -Dc_link_args=-static -Dcpp_link_args=-static --buildtype=release"

cache=$root/build/cache
src=$cache/stockfish-src
out=$root/dist/$arch/paperchess
mkdir -p "$cache"

die() { echo "make package: $*" >&2; exit 1; }

command -v git >/dev/null || die "git is needed to fetch Stockfish"
command -v rcc >/dev/null || die "rcc (Qt 6, $QT_BIN or /usr/lib/qt6/libexec) is needed"
command -v "$CROSS_CXX" >/dev/null || die "$CROSS_CXX is needed to build Stockfish for the tablet"
command -v meson >/dev/null || die "meson is needed to build lc0 for the tablet"
command -v ninja >/dev/null || die "ninja is needed to build lc0 for the tablet"
command -v python3 >/dev/null || die "python3 is needed to build lc0 for the tablet"

# ---- fetch a pinned file into the cache: download once, verify the sha256 every run ----
fetch_pinned() { # url dest sha256 label
    if [ ! -f "$2" ]; then
        echo "== fetching $4 from $1"
        curl -sSfL --max-time 900 -o "$2.part" "$1" \
            || { rm -f "$2.part"; die "cannot download $4: $1"; }
        mv "$2.part" "$2"
    fi
    [ "$(sha256sum "$2" | cut -d' ' -f1)" = "$3" ] \
        || { rm -f "$2"; die "$4 does not have the pinned sha256 $3; deleted, run again"; }
}

# ---- lc0 v0.32.1 with the pinned lczero-common submodule ----
lc0src=$cache/lc0-src
if [ ! -d "$lc0src/.git" ]; then
    echo "== fetching lc0 $LC0_TAG from $LC0_URL"
    rm -rf "$lc0src"
    git clone -q --depth 1 --branch "$LC0_TAG" --recurse-submodules --shallow-submodules "$LC0_URL" "$lc0src" \
        || die "cannot download the lc0 source: git clone --branch $LC0_TAG $LC0_URL (is github.com reachable?)"
fi
[ "$(git -C "$lc0src" rev-parse HEAD)" = "$LC0_COMMIT" ] \
    || die "the lc0 source in $lc0src is not commit $LC0_COMMIT (delete $lc0src to fetch it again)"
[ "$(git -C "$lc0src" submodule status | awk '{print $1}' | tr -d '+' | tr -d 'U')" = "$LCZERO_COMMON_COMMIT" ] \
    || die "the lczero-common submodule of $lc0src is not commit $LCZERO_COMMON_COMMIT"

# ---- the wrap sources, pinned, where meson finds them (no download at build time) ----
wraps=$cache/wraps
mkdir -p "$wraps"
fetch_pinned "$EIGEN_URL" "$wraps/$EIGEN_FILE" "$EIGEN_SHA256" "the eigen source"
fetch_pinned "$EIGEN_PATCH_URL" "$wraps/$EIGEN_PATCH_FILE" "$EIGEN_PATCH_SHA256" "the eigen wrap patch"
fetch_pinned "$ABSEIL_URL" "$wraps/$ABSEIL_FILE" "$ABSEIL_SHA256" "the abseil source"
fetch_pinned "$ZLIB_URL" "$wraps/$ZLIB_FILE" "$ZLIB_SHA256" "the zlib source"
fetch_pinned "$ZLIB_PATCH_URL" "$wraps/$ZLIB_PATCH_FILE" "$ZLIB_PATCH_SHA256" "the zlib wrap patch"
for f in "$EIGEN_FILE" "$EIGEN_PATCH_FILE" "$ABSEIL_FILE" "$ZLIB_FILE" "$ZLIB_PATCH_FILE"; do
    cp "$wraps/$f" "$lc0src/subprojects/$f"
done
# The abseil wrap carries its meson.build in packagefiles; put it over the extracted source.
rm -rf "$lc0src/subprojects/abseil-cpp-20240722.0"
tar -xzf "$wraps/$ABSEIL_FILE" -C "$lc0src/subprojects/"
cp -r "$lc0src/subprojects/packagefiles/abseil-cpp-20240722.0/." "$lc0src/subprojects/abseil-cpp-20240722.0/"

# ---- the five shipped Maia weights, pinned ----
for l in $MAIA_LEVELS; do
    eval "sha=\$MAIA_${l}_SHA256"
    fetch_pinned "$MAIA_URL/maia-$l.pb.gz" "$cache/maia-$l.pb.gz" "$sha" "the Maia weight maia-$l.pb.gz"
done
# Exactly the pinned downloads are in the cache: five weights, five wrap files.
[ "$(ls "$cache"/maia-*.pb.gz 2>/dev/null | wc -l)" -eq 5 ] || die "the cache holds other than the five pinned weights"
[ "$(ls "$wraps" | wc -l)" -eq 5 ] || die "the wraps cache holds other than the five pinned files"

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

# ---- build lc0 statically for the tablet (eigen backend, cached by the commit and the pins) ----
lc0=$cache/lc0-$arch
lc0_stamp="$LC0_COMMIT $LCZERO_COMMON_COMMIT $EIGEN_SHA256 $EIGEN_PATCH_SHA256 $ABSEIL_SHA256 $ZLIB_SHA256 $ZLIB_PATCH_SHA256 $LC0_BUILD_ARGS"
if [ ! -x "$lc0" ] || [ "$(cat "$lc0.stamp" 2>/dev/null)" != "$lc0_stamp" ]; then
    echo "== building lc0 ($LC0_BUILD_ARGS)"
    cross=$cache/lc0-cross-$arch.ini
    cat > "$cross" <<EOF
[host_machine]
system = 'linux'
cpu_family = '$LC0_CPU_FAMILY'
cpu = '$LC0_CPU'
endian = 'little'

[binaries]
c = '$CROSS_CC'
cpp = '$CROSS_CXX'
ar = '${CROSS_CC%-gcc}-ar'
strip = '$CROSS_STRIP'
pkg-config = 'pkg-config'
EOF
    # An empty pkg-config dir: no host library may leak into the cross build; the wraps provide
    # eigen, abseil and zlib.
    empty_pc=$cache/empty-pkgconfig
    mkdir -p "$empty_pc"
    rm -rf "$cache/lc0-build-$arch"
    PKG_CONFIG_LIBDIR="$empty_pc" PKG_CONFIG_SYSROOT_DIR="$empty_pc" \
        meson setup "$cache/lc0-build-$arch" "$lc0src" --cross-file "$cross" $LC0_BUILD_ARGS \
        || die "the lc0 meson setup failed"
    ninja -C "$cache/lc0-build-$arch" || die "the lc0 build failed"
    cp "$cache/lc0-build-$arch/lc0" "$lc0"
    "$CROSS_STRIP" "$lc0" || die "stripping lc0 failed"
    printf '%s' "$lc0_stamp" > "$lc0.stamp"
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
mkdir -p "$out/backend" "$out/stockfish" "$out/lc0" "$out/weights" "$out/puzzles"
cp package/manifest.json package/icon.png "$out/"
cp "$build/resources.rcc" "$out/resources.rcc"
cp backend/entry "$out/backend/entry"
cp "$backend_bin" "$out/backend/paperchess"
cp "$engine" "$out/stockfish/stockfish"
cp "$src/Copying.txt" "$out/stockfish/Copying.txt"
cp "$lc0" "$out/lc0/lc0"
cp "$lc0src/Copying.txt" "$out/lc0/Copying.txt"
for l in $MAIA_LEVELS; do
    cp "$cache/maia-$l.pb.gz" "$out/weights/maia-$l.pb.gz"
done
# The bundled puzzles: the same bytes for both CPUs.
[ -s puzzles/bundled.tsv ] || die "puzzles/bundled.tsv is missing or empty"
[ -s puzzles/SOURCE ] || die "puzzles/SOURCE is missing or empty"
cp puzzles/bundled.tsv puzzles/SOURCE "$out/puzzles/"
puzzles_date=$(sed -n 's/^Downloaded: *//p' puzzles/SOURCE)
[ -n "$puzzles_date" ] || die "puzzles/SOURCE has no Downloaded: line"
chmod 755 "$out/backend/entry" "$out/backend/paperchess" "$out/stockfish/stockfish" "$out/lc0/lc0"
chmod 644 "$out/manifest.json" "$out/icon.png" "$out/resources.rcc" "$out/stockfish/Copying.txt" "$out/lc0/Copying.txt" "$out/puzzles/bundled.tsv" "$out/puzzles/SOURCE"
chmod 644 "$out/weights"/maia-*.pb.gz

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

cat > "$out/lc0/SOURCE" <<EOF
lc0 in this package
===================

lc0                 the Leela Chess Zero engine, a GPL-3.0-or-later program (Copying.txt, next
                    to this file), built unmodified from the source below with the eigen backend.

Version             tag $LC0_TAG, commit $LC0_COMMIT
Source              $LC0_URL
                    (git clone --branch $LC0_TAG --recurse-submodules $LC0_URL; the commit above
                    is the tag's)
Submodule           libs/lczero-common, commit $LCZERO_COMMON_COMMIT
Wrap sources        $EIGEN_FILE (sha256 $EIGEN_SHA256), $ABSEIL_FILE (sha256 $ABSEIL_SHA256),
                    $ZLIB_FILE (sha256 $ZLIB_SHA256, from http://zlib.net, pinned like the
                    Stockfish net), with their wrap patches from wrapdb.mesonbuild.com
Build command       meson setup build lc0-src --cross-file <cross file> $LC0_BUILD_ARGS && ninja -C build
Compiler            $cxx_version
Target              $TARGET_TEXT, statically linked

The corresponding source of this exact binary is public: the commits and archives above, at the
addresses above.

lc0 is copyright the LCZero authors (see AUTHORS in the source). This package does not change it.
EOF
chmod 644 "$out/lc0/SOURCE"

cat > "$out/weights/SOURCE" <<EOF
The Maia weights in this package
==================================

weights/maia-1100.pb.gz   sha256 $MAIA_1100_SHA256
weights/maia-1300.pb.gz   sha256 $MAIA_1300_SHA256
weights/maia-1500.pb.gz   sha256 $MAIA_1500_SHA256
weights/maia-1700.pb.gz   sha256 $MAIA_1700_SHA256
weights/maia-1900.pb.gz   sha256 $MAIA_1900_SHA256

The Maia-1 networks of the CSSLab/maia-chess project, release $MAIA_RELEASE_TAG, GPL-3.0:
$MAIA_URL
(one file per level, maia-<level>.pb.gz; the five levels 1100, 1300, 1500, 1700 and 1900 are the
shipped ones). Played by lc0 (lc0/SOURCE) with WeightsFile set to the file of the level.
EOF
chmod 644 "$out/weights/SOURCE"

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

The engines in stockfish/ and lc0/ and the weights in weights/ have their own SOURCE files.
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
ls -l "$out/stockfish/stockfish" "$out/lc0/lc0" "$out/backend/paperchess" "$out/weights"/maia-*.pb.gz
