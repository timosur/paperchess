#!/bin/sh
# `make probe`: build the M0 probe (backend/examples/lichess_probe.rs) for the tablet, the way
# `make package` builds the backend: armv7, release, crt-static, the cross toolchain, no other
# environment. The result is build/probe/lichess_probe (gitignored, not part of the package).
set -eu
cd "$(dirname "$0")/.."
root=$(pwd)
TABLET=armv7-unknown-linux-gnueabihf
# The same target directory as `make package`: the dependencies are built once for both.
(cd backend && RUSTFLAGS="-C target-feature=+crt-static" CARGO_TARGET_DIR="$root/build/target-package" \
    cargo build --release --target "$TABLET" --example lichess_probe)
mkdir -p build/probe
cp "build/target-package/$TABLET/release/examples/lichess_probe" build/probe/lichess_probe
chmod 755 build/probe/lichess_probe
# Only a static ARM executable runs on the tablet whatever its libc is: check the ELF header.
readelf -h build/probe/lichess_probe | grep -E "Class|Machine"
if ! readelf -h build/probe/lichess_probe | grep -q "ELF32" \
    || ! readelf -h build/probe/lichess_probe | grep -q "ARM" \
    || readelf -lW build/probe/lichess_probe | grep -q "INTERP\|DYNAMIC"; then
    echo "make probe: build/probe/lichess_probe is not a static 32-bit ARM ELF" >&2
    exit 1
fi
echo "static 32-bit ARM ELF: ok"
ls -l build/probe/lichess_probe
