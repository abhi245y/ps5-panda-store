#!/bin/sh
# On arlp-server: links libphonemod.a for the PS5 into the flat image the loader places.
# Usage: link.sh LIBRARY ENTRY [OUT folder]. See ../ingame/build.sh for the why of each step.
set -eu
. "${PANDA_ENV:-/mnt/cloud1/ps5-pandamart/env.sh}"
here=$(cd "$(dirname "$0")" && pwd); rust=$1; entry=$2; out=${3:-$here/target}; lib=$PS5_PAYLOAD_SDK/target/lib
mkdir -p "$out"; cd "$out"
llvm-nm --undefined-only "$rust" 2>/dev/null | awk '$2 ~ /@FBSD/ {n=$2; sub(/@.*/, "", n); print $2, n}' | sort -u > rename
echo "clock_nanosleep pandamart_clock_nanosleep" >> rename
echo "pthread_setspecific pandamart_setspecific" >> rename
llvm-objcopy --redefine-syms=rename "$rust" mod.a
"$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -fPIC -c "$here/../std-test/shim.c" -o shim.o
"$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -fPIC -Wall -Werror -c "$here/shim.c" -o shim2.o
llvm-ar x "$lib/libc.a" emutls.o
llvm-objcopy --redefine-sym=pthread_setspecific=pandamart_setspecific emutls.o
if llvm-nm --undefined-only mod.a emutls.o "$lib/libunwind.a" 2>/dev/null | grep -w pthread_setspecific; then echo "^ must go through shim.c"; exit 1; fi
echo "{ global: $entry; CONTROL; libkernel_ret; local: *; };" > exports
ld.lld -shared --no-dependent-libraries -Bsymbolic --gc-sections --eh-frame-hdr --hash-style=sysv -z norelro -T "$here/image.ld" \
    --version-script=exports --unresolved-symbols=ignore-all -e "$entry" -Map=image.map -o image.elf shim.o shim2.o emutls.o mod.a "$lib/libunwind.a"
llvm-strip --strip-debug image.elf
llvm-size -A image.elf | awk '$2 > 20000 || /Total/'
for l in libkernel libSceLibcInternal; do llvm-nm -D --defined-only "$lib/$l.so" | cut -d' ' -f3; done | sort -u > have
llvm-nm -D --undefined-only image.elf | sed 's/^ *[Uw] //' | sort -u > need
echo "imports: $(wc -l < need)"
if comm -23 need have | grep .; then echo "^ the PS5 does not have these"; exit 1; fi
