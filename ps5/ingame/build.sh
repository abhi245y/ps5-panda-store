#!/bin/sh
# Run on arlp-server, in this folder. See ../std-test/build.sh for the std settings.
set -eu
. "${PANDA_ENV:-/mnt/cloud1/ps5-pandamart/env.sh}"
export RUSTC_BOOTSTRAP=1 RUST_LIBC_UNSTABLE_FREEBSD_VERSION=11
export RUSTFLAGS="-Ztls-model=emulated -Crelocation-model=pic -Ctarget-cpu=x86-64"
fs=$(rustc --print sysroot)/lib/rustlib/src/rust/library/std/src/sys/fs/unix.rs
grep -q 'd_fileno as u64,' "$fs" # std-test/build.sh puts this in
lib=$PS5_PAYLOAD_SDK/target/lib
mkdir -p target
rm -f target/*.elf target/*.a target/*.o
cargo build -j2 --release --target x86_64-unknown-freebsd -Zbuild-std=std,panic_unwind ${2:+--features $2} > target/cargo.log 2>&1 || { tail -40 target/cargo.log; exit 1; }
rust=target/x86_64-unknown-freebsd/release/libingame.a
llvm-nm --undefined-only "$rust" 2>/dev/null | awk '$2 ~ /@FBSD/ {n=$2; sub(/@.*/, "", n); print $2, n}' | sort -u > target/rename
echo "clock_nanosleep pandamart_clock_nanosleep" >> target/rename
echo "pthread_setspecific pandamart_setspecific" >> target/rename # see shim.c
llvm-objcopy --redefine-syms=target/rename "$rust" target/ingame.a
"$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -fPIC -c ../std-test/shim.c -o target/shim.o
"$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -fPIC -Wall -Werror -c shim.c -o target/shim2.o
# Only this member of the SDK's libc: the rest is to come from the game's own modules.
(cd target && llvm-ar x "$lib/libc.a" emutls.o)
llvm-objcopy --redefine-sym=pthread_setspecific=pandamart_setspecific target/emutls.o
if llvm-nm --undefined-only target/ingame.a target/emutls.o "$lib/libunwind.a" 2>/dev/null | grep -w pthread_setspecific; then echo "^ must go through shim.c"; exit 1; fi
echo '{ global: script_hook; CONTROL; libkernel_ret; local: *; };' > target/exports
ld.lld -shared --no-dependent-libraries -Bsymbolic --gc-sections --eh-frame-hdr --hash-style=sysv -z norelro -T image.ld \
    --version-script=target/exports --unresolved-symbols=ignore-all -e script_hook -Map=target/image.map \
    -o target/image.elf target/shim.o target/shim2.o target/emutls.o target/ingame.a "$lib/libunwind.a"
llvm-strip --strip-debug target/image.elf
llvm-nm -D --defined-only target/image.elf | awk '{print "#define IMAGE_" $3 " 0x" $1 "ull"}' > target/image_symbols.h
for l in libkernel libSceLibcInternal; do llvm-nm -D --defined-only "$lib/$l.so" | cut -d' ' -f3; done | sort -u > target/have
llvm-nm -D --undefined-only target/image.elf | sed 's/^ *[Uw] //' | sort -u > target/need
if comm -23 target/need target/have | grep .; then echo "^ the PS5 does not have these"; exit 1; fi
build=${1:-dev}
"$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -Wall -Wextra -Werror -Iloader -Itarget -DSELFTEST -o target/selftest.elf loader/main.c
"$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -Wall -Wextra -Werror -Iloader -Itarget -DBUILD="\"$build\"" -o target/ingame.elf loader/main.c
echo "imports: $(wc -l < target/need)"; ls -l target/*.elf; sha256sum target/selftest.elf target/ingame.elf
