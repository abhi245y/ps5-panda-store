#!/bin/bash
# From the laptop: build on build-server (through its shared job gate) and fetch the two payloads.
# push.sh: the memory test, into build/. push.sh calls: the lookups test, into build-calls/.
set -euo pipefail
cd "$(dirname "$0")/.."
far=/srv/ps5-pandamart
ssh build-server "mkdir -p $far/ingame $far/std-test"
rsync -a --exclude target --exclude build ingame std-test loader build-server:$far/
out=ingame/build${1:+-$1}
ssh build-server "job-gate PandaMart bash -c 'cd $far/ingame && ./build.sh $(cat ingame/src/*.rs ingame/loader/* loader/common.h ingame/image.ld ingame/shim.c ingame/build.sh std-test/src/checks.rs std-test/shim.c | sha256sum | cut -c1-8) ${1:-}'"
rm -rf "$out" && mkdir "$out"
scp -q build-server:$far/ingame/target/{selftest,ingame}.elf "$out/"
