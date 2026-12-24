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

## What has to be solved
1. **Channel speed and whether shared memory is allowed at all**: measured by `ingame/` (not run yet).
2. **Pointers as arguments**: about 225 places (a rough count by text search) pass the address of a text or a result to the game. The game cannot follow
   an address of another process. They have to travel in the shared memory, and results have to come back.
3. **Direct reads and writes of game memory** outside `safe_read`: each is to go through the payload's own reading or the helper.
4. **Callbacks and hooks that the game itself calls** (names, HUD): that small part has to stay in the helper.
5. **Time**: the helper waits a fixed time at most per tick, then lets the game go on. A late answer must be recognised and dropped.

## Order
1. Measure the channel (test ready). 2. Helper and payload with only the tick, player and position. 3. The whole mod with all parts
off. 4. Pointer arguments, with a check that refuses an unmarked one. 5. Parts, one at a time.

If shared memory is refused: the payload can still read and write the game through the kernel as the debug tool does, slower.
The other way, the whole mod inside the game in borrowed memory, stays possible only if the 16 MB test passes, and keeps the
heap and thread limits.
