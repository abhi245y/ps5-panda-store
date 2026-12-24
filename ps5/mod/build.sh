#!/bin/sh
# On arlp-server, in this folder, after the PS5 build of the library: links the image and makes the two payloads.
# Usage: build.sh LIBRARY BUILD-NAME [seconds in the game]
set -eu
. "${PANDA_ENV:-/mnt/cloud1/ps5-pandamart/env.sh}"
cd "$(dirname "$0")"
rm -rf target && mkdir target
./link.sh "$1" script_hook
llvm-nm -D --defined-only target/image.elf | awk '{print "#define IMAGE_" $3 " 0x" $1 "ull"}' > target/image_symbols.h
{ echo '#define NATIVES \'; awk -F'\t' 'NR > 1 && $4 != "" {print $4, $2}' ../data/ps5-natives.tsv | sort | awk '{print "NATIVE(" $1 ", \"" $2 "\") \\"}'; echo; } > target/natives.h
cc() { "$PS5_PAYLOAD_SDK/bin/prospero-clang" -O2 -Wall -Wextra -Werror -Iloader -Itarget -DBUILD="\"$build\"" "$@" loader/main.c; }
build=$2
cc -DSELFTEST -DSECONDS=12 -o target/ps5-panda-store-selftest.elf
cc -DSECONDS="${3:-60}" -o target/ps5-panda-store.elf
ls -l target/*.elf; sha256sum target/ps5-panda-store-selftest.elf target/ps5-panda-store.elf
