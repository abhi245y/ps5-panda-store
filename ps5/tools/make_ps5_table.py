#!/usr/bin/env python3
"""Map every address PandaMart uses to its PS5 01.002.001 address.

Reads upstream's modsig table and the local native database, writes
data/ps5-natives.tsv and data/ps5-internals.tsv. Internals start unresolved:
they are PC functions and globals that must be found again on PS5.
"""
import csv, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TABLE = ROOT.parent / "crates/modsig/src/table.rs"
DB = ROOT.parent.parent / "gta6-native-db/natives.tsv"
# Not in the database: found in the copied program, each the start of the function that holds the hash.
FOUND = {0xEB31C3C7A18DFDD6: "0x6BC4550", 0x030EFF3E882056A7: "0x6BC4990", 0x582C0998B0981713: "0x6BC4590",
         0x9CE61954D5D63565: "0x6BCFE30", 0xD3CF049D2B06083D: "0x6CA2280", 0x27059BE8B91651C9: "0x6CC3520"}
KINDS = ("func", "global", "vtable", "lot", "one_model", "look")


def main():
    text = TABLE.read_text(encoding="utf-8")
    text = text[text.index("pub static ENTRIES"):]
    natives = re.findall(r'\bnative\(\s*"([^"]+)",\s*(0x[0-9a-fA-F_]+),\s*"([^"]+)",\s*(0x[0-9a-fA-F_]+)', text)
    internals = re.findall(r'\b(' + "|".join(KINDS) + r')\(\s*"([^"]+)",\s*(0x[0-9a-fA-F_]+)(?:,\s*"([^"]+)")?', text)
    internals += [("entry", name, legacy, group) for name, legacy, group in
                  re.findall(r'\bEntry \{ name: "([^"]+)", legacy: (0x[0-9a-fA-F_]+), group: "([^"]+)"', TABLE.read_text(encoding="utf-8"))]
    # A row the patterns miss would silently vanish from the port.
    assert len(natives) == len(re.findall(r"\bnative\(", text))
    assert len([i for i in internals if i[0] != "entry"]) == len(re.findall(r'\b(?:' + "|".join(KINDS) + r')\(\s*"', text))

    with DB.open(encoding="utf-8") as f:
        db = {int(r["hash"], 16): r for r in csv.DictReader(f, delimiter="\t")}
    missing = []
    with (ROOT / "data/ps5-natives.tsv").open("w", encoding="utf-8") as out:
        out.write("group\tname\thash\tps5_rva\tdb_confidence\n")
        for name, _, group, ident in sorted(natives, key=lambda n: (n[2], n[0])):
            ident = int(ident.replace("_", ""), 16)
            row = db.get(ident) or (ident in FOUND and {"ps5_handler": FOUND[ident], "confidence": "found by hash"})
            if not row:
                missing.append(name)
            out.write(f"{group}\t{name}\t0x{ident:016X}\t{row['ps5_handler'] if row else ''}\t{row['confidence'] if row else 'missing'}\n")
    # Filled in by hand, with the evidence: only new entries are added.
    path = ROOT / "data/ps5-internals.tsv"
    known = {line.split("\t")[2] for line in path.read_text(encoding="utf-8").splitlines()}
    with path.open("a", encoding="utf-8") as out:
        for kind, name, _, group in internals:
            if name not in known:
                out.write(f"{group or kind}\t{kind}\t{name}\t\t\n")
    print(f"natives {len(natives)}, missing on PS5 {len(missing)}: {', '.join(missing)}")
    print(f"internals to find: {len(internals)}")


if __name__ == "__main__":
    sys.exit(main())
