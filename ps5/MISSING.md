# Places still to find on the PS5

Made by `tools/missing.py`; do not edit. An address goes into `data/ps5-internals.tsv` (or `ps5-natives.tsv`) only
with proof, see PORTING.md. Until then the mod refuses the place, says `modaddr: missing NAME` in its log and goes on.

89 open. Search order: 1 first.

## 1. money: Charging and paying money, reading the balance (4)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| BANK_FIGURE | func | The mod only checks its first bytes, never calls it. PS5's own: 0x3BA9430. The byte check in shown_bank() needs a PS5 version | shopmoney.rs |
| BUCKET_COUNT | func | WAITS for ENTITY_OF: 0x1ADDB30 (entity, item, bucket), called with currency_cash and both of the PC's bank buckets in 0x3BA93F0 and 0x1ADDA40 | shopmoney.rs |
| ENTITY_OF | func | SHAPE DIFFERS: 0x1ADFF60 (handle) returns a holder; the entity BUCKET_COUNT takes is at its +0x18. tools/live.py repeats the lookup | shopmoney.rs |
| FIND_ITEM | func | SHAPE DIFFERS: 0x30D2630 (list at inventory +0x10, id as two swapped u64 values), not a pointer to the id | shopmoney.rs |

## 1. shop: Buying: the player's inventory, prices, the check for free room (4)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| FIND_REQUEST | func | NOT FOUND: no function whose result is read at +0xec and +0x14 as on the PC | shop.rs, shopmoney.rs |
| ITEM_DB | global | WAITS for the live check: 0xDCF0030. The price natives and the game's other readers use the PC's three tables on it: +0x18/+0x20 rows 0x40, +0x30/+0x38 rows 0x28, +0x48/+0x50. Not 0xDCEDB10: that is another list (rows 0x68 at +0x58), used by FILLOUT_ITEM_INFO | garages.rs, shop.rs, shopgoto.rs, shopphone.rs |
| ROOM_CHECK | func | WAITS for a hook test: 0x56BA040 (op, result, ..). Holds the refusal code 0x18f226cb, starts with the PC's test of bit 0x40 at arg2+0x58, reads the count at op+0x20 and the item at op+0x38 as our hook does. The only other function with the code, 0x20CF530, calls it | shop.rs, shopmoney.rs |
| UNLOCK_GATE | func | NOT FOUND: the unlock list is 0xDCECD00 (UNLOCK natives). 0x24A9240 and 0x56C02C0 use it in the add path but do not take (key, mask*, result); it may be built into its caller | shop.rs |

## 2. map: Map markers (1)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| BLIP_POOL | global | WAITS for the live check: 0xE769488. REMOVE_BLIP, SET_BLIP_COORDS and 240 other places check a handle on it. Flags at +0x20 and mask at +0x28 (modaddr::POOL_*), a record's own handle at +0x140 as on the PC | shopgoto.rs, shophudprobe.rs, shopmap.rs |

## 2. names: Item names in the game's own words (4)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| LABEL_VTABLE | vtable | 2 PC patterns | shopnames.rs |
| TEXT_GET | func | 1 PC patterns | shopnames.rs |
| TEXT_MAKE | func | Lead: _CREATE_LOCALIZED_TEXT 0x8BC6C90 region calls 0x8BC7260 (out, two u32, 0, list): makes a formatted text, not the plain label string. Blips name a label as {u64 0, u32 hash} (0x21FEBF0) | shopnames.rs |
| TEXT_RELEASE | func | Lead: 0x21F4C60 (holder) releases the pointer a blip text holder has, through 0x3A4CA0 | shopnames.rs |

## 3. rooms: Rooms, staff, guards, pets, rides: finding and holding people, objects and vehicles (12)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| GLOBAL_TYPES | global | 2 PC patterns | shoprooms.rs |
| INTERIOR_POOL | global | WAITS for the live check: 0xC57ECE8. All 8 interior natives check a handle on it; same head as BLIP_POOL | shoprooms.rs |
| OBJECT_POOL | global | WAITS for the live check: 0xDCEBCB0 (type 4). 0x6B11960 looks a door's object handle up on it, flags +0x20, mask +0x28, stride +8 | shopdoors.rs, shoppiecesize.rs, shoprooms.rs |
| PED_POOL | global | WAITS for the live check: 0xDCECE80 (type 3, as the type bits of the player's handle 0x460001). 14 PED natives use it. Table by type 0xE799500, filled at 0x3E9F500 | shophangar_pickup.rs, shoplook.rs, shoppalmer.rs, shoprescue.rs and 1 more |
| SCRIPT_ENTITIES | global | 2 PC patterns | shoprooms.rs |
| TASK_PIN | func | NOT FOUND: must add to the table TASK_UNPIN's lead uses. 0x1249A10 adds one more use of an id; its callers 0x1249740 and 0x12484F0 copy a holder, they do not take a task. CREATE_OBJECT itself holds its task in another table, 0xABC2818 + 0x30 per context | shopair.rs, shopbribes.rs, shopcruise.rs, shopdealer.rs and 13 more |
| TASK_UNPIN | func | WAITS for TASK_PIN: 0x32AC250 (holder), 246 callers: returns if the holder's first u32 is 0, else drops that id from the thread's table (TLS block -0x198, +0x15a0; PC +0x1608) through 0x11AFE90 under a lock. 0xA4E110 does the same, 64 callers | shopair.rs, shopbribes.rs, shopcruise.rs, shopcruisecrew.rs and 15 more |
| THREAD_VTABLE_BASE | vtable | 2 PC patterns | shoprooms.rs |
| THREAD_VTABLE_POOLED | vtable | 2 PC patterns | shoprooms.rs |
| THREAD_VTABLE_STORY | vtable | 1 PC patterns | shoprooms.rs |
| VEG_MODIFIERS | global | 2 PC patterns | shopgrass.rs |
| VEHICLE_POOL_OWNER | global | WAITS for the live check: 0xD827180 (type 2 of the same table, see PED_POOL). An entity's type byte is at its +0x30 | shophangar_pickup.rs, shoplottest.rs, shoprides.rs, shoprooms.rs |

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

## 5. goto: Door states (1)

| Place | Kind | So far, or the way on PC | Used in |
|---|---|---|---|
| DOOR_TABLE | global | WAITS for the live check: 0xB053E48. The door natives' lookup 0x1FBD310 reads it as the mod does: mask +0, table +8, groups of 0x110 with 16 tags, id and record pairs from +0x10. A record's handle +0x2c, flags +0x34, ratios +0xea and +0xee, mode +0x100 (0x1FC2CA0) as on the PC | shopdoors.rs, shopgoto.rs |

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
