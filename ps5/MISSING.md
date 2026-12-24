# Places still to find on the PS5

Made by `tools/missing.py`; do not edit. An address goes into `data/ps5-internals.tsv` (or `ps5-natives.tsv`) only
with proof, see PORTING.md. Until then the mod refuses the place, says `modaddr: missing NAME` in its log and goes on.

80 open. Search order: 1 first.

## 1. money: Charging and paying money, reading the balance (3)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| BUCKET_COUNT | func | WAITS for the balance on screen: 0x1ADDB30 (entity, item, bucket), called with currency_cash and both of the PC's bank buckets in 0x3BA93F0 and 0x1ADDA40 | shopmoney.rs |
| ENTITY_OF | func | WAITS for BUCKET_COUNT. SHAPE DIFFERS: 0x1ADFF60 (handle) returns a holder; what BUCKET_COUNT takes is at its +0x18. Repeated by reads in the game 2026-12-24: the player's handle 0x460001 gives an inventory (id 0xc0000002) | shopmoney.rs |
| FIND_ITEM | func | SHAPE DIFFERS: 0x30D2630 (list at inventory +0x10, id as two swapped u64 values), not a pointer to the id | shopmoney.rs |

## 1. shop: Buying: the player's inventory, prices, the check for free room (2)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| ROOM_CHECK | func | WAITS for a hook test: 0x56BA040 (op, result, ..). Holds the refusal code 0x18f226cb, starts with the PC's test of bit 0x40 at arg2+0x58, reads the count at op+0x20 and the item at op+0x38 as our hook does. The only other function with the code, 0x20CF530, calls it | shop.rs, shopmoney.rs |
| UNLOCK_GATE | func | NOT FOUND: the unlock list is 0xDCECD00 (UNLOCK natives). 0x24A9240 and 0x56C02C0 use it in the add path but do not take (key, mask*, result); it may be built into its caller | shop.rs |

## 2. names: Item names in the game's own words (4)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| LABEL_VTABLE | vtable | 2 PC patterns | shopnames.rs |
| TEXT_GET | func | 1 PC patterns | shopnames.rs |
| TEXT_MAKE | func | Lead: _CREATE_LOCALIZED_TEXT 0x8BC6C90 region calls 0x8BC7260 (out, two u32, 0, list): makes a formatted text, not the plain label string. Blips name a label as {u64 0, u32 hash} (0x21FEBF0) | shopnames.rs |
| TEXT_RELEASE | func | Lead: 0x21F4C60 (holder) releases the pointer a blip text holder has, through 0x3A4CA0 | shopnames.rs |

## 3. rooms: Rooms, staff, guards, pets, rides: finding and holding people, objects and vehicles (8)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| GLOBAL_TYPES | global | 2 PC patterns | shoprooms.rs |
| SCRIPT_ENTITIES | global | 2 PC patterns | shoprooms.rs |
| TASK_PIN | func | WAITS for a test in the game: 0x3403770 (holder, task): drops an id the holder has, adds the task to the thread's table (TLS block -0x198, +0x15a0; PC +0x1608) through 0xF797C0 and writes the new id to the holder's first u32 | shopair.rs, shopbribes.rs, shopcruise.rs, shopdealer.rs and 13 more |
| TASK_UNPIN | func | WAITS for a test in the game, with TASK_PIN: 0x32AC250 (holder), 246 callers: nothing if the first u32 is 0, else drops that id from the same table through 0x11AFE90 and clears it. 0xA4E110 does the same, 64 callers | shopair.rs, shopbribes.rs, shopcruise.rs, shopcruisecrew.rs and 15 more |
| THREAD_VTABLE_BASE | vtable | 2 PC patterns | shoprooms.rs |
| THREAD_VTABLE_POOLED | vtable | 2 PC patterns | shoprooms.rs |
| THREAD_VTABLE_STORY | vtable | 1 PC patterns | shoprooms.rs |
| VEG_MODIFIERS | global | 2 PC patterns | shopgrass.rs |

## 4. hud: Hints and notices on screen (3)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| HANDLE_POOL | global | 1 PC patterns | shophud.rs, shoprooms.rs |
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
| SCRIPT_OWNER | func | 1 PC patterns | shopcruisecar.rs, shopphotos.rs, shoprooms.rs |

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

## 6. lot: Parking lot: paint, mods and number plates (9)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| MOD_COMPONENT | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs, shoplottest.rs |
| PLATE_APPLY | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |
| PLATE_DATA | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |
| PLATE_GET | lot | PC address only | shoplotcopy.rs |
| PLATE_SET | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |
| SHADER_COMPONENT | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |
| STATES | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |
| VEHICLE_EXTENSION | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs |
| VEHICLE_OF_HANDLE | lot | PC address only | shopgallery_cars.rs, shoplotcopy.rs, shoplottest.rs |

## 6. piece_boxes: Size of furniture pieces (2)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| BOX_ASK | func | 2 PC patterns | shoppiecebox.rs |
| BOX_OF | func | 2 PC patterns | shoppiecebox.rs |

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
