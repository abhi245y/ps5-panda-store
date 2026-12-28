# Panda Store for PS5

Panda Store is an unofficial port of [PandaMart by Leering](https://github.com/Leering/PandaMart) (version 8) to the PS5, for the story mode of GTA VI. In the game its menu is called PandaMart. It is not affiliated with Rockstar Games, Take-Two or Sony. It is for story mode only, never online, and no real money is used.

You earn money in the story, buy cars, garages, homes and businesses, get income from them and buy more.

No release exists yet. An alpha is being prepared.

## State

Tests were on a PS5 with system software 13.00 and GTA VI 01.002.001 (PPSA38500). No other version of the game or of the system has been tried.

| Works in tests on a PS5 | Written, not yet tried in the game | Not there |
|---|---|---|
| Buying cars, garages, one home and one business share at the exact price, still there after a restart | 26 homes in all, nine of which open by their own real doors | The app on the game's own phone |
| The bought car comes by the game's own phone (Scooter Bros, My Vehicles, Request) | Upgrades of a business | A bought car standing in its garage |
| Money from the business | Most of the 17 garages and 14 businesses, one by one | Furniture, staff, pets, guards, services |
| In and out of two homes and one garage | | Boats and aircraft, building a house |
| The menu with prices, details and photographs | | Buying PandaMart itself, a waypoint button |

The mod has its own menu, opened with R3 (press the right stick) and down. The markers on the map show the places.

## Known problem

On 28 December 2026, the test PS5 (system software 13.00) crashed once, about two seconds after the player walked into Southside House, a home bought with the mod. The picture froze, the console went off and had to be started again, and the saved games were fine afterwards. We do not know the cause, or whether the house or the mod caused it, and it has not been tried again since it happened that one time. You can still buy the house, but if you want to test it, please save your game first, because the console may crash and need a restart. Then tell us what happened, whether it crashed or not.

## Requirements

- A PS5 that already runs homebrew payloads, and a way to send an ELF file (a PS5 program) to it.
- GTA VI 01.002.001. The mod refuses other versions of the game.
- [ps5debug-NG](https://github.com/Pharaoh2k/ps5debug-NG) running on the console. It is not included.

## How to start

1. Start ps5debug-NG.
2. Start GTA VI and load your story until you can walk.
3. Send `ps5-panda-store.elf`.

Before its first start the mod copies your saves. Keep a backup of your own too. Details are in [docs/PLAYERS.md](docs/PLAYERS.md).

## How it works

A payload (a program sent to the console), `ps5-panda-store.elf`, runs beside the game and holds the whole mod. A small helper inside the game passes its calls on. The mod's own notes are in `/data/pandamart` on the console. See [docs/DESIGN.md](docs/DESIGN.md).

## Build

You need Docker and the [ps5-payload-sdk](https://github.com/ps5-payload-dev/sdk). Read [CONTRIBUTING.md](CONTRIBUTING.md) first.

```sh
export PS5_PAYLOAD_SDK=/path/to/sdk
ps5/docker/local.sh player   # the payload for players
ps5/docker/local.sh tests    # the tests
```

## Folders

| Folder | What is in it |
|---|---|
| `apps/larp/src` | PandaMart's game rules (Rust, shared with the PC mod; PS5 differences are behind the feature `ps5`) |
| `apps/phonemod`, `crates`, `pengvin` | The parts of the PC mod this port still uses; `pengvin` is the Cargo workspace |
| `ps5/mod` | The PS5 host, the menu, and the stand-in game for tests |
| `ps5/split` | The channel, drawing and controller between payload and helper |
| `ps5/helper` | The helper in the game |
| `ps5/payload` | The payload's main program and the copies of the saves |
| `ps5/data` | Addresses with their evidence, and doors |
| `ps5/docker` | Builds |
| `ps5/tools` | Scripts for looking at the program and for tests |

## Documents

| Document | What it says |
|---|---|
| [docs/PLAYERS.md](docs/PLAYERS.md) | How to install and use it (draft) |
| [docs/DESIGN.md](docs/DESIGN.md) | The payload outside, the helper inside |
| [docs/PORTING.md](docs/PORTING.md) | Rules for code, addresses and tests |
| [docs/TRANSLATING.md](docs/TRANSLATING.md) | Languages |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to build, test and send a change |
| [CHANGELOG.md](CHANGELOG.md) | What changed |

## Credits

- PandaMart by Leering and contributors.
- VODKA by skuza, the project PandaMart's source comes from.
- [VIctory](https://github.com/Marvisak/VIctory) by Marvisak and contributors, and [larpcity/larp](https://github.com/larpcity/larp) contributors: the base of that source, GPL-3.0-or-later.
- VISE by letilav0, and ACDevkit/Kerosene (MIT, wardrobe data: [apps/larp/WARDROBE-NOTICE.txt](apps/larp/WARDROBE-NOTICE.txt), [crates/modsig/VISE-NOTICE.txt](crates/modsig/VISE-NOTICE.txt)).
- The ps5-payload-sdk by John Törnblom.
- [ps5debug-NG](https://github.com/Pharaoh2k/ps5debug-NG) by Pharaoh2k, needed to run, not included.
- XeMo, for the database of the game's native functions.
- Ideas read in [FruitBasket](https://github.com/hadobedo/FruitBasket) by hadobedo (GPL-3.0).

The older full list of credits is in the repository's history and at the upstream project.

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).
