#!/usr/bin/env python3
"""Writes a price file for a test: every vehicle, garage, home, business and operation at a small price of its own, so that the sum that is taken shows which
price was read. test_prices.py OUT.ini, then in phonemod.ini: LARP_PANDAMART_INI=<its place on the PS5>.
The menu shows TEST PRICES on every page. The game's own prices and pandamart.ini stay as they are."""
import re
import sys
from pathlib import Path

FIRST = 11  # dollars; then one more for each line
PLACES = ("homes", "businesses", "operations")


def test_file(shipped: str) -> str:
    section, price, note, out = "", FIRST, "", ["# PRICES FOR A TEST ONLY. Never pack this file.", "test_prices = 1"]
    for line in shipped.splitlines():
        if line.startswith("["):
            section = line.strip("[] ")
            if section in ("vehicles", "garages", *PLACES):
                out.append(line)
        elif line.startswith("# "):
            note = line
        elif section in PLACES:
            # Only what is paid once to own a place: not shares, amounts for each unit, or income.
            m = re.match(r"([a-z0-9_]+) *= *\w+", line)
            if m and "Unit: dollars. " in note and "to 1000000000." in note and not m[1].endswith("_per_day"):
                out.append(f"{m[1]} = {price}")
                price += 1
        elif section in ("vehicles", "garages") and (m := re.match(r"([a-z0-9_]+) *= *(\w+)", line)) and m[1] != "unsold_vehicle":
            if section == "vehicles" and m[2] != "default" or section == "garages" and m[2] == "0":
                raise SystemExit(f"not the shipped file: {line}")
            out.append(f"{m[1]} = {price}")
            price += 1
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    text = test_file((Path(__file__).parents[2] / "apps/larp/pandamart.ini").read_text())
    prices = re.findall(r"^(?!test_prices)\w+ = (\d+)$", text, re.M)
    assert len(prices) == len(set(prices)) > 150 and "mcclane_garage" in text and "\nprimo = " in text, len(prices)
    Path(sys.argv[1]).write_text(text)
    print(len(prices), "prices, $%s to $%s" % (prices[0], prices[-1]))
