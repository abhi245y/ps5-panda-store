# The next runs in the game

Story mode only. Before each: klog on, the nine save slots compared with the backup, no `stop` file. After each: "hook removed" in the log,
a picture, the saves compared again. Two crashes of the same kind end that path.

| Run | phonemod.ini (with `LARP_SHOP=1`) | What is new in it | Passed when |
|---|---|---|---|
| 1 | `LARP_PARTS=modsave,testmove,shophelp,tellmoney`, `LARP_TEST_MOVE=Peewees@15`, `PS5_SECONDS=60` | the test move; the text's shorter pause; the slowest part's name | the log says "there, at ..."; the player can walk after it; the text stays without a blink of a second; "slowest tick so far" names a part |
| 2 | `LARP_PARTS=modsave,menu`, `LARP_TEST_KEYS=open@15\|close@20`, `PS5_SECONDS=32` | the second hook; the first drawing | one page is seen in a picture and gone after it; "drawn 1 times, failed at step 0"; "the screen's hook is out"; free memory before, at the drawing, and 10 s after it |
| 3 | as 2, `LARP_TEST_KEYS=open@15\|down@27\|ok@30\|down@33\|back@36\|r1@39\|close@50`, `PS5_SECONDS=60` | six drawings (ten is the limit in this build) | each page in a picture; texts fit their places; what a drawing takes comes back, or the menu stays small until that is solved |
| 4 | as 3 with `shopnames,shopphone`, every key 25 s later | the game's names and prices | $5,077 at the top; the names were found (163 in the log) but not shown: they came only after all 722 rows, and the run ended before |

**All four passed in the night of 2026-12-26** (run 1 with 16b7434, runs 2 to 4 with 7127da6): 1, 6 and 6 drawings, none refused, both hooks out, slowest
ticks 7.6, 8.9 and 39.4 ms, map, weapon wheel and phone whole afterwards, $5,077 before and after, all nine save slots the same.

| Next | phonemod.ini | What is new in it | Passed when |
|---|---|---|---|
| 5 | as 4, in a build with the early names; `LARP_TEST_KEYS=open@70\|down@80\|ok@90\|down@100\|down@110\|back@120\|r1@130\|close@150`, `PS5_SECONDS=165` | the second window; the game's button pictures; the game's names; the display's heap in the log | 7 drawings, none without a press; window, pictures and names ("Avarus", not "avarus") are seen; the heap and the versions stop growing after a few drawings |
| 6 | as 5, with `photos.bin` in the folder and no limit of 10 | photographs, 256 KB of the game's direct memory; the second use of a place; closing and opening again | 30 pages in at least three openings; the third and later photographs are the right ones; the displays' heap the same after each closing |
| 7 | a hook on the pad that only counts | after the user has seen the menu | the three open questions in ../MENU.md, "The controller" |

**Run 5 passed** (2026-12-26, 36e85e2): version accepted, 7 drawings, the game's names, prices and button pictures, $5,077, slowest tick 27.6 ms, both hooks out, no
crash, all nine save slots the same.

Before every run: `patch-server.elf` and `patch-web.elf` run on the PS5 (the user's repair for the game's closing error). They are never stopped by a test.

Only run 2 to 4 have the second hook, run 1 does not.

If the log says that a hook stays in: load nothing more, close the game normally.

What one drawing takes, on the copy of the game's memory (2026-12-26): 125 KB stay after the first page, 132 KB at the most at one moment; about
10 KB more after each further one, 240 KB after 13. The copy has no picture thread, so only the game can show whether those 10 KB come back.
"Free memory" in the log is the game's flexible memory. The display's own heap is another one, and it may not show there.

## Run 6, 2026-12-26 22:20, build 2643c1c: PASSED at the second start
- First start: ended after 60 s, before the first press. The settings asked for 275 s, that payload takes at most 180 and then runs 60. Since then
  the payload takes up to 600 s and the script that starts a run asks the build for its limit first.
- Second start, 178 s: 18 pages in three openings, none failed. The right photograph for each vehicle, also where a place was written over.
- 256 KB of direct memory given at the first request. Free flexible memory 2,048 KB all the time.
- All displays after closing 1, 2, 3: 3,975, 4,002, 3,987 KB: not growing, so the 190 KB are one lasting block.
- Slowest tick 35 ms (saves), menu 23 ms. Both hooks out, game closed without an error, all nine save slots the same.

## Run 7, 2026-12-27 01:22, build 512f4ea: ended after step 1, nothing moved
- Step 1, $100 out and $100 back: the game took both requests and refused both with 0xb1362542. Bank $5,077 before, between and after; all nine save slots same.
- The code means "not unlocked": before an add the game asks its unlock list (0xDCECD00, mask 8) about the item, and currency_cash is in the list without that
  flag. On the PC the hook UNLOCK_GATE says yes for the shop. Found in the program and shown on the memory copy: 0, with the flag set 1, afterwards 0 again.
- Proved in the game by this run: the lent price table, the added cost entries, sending a request, reading its end, a refusal without a loss.

## Run 8, 2026-12-27 02:23, build f756334: payments work, first purchase not started
- 7a: $100 out and $100 back, both accepted (state 5, code 0). Bank 5,077, 4,977 (twice), 5,077 (twice), the menu the same. Cash flags 0x96 before and, read again, after each.
- 7b: BMX refused by our own check before any payment, "vehicle storage is full". Run ended there. All nine save slots same; SAVEDATAPlayer and sce_sdmemory
  changed, as in runs 6 and 7 (run 6 asked for no money): probably the game's own writing, a guess.
- Memory copy: personal storage holds carbonrs (slot 0) and drafter (slot 1), the player's own.

## Run 9, 2026-12-27 03:07, build 8e501c6: the money comes back; first real purchase stopped by an old price

1. 9b, BMX for $300, treated as refused: $300 taken, $300 returned (both state 5, code 0), bank $5,077 as before.
2. 9c, Asterope GZ for $1,650: the game took $300, reported success, and the mod returned the $300. `0xab0603bc` in the log is the mod's own
   `PAID_SHORT`, no answer of the game. The vehicle was not asked for.
3. Cause: the mod was loaded a second time in one game session. The game's price table was still ours from 9b, our new records went behind the old
   ones, and the game used the first it found. The mod now starts from the game's own table at every load and puts it back when it ends.
   `prices_never_come_from_an_earlier_run` (fakesplit.rs) loads it three times in one game and fails without the fix.
4. Whether the game accepts an add straight into the garage is still open. 9d was not run. Storage, garage and the nine save slots as before.
5. Slowest tick 35 to 55 ms.

Run 10: a fresh game and one load only, step 9c.

## Run 10, 2026-12-27 04:33, build 7aa7806: the first purchase

1. 10c, a fresh game, one load: Asterope GZ for $1,650. The game took exactly that (bank $5,077 to $3,427) and accepted the add straight into the
   garage: record 7c12495f:6f7c5b35, slot 2255fa35. The game's own price table was put back at the end.
2. 10e, second load, look only: the car is in the garage, storage as before, the price table found was the game's own (25,064 entries).
3. Slowest tick 78 ms and 47 ms, no error line, nine save slots as before.

Open: the car was not seen in the game, only in its inventory; My Vehicles shows only its own first row; nothing was saved by us (the
game's autosave had it, see run 11).

**My Vehicles** was no fault: the page lists cars only after "Refresh parked list", and that button was locked. The purchase carries the mark the
list asks for (`flags 00000060` in 10c). On the memory copy the game counts the player's own two cars, so their pages say "Owned".

## Run 11, 2026-12-27 11:14, build 6cb377d: the car outlives closing the game

1. The purchase was refused, "No free garage spot": the car of run 10 was in the loaded game already, the bank at $3,427. Nothing was charged. So car and payment
   had been saved, by the game's own autosave, and came back after closing and starting. "Nothing was saved" under run 10 was wrong.
2. My Vehicles, "Refresh parked list": "Vehicle 1 of 1, asterope2", garage of house_20_6b73f22b, bay 1. The game counts 5 listings as owned.
3. The nine normal slots are equal by content. The game writes its autosave while it starts, and touches the times of all files.
Not tried: a save the player makes in the menu (with the next run that buys something, into an empty slot); walking to the car. Another purchase needs a free garage spot: the user's garage has one place.

## Run 12a, 2026-12-27 11:19, build c3b0a8e: the controller, only looking

1. The third hook went in and out; the game reacted to every button as usual. Named in the log: r3, down, left, circle, cross, touchpad, options, each pressed once
   or more. L3 did not arrive (the virtual pad had just connected again). Not pressed: the rest.
2. 30 readings a second, one pad, none failed, never two at once, but on many threads: 1,304 of 1,652 not on the first one. So readings have numbers since then
   (`turn` in pad.rs), and one after which a newer one has begun counts for nothing.
3. On foot the game has "detonate explosives" on the cross's right and the small map on down. So the menu opens with R3 + down, not right.

## Run 12b, 2026-12-27 11:52, build 85aba4b: the menu by controller, in the game

1. With the virtual pad: R3+down opens, the cross, L1, R1, Cross and circle do what they should, each press once; the page of a car with photo and price; circle on
   the first page closes. Lucia stays where she is meanwhile. The stick worked when tried 8 s after closing.
2. Second load: the payload stopped with its stop file while the menu was open. Gone within 3 s, camera and crouch worked right after.
3. 3,453 readings, none late, none two at once. Slowest tick 68 ms. No error line. The nine save slots as before.
Not tried: the real controller, the menu closing by itself (death, car, cutscene), Buy by controller, the system's panel while the menu is open.

## Run 12v, 2026-12-27 13:07, build 0d9770f: the PS5's own panel, and the controller lost (virtual pad)

1. PS button with the menu open: the PS5's panel lies over it. A press there moves nothing in our menu, circle leaves only the panel, the next press counts.
2. The pad taken away with the menu open: "Controller disconnected". Given back: the menu is still there, the same pad drives and closes it.
3. After each closing the camera followed the stick, tried about 2 s after. 7,055 readings: 363 with the system's bit, 182 failed (no pad), none late. Slowest tick 68 ms.
Not tried: car, death, arrest, cutscene and change of player in the game; a second, other pad.

## Run 12c, next: the user with the real controller

`runs/12c.ini`, 600 s, build 9c506e3 (before: 0d9770f), the parts of run 12b: buying is not loaded. Nobody presses but the user. To tell the user before: the mod ends by itself after
10 minutes and has to be loaded again.

## Runs 12w and 13a, 2026-12-27 15:28 to 15:35 (13.00, virtual controller): PASSED

12w, build 9c506e3, 90 s: open, down, up, Cross, circle, circle, each once; the camera follows after closing. Second load: ended by the stop file with the menu
open, gone when looked at 5 s later. No reading late. Slowest tick 67 and 68 ms. This build replaces 0d9770f for 12c.
13a, build 1c88ab9, looking only: 24 rows under Garages with names, prices and photographs, McClane Garage $4,400, the owned one "Yours"; a home's Buy says "Not
available yet". Slowest tick 69 ms. While the menu is up the game gets no input, so after about a minute it goes to its idle camera; a stick push after closing ends it.
Both: the nine save slots and the settings file the same, SAVEDATAPlayer and sce_sdmemory changed, the game closed without an error.
Buy looks active on cars and garages also when the part `buy` is not loaded; a press then does nothing.

## Run 13, the first garage: 13a passed (above), the rest not run

**Changed 2026-12-27, about 17:20, by the user: "You can add 100k to game save and then purchase all cars and bikes ... Then see if you can buy all homes and business".**
13b adds $100,000 instead of $2,000 ($3,427, then $103,427). 13c buys McClane Garage ($99,027 left) and, in the same load, one car of at most $5,000 into it. 13d as
below; if the game's list has no empty slot, no save by hand: the autosave kept the Asterope in run 11. 13e: bank, garage and both cars after a fresh start. Many
purchases only after that chain is clean, with a list first; the first purchase that does not end as planned stops the row.

Why: the user's one garage (Port Gellhorn Station Garage, one place) is full, so no second car can be bought. Item: **McClane Garage**, 54b80379, **$4,400** of
story mode money in the game's own price list, the cheapest of the 17. The bank has $3,427, so $2,000 is added first. Nothing of this is bought before the user
has tried the menu (12c) and says yes to exactly this purchase; the Coordinator gets item, price and place before.

| Step | What | Passed when | Stops the run |
|---|---|---|---|
| 13a, looking | a load without the parts `shopmoney` and `buy`: page Garages, details of McClane Garage | 17 garages with the game's names, McClane at $4,400 as in the game's own list, the owned one marked as owned; homes locked | another price; a garage missing; an owned one for sale |
| 13b, money | a fresh game; `runs/13c.ini`: `LARP_MONEY_TEST=income:2000@w19`, which needs the part `shopprobe` | bank $3,427, then $5,427, once | any other sum. No second try |
| 13c, buying | the same load as 13b (one load with buying for each game start, see run 9): the menu, McClane Garage, Buy, once | one charge of $4,400, one add request, bank $1,027, "owned" on the page; the log says that the item's unlock flag is as before | refused: the $4,400 must be back in the bank, once. No second try |
| 13d, the player's save | the user, or with the user's yes the virtual controller: the game's own Save, **into an empty slot only** | one new save, the nine others the same by checksum | no empty slot; any question about writing over a save; never Square in the list (it deletes) |
| 13e, after a restart | close the game, start, load the save of 13d; a load that only looks | the garage still owned, bank $1,027, the Asterope still in its garage | the garage or the money is not as saved |
| 13f, a second car | later and with its own yes: one car into the new garage | that car in McClane Garage, the Asterope where it was | refused: money back once |

Before 13a and before 13b a save copy of all slots; after 13c, 13d and 13e the comparison. The mod is not stopped while a purchase runs. To look at in the game after
13e, by the user: the garage's door opens. Open until 13c: whether the game takes a garage with the free cost record as it took the car (run 10); on the laptop this
cannot be tried, the memory copy has no prices and no answer to a request.

## Run 14, doors of places the user already owns: nothing is bought, not run yet

Neither `shopmoney` nor `buy` is loaded. Each a fresh game, by the virtual controller, one press at a time with a picture between.

| Step | What | Passed when | Stops the run |
|---|---|---|---|
| 14a | test move to the door of Port Gellhorn Station Garage (the first far move, 82 m so far); the line "Hold Triangle: Enter ..."; a tap; a hold: in; look; a hold at the exit: out | the line shows; a tap is the game's; the hold goes in, once; **the Asterope of run 10 stands there**; out again to the same place; the text is gone after the end | a fall; no ground; the game does something of its own with the hold; a black or empty room for more than 10 s |
| 14b | the same at the Leonida Keys Trailer, the first home | in and out, the room is whole | as above |
| 14c | as 14a, but at McClane Garage with the Primo of run 13 (settings `14c.ini`, 240 s) | the Primo stands there; out again to the same place | as above |
| 14d | right after 14c, the mod ended, the player before that garage: the game's own way in (its prompt), take the Primo, a few hundred metres, back | it drives, it goes back in | no prompt of the game; anything but the Primo; a police star; a crash |

**Results of 14c (2026-12-27, 23:31 to 23:47, build a592fb6):** the way in and out works, twice, no crash. **The Primo does not stand in
the garage** (second visit about 60 s, camera all round); from outside, the mod ended, the game offers no way in. So 14d was not possible.
Slots 1 to 10 unchanged. The mod's "Leave" line can be hidden by the game's own prompt: to be mended.

**What was found since, offline** (`program/tools/records.py`, `bays.py`, on the memory copy):
- The place is right: the game's own table has McClane's bay at (-2345.03, -3426.89, 8.57), slot 2255fa35, the container 8d67a626, as ours.
- The record: the game's own Vigero in the trailer has flags 0x2000, a build key and "nobody" as ffffffff; ours 0x60, no key, 0. But the
  PC notes saw the game store a moped with 0x60 itself (shopregistration.rs), so the flags alone are not the cause.
- The Vigero's container is bbaa729f, the one the original calls scenery, not 8d67a626. No car of this save lies in an 8d67a626 container
  but the two bought ones.
- The original's usual way to a bought car is not the garage: the game's own phone app My Vehicles, Request, and it is driven to the player
  (shopvalet.rs, the line after a purchase). Never tried on the PS5.

## Run 14e: only looking, nothing is bought

| Part | What | Good | Stop |
|---|---|---|---|
| 1 | slot 10 loaded, settings `14e.ini` (60 s): the records of all owned cars into the log, then the player before the trailer's bays at (-485.16, 1209.66) and (-487.24, 1212.18) | the Vigero stands there: cars the game stored do show after our move | a crash, a fall |
| 2 | the mod ended: Lucia's phone, My Vehicles, the list and the Primo's page, pictures, **no Request** | Primo and Asterope are listed with their garages | anything asking to pay or confirm |
| 3, only with its own yes | Request for the Primo, get in, a short drive | it comes and drives | anything but the Primo; a police star |

Autosave: the console's logs show no line for one during play; the save memory (`sce_sdmemory`) goes to disk when the game closes ("Sync savedata memory ... at app
suspend"). No switch found yet. So: at most 30 s inside, the game is closed only with the player outside, and a fresh start afterwards shows where they begin.
Inside a room: stop. Black picture, a fall, or no control for more than 20 s: close the game without saving, end of the turn. 14b only after a clean 14a.

Known and left, from the last review of 7966822: Triangle at a door can reach the game for one reading, or a very short tap can be lost, when two of the game's
readings of the pad overlap exactly then; and with two controllers in use the first one's other held buttons are hidden for up to 2 s. In the runs so far no reading
was late.

## The newer version, 01.003.001 (the other console, system 14.42)

- Nothing was read there yet: ps5debug-ng was not running on 2026-12-27 at 04:23, and only the user loads it.
- Step 1, looking only: `PS5_OTHER_VERSION=b-v103 tools/copy_program.py` copies the program once into `~/ps5-game-copies/b-v103/`.
- Then `tools/find_version.py ~/ps5-game-copies/b-v103 out.tsv` looks for the 500 addresses again. Its proof (`--demo`: our known version with code
  and data moved) gives 473 right, 27 left for a person, 0 wrong. A real new version also has changed code, so it will find fewer.
- Not covered by it: offsets inside the game's structures, scripts, item keys, prices.

Later: with `LARP_SHOP_BUY=top` (a test switch) and a lasting read failure the log fills with the same warning.

Later, from the review of 6cb377d (each of them refuses, none takes wrong money): one failed read while the prices are listed leaves that vehicle
refused until the next load; a test purchase needs the parts `shopphone` and `buy`; rows on a page of its own (parking lot, furniture) do not look
locked there.

The point left open at 85aba4b (two readings overlap exactly when the menu comes up, that press reaches the game too) is solved: such a reading now sees for itself
that the menu is up. Two points left open at
0d9770f are solved since: beat and its time stand in one 64-bit word (`life` in pad.rs), asked by readings in their order and by late ones alike.

What the menu does when something comes between, played on the laptop with the memory copy (`PS5_GONE=car@5-7`, `PS5_PAUSE=5-7`; not yet seen on the PS5):
in a car, dead, arrested, in a cutscene or while the player is switched it closes within 0.2 s, what is held then stays hidden from the game until it is let go,
the next press is the game's, and it does not open before that is over. While the game runs no script the pad is the game's after 0.5 s, and the menu goes on
afterwards. While the PS5's own panel is open nothing counts; a Cross held at its end is no press.
## Run 15: does the journal know the save again? (looking only, needs GRANTED, after 13 and 14)

The mod's own homes and businesses hang on it (`modjournal.rs`, PLAN.md point 4). Passed on the memory copy; nothing is bought here.
Settings `runs/15.ini`: LARP_PARTS=modsave. The file is `/data/pandamart/journal.txt`, new and ours.

| Step | What is done | What must be seen |
|---|---|---|
| 15a | Load the save, load the mod, stand still a minute, let it end, close without saving | "a minute of the game takes 5000 ms"; the world's clock and cash; the file holds `L` and `S` rows |
| 15b | Start again, load the same save, load the mod | nearly the same clock as in 15a, the same cash, its lines from the journal, not "NOT SURE" unless the mod came later than 15a's last row |
| 15c | With the mod running, load the same save once more from the game's own list | "the clock went from ... another world" once, then the same lines |
| 15d | Switch to the other of the two players and back, with the mod running | "the same world" or nothing; never "another world" |

Stop: a world taken for another in 15d, or none seen in 15c. Then no home or business of the mod's own is sold until it is understood.
The PS5 build with the journal is a new one: not to be mixed with cc9c31e, the build of run 13.

## Run 13 on 2026-12-27, 18:22 to 18:48: garage not bought, nothing lost

- The account holds $85,000 at most: of $100,000 only $81,573 came in. The autosave keeps the balance over a start (85,000, then 84,987 after a $13 meal).
- At exactly $85,000 the mod refuses every purchase: no room for the $1 change.
- At $84,987: $4,400 taken in one charge, then `house_start`'s own check stopped it and the $4,400 came back exactly. Cause: the check asked for the free record
  82f1e033; a house has only the donor's 3b79583b, put in by `house_price`. No add request was sent. Slot 10 is empty, slots 1 to 9 unchanged.
- Written, NOT built or tested or reviewed: the check reads the cost itself (`takes_no_cash`), three reasons with their own log line (`house_stop`); a full account
  pays by the way for over-full ones (`primary_candidate`, `>=`).
- Next: build, unit tests, faults put back, Codex, PS5 build, then READY: garage alone, the car into it, slot 10, restart, look. Settings `runs/13h.ini`, no money step.

**Since then built and reviewed (ee3170f, Codex three times, agy open until 28 December).** For the next version, before anybody else plays:
- Another character or save during a purchase or refund: only the log says that the money is gone from this one (`shop.rs`, `prepay_tick`, `owed_tick`, `house_tick`). Tell the player.
- A refund whose request record is gone before its end was seen while there was no player counts as fully paid (`shopmoney.rs`, about 2243). Say "not verified" instead.
- Left on purpose: five failed reads right after the in-memory debit of a full account lock payments and ask for the save to be loaded again.

### Run 13 again, 2026-12-27 22:06-22:31, PS5 A (13.00, 01.002.001), build e13a6cb: PASSED
- 13i look: bank $84,987; the journal's first lines on a PS5; next start: "the same as the lines taken".
- 13h: McClane Garage $4,400 (84,987 -> 80,587), Primo $2,250 (-> 78,337) straight into it ("garage confirmed", "Vehicles parked 1"). Ended by the stop file, clean.
- Saved by hand into empty slot 10; slots 1-9 byte for byte the same. Game restarted, slot 10 loaded by hand.
- 13e look: $78,337, McClane "Yours", 1 vehicle parked, the game's list has 54b80379 and 318d0040.
- Open: the car seen in the garage and driven. The journal row of the garage went from mask 401 to f8000401 right after the load ("NOT the same as the lines taken"): find out why before homes are sold.
  Found 2026-12-28: this version knows 27 of the 32 bits; a load fills the other five from the home's own default. The packs are the same. Now written without those bits.
- For the driver of the menu: the sort order and the tab stay as left; from a list one Circle leads home, a second closes the menu and the presses then reach the game. Look before each Cross.
- The USB3 capture card is black in short openings: one reader stays open for the whole run (tools/s.sh takes its newest frame, which can lag one press).

## Run 16, next: several garages and vehicles, then a drive (needs GRANTED)
Limits: the account holds at most $85,000 (not touched), bank now $78,337; a garage has 1 to 3 spots, shown only once it is owned. 97 cars and
bikes cannot all be parked, and all garages together cost over $400,000. So: a sample of every kind now, the full set later with a finished save (ask the user first).
Start: slot 10, one load, 13h settings. Stop at the first thing not as planned; no second try; nothing with less than 2 minutes left; no money added.
1. Look: the new log lines "vehicle prices" (class 0 car, 1 bike, 2 service): choose the vehicles from them, all of different kinds. Open the game's map: which garage is nearest to the player?
2. Garages: Mitchel Auto Center $5,000, Paradise $5,300, Domestic Timbers $5,700, Southside Storage $8,000 (together $24,000, leaves $54,337). If the nearest one is another of at most $15,000, it replaces Southside.
3. Vehicles, one each, as many as there are spots: the cheapest motorbike (at most $15,000), Dorado $4,000, Futo $4,750, Bison $9,000, Aleutian $8,150, Buccaneer $9,400; at most $50,300. After each, 6 seconds later (the count shown is up to 5 seconds old): money and "Vehicles parked".
4. No free spot left: one more try to buy must be refused BEFORE paying ("No free garage spot").
5. Save into the next empty slot (11), restart, load it, look again.
6. Drive: to the nearest garage with a bought car, in, out, a few hundred metres, back. Only that car, no crime, nobody touched. No save after it.

For later (Codex, rare): after a charge the game has not ended in 30 seconds, a refund that came in short is not tried again before the save is
loaded anew (the player is told). Letting refunds pass that lock could give one twice, so it was taken out again.

### Run 14e, 2026-12-28 00:31-00:46, PS5 A (13.00, 01.002.001), build of 52a8c59: PASSED, nothing bought
- The game's phone (Scooter Bros, My Vehicles) lists the two cars the mod put into garages: Asterope GZ and Primo. They were still there after a restart.
- "Request" for the Primo cost $221 ($100 and $121), balance 78,337 to 78,116; delivered to the player, label "LUCIA'S PRIMO", driven a few metres.
- At the same moment the game stored the player's Carbon RS in McClane Garage.
- Slots 1-10 the same afterwards; only the autosave and sce_sdmemory changed.
- Still open: inside McClane Garage no car stands in the bay.
- The owned-vehicle record (class 0xdd245b9c) has a yes/no value that is 1 in ours and in the original's own code, 0 in the game's stored car. No engine code was found that
  tests it; only the script natives copy it out, so a game script must read it. What it means is NOT known. Nothing is changed on it before run 14f.

## Run 14f, next: does a car the game stored itself stand in the garage? (looking only, needs GRANTED)
Settings `runs/14f.ini` (14c and the audit). Slot 10. Request the Primo (about $221) so that the game stores the Carbon RS in McClane Garage; read all records; go in and look.
- It stands there: compare its record with ours and find the difference. It does not: our record is not the cause, and the garage has to be shown another way.
- With a finished save loaded (below) the same look costs nothing: that save has garages and vehicles the game stored itself. Then that look comes first.

## Run 17: a finished save as a new slot 11 (needs the user's yes to the trophies, and GRANTED)
Reason: larger sums for expensive purchases, and a look at garages the game filled itself. Whether the account limit is higher there is NOT known: read it first.
The save (930.048, the version of 01.002.001) and Garlic SaveMgr 2.0.8 stay on the laptop, git-ignored; `tools/add-save.py` adds, `tools/test-add-save.py` proves its stops.
1. Copy and read twice: all save files, the profile's `savedata.db`, the picture for slot 11. Game closed. Port 8082 free.
2. Load Garlic, `add-save.py HOST DIR check`, then `install`, then Garlic's own `/api/shutdown`; it must be gone from the list and 8082 closed. Copy again: slots 1-10 the same byte for byte.
3. Only with the user's own yes: start the game, load slot 11 once. It does not load: stop, no second try.
4. No save by hand into a used slot; purchases later go into an empty one.
Undo, only with the user's yes and with the game closed: delete `sdimg_SAVEDATASARC0010`, and take out the one line `title_id='PPSA38500' and dir_name='SAVEDATASARC0010'`
of the profile's `savedata.db` (or put the copy from step 1 back, if the list was not changed since).

### Run 17, 2026-12-28 01:43-02:03, PS5 A (13.00, 01.002.001): PASSED, nothing bought, no mod loaded
- Added as slot 11 without a warning; slots 1-10 the same byte for byte. The game loads the newest save by itself at its start, so it was slot 11 that came up.
- Load list: "The End of the Road (100%)". Account $998,826,122, wallet $0; a job in the game added $20,000. So the $85,000 limit belongs to the earlier chapter, not to the mod.
- The penthouse has a car lift: Penthouse (Mid, Lower), Sky Garage (Upper, Lower), Street. A car the game stored itself STANDS in Sky Garage (Upper); the map shows about ten in the building.
- Next (run 18, looking only): slot 11 with the audit, and the records of these cars beside those of slot 10. Then 14f is needed only if they show no difference.

## Run 18: the game's parked cars beside ours, value by value (looking only, needs GRANTED, about 10 minutes)
Build 35d0f55 (sha256 2227cfbe505b22c7…), settings `runs/18a.ini`: only modsave and shopprobe; no menu, no purchase, no payment, no controller hook. Nothing is saved by hand.
Seen offline: in the memory copy the Vigero that is parked has 0 in word 10 of its item row (SunshineGarage: 1 = outside the garage) and 0 in the yes/no value of its record;
the two vehicles that were out in the world have 1 in both. Ours were written with 1 in the record. Guess to be tested: 1 = out in the world, so the game does not put ours into the room.
1. Start the game; it loads the finished save by itself (100% in the Load list, else stop). Mod for 60 s; log to the laptop.
2. Load slot 10 from the list. Mod for 60 s again: Primo and Asterope GZ.
3. Close. Copies compared.
Holds if every car in the Sky Garage has 0 in both and ours have 1. Then the purchase writes 0, first on the memory copy, then in a new empty slot. Does not hold: compare the other values.

### Run 18, 2026-12-28 02:52-03:03, PS5 A: PASSED, looking only. The guess does not hold
Logs `night-20261226/log-18a-slot11.txt` (9 vehicles) and `log-18a-slot10.txt` (5). Saves: only the autosave and sce_sdmemory changed.
- Word 10 of the row: 0 for every parked car, ours too; 1 for the four vehicles that were outside. So 1 = outside, and ours are right.
- The yes/no value of the record (+0x34): 1 in 5 of the 7 cars the game parked itself. So it does not decide it, and the purchase stays as it is.
- Record +0x38 is 0 in ours and set in all 12 of the game's: it is the label of a RADIO STATION (read from the game's own texts: VCRR, Vice City FM, The Chamber 106.6,
  Dirty South Classics, WKTT, Circoloco Records Radio, Stockyard FM). Ours never had a radio on. Not the reason for the empty bay; not to be filled in.
- Record +0x20, low half (the original's "saved parts key"): 0 in ours, set in all 12 of the game's. State word +0x24: 0x60 in ours; 0, 0x20, 0x30, 0x50 or 0x2000 in the game's
  parked cars. What the game does with them is NOT known.
- What fits all of it, NOT proven: the game writes these when it stores a car that was out in the world. Ours were put into the list and never stored by the game.
- To be tested, nothing written by us (needs GRANTED; about $221 of story money for the delivery): slot 10, request the Primo by phone, drive it into its own garage (McClane), go in, look,
  and read the record again. It stands there: a bought car shows after its first drive home, and the README says so. It does not: the room of McClane is the question, not the car.
- Models: slot 10 parked Primo and Asterope GZ (ours), Vigero (the game's); outside Carbon RS and Drafter.

## Run 19a, next: does a bought car stand in its garage after its first drive home? (needs GRANTED, about 25 minutes, no purchase)
Build 35d0f55, settings `runs/19a.ini` (= 18a: only looking, 60 s). Slot 10. About $221 of story money for the delivery. The mod writes nothing into the game.
Read each time for Primo, Asterope GZ, Vigero, Carbon RS: +0x20 (low half), +0x24, word 10 of the row, the garage at +0x28.
1. Saves copied and read twice. Load slot 10. Look 1: before the request.
2. The game's phone: Scooter Bros, My Vehicles, Primo, Request. Look 2: when the player sits in it.
3. Drive it into McClane Garage. Go out and in again, picture of the bay. Look 3: after storing.
4. Save by hand into slot 12, only if the list shows it as EMPTY; any question about overwriting: stop.
5. Close, start, load slot 12. Look 4, and into the garage again, picture.
6. Control: the Asterope GZ, never requested, must keep its values.
Stands there: a bought car comes by phone and has its place in the garage once it was driven home; the README says so, and nothing is written into these fields.
Does not stand there: the room is the question, not the record. Stop there, no try with written values.

## Run 19b, after 19a: the journal over a restart, and a home's door (about 15 minutes, no purchase)
Build 23baf0a (sha256 a2196fd1ed7d87d0…; not 8dd15e4: PS5 builds of that night before 23baf0a may hold old code), settings `runs/19b.ini`. First the old `journal.txt` is copied to `journal-<profile>.txt` (only this console has an old one).
0. The first line of the log on the console must say "build 23baf0a". Anything else: stop.
1. New in this build, seen for the first time: the copy of the saves in `/data/pandamart/saves/` (14 files and the list; compared with the laptop's copy), and the profile's own journal.
2. Slot 12 (or 10): the log takes the state of the garage as sure, and the row of the garage stays the same after the load (before: 401 became f8000401).
3. The player is put before the trailer at (-2675.45, -6052.9), which this save owns: "Hold Triangle: Enter", in, the bed is offered, out again. No sleeping.
4. Close, start, load, the same run again: the same state, sure.
Stop: another profile's number in a path, a copy that is not whole, a fall, a crash.

## Run 20: one hour with the player's own settings, no purchase (about 70 minutes)
Build: the one after Codex's review. No settings file of ours: the mod writes its own (`PS5_SECONDS=0`). Besides walking, driving, a call by phone, the menu again and again:
1. **The bed**: in the Leonida Keys Trailer, where does its line show, and what must a player do to see it? Not found within a minute: the help text has to say where.
2. **Slow steps**: which step is it when a tick takes more than 50 ms (up to 105 ms in run 19b, mostly `shophome` on entering a home)?
3. Save copies: a second start without playing makes none; with more than four copies the older ones between go, the first stays. Only looked at by the list of the folder.

## Run 21: the first purchases of the alpha (about 30 minutes)
Same build and settings as run 20 (the player's own; no `PS5_SECONDS`, no test prices, no test keys). Slot 11 is loaded (finished save, about $998.8 million). List and prices: `../ALPHA.md`.
1. Before each Buy: name and price on the page, money before. After it: money after = before less the price exactly, "Yours", and in `journal-<profile>.txt` a line `due KEY PRICE HAD CASH CLOCK 3`
   (for the business none stays).
2. Order: partnership, garage (Mitchel if McClane is owned), Primo, Thrax if a spot is free, home (Bayside if the motel room is owned).
3. After the last one: save by hand into the empty slot 14 (13 was used in run 20). The button must say Save.
4. Slot 14 loaded while the mod runs: everything still there, the log says "Over" for each line, no money moves.
Stop: a price or a sum that is not the expected one, a question about overwriting, "Back(" in the log although the thing is there, a crash.

### Run 19a, 2026-12-28 03:27-03:57, PS5 A (13.00, 01.002.001), build 35d0f55, slot 10, nothing bought
- The player was put before McClane Garage by the test move (settings `19m.ini`, 6.4 km from Belville); the mod had ended before the car was requested.
- Request for the Primo: $100 (base fee only: the game counts it as being here), 78,337 to 78,237 (the balance after the second $100 was not read). It came to the street behind the yard. The yard is closed: no way out on foot found, the fence
  cannot be climbed. So nothing was driven in: **driving into a garage is untested**, the README must not promise it.
- The exchange does the storing: at the request of one vehicle the game parks the one that was outside in the spot that became free (McClane, 54b80379). Primo asked for: Carbon RS parked there.
  Carbon RS asked for ($100): Primo parked there. By the game's own code, both times.
- The fields, low half of +0x20 / +0x24:

| | before | delivered, outside | parked by the exchange |
|---|---|---|---|
| Primo (ours) | 0 / 0x60 | 85a52e14 / 0x820 | 85a52e14 / 0x20 |
| Carbon RS (the game's) | c424d6fa / 0x870 (outside) | c424d6fa / 0x870 | c424d6fa / 0x70 |
| Asterope GZ (control, never asked for) | 0 / 0x60 | the same | the same |

- So the key belongs to the car, the game makes it at the first delivery (whether at the request or at the arrival was not separated), and it stays. Bit 0x800 of the state is "outside". Bit 0x40 went
  from ours at the same time. Nothing has to be written there by us.
- **The Primo parked by the game itself does not stand in the room either** (in by the mod's door, all round, a minute). So our record is not the cause: the room of McClane, entered by the mod's door, shows no car.
- Saved by hand into the empty slot 12, game closed and started: it loads the newest save by itself, which was slot 12 (03:52; the autosave was of 03:50). All values the same as before the restart,
  the Primo in McClane with its key, the Carbon RS outside at the player's side, the Asterope unchanged. The room was empty again (about 20 s).
- Rule for players: a bought car comes by phone (from $100); ask for another one and the game puts the first back by itself. That it is to be SEEN in the garage is not true for McClane.
- Next question: which part shows the parked cars in a room (Sky Garage of the finished save does). Not before the money line and run 19b.

### Run 19b, 2026-12-28 04:09-04:21, PS5 A (13.00, 01.002.001), build 23baf0a, nothing bought: PASSED
- First start: "2 lines of the journal" for clock 2967931, cash 79591; the old damaged garage row f8000401 became 401 and was noted. Closed, started: "the same as the lines taken" (clock 2969630).
- Leonida Keys Trailer: in by Hold Triangle (8 s), "Hold Triangle: Eat" offered, out to the same place. The bed's line was NOT seen (back room walked through once). The second start: only the door's line seen.
- The mod's save copy: 15 files at both starts. Slot 12 the same as the laptop's copy, the autosave another one (probably written by the game in between); the other 13 not compared.
- Slot 12 loaded from the Load list while the mod ran: "another world", the state taken by the STORED clock 2942941 (01:29). 130 ms later the game puts the clock to 2966400, 08:00: a game saved by hand goes on at 8 in the morning.
  The autosave does not jump. A mod that comes after the load sees only the later clock: `pick` then goes by the cash, and shopdue.rs allows two days.
- Slow single ticks: 105 ms (shophome, on entering), 83, 69, 69, 62 ms. To be looked at before run 20.

### Run 20, 2026-12-28 06:17-07:08, PS5 A (13.00, 01.002.001), builds 2ce79df, 145c0f3, eaa2667, nothing bought: no crash
- Started as a player starts it, with the settings the mod writes itself. The first minute said nothing; since 145c0f3 a hello names the two buttons.
- All 8 tabs, their lists and the detail pages that were opened work. In a car the menu stays closed on purpose; since 75deae1 it says so.
- The bed of the Leonida Keys Trailer: its line shows right beside the bed, at the end of the trailer away from the road. The hour could not be chosen: the choice (`set_chooser`) was connected to
  nothing on the PS5, so also at a wardrobe. Connected in eaa2667 (`Pad.choose`, `Pad.chosen`). Slept 15:15 to 22:00, $1 taken, and the game's Load list showed an autosave of that minute (07:01).
  Loaded: clock 3016906, cash 79425, the same two lines, outside at a shop. "Game saved." never comes on the PS5: the mod sees no save there.
- The way in (`street()`) is at that same far end, beside the map's icon, not at the door with the steps. It is the PC mod's place. Way out by the line: not tried in this run.
- The mod started while the player was inside: no lines at the bed and the door (2ce79df). Since eaa2667 the visit is taken up again.
- The Primo of an earlier run came by phone ($165), drives, the game names it "Lucia's Primo", and after the load it stood where it had been left.
- Slow steps (over 50 ms): before, about one a second, 50 to 107 ms, longest 204 ms, nearly all the search for beds. After it was cut into steps: a few a minute, mostly 66 to 69 ms (about two
  frames at 30 a second; why is not known), longest 108 ms while sleeping. Whether the picture stutters was not measured.
- Saved by hand into slot 13 (06:30). Slots 1-12 the same by checksum; changed: Player, sce_sdmemory; new: SARC0012.
- After the run: 8ef6a7b (Codex 68) and ece75a3, not yet on the console.

### Run 21, 2026-12-28 07:37-08:13, PS5 A (13.00, 01.002.001), builds 61ef35e then bd4bde9: PASSED after one fix, no crash
- Slot 13 first, 61ef35e, mod started as a player starts it: start message within 12 s; the hint at the trailer's visible door; into the home in 8 s; slept, exactly $1 (79,591 to 79,590 over all stacks); out by the line.
- Slot 11 loaded with the mod running (known as another world, $998,826,122): Salon Belle bought, exact. McClane Garage **refused after the payment**, $4,400 taken and given back exactly: the mod still
  asked the property list of the save that was loaded first (`PLACES` in shop.rs was remembered for ever). Every player who loads a second save while the mod runs would have met it, with vehicles too.
- bd4bde9 asks again after a second, and refuses before the payment if there is no list. Game started anew: the salon was there. Then slot 13, then slot 11 loaded, and all five bought in slot 11:

| | Price | Shown after it |
|---|---|---|
| Salon Belle | $50,000 | $998,776,122 |
| McClane Garage | $4,400 | $998,771,722 |
| Primo | $2,250 | $998,769,472 |
| Thrax (above the old $85,000) | $100,000 | $998,669,472 |
| Port Gellhorn Motel Room | $60,000 | $998,609,472 |

- Saved by hand into the empty slot 14 (08:06), loaded, then game and mod started anew: $998,609,472, all five listed as owned, each payment line "Over", nothing moved. Slots 1 to 13 are the same files as before.
- Slow: at least 40 ticks of 50 ms and more in about 10 minutes (the log stops counting at 40), longest 202 ms while playing. The game itself waits at most 3 ms for each hook call, 3,599 such waits in 254,265 calls; its whole pause in one piece was not measured.
- Not tried: requesting the Thrax, collecting at the salon, going into the motel room.

## After run 21: less asking, and a test that changes the save
- `PS5_OTHER="70:3b287f7e:302bbd3f"` with a memory copy (`PS5_COPY`): after 70 s every item of the player gets the ids of another save, the game's own table of them is sorted anew, the clock goes back ten minutes. From then
  on no question to the game may have an id of the first save in it. With the fault of run 21 put back it fails ("OLD SAVE: INVENTORY_GET_GUID_FROM_ITEMID was asked for a thing of the first save"); without it it passes.
- The log says each minute what the mod asked, per part. On the memory copy (3 cash stacks, menu open): 191,634 questions a minute before, 102,250 after; the game went on without the mod 236 times before, 44 after; longest tick 281 ms before, 48 ms after. The finished save has 674 stacks: to be seen in run 22.

## Run 22: slot 14 as a player finds it (needs GRANTED, about 45 minutes, nothing bought)
1. Game started, slot 14 loaded, then the package's payload sent, nothing else from outside. Everything of run 21 there, $998,609,472 and what the salon has earned.
2. The Thrax requested by the phone, a short drive (a few metres on the street, nobody near).
3. To the salon: collect at the sidewalk marker; the amount on the line is the amount that comes.
4. To the motel room: in by its door, out again, out at the same place.
5. Slot 13 loaded, then slot 14, mod running: nothing of one in the other, no money moves.
6. Ten minutes measured in the finished save: aim, no tick above 70 ms; compare with run 21.
Slot 14 may be written over; slots 1 to 13 not. Stop: a sum that is not the expected one, no way out of the room, a crash.

### Run 22, 2026-12-28 09:11-09:38, PS5 A, build 8792094: PASSED but for the 70 ms, nothing bought, nothing saved by hand
- Slot 14 as a player finds it: $998,609,472, 28 listings, salon and motel there. Slot 13 with the mod running: $78,137, 7 listings, no salon; slot 14 again: all as before.
- Salon: $103 asked, $103 came. Motel room: in after 8 s, out after 0.7 s at the same place. Thrax by the phone: delivered, "Lucia's Thrax", driven (too hard: into a fence and an SUV).
- Salon, Thrax and motel ran with `testmove`: the way there as a player is not proven.
- Longest step of the mod per minute 68 to 134 ms with the menu in use, 12 to 68 ms without (first minute 177, a load 229); the game itself was held 8.5 ms at most. Left so: only the menu answers a little later.
- The game set its clock back by 2 to 22 of its seconds four times in the same world; the mod took it for a load. Now it does not (`only_the_clock`), the journal notes it.
- The game's own sponsor pays $20,000 some minutes after slot 14 is loaded.

## Run 23, 2026-12-28 11:12-12:05, PS5 A (13.00, 01.002.001), player build 2133b96, nothing bought, nothing saved by hand: passed, no crash
The way as a player goes it, without any test tool. Every sum in the log adds up:

| What | Cash the mod reads |
|---|---|
| slot 14 loaded | $998,609,472 (and $2,000,000 that are the other character's) |
| the game's own sponsor, +$20,000 | $998,629,472 |
| first taxi, $72 | $998,629,400 |
| collected at Salon Belle, +$739 | $998,630,139 |
| second taxi, $204 on the phone's screen, 4.05 miles | $998,629,935 |

- Run 23 was not saved: slot 14 is still the save of 08:06 with $998,609,472. The $20,463 more at the end are 20,000 - 72 + 739 - 204. The next run starts at $998,609,472
  again, and the sponsor's $20,000 come again some minutes after the load.
- Out of the penthouse on foot: past the lion, the passage beside it, the red heart, the doors "SKY GARAGE", left of them hold Cross "Call my vehicle". About 3.5 minutes.
- Motel room at Port Gellhorn: in after 8.1 s, out after 0.7 s to the place he came from. It is dark at night; the mod adds no lamps there.
- Slot loaded again at the end: the money and what he owns are that save's.
- The mod's longest step 135 ms, inside the penthouse; up to 18 steps of 50 ms and more in a minute there. The game itself stood still for 6.8 ms at most.
- The game went on after the mod was ended by the stop file.

Known and left (Codex 75 and 78): a refund that comes in two parts, with the clock set back, a save and the end of the game all at that moment: the player is told, the rest does not come by itself. And
money earned that is exactly a price, spent within seconds, with the clock set back onto the second of an older save: that save gets the purchase.

## Run "homes" (needs GRANTED, at most 60 minutes; what is left over gets a second turn)
Build for tests (`split,testing`), the player's own settings plus the part `testmove`: menu, price and money are the ones a player has. The file `go` in the mod's
folder puts the player at a home, so that the time goes into the doors. The ways on foot, the package and a normal save are run 24's.
Money: slot 14 ($1,000,609,472), never another. By hand only into slot 14 or 15 (empty).

0. Saves copied. Slot 14 loaded, mod sent. Three minutes in the penthouse, menu shut: the longest step of each minute beside run 23's there (up to 135 ms).
1. **Before anything is bought:** `go` to 10th Ave: the lines "before" say each door's flags, number and place. A picture; the door is tried: it is shut.
2. 10th Ave Apartment bought by the menu ($145,000): the money after it is exact. The door opens beside him, he walks in (picture), out, 20 m away: "GiveBack", the flags are the ones from before.
3. The same with 9th Ave House ($290,000), RASPUTIN's vacation home ($475,000; its doors and its "Hold Triangle") and East Grace House beside it.
4. Saved by hand into slot 14. Slot 13 loaded (none of these homes): at 10th Ave the doors are shut, the flags as before, no line "Open". Slot 14 again: open again.
5. One upgrade at Salon Belle: the exact price, the day's money goes up.
6. While there is time, each bought, looked at from outside, walked into, left: Southside, Salton, Capri, Hamlet, Kelly County, Lake Bonner, Leaf Links; then the homes with the mod's door nobody has been in yet:
   Bayside, Vice Seven Condo, Vice Seven Sky Loft, Little Cuba, Star Point, Starfish, Watson, Key Lento (2), Tallaloko, Motel Suite, Motor Lodge.
7. The motel room (Port Gellhorn) once by day: is it only dark at night? The PC version adds no lamps there, it is the game's own room.
A home fails if: no way in within a minute, no floor, a black room, no way out, a door that stays open for slot 13. It is written down and left out of the alpha; the run goes on with the next one.
The run stops: a sum that is not the expected one, a crash, a fall, a mission or a scene that begins by itself, something that moves without a press.
Afterwards: the lines "before" replace KEYS' lines in `data/home-doors.tsv`, pictures of the new homes for the menu.

### Run "homes", 2026-12-28 15:42-16:06, PS5 A (13.00, 01.002.001), build c1dade0-testing: steps 0 to 4 PASSED, then the whole console went down
**Passed.** Every sum exact, no refusal.

| Home | Price | Bought | Entered |
|---|---|---|---|
| 10th Ave Apartment | $145,000 | yes | by its real door, through the kitchen, out by the other door |
| 9th Ave House | $290,000 | yes | by its real door |
| East Grace House | $395,000 | yes | "Hold Triangle", in and out |
| RASPUTIN's vacation home | $475,000 | yes | "Hold Triangle" |
| Capri Mansion, Hamlet Cottage, Kelly County House, Lake Bonner House, Leaf Links Mansion, Salton House, Star Point House | | yes | not yet |
| Southside House | $195,000 | yes | by its real door; **somebody sits inside**; the console went down there |

- Before buying: 10th Ave and 9th Ave locked ("Use snap gun / Break open").
- Saved by hand into slot 14 (15:57). Slot 13 loaded: 10th Ave locked, no line "Open", no entrance offered at East Grace. Slot 14 again: the money exact, 10th Ave opens.
- Every door given back had the flags from before again, also after the load.
- The penthouse with the menu shut: longest step 50 ms in the first minute, 13 ms in the next (run 23: up to 135 ms). While buying one home after the other: up to 109 ms, the
  game stood still for 22 ms at most.
- The eight homes from Capri on were bought after the save and are not in it.

**The fault.** 16:05:14.2 the picture stood still, 16:05:46 it was black, the console was off the network. No CE number, no signal, no line of a panic in the console log or
the mod's log. A fault in the game alone would leave the console running, so something in the console's system stopped.

| Suspect | For | Against |
|---|---|---|
| A door of Southside House opened by the mod | the last line of the mod's log, it arrived 1.1 s before the picture stood still. Door `a7fb328a0f3b635d` had the flags `1200001`, no other of the 17 opened had bit 0 and `200000` together | an ordinary call into the game's own door code; the same call went well 16 times. It does not reach the system. 40 of the game's 1,250 doors have both flags; on the memory copy its code opens and gives back 33 of them, the other 7 stop where the copy or the emulator lacks something, as some ordinary doors do |
| The mod's log read over the console's file server at that moment | the read began about 0.4 s before the picture stood still and broke off after 208 of 406 KB. The mod writes into that same file | some 40 such reads in this run alone went well, and many in earlier runs. The file server's public source reads and sends in small ordinary pieces; which version runs there is not known |
| The house itself (somebody inside, a room loaded) | it happened 2 s after stepping in | the game's own work |
| The state of the console | on for 19 hours, about 25 restarts of the home screen and many test loads by others shortly before | nothing in the console log |
| The mod's shared memory (a mapped file) or its memory for the menu | runs all the time | no change before the fault: 2,048 KB free, the menu's share even |

**Read after the restart (16:30-16:40, nothing started).** All save files read twice: slots 1 to 13 as before the run, slot 14 changed by the hand save of 15:57, the game's
shared file SAVEDATAPlayer changed as in the runs before. The player's settings file is back (it had been overwritten by the run's settings, checked by its checksum). The error
history has no entry for 16:05 and no crash file is new; the log on the console's disk ends 2 KB before the laptop's copy. That fits a stop of the whole system. It is a hint, no proof.

Not decided. Next, in this order, each only after the one before went well:
1. Done: read after the restart.
2. No file is read from the console while the game runs any more: the mod's log arrives on the laptop by itself (`send.py`).
3. All saves copied, Dcord closed, nothing else open. From a fresh start: Southside House alone, bought and entered. The test build leaves a door flagged like the last one shut for two minutes, then opens it; five minutes in all. The log says what comes next before each door call, and every line gets its arrival time on the laptop. Down in the first two minutes: the house or the state of the console. Down at the door: the door. Not down: the log read stays the suspect. If it goes down again, the house or its doors are the cause: Southside leaves the list, and the door with `1200001` is looked at.
4. If it passes: the seven homes bought but not entered.

## Run 24: the final package on a normal save (needs GRANTED, at most 60 minutes)
Only what a player gets: the package's payload and photographs, started as docs/PLAYERS.md says, the standard settings file made by the mod itself. No test tool, no cheat, no
added money, no `go` file. A save from the middle of the story (one of slots 1 to 10, only loaded). By hand only into the empty slot 15; with its money alone, so what is bought is what it can pay.
1. The package unpacked into an empty folder; every step of docs/PLAYERS.md done word by word. A step that is wrong or missing there is a fault.
2. The menu: prices, photographs, money the same as the game's.
3. One car bought, the exact price; asked for by the game's phone; a few metres driven.
4. The dearest home or garage the save can pay: bought, reached by taxi and on foot, in and out.
5. A business if the money is enough; else written down as not possible with this save.
6. Saved by hand into slot 15, the game closed, started again, the payload sent again: all of it still there, the money the same.
7. The slot it came from loaded: nothing of slot 15 in it.
Stop: a sum that is not the expected one, a crash, a message a player could not understand (then: written down, go on).
Passed only if 1 to 4, 6 and 7 passed in one go with one build. Then the alpha is ready for the decision about it.

## Handover, 28 December 2026, evening

State: `port/alpha`. Build `bfefe7b` (test, player and tests build are there) has not run on a console. New since run "homes": no 8 s wait
at a home's door, a small look with the right stick every 20 s against the idle camera (a guess until seen), a purchase said in large and
green with "Status: Yours", the "Leave" line only 2 s after the move. Test build only: a line before each door call, and the odd kind of
door waits two minutes. The door's bits are set and cleared as in the build that ran at the crash. Checked: 72 unit tests around the change,
the offline checks, Codex (two findings, repaired). Not run: the complete test suite.

Next step: the short run at Southside House with `bfefe7b-testing`: saves copied, slot 14, buy, in, two minutes, door opens, five minutes,
out, no save, no file read from the console while the game runs. If the console goes down again, Southside is left out. If it stays up, the
crash is only not repeated; then the door's bits as the PC mod does it, with a short run of its own. After that: the homes not entered yet,
a full test played by Astra with the delay measured in the game's own menu and in ours, then the final package.

Open: nine homes without a photograph, somebody sits in Southside House, the cause of the crash.

Waits for the maintainer: yes or no to the Southside run; which faults they noticed in the recording.
