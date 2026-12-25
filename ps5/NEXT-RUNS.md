# The next runs in the game

Story mode only. Before each: klog on, the nine save slots compared with the backup, no `stop` file. After each: "hook removed" in the log,
a picture, the saves compared again. Two crashes of the same kind end that path.

| Run | phonemod.ini (with `LARP_SHOP=1`) | What is new in it | Passed when |
|---|---|---|---|
| 1 | `LARP_PARTS=modsave,testmove,shophelp,tellmoney`, `LARP_TEST_MOVE=Peewees@15`, `PS5_SECONDS=60` | the test move; the text's shorter pause; the slowest part's name | the log says "there, at ..."; the player can walk after it; the text stays without a blink of a second; "slowest tick so far" names a part |
| 2 | `LARP_PARTS=modsave,menu`, `LARP_TEST_KEYS=open@15\|close@20`, `PS5_SECONDS=32` | the second hook; the first drawing | one page is seen in a picture and gone after it; "drawn 1 times, failed at step 0"; "the screen's hook is out"; free memory before, at the drawing, and 10 s after it |
| 3 | as 2, `LARP_TEST_KEYS=open@15\|down@27\|ok@30\|down@33\|back@36\|r1@39\|close@50`, `PS5_SECONDS=60` | six drawings (ten is the limit in this build) | each page in a picture; texts fit their places; what a drawing takes comes back, or the menu stays small until that is solved |
| 4 | as 3 with `shopnames,shopphone`, every key 25 s later | the game's names and prices | real car names; $5,077 at the top |

Run 1 is done and judged before run 2 is loaded: only run 2 to 4 have the second hook.

If the log says that a hook stays in: load nothing more, close the game normally.

What one drawing takes, on the copy of the game's memory (2026-12-26): 125 KB stay after the first page, 132 KB at the most at one moment; about
10 KB more after each further one, 240 KB after 13. The copy has no picture thread, so only the game can show whether those 10 KB come back.
"Free memory" in the log is the game's flexible memory. The display's own heap is another one, and it may not show there.
