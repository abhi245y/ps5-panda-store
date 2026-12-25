# The next runs in the game

Story mode only. Before each: klog on, the nine save slots compared with the backup, no `stop` file. After each: "hook removed" in the log,
a picture, the saves compared again. Two crashes of the same kind end that path.

| Run | phonemod.ini (with `LARP_SHOP=1`) | What is new in it | Passed when |
|---|---|---|---|
| 1 | `LARP_PARTS=modsave,testmove,shophelp,tellmoney`, `LARP_TEST_MOVE=Peewees@15`, `PS5_SECONDS=60` | the test move; the text's shorter pause; the slowest part's name | the log says "there, at ..."; the player can walk after it; the text stays without a blink of a second; "slowest tick so far" names a part |
| 2 | `LARP_PARTS=modsave,menu`, `LARP_TEST_KEYS=open@15\|close@20`, `PS5_SECONDS=30` | the second hook; the first drawing | one page is seen in a picture and gone after it; "drawn 1 times, failed at step 0"; "the screen's hook is out"; free memory as before |
| 3 | as 2, `LARP_TEST_KEYS=open@15\|down@17\|ok@19\|down@21\|ok@23\|back@25\|back@27\|r1@29\|close@31`, `PS5_SECONDS=45` | pages in turn | each page in a picture; texts fit their places; free memory does not fall from page to page |
| 4 | as 3 with `shopnames,shopphone`, first key after 40 s | the game's names and prices | real car names; $5,077 at the top |

Run 1 is done and judged before run 2 is loaded: only run 2 to 4 have the second hook.

If the log says that a hook stays in: load nothing more, close the game normally.
