#!/bin/sh
# On arlp-server, in this folder: the mod and the stand-in game in two processes (src/fakesplit.rs).
# Usage: test-split.sh [parts, comma list] [seconds]
set -eu
. /mnt/cloud1/ps5-pandamart/env.sh
unset LD_LIBRARY_PATH
export CARGO_TARGET_DIR=/mnt/cloud1/ps5-pandamart/target-fake RUSTFLAGS="-L native=/mnt/cloud1/ps5-pandamart/winstub"
export CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=line-tables-only
PS5_PARTS=${1:-} PS5_SECONDS=${2:-5} nice cargo run -j3 -p phonemod-ps5 --features fakegame,split --bin fakesplit
