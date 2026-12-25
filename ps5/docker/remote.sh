#!/bin/bash
# On the laptop: builds what is in this working copy on the Oracle server, in Docker.
# Usage: remote.sh BUILD-NAME [cargo options]. The payloads come back into ps5/mod/build/.
set -euo pipefail
cd "$(dirname "$0")/../.."
far=ps5-panda-store-build
# Only what git knows or would add: the game's files (ps5/program) are ignored and never leave the laptop.
git ls-files -z -co --exclude-standard | while IFS= read -r -d '' f; do if [ -e "$f" ]; then printf '%s\0' "$f"; fi; done |
    tar cz --null -T - | ssh -o BatchMode=yes -o ServerAliveInterval=20 oracle-server "rm -rf ~/$far/src && mkdir ~/$far/src && tar xzf - -C ~/$far/src"
ssh -n -o BatchMode=yes -o ServerAliveInterval=20 -o ServerAliveCountMax=6 oracle-server "cd ~/$far && sudo -n docker run --rm --user \$(id -u):\$(id -g) --cpu-shares 128 --memory 8g \
    -v \$PWD/src:/src -v \$PWD/sdk:/sdk:ro -v \$PWD/target:/target -v \$PWD/cargo-registry:/rust/cargo/registry \
    $far sh /src/ps5/docker/build.sh $(printf '%q ' "$@")"
mkdir -p ps5/mod/build
ssh -n -o BatchMode=yes -o ServerAliveInterval=20 -o ServerAliveCountMax=6 oracle-server "tar czf - -C ~/$far/src/ps5/mod/target ps5-panda-store.elf ps5-panda-store-selftest.elf" | tar xzf - -C ps5/mod/build
