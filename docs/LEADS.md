# Leads for places not found yet

Written by hand. MISSING.md is made by `ps5/tools/missing.py`.

## Leads of 2026-12-28 (read in FruitBasket, GPL-3.0, as it lies in a member's package; nothing tried in the game)
Offsets from the image base. The bytes were compared with our copy of the program.

| Place | Lead | How sure |
|---|---|---|
| FIELD_NOTIFY | the whole native 0x6D604F0 (0x635B9DBEC306DF1D), one argument: the field's address | used by running code |
| APPENDED_NOTIFY | the whole native 0x6D617C0 (0xBDA2D65CB47B15BE), the same way | used by running code |
| SCRIPT_NEW | 0xF9A650(class descriptor), after 0xF9FF70(class, &a, &b); not the PC's arguments | half |
| ARRAY_STORE | 0x3DB2E60(slot's address, object); not the PC's arguments | half |
| ARCHETYPE_KEYS | global 0xE561800: 10007 buckets, each 0x58, as in shoponemodel.rs | the layout fits, no entry seen |
| FOCUS_GAINED, FOCUS_LOST, WIDGET_SEND | perhaps not needed: it seems to read the grid's own `_focusedIndex` | from texts only |
| LOOK_* | inside of the natives PED_LOOK_* (0x6BACBF0 and seven more) | a direction only |

**Set waypoint is not in the alpha's menu.** `_SET_NEW_WAYPOINT_AT_COORD` (0x6D165A0) was never run on a console by us. The member's header (`include/ps5_offsets_01002001.h:106-112`, package of 2026-12-28) says it and
BLIP_ADD_FOR_COORDS (0x6D12F00) "caused PS5 FW 11.60 crash / kernel panic on D-Pad Left". The second one we use in every run without harm. The memory copy stops in the first one at 0x124D257, because it reads the script
thread's own object there, which a copy has not; the door native 0x6B111F0 goes through the same place and KEYS uses it in the game. So a call from another thread may have been the member's trouble. To try it: a turn of its own, with
the user at the console and their yes to exactly that; `shopwaypoint.rs` `install`.

The script thread's own object is at `fs:0 - 0x198`. FruitBasket hooks GET_ENTITY_COORDS (0x6B5D2E0) and four more places: not beside our mod before a test.
