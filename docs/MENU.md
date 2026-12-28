# The shop's menu on the PS5

State, 2026-12-26: **seen in the game** (build 7127da6, runs 2 to 4 in diary/RUNS.md): pages, real names, real prices, $5,077. Driven by test
keys only; nothing can be bought. Since then, not yet on the PS5: the second window, the game's own button pictures, the vehicle values.

## How it works

1. The pages are PandaMart's own: `crates/larp-hle/src/settings/phoneapp.rs` builds a `Page` (title, tabs, rows with
   prices, notices) from the shop's data and takes key presses. Nothing of that was written again.
2. On the PC a painter makes a picture of the page for the phone's screen. That needs a texture in the game's memory; on
   the PS5 only about 2 MB are free there. So `mod/src/menu.rs` turns the page into a **list**: boxes and short texts
   on a 1920 x 1080 screen (`split/drawlist.rs`), at most 160 boxes, 96 texts,
   24 button pictures and one photograph.
3. The list lies in the shared memory. The helper in the game (`split/paint.rs`) reads it and puts it into the movie
   of the game's own on-screen display: one `flash.display.Shape` for the boxes, one `flash.text.TextField` per text.
   The helper knows nothing of the shop; what it keeps lies in the shared memory too, so the menu takes none of the
   game's own memory except what the movie itself needs for its objects.
4. It is drawn only inside the game's own call that takes that movie (a second hook, put in only when the part `menu`
   is named). There the movie is the game's to change. Never from a script.

The hook leaves only after the helper has said that everything is hidden (`leave`, `left`). If the game does not take that movie
within two seconds, the hook stays in, hides the menu at the next chance and from then on only passes calls on.

It goes away by itself: when the payload has given no sign for half a second, when the game's scripts sleep (pause
menu), when the payload leaves, and for good when one step fails. A step of hiding that fails is tried again ten times a second.
If the payload loses the movie or finds another one, the one drawn in is cleared first; until the game takes that one again nothing is drawn. Another movie (after a reload) means new objects;
the old ones are not touched.

## When and on which thread

Everything that touches the display (draw, hide, clear on leaving, on silence, on a lost display) goes through `paint()`, and that has one caller:
`screen_hook`, in the game's own slot 0xa2caff0, right after the game's function 0x1753b30 took the movie of the on-screen display. KEYS draws
in the same slot at the same moment. The payload only writes a list and a flag; the script hook never touches the display. If the game does not
take the movie any more, nothing is done to it, also not to hide.

Two checks that KEYS does not have (2026-12-26):

- *Alone with it.* The lock of this movie is an empty one (0x12d0 only returns), so taking it keeps nobody out. But the game writes down which
  thread has it (+0x20) and how often it is taken (+0x28). Only when that is this thread and once, anything is done; else it waits for the next
  time and counts it ("not alone with the display").
- *The tree is whole.* After the first shape is added, its node must be in its parent's list. If not, step 12: that shape is not touched again and
  nothing is drawn any more in this run. This looks after the adding; whether the adding itself is right is the game's own work.

## Sources

The way through the display's movie, the five functions, the place of the hook and the way to find the movie are from the
owner's own project KEYS (`ps5-homestead`: ENGINE.md, GAME-UI.md; facts and notes, own code here). Checked again here:

| What | Offset (01.002.001) | Checked |
|---|---|---|
| Hook's place in the data; function that takes a movie | 0xa2caff0; 0x1753b30 | in five memory copies the place holds that function; it takes one argument |
| Object by name, create, get, set, call | 0x8ddf110, 0x1d4f9b0, 0x1d49810, 0x1d4c170, 0x1d516d0 | first bytes; the payload compares them before each run. "Object by name" was run on a memory copy (`tools/emulate.py`) and found the movie's root |
| List of movies | 0xe76f4d0 | in the whole memory copy exactly one movie has the display's file name and 10 or more children |

| Button pictures; loader and address of a picture | class names; `img://` | KEYS' `image/pad_glyphs.inc`, `image/ui.c`, ENGINE.md 95 to 146 |
| Handling table, its parts, weight | 0xc57ee48 | ML6 `include/gta6/handling.h` (MIT); read in the memory copy |

KEYS stays a clean-room project: nothing of PandaMart goes there.

## Trying it without a PS5

- `mod/test-split.sh modsave,menu` runs the pages, the list and the helper's drawing with a stand-in movie
  (`mod/src/fakemovie.rs`), which stops at anything the real one could not use and at anything still on the screen at the end.
- `PS5_LISTS=folder` keeps every list, `tools/drawlist.py` makes pictures of them. `PS5_KEYS` says what is pressed.
- In the game: `LARP_PARTS=modsave,menu` and `LARP_TEST_KEYS=open@20|down@22|ok@24|back@27|close@30` in phonemod.ini.

## The second window

Beside the list stands what the cursor is on: photograph, name, price, facts, the shop's text. On an entry's own page it leaves out what the page
says already. It is as tall as its contents. `Chosen` (settings/phoneapp.rs) gives the shop's part, `mod/src/specs.rs` the game's:

| Shown | From | Backed by |
|---|---|---|
| Class | `GET_VEHICLE_CLASS_FROM_NAME`, called | run on the memory copy for all 147 vehicles of the list; the names of the classes are ours, by what is in each (6: Banshee, Comet, Elegy; 14: Dinghy, Squalo). 0 is also "none": not shown |
| Top speed | handling part 0x6fdd2f18, +0x9c, then the curve of `GET_VEHICLE_ESTIMATED_MAX_SPEED` (0x6db4ec0) | that function reads this very field; its curve's points are 100, 200, 260 and 300 mph in m/s, so the unit is sure. A Comet: 174 mph. Boats and aircraft go another way in it (0x81026f0), not read yet: not shown |
| Weight | handling part 0xb4e0f8b0, +0x8 | ML6's `handling.h` (MIT) names it, "pushed to physics at spawn"; the numbers fit (bicycle to bus) |

The handling table: a pointer at 0xc57ee48, the count (1,098) 8 behind it; an entry has the model's joaat at +8. The whole table is always in memory.

**Not shown: acceleration, braking, grip.** The numbers are there (engine part 0x88d3a1a3: +0x20 looks like torque in Nm, 705 for a Comet and 36 for a
Sanchez; part 0xedf48412 +0xb4 looks like braking), but no function was found that says so, and the list of natives has none for them. The
game was not seen to show such bars anywhere. Until one of that is found they would be guesses under a sure name. `GET_VEHICLE_MODEL_NUMBER_OF_SEATS` gave
6 for a Comet on the copy: not used either.

## The buttons' pictures

The class `platform_ps5.input_icons.Main_Button_<n>` in the display's movie, as KEYS found and showed them on a PS5: 30 cross, 31 circle, 34 L1, 36 R1.
64 of the movie's units wide. Each clip stays at one address and is used again; when the movie does not give one, `no_icons` says at which step and the
payload draws its own. On the memory copy the game's function answers yes and gives nothing back for this class (step 2), as for the picture loader:
only classes that were in use when the copy was made can be created there. So that way back is what the copy proves; the pictures themselves only the PS5.

## Photographs

- **The game has none for this.** Its item database (`_ITEMDATABASE_FILLOUT_UI_DATA`, the table at [0xdcedb10]+0x110) has pictures for 3,742 of 22,412
  items, for none of the shop's 147 vehicles, 61 buildings and 32 pets.
- **PandaMart's release has them**: `PandaMart-v8.zip`, folder `plugins/catalog`: 147 vehicles, 89 buildings, 32 pets and a few more, mostly 640 x 360 PNG, each
  named by the item's key. The player would copy that folder to the PS5, as on the PC. Nothing of it is in this repository. Its NOTICE.txt names no
  licence for the photographs: they are pictures of the game, so they are not passed on by us. Without the folder the window has no picture.
- **In memory** one is 640 x 384 dots as BC1 in 4 KB tiles, 120 KB, in direct memory.
- **The way** (`mod/src/photos.rs`; KEYS', tried on a PS5): direct memory, a texture (0x1bcbcd0), a dictionary for it (0x3fcf5d0, 0x3fcfb00), then
  `flash.display.Loader` with `img://<dictionary>/<texture>`. A loader keeps its picture for good. The calls run in the same hook call of a script as all others;
  the thread cells these functions use fill themselves (read in the program).
- **Memory.** The largest free piece of direct memory measured in the game was 1 MB (diary/PLAN.md, 2026-12-24, one moment). KEYS asks for 9.4 MB and got it on
  some starts, on others not. So this asks once for 256 KB: two places, each with one texture made once. The next photograph is written into the place that
  is not shown. Nothing is given back while the game runs, so nothing can point at memory that is gone. A new start in the same run of the game finds its
  dictionary again and takes the places over. Refused, or anything looks different from KEYS' notes: no photographs in that run, the rest of the menu stays.
- **Only the PS5 can answer** whether the new dots show in a loader that already has its picture: KEYS never wrote over a texture in use. The third photograph
  of a run is the first that needs it. If the old one stays, the way out is a texture for each photograph shown.
- **The file:** `tools/photos.py` makes `photos.bin` (30 MB, 246 photographs: vehicles, buildings, pets and the few others) out of the release's `catalog` folder, on the
  laptop. It belongs into /data/pandamart. Neither goes into this repository, and whether it may go out with an alpha is a question for the user (diary/PLAN.md).

## The controller: design

In the code since 2026-12-27 (`split/pad.rs` in the game, `mod/src/hands.rs` in the payload), tried in the game with a virtual pad in run 12b. The user has seen pictures of the menu
and wants this before homes and businesses. `LARP_PAD=look`: the hook only counts. `LARP_PAD=on`: the menu takes the pad while it shows. Neither: no hook.

**Where.** The game reads each pad at 0x84123b0 through the import slot 0xa3ea780 (one other caller, 0x6f52802). Its caller takes the answer 0
as "well" and then looks at "connected" (+0x4c): the kind that gives the present state, not a count of readings, so the name noted earlier, scePadRead, was wrong. Replacing that pointer is a
change of data, like the two hooks that are there. KEYS has the same place. The other way, the scripts' `DISABLE_CONTROL_ACTION`, is given up: the
control's numbers are not known for the PS5, a late tick lets a press through, and in the pause page no script runs at all.

**Who decides.** The hook, inside the game, alone: the payload is outside and may answer late. It calls the game's own function first and then either
passes the pad on or gives a neutral one: no buttons, both sticks in the middle, triggers 0; touch and motion as they are.

| It gives a neutral pad only while all of this is true | So it ends by itself when |
|---|---|
| the payload's flag "menu has the pad" is set | the menu closes |
| the payload's beat is younger than 500 ms | the payload hangs, is killed, or the game's scripts sleep (pause, loading) |
| the menu really shows (`painted` is not 0) | nothing is on the screen, for whatever reason |
| the pad is connected and the call went well | it is unplugged: passed on as it is. One bad reading forgets nothing |
| it is the pad last used | another one is never touched while the menu is open; if this one is gone, the next that is used takes its place |

**Presses for the menu.** The hook adds newly pressed buttons to a word in the shared memory and never takes one out; the payload swaps it for 0 at its tick. So
a short press between two ticks is not lost. Held directions repeat as on the PC (phoneapp.rs).

**The four cases from the review of 2026-12-26** are solved, each with a test in `pad.rs`: what is hidden belongs to its own pad; the two seconds count from
the closing, whatever reading comes first after it; only the payload empties the word, before an opening; a pad that never had the menu has nothing hidden.
Two threads at once: one waits a moment, and if it cannot be known whose the reading is, the game gets a pad at rest, never a press of the menu.

**A press is for the page the player sees.** The payload takes a press out of the word only when the helper has drawn the newest list; if that takes 2 s the menu
closes and the pad goes back. A second press on "Buy" while a purchase is under way is left out; on the PC it is kept and buys again.

**Whose function is in the slot.** The value differs from start to start. The payload puts its hook in only if the value lies in the code of `libScePad.sprx`;
after another mod, or a run that was killed, there is no controller for the menu and the log says so.

**Giving back.** After the menu closes the buttons, sticks and triggers that are still in use stay hidden until each was let go once, at the longest 2 s. Else the circle that closes
the menu would also act in the game.

| Case | What happens |
|---|---|
| Death, arrest, a cutscene, a change of player, getting into a car | the payload sees it within 0.2 s, closes the menu, gives back |
| A mission starts, a phone call | not seen (none of the known natives tells it): the player closes with circle; a cutscene closes it |
| Pause menu | cannot open while the pad is taken. If the system opens it: no beat, given back after 500 ms, the menu hides |
| PS button | the system takes that itself, the hook does not touch it. What is still down when its panel closes is no press for the menu |
| Payload stopped in order | flag off, buttons let go or 2 s, pointer put back, only then the helper goes: the same order as the screen's hook |
| Payload killed | the beat stops, given back after 500 ms; the hook stays and only passes on |

**Opening.** On the PC the page opens with the phone. Here two buttons together open it and close it, `LARP_PAD_OPEN=r3+down` until the user chooses (right is "detonate explosives" on foot) (KEYS has
L3+R3). The game sees those two as well, once, when it opens. It opens only on foot, alive, free, in no cutscene; when that ends the menu closes.

**Seen in run 12a:** 30 readings a second of one pad, never two at once, from many threads. A reading counts only when no newer one of that pad has begun
(`turn` in pad.rs). Not seen: the system's bit 31, and whether 0x6f52802 reads as well.

## Old drawings

On the stand every further drawing leaves about 10 KB. In the game they should come back: the display keeps versions of its tree (holder +0x5330). 0x1193730
closes one, the drawing thread takes it (0x4f9600), and the next close frees what was drawn (0x509370). The stand has no drawing thread, so there nothing is
freed. In the memory copy the thirteen screen movies hold 3 to 5 versions each after up to 9,064. **In the running game they do** (run 5, 2026-12-26): four versions kept all the
time, the count of freed ones going up, and the displays' heap at 3,784 KB before, 3,957 KB with the first page, 3,927 to 3,984 KB over seven drawings.
After closing 3,982 KB: about 190 KB stay. By the code that is one block and not one for each opening: the helper makes a text, a box, a button and a
picture once for each of the display's movies, hides them on closing and uses the same again (`paint.rs`, `Own`). Run 6 opens and closes several times to show it.
The limit of 10 drawings a run is gone since then; less than 1 MB of free memory still stops all drawing.

## The 39 ms tick

One tick of run 4 took 39 ms. It is the payload's own time, mostly the first reading of the state files (32 ms, once). The game does not wait for it: at most 3 ms, then it goes on
without the mod ("went on without the mod" in the log). Nothing to change.

## Not there yet

- **The controller** works in the game with a virtual pad (run 12b); the real one is not tried yet: "The controller: design" below.
- **Buying and settings, all but two.** Select works for road vehicles ("Buy", "Buy another") and for the list in My Vehicles (refresh, next,
  previous); not yet pressed in the game. Every other row that would buy, call, open a link or change a setting is grey, says "Not in this test version yet"
  and its press is left out (`menu.rs`, `works`). One part after another is let in there once it is proven.
- **Photographs** are built and not yet tried on the PS5: "Photographs" above.

## What FruitBasket would make easier

FruitBasket (GPL-3.0; notes only, no code of it is here) lets a mod add a real app to the game's phone: lists, focus, buttons,
back and sounds come from the game. With it this file's points 2 to 4 and the controller would not be needed, and the shop would
look as on the PC. Against it: the player needs FruitBasket as well, and its licence question (diary/PLAN.md, "Licences") is the
owner's to decide.
