# The homes on the PS5

26 homes are sold. 17 are PandaMart's own (`WAYS` in `shopentry.rs`): hold Triangle at the door, the mod puts the player inside. Nine are new here
(`shopowndoors.rs`): their own doors open for the owner, nobody is put anywhere. The doors of four of the 17 (Belville, Starfish, Tallaloko, Watson) open too.

## Where the homes' doors come from

The maintainer decided on 2026-12-28: "take all the homes which are available and working on keys."

| What | Where it comes from |
|---|---|
| All 130 lines of `data/home-doors.tsv` (door numbers, positions, distances) | KEYS, `data/doors.tsv`. That list came through the Homestead mod (KEYS, `CLEANROOM.md`). Not measured with this mod |
| The names and the places before the front door of the nine new homes (`HOMES` in `shopowndoors.rs`) | KEYS, `data/listings.tsv`, the same way |
| Which flags open a door (`0x270001`) | KEYS, `SPEC-doors.md`. Checked here on a copy of the game: locked, open after the call, locked again after giving it back |
| How a door is opened, given back and read, the prices, the texts | Written for this mod |
| The table of doors in the game (`DOOR_TABLE`) and the numbers of seven of Belville's doors in it | Found and read here (copy `roam2`) |

A build for tests writes down every door it can see near one of these homes: number, position, flags ("shop doors: before"). A line measured so takes the
place of the one from KEYS and gets the word `measured`. What is still from KEYS on the day of publishing is the maintainer's decision.

## What was seen in the game

| Home | On KEYS | With this mod |
|---|---|---|
| 10th Ave Apartment, 9th Ave House | walked in | walked in by their real doors; 10th Ave again after saving and loading, locked for a save that does not own it |
| Belville (RASPUTIN's vacation home, East Grace House) | walked in | in by "Hold Triangle"; East Grace also out |
| Southside House | no note of a visit | walked in; somebody sits inside; the console went down 2 s later, cause not known (docs/diary/RUNS.md) |
| Capri Mansion | seen from outside | not yet |
| Leaf Links, Lake Bonner, Salton, Hamlet, Kelly County, Starfish, Tallaloko, Watson | no note of a visit | not yet |
| Pegassi Penthouse, Port Gellhorn Motel Room | not in KEYS | in and out |
| The other homes with a door of the mod | not in KEYS | not yet |

On the copy `roam2` (2026-12-28) the mod's own code went to Belville as its owner: the doors beside the player opened (0x1 to 0x0), and were locked again when
the player left (0x0 to 0x1). As the owner of another home: no door touched. The copy has no world, so nobody has walked through a door there.

A home that fails in the run "homes" is left out of the alpha.

## Rules for the doors

- A door opens only while its owner stands near it on foot, with no cutscene, arrest or change of character.
- As soon as that ends, or a save is loaded that has not got the home, the mod takes its flags away again. The game's own come through.
- A door that is open already is not touched, and not shut either.
- A door that the game shuts again while the owner stands there is opened three more times, then it is left to the game.
- The mod cannot see that a mission is running. It touches only the doors in the list, and only for the owner.
- When the mod is stopped, or the player is gone, it gives back what is open first. A door whose record cannot be read at that moment is tried again.
