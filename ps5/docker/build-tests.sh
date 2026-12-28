#!/bin/sh
# Inside the container, for tests.sh.
set -eu
t=x86_64-unknown-linux-musl
mkdir -p /target/stub /target/out
clang --target=$t -c /src/ps5/docker/winstub.c -o /target/stub/stub.o
for l in kernel32 user32; do rm -f /target/stub/lib$l.a; llvm-ar rcs /target/stub/lib$l.a /target/stub/stub.o; done
export CARGO_TARGET_DIR=/target RUSTFLAGS="-Clinker=rust-lld -Clinker-flavor=ld.lld -Clink-self-contained=yes -Clink-arg=--allow-multiple-definition -L native=/target/stub"
# No cache for the next build: it grew to 8 GB on a server with little room.
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=line-tables-only
cd /src/pengvin
build() { "$@" --target $t -p phonemod-ps5 --features fakegame,split > /target/tests.log 2>&1 || { grep -E "^error" -A12 /target/tests.log | head -80; exit 1; }; tail -1 /target/tests.log; }
build cargo build --locked --bin fakesplit
cp /target/$t/debug/fakesplit /target/out/
if [ "${1:-}" != quick ]; then
    build cargo test --locked --no-run --lib
    cp "$(sed -n 's/.*Executable.*(\(.*\))$/\1/p' /target/tests.log | tail -1)" /target/out/unit
    # The menu's own crate, which the mod only links.
    cargo test --target $t --locked --no-run --lib -p phonemod-hle > /target/lists.log 2>&1 || { grep -E "^error" -A12 /target/lists.log | head -80; exit 1; }
    cp "$(sed -n 's/.*Executable.*(\(.*\))$/\1/p' /target/lists.log | tail -1)" /target/out/lists
fi
for f in unit lists fakesplit; do [ ! -e /target/out/$f ] || llvm-strip --strip-debug /target/out/$f; done
