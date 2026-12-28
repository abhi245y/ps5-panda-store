#!/bin/bash
# On the laptop: builds the tests and the stand-in game from this working copy on another computer (PANDA_BUILD_HOST), for this kind of
# computer, into ps5/mod/build/tests/: `unit` and `lists` (the small tests of the mod and of the menu's crate) and `fakesplit`. Building there, running here.
# Usage: tests.sh [quick]: quick leaves the small tests AS THEY WERE: do not run them after it.
set -euo pipefail
cd "$(dirname "$0")/../.."
far=ps5-panda-store-build host=${PANDA_BUILD_HOST:-oracle-server}
exec 9< "$0"; flock -n 9 || { echo "another tests.sh is running; they share a folder"; exit 1; }
# Only a file with the same content keeps its time, all others get the server's: with the laptop's time cargo leaves out what was edited
# while an older build ran (seen 2026-12-28: a new commit, an old program).
git ls-files -z -co --exclude-standard | while IFS= read -r -d '' f; do if [ -e "$f" ]; then printf '%s\0' "$f"; fi; done |
    tar cz --null -T - | ssh -o BatchMode=yes -o ServerAliveInterval=20 "$host" "cd ~/$far && rm -rf new-tests && mkdir -p new-tests src-tests target-tests && tar xzmf - -C new-tests && cd new-tests && \
        find . -type f -exec sh -c 'for f; do if cmp -s \"\$f\" \"../src-tests/\$f\"; then touch -r \"../src-tests/\$f\" \"\$f\"; fi; done' sh {} + && cd .. && rm -rf src-tests && mv new-tests src-tests"
ssh -n -o BatchMode=yes -o ServerAliveInterval=20 -o ServerAliveCountMax=6 "$host" "cd ~/$far && { sudo -n docker image inspect $far-tests > /dev/null 2>&1 || sudo -n docker build -t $far-tests - < src-tests/ps5/docker/Dockerfile.tests > image-tests.log 2>&1; } && \
    sudo -n docker run --rm --user \$(id -u):\$(id -g) --cpu-shares 128 --memory 8g \
    -v \$PWD/src-tests:/src -v \$PWD/target-tests:/target -v \$PWD/cargo-registry:/rust/cargo/registry $far-tests sh /src/ps5/docker/build-tests.sh ${1:-}"
mkdir -p ps5/mod/build/tests
ssh -n -o BatchMode=yes -o ServerAliveInterval=20 -o ServerAliveCountMax=6 "$host" "tar czf - -C ~/$far/target-tests/out unit lists fakesplit" | tar xzf - -C ps5/mod/build/tests
