# The mod outside, a helper inside

Proposed by the owner, 2026-12-24. Reason: GTA VI has about 2 MB of memory left, the mod needs 12 MB and a heap.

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

## How it is solved (`split/`)
- `channel.rs`: the shared memory, 1 MB, at the same address on both sides. One side has the turn at a time.
- `helper.rs` (game): gives the payload a tick at each hook call and does its requests on the script thread: call a native, call a
  function, read, write, lock, unlock. No heap, no shop logic.
- `outside.rs` (payload): `shop::call`, the direct function calls (`modaddr::function` hands out stubs), `shop::look` and
  `shop::put` become requests.
- **Addresses as arguments**: the work thread's stack lies in the shared memory, and so do the structures the mod keeps for the game
  (`shop::cells`). An address in there means the same to the game. Addresses of anything else (heap, constants) are found by the
  stand-in test and reported as UNMARKED ADDRESS. It sees arguments only, not addresses inside structures.
- **Time**: a hook call waits 3 ms at most, then the mod's tick goes on at the next call.
- **Locks**: while the payload holds a lock of the game the helper stays. After 100 ms without an end it gives the locks back itself and
  takes no more requests, so a crashed payload cannot freeze the game.

## Still open
1. Whether the PS5 lets the game map the payload's memory, and how fast an answer comes: `ingame/`, not run yet.
2. Structures that hold addresses of other structures: to be read through one by one (`shoplook`, `phonegrid`, `shopmoney`).
3. Callbacks and hooks that the game itself calls (names, HUD) stay off until the helper has a part for them.

## Order
1. Measure the channel (test ready). 2. Helper and payload with only the tick, player and position. 3. The whole mod with all parts
off. 4. Pointer arguments, with a check that refuses an unmarked one. 5. Parts, one at a time.

If shared memory is refused: the payload can still read and write the game through the kernel as the debug tool does, slower.
The other way, the whole mod inside the game in borrowed memory, stays possible only if the 16 MB test passes, and keeps the
heap and thread limits.
