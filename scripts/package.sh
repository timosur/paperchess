#!/bin/sh
# `make package`: build the AppLoad folder dist/paperchess/ (design decision 3, tasks 9.2-9.4).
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
CROSS_CXX=arm-linux-gnueabihf-g++
# -static: the engine does not depend on the tablet's libc or libstdc++ (the sandbox's toolchain
# is newer than the tablet's, see docs/packaging.md).
SF_BUILD_ARGS="ARCH=armv7 CXX=$CROSS_CXX EXTRALDFLAGS=-static"
TABLET=armv7-unknown-linux-gnueabihf

cache=$root/build/cache
src=$cache/stockfish-src
out=$root/dist/paperchess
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

# ---- build Stockfish for the tablet (cached by the build command and the commit) ----
engine=$cache/stockfish-armv7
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

# ---- the backend for the tablet ----
echo "== building the backend ($TABLET, release)"
(cd backend && cargo build --release --target "$TABLET")
backend_bin=backend/target/$TABLET/release/paperchess

# ---- the compiled QML: only the app's own files ----
build=$root/build
mkdir -p "$build"
scripts/make-qrc.sh "$build" > "$build/resources.qrc"
rcc --binary -o "$build/resources.rcc" "$build/resources.qrc"

# ---- the folder ----
rm -rf "$out"
mkdir -p "$out/backend" "$out/stockfish"
cp package/manifest.json package/icon.png "$out/"
cp "$build/resources.rcc" "$out/resources.rcc"
cp backend/entry "$out/backend/entry"
cp "$backend_bin" "$out/backend/paperchess"
cp "$engine" "$out/stockfish/stockfish"
cp "$src/Copying.txt" "$out/stockfish/Copying.txt"
chmod 755 "$out/backend/entry" "$out/backend/paperchess" "$out/stockfish/stockfish"
chmod 644 "$out/manifest.json" "$out/icon.png" "$out/resources.rcc" "$out/stockfish/Copying.txt"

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
Target             32-bit ARM (ARMv7, hard float), statically linked

The corresponding source of this exact binary is public: the commit above, together with the
network named above, at the addresses above.

Stockfish is copyright the Stockfish developers (see AUTHORS in the source). This package does
not change it.
EOF
chmod 644 "$out/stockfish/SOURCE"

echo "== testing the package"
scripts/package-test.sh "$out"
echo "== the package is in $out"
du -sh "$out"
ls -l "$out/stockfish/stockfish" "$out/backend/paperchess"
