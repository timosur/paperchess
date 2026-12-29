#!/bin/sh
# `make probe`: build the M0 probe (backend/examples/lichess_probe.rs) for both tablet CPUs, the way
# `make package` builds the backend: release, crt-static, the cross toolchain, no other
# environment. The results are build/probe/armv7/lichess_probe (reMarkable 1 and 2) and
# build/probe/aarch64/lichess_probe (Paper Pro, Paper Pro Move, Paper Pure); gitignored, not packaged.
set -eu
cd "$(dirname "$0")/.."
root=$(pwd)

probe_for() {
    cpu=$1 target=$2 machine=$3
    # The same target directory as `make package`: the dependencies are built once for both.
    (cd backend && RUSTFLAGS="-C target-feature=+crt-static" CARGO_TARGET_DIR="$root/build/target-package" \
        cargo build --release --target "$target" --example lichess_probe)
    mkdir -p "build/probe/$cpu"
    cp "build/target-package/$target/release/examples/lichess_probe" "build/probe/$cpu/lichess_probe"
    chmod 755 "build/probe/$cpu/lichess_probe"
    # Only a static executable of the right CPU runs whatever the tablet's libc is.
    bin=build/probe/$cpu/lichess_probe
    if ! readelf -h "$bin" | grep -q "Machine:.*$machine" \
        || readelf -lW "$bin" | grep -q "INTERP\|DYNAMIC"; then
        echo "make probe: $bin is not a static $machine ELF" >&2
        exit 1
    fi
    echo "$bin: static $machine ELF, $(wc -c < "$bin") bytes"
}

probe_for armv7 armv7-unknown-linux-gnueabihf ARM
probe_for aarch64 aarch64-unknown-linux-gnu AArch64
