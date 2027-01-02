#!/bin/sh
# After the PS5 build of the mod's library with --features split: the helper's image, then the payload around both.
# Usage: build.sh LIBRARY BUILD-NAME [seconds in the game]. ../docker/build.sh sets the Rust flags.
set -eu
. "${PANDA_ENV:-/dev/null}"
here=$(cd "$(dirname "$0")" && pwd); rust=$1; name=$2; lib=$PS5_PAYLOAD_SDK/target/lib
for f in channel drawlist gym pad; do [ "$rust" -nt "$here/../split/$f.rs" ] || { echo "the library is older than split/$f.rs"; exit 1; }; done
sdk() { "$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -Wall -Wextra -Werror "$@"; }
cd "$here/../helper"
CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$here/target-cargo}/helper; export CARGO_TARGET_DIR
cargo build -j2 --release --target x86_64-unknown-freebsd -Zbuild-std=core
cd "$here"; rm -rf target; mkdir target; cd target
llvm-ar x "$CARGO_TARGET_DIR/x86_64-unknown-freebsd/release/libhelper.a"
sdk -fPIC -ffunction-sections -c ../../mod/shim.c -o shim.o
# pandamart_setspecific is not used here: the loader wants that import, to find its way through libkernel.
echo '{ global: script_hook; screen_hook; pad_hook; gym_pin_hook; gym_there_hook; gym_get_hook; GYM_GO; CONTROL; libkernel_ret; pandamart_setspecific; local: *; };' > exports
ld.lld -shared --no-dependent-libraries -Bsymbolic --gc-sections --hash-style=sysv -z norelro -T ../../mod/image.ld \
    --version-script=exports --unresolved-symbols=ignore-all -e script_hook -u screen_hook -u pad_hook -u gym_pin_hook -u gym_there_hook -u gym_get_hook -Map=image.map -o image.elf shim.o ./*.rcgu.o
llvm-strip --strip-debug image.elf
llvm-nm -D --defined-only image.elf | awk '{print "#define IMAGE_" $3 " 0x" $1 "ull"}' > image_symbols.h
for l in libkernel libSceLibcInternal; do llvm-nm -D --defined-only "$lib/$l.so" | cut -d' ' -f3; done | sort -u > have
llvm-nm -D --undefined-only image.elf | sed 's/^ *[Uw] //' | sort -u > need
# A tool that failed leaves these empty.
grep -q pthread_setspecific need
grep -q '^mmap$' need
grep -q '^mmap$' have
[ "$(grep -c IMAGE_ image_symbols.h)" = 10 ]
echo "helper: $(wc -c < image.elf) bytes, imports: $(tr '\n' ' ' < need)"
comm -23 need have > missing
if [ -s missing ]; then cat missing; echo "^ the PS5 does not have these"; exit 1; fi
{ echo '#define NATIVES \'; awk -F'\t' 'NR > 1 && $4 != "" {print $4, $2}' ../../data/ps5-natives.tsv | sort | awk '{print "NATIVE(" $1 ", \"" $2 "\") \\"}'; echo; } > natives.h
[ "$(grep -c "^NATIVE(" natives.h)" -gt 400 ]
# The mod as an ordinary program: PS5 libraries export plain names, stat@FBSD_1.0 becomes stat.
llvm-nm --undefined-only "$rust" 2>/dev/null | awk '$2 ~ /@FBSD/ {n=$2; sub(/@.*/, "", n); print $2, n}' | sort -u > rename
echo "clock_nanosleep pandamart_clock_nanosleep" >> rename
llvm-objcopy --redefine-syms=rename "$rust" mod.a
cd ..
sdk -c ../mod/shim-std.c -o target/std.o
program() { out=$1; shift; sdk -Wl,--gc-sections -Wl,--eh-frame-hdr -I../helper -Itarget -DBUILD="\"$name\"" "$@" -o "target/$out" main.c target/std.o target/mod.a "$lib/libunwind.a" -lSceUserService; }
program ps5-panda-store-selftest.elf -DSELFTEST -DSECONDS=12
program ps5-panda-store.elf -DSECONDS="${3:-60}"
llvm-strip --strip-debug target/*store*.elf
# Nothing of our tests in what players get, and all of it in a build for tests: else these words prove nothing.
for word in LARP_TEST_MOVE LARP_TEST_KEYS LARP_TEST_REFUSE LARP_TEST_CAR "shop scout:" "test move:" "TEST PRICES"; do
    found=no; ! grep -aqF "$word" target/ps5-panda-store.elf || found=yes
    case "$name,$found" in *-testing,yes) ;; *-testing,no) echo "a build for tests without \"$word\""; exit 1 ;;
    *,yes) echo "STOP: \"$word\" of our tests is in the player's build"; exit 1 ;; esac
done
ls -l target/*.elf; sha256sum target/ps5-panda-store-selftest.elf target/ps5-panda-store.elf
