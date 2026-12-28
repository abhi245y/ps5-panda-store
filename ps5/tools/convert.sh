#!/bin/bash
# After merging a new PandaMart version: opens its Linux parts to the PS5 and gives its native
# handlers the PS5's calling convention. Safe to run again. Windows keeps its own convention
# (`extern "C"` there), but the PengVIn build of this branch no longer fits the PC game.
set -euo pipefail
cd "$(dirname "$0")/../.."
mapfile -t F < <(grep -rlE 'target_os = "linux"|extern "win64"' apps/larp/src apps/phonemod/src crates/phonemod-* crates/larp-gpu crates/larp-hle --include='*.rs' || true)
echo "${#F[@]} files to change"
[ ${#F[@]} = 0 ] || sed -i -E 's/cfg\(not\(target_os = "linux"\)\)/cfg(windows)/; s/cfg\(target_os = "linux"\)/cfg(not(windows))/; s/extern "win64"/extern "C"/g' "${F[@]}"
sed -i 's/naked_asm!("mov rdx, \[rsp\]"/naked_asm!("mov rsi, [rsp]"/' crates/phonemod-loader/src/pengvin.rs
