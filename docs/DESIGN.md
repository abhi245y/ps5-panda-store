# The mod outside, a helper inside

Decided 2026-12-24. Reason: GTA VI has about 2 MB of memory left, the mod needs 12 MB and a heap.

- **Payload**, `ps5-panda-store.elf` (its own process, plenty of memory): all of PandaMart: shop, prices, layouts, saves, settings, threads.
- **Helper** (in the game, well under 1 MB): the script hook, calls of game functions, writes to the game. No shop logic.
- **Channel**: a small piece of shared memory with one question and one answer at a time.

One step of the mod: the game's script thread enters the helper, the helper tells the payload "a tick". The payload runs the
mod's tick and sends each game call back to the helper, which makes it on the script thread and returns the result. "Tick done"
lets the game go on.

## Why it fits this code
- Nearly every game function goes through `shop::call`, and memory is mostly read through the host's `safe_read`. These two become messages.
- Stand-in game, all 27 parts on, nobody shopping: about 970 calls a second, about 4 per tick. Building a room makes many more: not measured.
- The payload has its own heap, thread stacks and folder listing, all of which are short or refused in the game.
- If the payload crashes, the helper stops waiting and the game goes on. Today a crash of the mod is a crash of the game.

## How it is solved (`ps5/split/`)
- `channel.rs`: the shared memory, 4 MB, at the same address on both sides. One side has the turn at a time.
- `helper.rs` (game): gives the payload a tick at each hook call and does its requests on the script thread: call a native, call a
  function, read, write, lock, unlock. No heap, no shop logic.
- `outside.rs` (payload): `shop::call`, the direct function calls (`modaddr::function` hands out stubs), `shop::look` and
  `shop::put` become requests.
- **Addresses as arguments**: the work thread's stack lies in the shared memory, and so does what the mod keeps for the game
  (`shop::cells`, `kept`, `kept_bytes`). An address in there means the same to the game. A native that changes something the mod
  stores elsewhere gets a copy on that stack (`shop::call_on`, `shop::unpin`). **Rule for new code:** never pass the address of a field
  of a stored structure, of a Vec, or of a constant.
- **Time**: a hook call waits 3 ms at most, then the mod's tick goes on at the next call.
- **What the payload owes the game**: a lock it took, or a cell it changed for a moment (`shop::with_cell`, the script frame). Until that is
  settled the helper stays in the hook call. If the payload ends, panics or is silent for 100 ms, the helper gives everything back
  itself and takes no more requests.
- **One script**: what a tick makes belongs to the script it runs in, and rooms ask which script that is. A slow tick goes on only in
  hook calls of the script it began in. If that script has ended, any other finishes it after 2 seconds, and then
  `shop::same_script` is false and nothing is made.
- **One moment**: a slow tick goes on at a later hook call. What must happen in one script at one time runs in
  `shop::in_one_go` (the script frame of `with_program`): the hook call does not end before it.
- **Shutdown** (`payload/main.c`): the last tick ends, the hook comes out, the process is left by `_exit`. It does not wait for a mutex of
  the mod, because a stopped work thread may hold it for good, and it does not unmap the shared memory, where that thread's stack is.
- **Later** (`outside::later`): one native that the helper calls by itself after so many milliseconds, or at once when the payload stops or
  gives up. For what must be undone whatever happens: `testmove` asks for "let the player go" before it holds them still. While that is open the
  payload does not take the hook out.
- **A task moves** (`shoprooms::held_task`): the game's scripts make an object by a task, and the task lies in memory that is tidied up
  while it runs. The pin is a strong handle: it keeps the task, but not its place. (The game also has weak handles, which keep nothing.)
  A pin belongs to the script context of the worker thread it was made on, and a script's next call can come from another worker.
  **Rule for new code:** `start_task` and `ended` do all of this; where they do not fit, ask the pin's entry for the place before each look, never keep the address, ask it and give it back only in its
  own context, and look at the model of the object a task names before it is moved or deleted.
- **A piece is filed under its room** (`shoprooms::misfiled`): the game files an object by its point after each move. A point at a wall or in
  the floor can count as outdoors, and then the object is drawn from a few sides only. So a home's piece is made a little nearer the
  middle, put in its place, looked at once, and filed with the game's own function under the room if it is not. A piece that stays
  outdoors 0.8 m nearer the middle too belongs there (a porch).
- **Who makes the pieces of a room**: the script met most often. Others come by twice a second or end soon, and the game takes a script's
  objects away with it.
- **As nobody** (`native_as_nobody`, `later_as_nobody`): the game ties a screen fade to the script that asks for it, and that script may sleep
  while the player is indoors. The helper calls these natives as if no script were running, so any script's call can give the screen back.
- **The second hook** (part `menu` only): on the game's call that takes a screen movie. It draws the list in the shared memory (`paint.rs`)
  and leaves only after the helper has said that nothing shows any more.
- **The gym's hooks** (part `shoppacks::gym` only): at the start of the three functions by which the game's gym script gets a piece of the map.
  They call the game's own function first. Only where it has nothing, they offer the mod's piece of that kind nearest to the place, from a list in
  the shared memory (`gym.rs`). The list counts for two seconds: if the payload stops, the game gets its own answers again.
- **The menu's look** (`menu.rs`, `drawlist.rs`): the game's drawing calls that we use know one colour for each shape. A fade is a row of
  plain strips, at most `STRIPS` on one page. A shape with a negative corner radius is one of the special kinds: cross, fade, slant, tick.
  The texts use the game's own fonts 1 (plain), 16 (headings) and 3 (prices).
- **If the payload dies** while the hook is in: the helper gives back what was owed within 0.1 s and from then on only passes calls on.
  Close the game normally; do not start the payload again before that. If a game function itself never returns, nothing outside can
  help: that is so on the PC too.
- **In the game** (`helper/`): the hook and `helper.rs`, 32 KB with its data, only `core`, no heap, no thread-locals. At the first hook call
  it maps the payload's file `/data/pandamart/split-PROCESS.bin`, which is the shared memory. A panic in it would end the game, so the build fails if any code there can panic.
- **The payload** (`payload/`): the loader, the whole mod as an ordinary program, the log. `ps5/docker/local.sh player` builds it.
- **Money**: changes that belong together are one request (`shop::put_all`): all of them or none.
- **No panic passes through a stub**: on a refusal the work thread stops for good, the rest of the payload lives on and takes the hook out.
