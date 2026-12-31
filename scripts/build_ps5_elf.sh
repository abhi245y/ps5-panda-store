#!/usr/bin/env bash
# Automated PS5 ELF Compilation Script using https://github.com/ps5-payload-dev/sdk
# Execution Order:
#   1. Jailbreak PS5
#   2. Launch ps5debug-ng
#   3. Launch the game
#   4. Send ps5-panda-store.elf payload to PS5_HOST:9021
# Preserves ps5debug-ng runtime behavior and original ps5-panda-store working functions (no external mod loader).
set -euo pipefail

export PS5_PAYLOAD_SDK="${PS5_PAYLOAD_SDK:-/opt/ps5-payload-sdk}"
TARGET_ELF="ps5-panda-store.elf"

if [ ! -d "$PS5_PAYLOAD_SDK" ]; then
  echo "[ps5-payload-dev/sdk] Installing SDK into $PS5_PAYLOAD_SDK ..."
  mkdir -p "$PS5_PAYLOAD_SDK"
  curl -fsSL "https://github.com/ps5-payload-dev/sdk/releases/latest/download/ps5-payload-sdk.tar.gz" | tar -xz -C "$PS5_PAYLOAD_SDK" --strip-components=1
fi

echo "[ps5-payload-dev/sdk] Compiling $TARGET_ELF for PS5 build 01.002.001 ..."
make clean
make PS5_PAYLOAD_SDK="$PS5_PAYLOAD_SDK"

if [ -f "$TARGET_ELF" ]; then
  echo "[OK] Built PS5 payload ELF: $TARGET_ELF"
  file "$TARGET_ELF" || true
  if [ -n "${PS5_HOST:-}" ]; then
    echo "[deploy] Ensure PS5 is jailbroken, ps5debug-ng is running, and the game is launched."
    echo "[deploy] Sending $TARGET_ELF payload to ${PS5_HOST}:9021 ..."
    nc -q 0 "$PS5_HOST" 9021 < "$TARGET_ELF"
  fi
else
  echo "[ERROR] Expected ELF output $TARGET_ELF was not produced." >&2
  exit 1
fi
