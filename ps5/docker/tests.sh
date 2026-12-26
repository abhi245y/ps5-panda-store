#!/bin/bash
# On the laptop: builds the tests and the stand-in game from this working copy on the Oracle server, for this kind of
# computer, into ps5/mod/build/tests/: `unit` and `lists` (the small tests of the mod and of the menu's crate) and `fakesplit`. Building there, running here.
# Usage: tests.sh [quick]: quick leaves the small tests AS THEY WERE: do not run them after it.
set -euo pipefail
cd "$(dirname "$0")/../.."
far=ps5-panda-store-build
exec 9< "$0"; flock -n 9 || { echo "another tests.sh is running; they share a folder"; exit 1; }
git ls-files -z -co --exclude-standard | while IFS= read -r -d '' f; do if [ -e "$f" ]; then printf '%s\0' "$f"; fi; done |
    tar cz --null -T - | ssh -o BatchMode=yes -o ServerAliveInterval=20 oracle-server "rm -rf ~/$far/src-tests && mkdir -p ~/$far/src-tests ~/$far/target-tests && tar xzf - -C ~/$far/src-tests"
ssh -n -o BatchMode=yes -o ServerAliveInterval=20 -o ServerAliveCountMax=6 oracle-server "cd ~/$far && { sudo -n docker image inspect $far-tests > /dev/null 2>&1 || sudo -n docker build -t $far-tests - < src-tests/ps5/docker/Dockerfile.tests > image-tests.log 2>&1; } && \
    sudo -n docker run --rm --user \$(id -u):\$(id -g) --cpu-shares 128 --memory 8g \
    -v \$PWD/src-tests:/src -v \$PWD/target-tests:/target -v \$PWD/cargo-registry:/rust/cargo/registry $far-tests sh /src/ps5/docker/build-tests.sh ${1:-}"
mkdir -p ps5/mod/build/tests
ssh -n -o BatchMode=yes -o ServerAliveInterval=20 -o ServerAliveCountMax=6 oracle-server "tar czf - -C ~/$far/target-tests/out unit lists fakesplit" | tar xzf - -C ps5/mod/build/tests
