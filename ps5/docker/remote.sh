#!/bin/bash
# On the laptop: builds what is in this working copy on another computer (PANDA_BUILD_HOST, by SSH), in Docker. Without one: local.sh.
# Usage: remote.sh BUILD-NAME [cargo options]. The payloads come back into ps5/mod/build/.
set -euo pipefail
cd "$(dirname "$0")/../.."
far=ps5-panda-store-build host=${PANDA_BUILD_HOST:-oracle-server}
exec 9< "$0"; flock -n 9 || { echo "another remote.sh is running; they share a folder"; exit 1; }
# Only what git knows or would add: the game's files (ps5/program) are ignored and never leave the laptop.
# Only a file with the same content keeps its time, all others get the server's: with the laptop's time cargo leaves out what was edited
# while an older build ran (seen 2026-12-28: a new commit, an old program).
git ls-files -z -co --exclude-standard | while IFS= read -r -d '' f; do if [ -e "$f" ]; then printf '%s\0' "$f"; fi; done |
    tar cz --null -T - | ssh -o BatchMode=yes -o ServerAliveInterval=20 "$host" "cd ~/$far && rm -rf new && mkdir -p new src && tar xzmf - -C new && cd new && \
        find . -type f -exec sh -c 'for f; do if cmp -s \"\$f\" \"../src/\$f\"; then touch -r \"../src/\$f\" \"\$f\"; fi; done' sh {} + && cd .. && rm -rf src && mv new src"
ssh -n -o BatchMode=yes -o ServerAliveInterval=20 -o ServerAliveCountMax=6 "$host" "cd ~/$far && sudo -n docker run --rm --user \$(id -u):\$(id -g) --cpu-shares 128 --memory 8g \
    -v \$PWD/src:/src -v \$PWD/sdk:/sdk:ro -v \$PWD/target:/target -v \$PWD/cargo-registry:/rust/cargo/registry \
    $far sh /src/ps5/docker/build.sh $(printf '%q ' "$@")"
mkdir -p ps5/mod/build
ssh -n -o BatchMode=yes -o ServerAliveInterval=20 -o ServerAliveCountMax=6 "$host" "tar czf - -C ~/$far/src/ps5/mod/target ps5-panda-store.elf ps5-panda-store-selftest.elf" | tar xzf - -C ps5/mod/build
