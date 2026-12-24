#!/usr/bin/env python3
"""Copies files of GTA VI from the PS5 over FTP into ps5/program/app0/ (ignored by git, never to be shared).
Only reads. The game must be open: its files can be seen only then. Goes on where an earlier run stopped.
Usage: copy_files.py --list | PATH.. (as in the list)   Host: PS5_HOST or 192.168.1.22"""
import ftplib, os, sys
from pathlib import Path
OUT = Path(__file__).resolve().parent.parent / "program/app0"
f = ftplib.FTP(); f.connect(os.environ.get("PS5_HOST", "192.168.1.22"), 2121, 20); f.login(); f.voidcmd("TYPE I")
def rows(folder):
    lines = []; f.cwd(folder); f.retrlines("LIST", lines.append)
    cut = [l.split(None, 8) for l in lines]
    return [(c[0][0] == "d", int(c[4]), c[8]) for c in cut if len(c) > 8 and c[8] not in (".", "..")]
roots = [n for _, _, n in rows("/mnt/sandbox") if n.startswith("PPSA38500")]
root = next((f"/mnt/sandbox/{n}/app0" for n in roots if rows(f"/mnt/sandbox/{n}")), None)
if not root: sys.exit("GTA VI is not open")
sizes, todo = {}, [""]
while todo:
    at = todo.pop()
    for folder, size, name in rows(f"{root}/{at}"):
        if folder: todo.append(f"{at}{name}/")
        else: sizes[at + name] = size
if sys.argv[1:] in ([], ["--list"]):
    for name, size in sorted(sizes.items(), key=lambda x: -x[1]):
        to = OUT / name; print(f"{size:14} {'here' if to.exists() and to.stat().st_size == size else '-':4} {name}")
    sys.exit()
for name in sys.argv[1:]:
    if name not in sizes: print("not there:", name); continue
    to = OUT / name; to.parent.mkdir(parents=True, exist_ok=True)
    part = to.with_name(to.name + ".part")
    if to.exists() and to.stat().st_size == sizes[name]: print("here already:", name); continue
    have = part.stat().st_size if part.exists() else 0
    with part.open("ab") as h: f.retrbinary(f"RETR {root}/{name}", h.write, 1 << 18, rest=have or None)
    if part.stat().st_size != sizes[name]: sys.exit(f"{name}: {part.stat().st_size} of {sizes[name]} bytes")
    part.rename(to); print(f"{sizes[name] >> 20:6} MB {name}", flush=True)
