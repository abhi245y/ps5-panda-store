# The shop's menu on the PS5

State, 2026-12-26: written, tested against a stand-in screen, **not yet seen in the game**.

## How it works

1. The pages are PandaMart's own: `crates/larp-hle/src/settings/phoneapp.rs` builds a `Page` (title, tabs, rows with
   prices, notices) from the shop's data and takes key presses. Nothing of that was written again.
2. On the PC a painter makes a picture of the page for the phone's screen. That needs a texture in the game's memory; on
   the PS5 only about 2 MB are free there. So `mod/src/menu.rs` turns the page into a **list**: boxes and short texts
   on a 1920 x 1080 screen (`split/drawlist.rs`), at most 128 boxes and 72 texts.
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

KEYS stays a clean-room project: nothing of PandaMart goes there.

## Trying it without a PS5

- `mod/test-split.sh modsave,menu` runs the pages, the list and the helper's drawing with a stand-in movie
  (`mod/src/fakemovie.rs`), which stops at anything the real one could not use and at anything still on the screen at the end.
- `PS5_LISTS=folder` keeps every list, `tools/drawlist.py` makes pictures of them. `PS5_KEYS` says what is pressed.
- In the game: `LARP_PARTS=modsave,menu` and `LARP_TEST_KEYS=open@20|down@22|ok@24|back@27|close@30` in phonemod.ini.

## Not there yet

- **The controller.** Presses come from the test keys only. The game must not act on a press that the menu takes, so this is a step
  of its own. Two ways: the scripts' own natives (DISABLE_CONTROL_ACTION, IS_CONTROL_JUST_PRESSED), which end by
  themselves with the payload, or a hook on the reading of the controller, as KEYS has. The first is to be tried first.
- **Buying and settings.** A press that would buy, open a link or change a setting is left out (`menu.rs`, `allowed`),
  until money is proven to go the right way.
- **Photos.** They need textures in the game's memory.
- **Show on the map** (a waypoint to the chosen place): the markers are on the map already; the button is left out with the others.
- Text widths are estimates of the game's font. After the first picture from the game: compare and correct `width`.

## What FruitBasket would make easier

FruitBasket (GPL-3.0; notes only, no code of it is here) lets a mod add a real app to the game's phone: lists, focus, buttons,
back and sounds come from the game. With it this file's points 2 to 4 and the controller would not be needed, and the shop would
look as on the PC. Against it: the player needs FruitBasket as well, and its licence question (PLAN.md, "Licences") is the
owner's to decide.
