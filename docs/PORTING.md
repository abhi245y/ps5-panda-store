# How this port is made

Rules for every change. [diary/PLAN.md](diary/PLAN.md) says what comes next, [MISSING.md](MISSING.md) what is still to be found.

## Code

1. **One source.** The gameplay files stay upstream's, so a new PandaMart version can be merged. PS5 differences live in
   `ps5/` or behind the feature `ps5`. No copies of gameplay files.
2. **One game version.** GTA VI PPSA38500 01.002.001 only. The loader compares known bytes and refuses anything else.
3. **Missing means refused.** An address without proof stays empty. Natives go through `shop::call`, direct calls through
   `modaddr::function`, direct reads of a table through `modaddr::data`. None of them may reach address 0.
4. **Game code is never read from inside the game.** It ends the game. The loader reads it from outside.
5. **Memory that may be gone** is read with `ReadProcessMemory` (the host's safe read), never through a plain pointer.
6. **Panics stop at the hook** and switch the mod off. They never unwind into the game.
7. **Every part has a switch** (`LARP_PARTS` in phonemod.ini) and is off until it has passed its own test.
8. **Everything can be undone.** Each changed byte of the game is known, written only over the expected bytes, and put back.

## An address counts as proven when

1. it was found by something a compiler keeps: a native that calls it, a hash, a structure's field offsets, a string;
2. exactly one place in the program fits, and a second, independent way gives the same place;
3. a read-only check in the game gave the value expected (the balance on screen, the player's position);
4. the evidence is written beside it in `data/ps5-internals.tsv`.

A native from the database needs only its own hash inside its handler (checked over the whole table from a copy of the
program) and, before it is used to change anything, step 3.

Fields inside structures are separate facts: the PC's offsets are not taken as the PS5's until step 3 has shown them.

## Tests, in this order

| Step | Where | Shows |
|---|---|---|
| 1. `unit` and `lists` (`ps5/docker/local.sh tests`) | a PC | the gameplay rules still work |
| 2. `fakesplit`, whole mod in a stand-in game | a PC | it starts, parts tick, nothing missing is called |
| 3. Self test | PS5, outside the game | the image, its imports and the console's libraries fit |
| 4. In game, read only | PS5, spare save | natives and structures are what we think |
| 5. In game, one part, changing things | PS5, spare save | that part works |
| 6. Longer play, save, load, close | PS5 | nothing is damaged |

A step starts only when the ones before it passed on the same build. A crash or a wrong value goes back to step 2 with a test
that shows it.

## Each run in the game

- One question per run, written down before with the answer that counts as a pass.
- A second, independent review of the change first. The maintainer agrees to the run.
- Copy of the story saves. The spare save is never your own progress.
- Console log recorded from before the load. Checksum of the build noted with the result.
- Close-game fix in place before the save loads. Frame generation, KEYS and other mods off.
- Afterwards: hook out and read back, results in [diary/PLAN.md](diary/PLAN.md) or [diary/RUNS.md](diary/RUNS.md).

## Publishing

GPL-3.0-or-later with upstream's licence and credits. No game code, program copies or save files in the repository.
XeMo is credited for the native database. Unofficial, story mode only.
