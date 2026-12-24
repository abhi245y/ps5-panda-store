#!/bin/bash
# From the laptop: build on build-server, run once on the PS5. Stops at the first failure.
set -euo pipefail
cd "$(dirname "$0")"
far=/srv/ps5-pandamart/std-test
rm -rf build && mkdir build
scp -qr Cargo.toml build.sh shim.c src build-server:$far/
ssh build-server "cd $far && ./build.sh"
scp -q build-server:$far/target/std-test.elf build/
python3 ../rust-test/send.py build/std-test.elf
