# Places still to find on the PS5

Made by `tools/missing.py`; do not edit. An address goes into `data/ps5-internals.tsv` (or `ps5-natives.tsv`) only
with proof, see PORTING.md. Until then the mod refuses the place, says `modaddr: missing NAME` in its log and goes on.

62 open. Search order: 1 first.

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

## 1. shop: Buying: the player's inventory, prices, the check for free room (1)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| ROOM_CHECK | func | WAITS for a hook test: 0x56BA040 (op, result, ..). Holds the refusal code 0x18f226cb, starts with the PC's test of bit 0x40 at arg2+0x58, reads the count at op+0x20 and the item at op+0x38 as our hook does. The only other function with the code, 0x20CF530, calls it | shop.rs, shopmoney.rs |

## 3. rooms: Rooms, staff, guards, pets, rides: finding and holding people, objects and vehicles (4)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| TASK_PIN | func | WAITS for a test in the game: 0x3403770 (holder, task): drops an id the holder has, adds the task to the thread's table (TLS block -0x198, +0x15a0; PC +0x1608) through 0xF797C0 and writes the new id to the holder's first u32 | shopair.rs, shopbribes.rs, shopcruise.rs, shopdealer.rs and 13 more |
| TASK_UNPIN | func | WAITS for a test in the game, with TASK_PIN: 0x32AC250 (holder), 246 callers: nothing if the first u32 is 0, else drops that id from the same table through 0x11AFE90 and clears it. 0xA4E110 does the same, 64 callers | shopair.rs, shopbribes.rs, shopcruise.rs, shopcruisecrew.rs and 15 more |
| THREAD_VTABLE_POOLED | vtable | 2 PC patterns | shoprooms.rs |
| THREAD_VTABLE_STORY | vtable | 1 PC patterns | shoprooms.rs |

## 4. hud: Hints and notices on screen (2)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| HUD_LOG | global | 1 PC patterns | shophud.rs |
| HUD_TABLE | global | 1 PC patterns | shophudprobe.rs |

## 4. phone: The app on the game's own phone (the FruitBasket app can stand in) (7)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| APPENDED_NOTIFY | func | inside native 0xbda2d65cb47b15be | phonegrid.rs |
| ARRAY_STORE | func | 1 PC patterns | phonegrid.rs |
| FIELD_NOTIFY | func | inside native 0x635b9dbec306df1d | phonegrid.rs |
| FOCUS_GAINED | vtable | 2 PC patterns | phonegrid.rs |
| FOCUS_LOST | vtable | 2 PC patterns | phonegrid.rs |
| SCRIPT_NEW | func | 2 PC patterns | phonegrid.rs |
| WIDGET_SEND | func | 2 PC patterns | phonegrid.rs |

## 4. phone_shared: The app on the game's own phone (the FruitBasket app can stand in) (1)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| PHONE_SCRIPT_EVENTS | phone | PC address only | shoprooms.rs |

## 5. photos: Photos of homes and cars (1)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| SCRIPT_OWNER | func | Lead: CREATE_CAMERA 0x6B1BC70 builds its request in 0x6E4E4F0, then makes the camera in 0x28D1370; no function (out id) seen there yet. Only a check before a photo camera | shopcruisecar.rs, shopphotos.rs, shoprooms.rs |

## 6. look: Changing clothes at home (10)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| LOOK_ATTACH_PED | look | PC address only | shoplook.rs |
| LOOK_COPY20 | look | PC address only | shoplook.rs |
| LOOK_COPY4 | look | PC address only | shoplook.rs |
| LOOK_DESTROY_NOP | look | PC address only | shoplook.rs |
| LOOK_FILL_ITEM | look | PC address only | shoplook.rs |
| LOOK_NEW_INV | look | PC address only | shoplook.rs |
| LOOK_ON_BUILT | look | PC address only | shoplook.rs |
| LOOK_ON_FAILED_FREE | look | PC address only | shoplook.rs |
| OUTFIT_COLLECTION_REQUEST | look | PC address only | shoplook.rs |
| PED_RESOLVE | look | PC address only | shoplook.rs |

## 6. lot: Parking lot: paint, mods and number plates (5)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| PLATE_APPLY | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |
| PLATE_DATA | lot | Built into its callers, for example 0x81171BF: owner & ~15, then the pointer at +0x28 | shopgallery_cars.rs, shoplotcopy.rs |
| PLATE_GET | lot | PC address only | shoplotcopy.rs |
| PLATE_SET | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |
| VEHICLE_EXTENSION | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |

## 6. piece_boxes: Size of furniture pieces (1)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| BOX_ASK | func | Built into its callers on the PS5 (0x4F5D3CF, 0x606D6D6, 0x6075AF9): box = BOX_OF(number); if box and its +0x14 is 0, set +0x14 to 1 and call 0x2E18680(queue, box). The queue: the pointer in the global read at 0x4F5D3ED, its +0x448, then +0xf0. To be written in host.rs as a function of ours | shoppiecebox.rs |

## 6. wardrobe_visual: Changing clothes at home (1)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| LOOK_COLLECTIONS | global | PC address only | shoplook.rs |

## 8. one_model: Homes drawn by the player, as one model (13)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| ARCHETYPE_KEYS | one_model | PC address only | shopmodelstock.rs, shopmodeltrial.rs, shoponemodel.rs |
| ARCHETYPE_STORE | one_model | PC address only | shoponemodel.rs |
| CLASS_SIGNATURES | one_model | PC address only | shoponemodel.rs |
| DRAWABLE_STORE | one_model | PC address only | shoponemodel.rs |
| DRAWABLE_VTABLE | one_model | PC address only | shoponemodel.rs |
| EFFECTS_BY_NAME | one_model | PC address only | shoponemodel.rs |
| EFFECT_BASE | one_model | PC address only | shopmodelstock.rs, shoponemodel.rs |
| FRAGMENT_STORE | one_model | PC address only | shoponemodel.rs |
| RAY_FRAME_RECORDS | one_model | PC address only | shopmodelhits.rs, shoponemodel.rs |
| STREAMING_TASKS | one_model | PC address only | shoponemodel.rs |
| STREAMING_TASKS_START | one_model | PC address only | shoponemodel.rs |
| TYPE_FILE_STORE | one_model | PC address only | shopmodeltrial.rs, shoponemodel.rs |
| UPDATE_TASKS | one_model | PC address only | shoponemodel.rs |

## 9. probe: Developer tools only (12)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| KIND_CHECK | func | 2 PC patterns | shop.rs |
| PROMPT_TYPES | global | 2 PC patterns | shophudprobe.rs |
| SAVE_RING | global | 2 PC patterns | shopprobe.rs |
| SAVE_RING_COUNT | global | 2 PC patterns | shopprobe.rs |
| SAVE_RING_INDEX | global | 1 PC patterns | shopprobe.rs |
| SAVE_SLOT0 | global | 1 PC patterns | shopprobe.rs |
| SAVE_SLOT1 | global | 1 PC patterns | shopprobe.rs |
| SAVE_SLOT2 | global | 1 PC patterns | shopprobe.rs |
| SAVE_SLOT3 | global | 1 PC patterns | shopprobe.rs |
| SAVE_SLOT_POINTER0 | global | 1 PC patterns | shopprobe.rs |
| SAVE_SLOT_POINTER1 | global | 1 PC patterns | shopprobe.rs |
| SAVE_STATE | global | 2 PC patterns | shopprobe.rs |

## 9. tools: Developer tools only (4)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| GARAGE_COUNT | global | 2 PC patterns | garages.rs |
| GARAGE_LIST | global | 2 PC patterns | garages.rs |
| GARAGE_SAFEHOUSES | global | 2 PC patterns | garages.rs |
| GARAGE_STORED | global | 1 PC patterns | garages.rs |
