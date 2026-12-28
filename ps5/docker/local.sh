#!/bin/bash
# Builds on this computer; needs nothing but Docker. The first time takes a while: it makes the images.
# Usage: local.sh player    the payload for players
#        local.sh testing   the payload with the test tools in it
#        local.sh tests     the small tests and the stand-in game, for a 64-bit PC with Linux, into ps5/mod/build/tests/
# PS5_PAYLOAD_SDK: the folder of the ps5-payload-sdk (https://github.com/ps5-payload-dev/sdk). Not needed for `tests`.
# BUILD_NAME: the name in the log and the start message; the commit if nothing else is said.
# DOCKER: "docker" if nothing else is said, or for example "sudo docker" or "podman".
set -euo pipefail
cd "$(dirname "$0")/../.."
what=${1:-player}; docker=${DOCKER:-docker}; name=ps5-panda-store-build; cache=$PWD/target/docker
case $what in player | testing | tests) ;; *) sed -n '3,8p' "$0"; exit 1 ;; esac
$docker image inspect $name > /dev/null 2>&1 || $docker build -t $name -f ps5/docker/Dockerfile ps5/docker
mkdir -p "$cache/$what" "$cache/registry" ps5/mod/build
me=$(id -u):$(id -g)
# Without root rights Docker's own root is this user, and any other number is a stranger to these folders.
case "$docker $($docker info 2> /dev/null)" in *podman* | *rootless*) me=0:0 ;; esac
# label=disable: with SELinux (Fedora) a container may not read these folders otherwise.
run() { $docker run --rm --user "$me" --security-opt label=disable -v "$PWD:/src" -v "$cache/$what:/target" -v "$cache/registry:/rust/cargo/registry" "$@"; }
if [ "$what" = tests ]; then
    $docker image inspect $name-tests > /dev/null 2>&1 || $docker build -t $name-tests -f ps5/docker/Dockerfile.tests ps5/docker
    run $name-tests sh /src/ps5/docker/build-tests.sh
    mkdir -p ps5/mod/build/tests; cp "$cache"/tests/out/{unit,lists,fakesplit} ps5/mod/build/tests/
    ls -l ps5/mod/build/tests
else
    : "${PS5_PAYLOAD_SDK:?the folder of the ps5-payload-sdk}"
    features=split; [ "$what" = player ] || features=split,testing
    run -v "$PS5_PAYLOAD_SDK:/sdk:ro" $name sh /src/ps5/docker/build.sh "${BUILD_NAME:-$(git describe --always --dirty --exclude '*' 2> /dev/null || echo local)}" --features $features
    cp ps5/mod/target/ps5-panda-store.elf ps5/mod/target/ps5-panda-store-selftest.elf ps5/mod/build/
    ls -l ps5/mod/build/*.elf
fi
