# Contributing

Thank you for helping. Read [README.md](README.md), [docs/DESIGN.md](docs/DESIGN.md) and [docs/PORTING.md](docs/PORTING.md) first.

## Set up and build

You build with Docker only.

```sh
export PS5_PAYLOAD_SDK=/path/to/sdk     # https://github.com/ps5-payload-dev/sdk
ps5/docker/local.sh player              # the payload for players
ps5/docker/local.sh testing             # the payload with the test tools in it
ps5/docker/local.sh tests               # the tests and the stand-in game, for a 64-bit PC with Linux
```

The header of `ps5/docker/local.sh` says more. The `testing` build has test tools in it and is never given to players. `ps5/docker/remote.sh` and `ps5/docker/tests.sh` do the same on another computer over SSH.

## Run the tests

```sh
ps5/mod/build/tests/unit
ps5/mod/build/tests/lists
ps5/mod/build/tests/fakesplit
```

`unit` has about 1,790 tests and takes a while. A part of a name selects some, for example `unit shopentry`. All that are run must pass; 23 are left out on Linux, each with its reason in the code. One checks a speed (`a_house_takes_less_than_fifty_milliseconds`) and can fail on a busy computer: run it alone then.

`fakesplit` is a stand-in game: the payload and the helper run as two programs and every call into the game gets a simple answer. It shows that the mod starts, that its parts run and that nothing missing is called. Time, streaming, drawing and speed only show on a PS5.

With a copy of the memory of your own game (`ps5/tools/copy_program.py`, needs a PS5) it runs the game's own functions instead: `PS5_COPY=<folder of the copy> PS5_PARTS=modsave,menu PS5_SECONDS=6 ./fakesplit`. Such a copy stays on your computer.

## Rules

- Say what you tested and where: offline, in the stand-in game, or on a PS5, with its system software and game version.
- Anything that touches money, saves or doors needs a test that fails without your change.
- Back up your saves before you try anything.
- Story mode only.
- A new address in the game needs the proof described in [docs/PORTING.md](docs/PORTING.md).
- Code or data from others needs a licence that fits GPL-3.0-or-later, and you name its source. No code from mods without a licence.
- Your contribution is under GPL-3.0-or-later.

## How a change goes in

1. Make a branch.
2. Make one pull request for each thing. Nobody pushes to `main` directly.
3. In the pull request, say what changed, what you tested and where, and what is not tested.

New PandaMart versions are merged from upstream. Files that were removed here and changed there stay removed.

## What never goes into the repository

- Files of the game, copies of its memory or program, saves.
- PandaMart's release photographs.
- Keys.
- Names or numbers of consoles.

## Where to start

Help is welcome first with:

- The app on the game's own phone.
- System software other than 13.00.
- Furniture and staff.
