#!/bin/sh
# Run on arlp-server, in this folder. Uses the system Rust and the PS5 SDK.
set -eu
. /mnt/cloud1/ps5-homestead/env.sh
mkdir -p build
/usr/bin/rustc --edition 2021 --crate-type staticlib -C opt-level=2 -C panic=abort -C relocation-model=pic \
    -C target-cpu=x86-64 test.rs -o build/libtest.a
"$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -Wl,--gc-sections -o build/rust-test.elf build/libtest.a
sha256sum build/rust-test.elf
