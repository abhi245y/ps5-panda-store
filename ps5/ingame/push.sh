#!/bin/bash
# From the laptop: build on arlp-server and fetch the two payloads.
set -euo pipefail
cd "$(dirname "$0")/.."
far=/mnt/cloud1/ps5-pandamart
ssh arlp-server "mkdir -p $far/ingame $far/std-test"
rsync -a --exclude target --exclude build ingame std-test loader arlp-server:$far/
ssh arlp-server "cd $far/ingame && ./build.sh $(cat ingame/src/*.rs ingame/loader/* loader/common.h ingame/image.ld ingame/shim.c ingame/build.sh std-test/src/checks.rs std-test/shim.c | sha256sum | cut -c1-8)"
rm -rf ingame/build && mkdir ingame/build
scp -q arlp-server:$far/ingame/target/{selftest,ingame}.elf ingame/build/
