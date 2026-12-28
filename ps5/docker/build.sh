#!/bin/sh
# Inside the container: the mod's library for the PS5, then the payloads into ps5/mod/target.
# Usage: build.sh BUILD-NAME [cargo options, such as --features split]. ps5/docker/remote.sh calls it.
set -eu
export RUSTC_BOOTSTRAP=1 RUST_LIBC_UNSTABLE_FREEBSD_VERSION=11 CARGO_TARGET_DIR=/target PANDA_ENV=/dev/null
export RUSTFLAGS="-Ztls-model=emulated -Crelocation-model=pic -Ctarget-cpu=x86-64"
name=$1; shift
case "$*" in *testing*) name=$name-testing ;; esac # seen in the log and in the start message; payload/build.sh looks at it
cd /src/pengvin
if ! cargo rustc --locked --release --crate-type staticlib -p phonemod-ps5 --target x86_64-unknown-freebsd -Zbuild-std=std,panic_unwind "$@" > /target/build.log 2>&1; then
    grep -E "^error" -A12 /target/build.log; exit 1
fi
tail -1 /target/build.log
lib=/target/x86_64-unknown-freebsd/release/libphonemod.a
case "$*" in # the mod in the payload with a helper in the game, or all of it in the game
*split*) cd /src/ps5/payload && sh build.sh $lib "$name"; mkdir -p ../mod/target; cp target/*.elf ../mod/target/ ;;
*) cd /src/ps5/mod && sh build.sh $lib "$name" ;;
esac
