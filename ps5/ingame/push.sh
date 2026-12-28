#!/bin/bash
# From the laptop: build on arlp-server (through its shared job gate) and fetch the two payloads.
# push.sh: the memory test, into build/. push.sh calls: the lookups test, into build-calls/.
set -euo pipefail
cd "$(dirname "$0")/.."
far=/mnt/cloud1/ps5-pandamart
ssh arlp-server "mkdir -p $far/ingame $far/std-test"
rsync -a --exclude target --exclude build ingame std-test loader arlp-server:$far/
out=ingame/build${1:+-$1}
ssh arlp-server "/mnt/cloud1/claude/bin/arlp-job PandaMart bash -c 'cd $far/ingame && ./build.sh $(cat ingame/src/*.rs ingame/loader/* loader/common.h ingame/image.ld ingame/shim.c ingame/build.sh std-test/src/checks.rs std-test/shim.c | sha256sum | cut -c1-8) ${1:-}'"
rm -rf "$out" && mkdir "$out"
scp -q arlp-server:$far/ingame/target/{selftest,ingame}.elf "$out/"
