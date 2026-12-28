<!-- DRAFT for the package. Homes, businesses and the run without a time limit are not proven on a PS5 yet
     (ALPHA.md, runs 19 to 24): change this text to what those runs show. -->

# Panda Store for PS5

Panda Store is an unofficial port of [PandaMart by Leering](https://github.com/Leering/PandaMart), which is licensed under GPL-3.0-or-later. This port has the same licence. It is not affiliated with Rockstar Games, Take-Two or Sony.

The idea is simple. You earn money in the story and buy cars, garages, homes and businesses. You get income from what you own, and then you buy more. What you buy stays yours in your save.

This is an early test version, so errors can happen. Please keep your own backup of your saves as well. It is for story mode only, never online, and no real money is used.

## What you can do

- Buy cars, motorbikes and service vehicles at the game's own prices.
- A vehicle you bought waits in one of your garages. The game's own phone brings it to you for a small fee: open Scooter Bros, then My Vehicles, then Request.
- Buy 17 garages.
- Buy 7 homes, go in by holding Triangle, and sleep in a bed there.
- Buy 14 businesses that earn money for every day of the game. The money goes to your BuckMe account by itself, or you can collect it early at the place by holding Triangle.

## Not in this version

Boats, planes, helicopters, staff, pets, guards, furniture, building your own house and buying PandaMart itself are not included yet, so they are not in the menu.

## What you need

- A PS5 that already runs homebrew payloads.
- GTA VI version 01.002.001. Other versions are refused, and nothing is changed then.
- System software 13.00 is the only one this has been tried on.
- [ps5debug-NG](https://github.com/Pharaoh2k/ps5debug-NG) running on the console. It is licensed under GPL-3.0 and is not part of this package.
- A way to send an ELF file to the console.

## Install

1. Start ps5debug-NG.
2. Start GTA VI and load your story until you can walk.
3. Send `ps5-panda-store.elf`.

If you want to see pictures, you can also copy `photos.bin` into `/data/pandamart/`.

When the mod is ready, a message at the left of the screen says so and names the two buttons that open the menu.

You have to send the mod again after each start of the game.

## How to use it

Press the right stick (R3) and the down button together to open and close the menu. You must be on foot.

- Use the D-pad to move.
- Press Cross to choose and Circle to go back.
- Press L1 and R1 to switch between tabs.

**Your home.** The icon on the map shows where you go in. That is not always the door you can see: at the Leonida Keys Trailer it is the end of the trailer away from the road. Stand there until "Hold Triangle: Enter" appears. To leave, stand where you came in.

**Your bed.** Stand right beside the bed until "Hold Triangle: Sleep and save" appears. Choose the hour with left and right on the D-pad, then press Cross. Sleeping costs $1 of game money, because the payment makes the game save. It saves into the game's autosave, not into one of your own slots.

## What it changes

The mod changes nothing in the game's files. Your purchases are written into your own save when the game next saves. The doors of your homes and your businesses only work while the mod is running. The mod keeps what belongs to it in `/data/pandamart/journal-<profile>.txt`.

## Your saves

Before it starts, the mod copies the saves of the profile that is playing to `/data/pandamart/saves/`. Each copy is a folder of about 130 MB. If nothing has changed since the last copy, no new one is made. The very first copy has `first` in its name and always stays, because it is from before the mod. Of the later copies the mod keeps the newest three and removes its own older ones, so the copies take up to about 520 MB for each profile. If there is not enough free space for a new copy, the message says so and the mod starts with the last copy it has. If there is no copy at all, the mod does not start.

## Going back to an earlier save

1. Close the game completely.
2. In `/data/pandamart/saves/`, choose the copy you want to go back to. The name of its folder holds the game number, the profile and the date.
3. With an FTP program, copy the files from that folder to `/user/home/<profile>/savedata_prospero/<game number>/`.

Leave `savedata.db` alone if you still have the same save slots.

## Stopping and removing

To stop the mod without closing the game, create an empty file called `/data/pandamart/stop`. Delete that file before the next start.

To remove the mod, close the game and delete `/data/pandamart`. If you want to keep the copies of your saves, keep the `saves` folder.

## When something is wrong

The log is in `/data/pandamart/ps5-panda-store.log`.

| Message | What it means |
| --- | --- |
| "ps5debug does not answer on port 744" | ps5debug-NG is not running. |
| "not GTA VI 01.002.001" | You have another version of the game. |
| "GTA VI is not running, or more than one game is" | Start the game first. |
| "no copy of your saves" | The copy of your saves failed, and the reason follows in the message. |
| "another mod (KEYS?) already uses this place" | Another mod is loaded. Restart the game and load only one mod. |
