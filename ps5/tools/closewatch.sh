#!/bin/bash
# Waits for GTA VI to start and applies the close fix (closefix.py) before a save is loaded.
# Tries every 2 s for 10 minutes. closefix.py writes only over the byte expected (20).
cd "$(dirname "$0")" || exit 1
for _ in $(seq 300); do
    out=$(timeout 20 python3 closefix.py --write 20 2>&1)
    case $out in
        *"written, now: 01"*) echo "$(date +%T) close fix applied"; grep -E "frame generation|pid" <<<"$out"; exit 0 ;;
        *"byte now: 01"*) echo "$(date +%T) close fix was already there"; grep -E "frame generation|pid" <<<"$out"; exit 0 ;;
    esac
    sleep 2
done
echo "not applied. Last answer: $(tail -1 <<<"$out")"; exit 1
