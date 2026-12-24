#!/bin/sh
# Run on arlp-server, in this folder. Rebuilds std with emulated thread-locals:
# neither elfldr nor a mod inside the game sets up a TLS segment for us.
set -eu
. /mnt/cloud1/ps5-pandamart/env.sh
export RUSTC_BOOTSTRAP=1
# The PS5 is FreeBSD 11 inside. Its struct stat and dirent differ from 12, which is the default.
export RUST_LIBC_UNSTABLE_FREEBSD_VERSION=11
export RUSTFLAGS="-Ztls-model=emulated -Crelocation-model=pic -Ctarget-cpu=x86-64"
# std itself needs one cast for that. This Rust copy is only ours.
fs=$(rustc --print sysroot)/lib/rustlib/src/rust/library/std/src/sys/fs/unix.rs
sed -i 's/d_ino: (\*entry_ptr)\.d_fileno,/d_ino: (*entry_ptr).d_fileno as u64,/' "$fs"
grep -q 'd_fileno as u64,' "$fs"
rm -f target/std-test.elf
cargo build --release --target x86_64-unknown-freebsd -Zbuild-std=std,panic_abort > target/cargo.log 2>&1 || { tail -30 target/cargo.log; exit 1; }
# PS5 libraries export plain names: stat@FBSD_1.0 becomes stat.
lib=target/x86_64-unknown-freebsd/release/libstd_test.a
llvm-nm --undefined-only "$lib" 2>/dev/null | awk '$2 ~ /@FBSD/ {n=$2; sub(/@.*/, "", n); print $2, n}' | sort -u > target/rename
echo "clock_nanosleep pandamart_clock_nanosleep" >> target/rename
llvm-objcopy --redefine-syms=target/rename "$lib" target/libstd_test.a
"$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -Wl,--gc-sections -Wl,-Map=target/map.txt -o target/std-test.elf \
    shim.c target/libstd_test.a
sha256sum target/std-test.elf
