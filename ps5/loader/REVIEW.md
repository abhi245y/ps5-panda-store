# Loader review, 2026-12-24

**Not independent.** Codex declines this part, agy has no quota until about 2026-12-28. This is the author's own line by line reading of
`common.h` and the two loaders that use it. An outside review is still to be done before anything is given to other people.

Checked: every way out after the hook went in, broken or slow connections, the game closing at any moment, wrong versions, a second mod.

| Case | What happens |
|---|---|
| Any failure before the hook | The loader stops. At most an unused, never called image stays in the game until it closes. |
| `hook_in` reports a failure although the write arrived | `take_out` runs all the same and checks the five bytes. |
| Connection lost while the hook is in | `take_out` opens a new one and tries again, then says plainly that the hook is still in. |
| A game thread sits between the call and the first counted instruction | The image is never unmapped, so it still finds its code. |
| The game is closed or crashes meanwhile | `alive` asks the kernel, not the debug tool. Nothing is written afterwards. |
| The debug tool hangs | Each step gives up after 5 s. The alarm ends the loader only after all waits together. |

Known and accepted:
1. If the loader itself is killed, the hook stays in and the mod goes on without supervision until the game closes.
2. The in-game test keeps 16 MB of shared memory mapped if it is stopped between two steps. Closing the game frees it.
3. The hook's four bytes are written while the game runs. They lie on a four-byte boundary, and one aligned write is not seen in halves.
   This relies on the debug tool writing them at once; it has worked in every run so far, but is not guaranteed by its documentation.

With the split design (../DESIGN-split.md) case 1 gets better: the helper only waits 3 ms at most and then lets the game go on.
