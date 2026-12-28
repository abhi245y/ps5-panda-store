#!/usr/bin/env python3
"""Writes ps5/program/MISSING.md (ignored by git): every place of the PC game that PandaMart uses and that has no PS5
address yet, with the parts that need it and the PC's way to it. Run it after changing data/*.tsv."""
import csv, re
from pathlib import Path
PS5 = Path(__file__).resolve().parent.parent
ROOT = PS5.parent
WHAT = {  # group: (what stops working in the game, order of the search)
    "shop": ("Buying: the player's inventory, prices, the check for free room", 1),
    "money": ("Charging and paying money, reading the balance", 1),
    "names": ("Item names in the game's own words", 2),
    "map": ("Map markers", 2),
    "entry": ("Going into homes", 2),
    "rooms": ("Rooms, staff, guards, pets, rides: finding and holding people, objects and vehicles", 3),
    "phone": ("The app on the game's own phone (the FruitBasket app can stand in)", 4),
    "hud": ("Hints and notices on screen", 4),
    "photos": ("Photos of homes and cars", 5),
    "goto": ("Door states", 5),
    "lot": ("Parking lot: paint, mods and number plates", 6),
    "look": ("Changing clothes at home", 6), "wardrobe_visual": ("Changing clothes at home", 6),
    "phone_shared": ("The app on the game's own phone (the FruitBasket app can stand in)", 4),
    "piece_boxes": ("Size of furniture pieces", 6),
    "cruise_reads": ("Cruise ship", 7), "cruisedeck": ("Cruise ship", 7),
    "one_model": ("Homes drawn by the player, as one model", 8),
    "tools": ("Developer tools only", 9), "probe": ("Developer tools only", 9),
}
table = (ROOT / "crates/modsig/src/table.rs").read_text(encoding="utf-8")
sources = {p.name: p.read_text(encoding="utf-8") for p in sorted((ROOT / "apps/larp/src").glob("*.rs"))
           if re.match(r"shop|business|modsave|phonegrid|garages|titlecode", p.name) and "_test" not in p.name}

def rows(name):
    with (PS5 / "data" / name).open(encoding="utf-8") as f:
        return [r for r in csv.DictReader(f, delimiter="\t") if not r["ps5_rva"] and not r.get("evidence", "").startswith("NOT NEEDED")]

def clue(name):
    m = re.search(r'\w+\(\s*"%s".*?(?=\n    \w+\(|\n    //|\n\];)' % re.escape(name), table, re.S)
    text = m[0] if m else ""
    via = sorted(set(re.findall(r"Scope::Native\((0x[0-9a-f]+)\)", text)))
    return ("inside native " + ", ".join(via)) if via else f"{len(re.findall('pattern:', text))} PC patterns" if "pattern:" in text else "PC address only"

everything = [(r["group"], r["name"], r["kind"], r["evidence"] or clue(r["name"])) for r in rows("ps5-internals.tsv")]
everything += [(r["group"], r["name"], "native " + r["hash"], "not in our database") for r in rows("ps5-natives.tsv")]
out = ["# Places still to find on the PS5", "",
       "Made by `tools/missing.py`; do not edit. An address goes into `data/ps5-internals.tsv` (or `ps5-natives.tsv`) only",
       "with proof, see docs/PORTING.md. Until then the mod refuses the place, says `modaddr: missing NAME` in its log and goes on.",
       "", f"{len(everything)} open. Search order: 1 first.", ""]
for g in sorted({e[0] for e in everything}, key=lambda g: (WHAT[g][1], g)):
    mine = [e for e in everything if e[0] == g]
    out += [f"## {WHAT[g][1]}. {g}: {WHAT[g][0]} ({len(mine)})", "", "| Place | Kind | So far, or the way on PC | Used in |", "|---|---|---|---|"]
    for _, name, kind, how in mine:
        users = [f for f, t in sources.items() if re.search(r"\b%s\b" % re.escape(name.split("::")[-1]), t)]
        out.append(f"| {name} | {kind} | {how} | {', '.join(users[:4])}{f' and {len(users) - 4} more' if len(users) > 4 else ''} |")
    out.append("")
(PS5 / "program" / "MISSING.md").write_text("\n".join(out), encoding="utf-8")
print(len(everything), "open")
