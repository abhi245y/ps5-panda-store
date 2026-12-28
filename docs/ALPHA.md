# The first alpha: what it is, what is proven, what is left

Written 2026-12-28, 02:30. Measured against SOUL.md. "Proven" means seen on the user's PS5 (system 13.00, GTA VI 01.002.001), and only there.

## Where each foundation stands

| Foundation | Proven on the console | Written, never run on the console | Missing or broken |
|---|---|---|---|
| Economy | The game's own prices are read; paying takes exactly the price, up to $100,000 in the finished save (run 21: five purchases, $216,650); a purchase that fails gives the exact money back (seen in run 21) | Business takings paid into the account | Two messages to the player when a payment is cut off by a change of character or save |
| Ownership | Cars, garages, one home of the game (motel room), one business partnership (salon): still owned after save, close and restart (run 21) | The mod's own homes in a new save; bikes and service vehicles | A bought car does not stand in its garage |
| Progression | Nothing yet | 14 businesses, their upgrades, PandaMart itself at $500,000,000 | A run in which money really grows |
| World interaction | The game's phone brings the bought car, and it drives (a few metres); the mod's door into one garage and out again; markers on the map; the line at a door | Doors of homes; sleeping and the like at home; collecting at a business | Furniture, staff, pets, guards and services: places in the game still to be found or tried (MISSING.md) |
| Persistence | Cars and garage (they are in the game's save); the mod's own journal was written and read back once | The journal with a business or a home in it; loading an older save | (Solved 2026-12-28: a garage's row read differently after a load because of five bits this version does not know; same packs. One journal for each profile now) |
| The app | The mod's own menu with prices, details and photographs, by a virtual controller | The same by a real controller (the user, run 12c) | The app on the game's own phone (7 places not found); it is a menu of our own, opened with R3 and the down button |

Also: until 24dd4b7 a run ended after 10 minutes at most, a limit from the tests. It now runs until the game is closed (PS5_SECONDS=0). No long session has been tried.

## The smallest alpha that has the soul

1. Buy a car, bike or service vehicle at its real price; the game's phone brings it; it is there after a restart.
2. Buy one of the game's garages.
3. Buy one home, go in by its door, find it again after a restart.
4. Buy one business; it earns with the game's clock; collect there or get it into the account; the menu shows it; it is there after a restart.
5. The menu with photographs. What is not tried yet is visible and says "Not in this test version yet". Only kinds that passed a run are unlocked.
6. It runs until the game is closed, copies the saves before its first change, and refuses another version of the game.

**Cut first, in this order:** more than one home; sleeping and the like at home; business upgrades; photographs (if their licence stays open);
the bought car standing in the garage (then the text says: call it by the phone); the home itself.
**Never cut:** exact payment, the copy of the saves, the refusal of other versions, what was bought being there after a restart.

## Runs on PS5 A, in order

Every run: saves copied and compared before and after; game closed from outside; stop at the first thing not as planned, no second try; a crash ends the turn.

| Run | Buys | What | Passed | Stops |
|---|---|---|---|---|
| 18 | no | Records of the cars the game stored itself (slot 11) beside ours (slot 10) | a difference that every one of them shows | not slot 11 at the start; a crash; a pause of the game that can be seen |
| 19 | no | The journal over a restart and a load (run 15), and a home already owned in slot 11: in by the mod's door and out | the same lines come back; the room is whole; out at the same place | another world taken for ours; a fall; a black room for more than 10 s |
| 20 | no | One hour without the 10-minute limit: menu opened and closed often, walking, the game's own menu; memory and longest tick in the log | no crash, memory not falling, no hitch | memory falling steadily; one tick over 50 ms; a crash |
| 21 | yes | The list below in one session, one after the other, money looked at after each; then one save by hand into the empty slot 14 | each price exact; each thing "Yours" | a price or a sum that is not the expected one; any question about overwriting |
| 22 | no | Restart, slot 14: all of it still there; collect at the business; into the home; request the car, a short drive | all five | anything missing: no repair in that save |
| 23 | no | A stranger's first start: empty folder, the packed files only, the copy of the saves is made, the texts are read | works with README only | anything that needed knowledge from here |

The fix that run 18 leads to goes into the build of run 21. Both reviewers read that build first (agy is back on 28 December, about 16:30).

## Shopping list for run 21 (real prices, slot 11 holds about $998.8 million)

| | Price |
|---|---|
| Salon Belle partnership (first, so that it earns meanwhile; $1,600 for each day of the game, a day is 2 hours) | $50,000 |
| McClane Garage | $4,400 |
| Primo, the car we know | $2,250 |
| Thrax, a car above the old limit of $85,000, only if a garage spot is free | $100,000 |
| Port Gellhorn Motel Room, a home | $60,000 |
| Together | $216,650 |

If the finished save already owns the garage: Mitchel Auto Center, $5,000. If it owns the home: Bayside Apartment, $180,000. With both, $337,250. Requesting a car costs
about $220 more each time.

## Which consoles

- Tried on one console only: system 13.00, GTA VI 01.002.001 (PPSA38500). Nothing is known about other systems, not even 12.x or 13.x.
- 01.003.001 does not work: its code cannot be read on the console we have. The mod sums the game's read-only block before it writes anything and refuses
  every other version with "this is another version of GTA VI". That refusal has not been seen on a real other version yet: to be tried on the 14.42 console, with its own turn.
- A stranger needs: a PS5 that already runs homebrew payloads, GTA VI 01.002.001, a way to send an ELF file, and the package: the payload, `pandamart.ini`,
  the photographs, README. The payload is sent when the story has loaded, again after each start of the game.
- And ps5debug-NG running on the console: the payload talks to the game through its port 744. By Pharaoh2k, GPL-3.0, https://github.com/Pharaoh2k/ps5debug-NG
  (1.3.5 of 2026-12-27; which build the user runs is still to be read). Its own list of systems has 13.00 to 13.60 as verified. Without it the payload writes
  "refused: ps5debug does not answer on port 744" and touches nothing. We do not ship it; the README names it.
- Doing without it later: the payload would do the five things itself that it asks of ps5debug-NG: read and write the game's memory (mdbg, in the SDK), change
  its protection (kernel_mprotect, in the SDK; the self-test uses both already), list its memory, and get new memory inside the game. Only the last has no
  ready function in the SDK: it needs one system call made in the game's name. To be tried in a program of our own first, not in the game.
- Not known: whether it works without the closing-error repair that the user runs (`patch-server.elf`, `patch-web.elf`).

## A first-time user's safety

Built: exact payments and refunds; other versions refused; the game's own limit of the account respected.
Built 2026-12-28, not yet run on the console: the copy of the saves of the profile that plays, before the mod's first change (126 MB for 14 files here), kept per start, never overwritten,
and no start without it; the journal separate for each profile; a first page, shown once, that says in plain words what changes in the save and how to go back.
Online mode: this version of the game shows none (its menus have Map, Game, Store, Help, Photo Studio, Settings), and the mod runs with this version only. So
there is nothing to ask the game. A version with an online mode needs that check before it is supported.

## A last run before anybody gets it (24)

The final package only, by its README: a normal save from the middle of the story (one of slots 1 to 10), no cheat, no added money, through the whole loop; saved
into a new slot. The user allowed on 2026-12-28 whatever is done to the story saves on this console; slots 1 to 11 are kept all the same, so that results can be compared.
No value may be fixed to our console, profile, save or slot. A feature counts only when it works bought at the real price.

## Only the user can decide

Publishing; the licence of the photographs (PandaMart's release names none for them); credit for the member of the Discord who sent their own port.

## Known problems

- Daily income can be paid twice when the game crashes in the very moment it is paid, or when the journal cannot be written just then. Accepted for the alpha.
- A purchase takes a few seconds: first the money, then the item. If the game saves in between and is closed or crashes before the item is there, that save has neither. Closed in the code, not
  seen on the console: before the first dollar the journal gets a line with the item, the price and the money there was (`apps/larp/src/shopdue.rs`). A load that finds it decides by what that save shows:
  the price comes back, once in that load, or nothing moves and the player is told. Codex' first round (64) found ten points, the second (65) nine; the third (66) three rare ones; closed but for what stands below. None of them pays twice or charges twice.
- Stays after that, always with a sentence to the player and never with money on a guess: a price taken from several accounts, saved between two of the parts; money earned or spent in those very
  seconds; a refund that the game refused, once other money has moved (full accounts, for example); a refund that
  goes to several accounts, saved between two of them. The player is told to look at the balance or to load an older save.