# Working without the PS5

Three stands, from quick to real. None needs the console.

| Stand | What it is | What it proves | Where |
|---|---|---|---|
| Small tests | `unit`, the crates' own tests | the mod's rules, layout, reading of settings | anywhere |
| Stand-in game | `fakesplit`: every native gives a simple answer | two processes, locks, a killed payload, no foreign address is handed over, the menu is always hidden again | anywhere |
| **Copied game** | `fakesplit` with `PS5_COPY=<copy>`: the game's own code runs on a copy of its memory | the natives' argument order, what they answer for the real save, the places in memory | only where a copy of the game's memory is |

`ps5/docker/local.sh tests` builds them with Docker, for a 64-bit PC with Linux, into `ps5/mod/build/tests/`. `ps5/docker/tests.sh` does the same on
another computer over SSH.

```sh
cd ps5/mod/build/tests
PS5_PARTS=modsave,menu PS5_SECONDS=6 ./fakesplit                                             # stand-in
PS5_COPY=~/.../ps5/program/snap-roam2 PS5_PARTS=modsave,tellmoney PS5_SECONDS=6 ./fakesplit  # copied game
```

The copies are of your own game: git-ignored, never uploaded, not on a server, not given to a reviewer.

## The copied game (`mod/src/copygame.rs`)
- It maps the copy and the program at the game's own addresses in a process of its own; writes stay in that process.
- First run, 2026-12-26: it gives what the PS5 gave on 2026-12-25: 3 cash stacks, $6,531, of it 1 stack and $5,077 the player's.
- `snap-roam2` lacks the game's texts, so cars keep their short names there. Filling them in from `snap-roam3`, a later copy of the same run,
  was tried on 2026-12-26 and ends in the text lookup (0x8be9bc7): the two moments do not fit together.
- The game's small heaps were copied while in use and do not fit together, so new memory comes from the stand.
- `PS5_MOVIE=1` lets the helper draw with the game's own movie functions into its own movie, instead of the stand-in's.
  Since 2026-12-26 the whole menu runs through it: every page drawn, all steps succeeded, everything hidden again. Two things stood in the way,
  both of the stand and not of the mod. First, the copy was made while the game ran, and its display tree is torn: the root's own list has two
  children that belong to another parent, and eleven others name the root as theirs. So the game's right place for our shape (10) lies behind
  that list; the stand puts it at the list's end. Second, the system's table of letters was missing (colours in the text need it).
  Its log says per heap how much is in use after each drawing and the most at one moment.
  Nothing in these calls waits for another thread. What a picture of it looks like is not seen here.
- Functions of the PS5's system are not there. Four that only look at memory are done in Rust; every other answers 0 and is listed at the end.
- The world stands still. Only the clock is moved on, one second of the game for each 100 hook calls.
- Two kinds of natives end the run there, because the thread is no true script of the game: those that belong to one script (map marks, place
  0x6cc4bb9) and moving the player (the script context at [fs:-0x198] is missing, place 0x124d257). Not a fault of the mod: both parts, or the
  same natives, need their run in the game. `shopmap` had it on 2026-12-25; `testmove` has not.
- **It cannot show:** what needs time to pass (the ground loading after a move, a text that ends), other threads of the game, drawing, speed.
  A part that passes here still needs its first run in the game.

## What is still missing for more of this
Memory copies are made with `tools/copy_program.py` while the game runs; that needs a turn at the console.

| Missing | For what |
|---|---|
| A whole copy (with the game's heap, about 1.7 GB) as Jason | the money rule: which cash is his |
| The same with cash in the wallet | the $4 and the savings, which are left out today |
| The same standing at a business, with its help text on | the text's end and its next one |
| One whole copy with the game's texts in it (the 0x806... areas) | real car names and prices in the menu |
| The same with the game's phone open, and with a shop's page open | the phone's own list (63 open places, MISSING.md) |
| The same on a second save | that nothing depends on this one |

Today `snap-roam2` has the heap and `snap-roam3` the texts, both from the same run; the other three copies hold the program's own data only.

Thread blocks: on the PS5 fs does not point where fs:[0] says (seen in a dump, 2026-12-26). The game's thread-locals lie below the address in
fs:[0]. The stand did not have this difference, so a check of the menu's passed here and refused every time in the game; now it has it.
