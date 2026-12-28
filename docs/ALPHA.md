# The first alpha: what it is, what is proven, what is left

Updated 2026-12-28. Measured against [SOUL.md](SOUL.md). No release exists yet. "Proven" means seen on one PS5 (system software 13.00, GTA VI 01.002.001), and only there.

## Where each foundation stands

| Foundation | Proven on the console | Written, not yet tried in the game | Not there |
|---|---|---|---|
| Economy | The game's own prices are read; paying takes exactly the price; a purchase that fails gives the exact money back (run 21); money from the business | Most businesses; upgrades of a business | |
| Ownership | Cars, garages, one home, one business share: still owned after a restart | Most of the 26 homes, 17 garages and 14 businesses, one by one | A bought car does not stand in its garage |
| Progression | | A run in which money really grows over a long time | Buying PandaMart itself |
| World interaction | The game's phone brings the bought car; in and out of two homes and one garage; markers on the map show the places | The nine homes that open by their own doors; eating, showering and the like at home | Furniture, staff, pets, guards, services, boats and aircraft, building a house, a waypoint button |
| Persistence | What was bought is there after a restart | The journal when an older save is loaded, in every case | |
| The app | The mod's own menu with prices, details and photographs, by a virtual controller (a program that presses buttons) | The menu with a real controller: the diary records no run with one | The app on the game's own phone; the menu is our own, opened with R3 + down |

The runs behind this are written down in [diary/RUNS.md](diary/RUNS.md). Some visits in run 22 used a test tool that puts the player there. Run 23 went the way as a player goes it, with the build players get. No long session of many hours has been tried.

## The smallest alpha that has the soul

1. Buy a car at its real price; the game's phone brings it; it is there after a restart.
2. Buy one of the game's garages.
3. Buy one home, go in by its door, find it again after a restart.
4. Buy one business; it earns with the game's clock; collect there; the menu shows it; it is there after a restart.
5. The menu with photographs. What is not tried yet is visible and says "Not in this test version yet".
6. It runs until the game is closed, copies the saves before its first change, and refuses another version of the game.

**Cut first, in this order:** more than one home; sleeping and the like at home; business upgrades; photographs (if their licence stays open); the bought car standing in the garage (call it by the phone instead); the home itself.
**Never cut:** exact payment, the copy of the saves, the refusal of other versions, what was bought being there after a restart.

## What is left

- The run "homes": the nine homes that open by their own doors, and the other homes. A home that fails is left out of the alpha.
- A last run with the final package only, by its README, on a normal save from the middle of the story, with no cheat and no added money. No value may be fixed to one console, profile, save or slot. A feature counts only when it works bought at the real price.

## Which consoles

- Tried on one console only: system software 13.00, GTA VI 01.002.001 (PPSA38500). Nothing is known about other system software.
- The mod checks the game's version before it writes anything and refuses every other one with "this is another version of GTA VI". That refusal has not been seen on a real other version yet.
- A player needs: a PS5 that already runs homebrew payloads, GTA VI 01.002.001, a way to send an ELF file, and ps5debug-NG running on the console.
- ps5debug-NG (by Pharaoh2k, GPL-3.0, <https://github.com/Pharaoh2k/ps5debug-NG>) is not shipped with the mod. The payload talks to the game through its port 744. Without it the payload writes "refused: ps5debug does not answer on port 744" and touches nothing.
- Doing without it later: the payload would do by itself the five things it asks of ps5debug-NG: read and write the game's memory, change its protection, list its memory, and get new memory inside the game. Only the last has no ready function in the SDK. It would be tried in a program of our own first, not in the game.
- The tests used a separate repair for the game's error at closing. Whether the mod needs it is not known.

## A first-time player's safety

- Exact payments and refunds; other versions refused; the game's own limit of the account respected.
- Before the mod's first change it copies the saves of the profile that plays, and it does not start without a copy. The journal is separate for each profile. A first page, shown once, says what changes in the save and how to go back.
- Online mode: this version of the game shows none, and the mod runs with this version only. A version with an online mode needs a check before it is supported.

## Open decisions

For the maintainer: publishing; the licence of the photographs (PandaMart's release names none for them); credit for a member who sent their own port.

## Known problems

- Daily income can be paid twice when the game crashes in the very moment it is paid, or when the journal cannot be written just then. Accepted for the alpha.
- A purchase takes a few seconds: first the money, then the item. If the game saves in between and is closed or crashes before the item is there, that save has neither. Handled in the code, not seen on the console: before the first dollar the journal gets a line with the item, the price and the money there was (`apps/larp/src/shopdue.rs`). A load that finds it decides by what that save shows: the price comes back, once in that load, or nothing moves and the player is told. None of this pays twice or charges twice.
- Rare cases stay after that, always with a sentence to the player and never with money on a guess: a price taken from several accounts, saved between two of the parts; money earned or spent in those very seconds; a refund that the game refused, once other money has moved (full accounts, for example); a refund that goes to several accounts, saved between two of them. The player is told to look at the balance or to load an older save.
