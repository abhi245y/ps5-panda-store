#!/bin/sh
# Inside the container: the mod's library for the PS5, then the payloads.
# docker run --rm -v SOURCE:/src -v SDK:/sdk:ro -v TARGET:/target ps5-panda-store-build sh /src/ps5/docker/build.sh
set -eu
export RUSTC_BOOTSTRAP=1 RUST_LIBC_UNSTABLE_FREEBSD_VERSION=11 CARGO_TARGET_DIR=/target
export RUSTFLAGS="-Ztls-model=emulated -Crelocation-model=pic -Ctarget-cpu=x86-64"
cd /src/pengvin
cargo rustc --locked --release --crate-type staticlib -p phonemod-ps5 --target x86_64-unknown-freebsd -Zbuild-std=std,panic_unwind
