#!/usr/bin/env python3
"""Checks every native's address against the copied program: a handler holds its own hash."""
from program import *
starts = sorted(r for _, _, r in natives() if r)
good, bad = 0, []
for name, h, rva in natives():
    where = [a for a in find(struct.pack("<Q", h))]
    near = [a for a in where if rva and rva < a < rva + 0x2000]
    if rva and near: good += 1
    else: bad.append((name, hex(h), rva and hex(rva), [hex(a) for a in where[:4]]))
print(f"{good} natives hold their own hash; {len(bad)} do not:")
for b in bad: print(" ", *b)
