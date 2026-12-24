# PS5 Panda Store

This is an unofficial port of [PandaMart](https://github.com/Leering/PandaMart) version 8, by Leering, to the PS5 version of GTA VI story mode (PPSA38500, game version 01.002.001). PandaMart is a PC mod that adds a store for homes, vehicles and businesses to the in-game phone.

This project is not affiliated with or endorsed by Leering, Rockstar Games or Sony.

## Status

This is a work in progress. It is not playable yet, and there is nothing to install.

So far:

- Rust code runs inside the game on the PS5.
- The whole mod starts and ticks in a stand-in game on a PC. It does not yet do this in the real game.
- All 449 game functions that the mod calls have a known PS5 address.
- 89 other places in the game program are not confirmed yet. The parts that need them stay off.

This is for story mode only. It must not be used online.

## Branches

The `main` branch starts as the unchanged source of PandaMart version 8. All port work comes in through pull requests.

## Where things are

- `ps5/PLAN.md` has the plan and test results.
- `ps5/PORTING.md` has the rules for porting and testing.
- `ps5/MISSING.md` lists the places in the game that still need to be found.
- `ps5/mod/` holds the PS5 host and the stand-in game.
- `ps5/tools/` holds the tools.
- `README.md` in the root is the original one from the upstream project. It is about the PC project that the source comes from.

## Game files

The repository contains no game files, game code or game assets, and none may be added.

## Licence and credits

The licence is GPL-3.0; see `LICENSE`. All upstream credits and notices stay. PandaMart is by Leering, and the upstream source also contains VODKA by skuza.
