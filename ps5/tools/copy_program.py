#!/usr/bin/env python3
"""Copies the running GTA VI 01.002.001's own program (code and data) from the PS5's memory, through
ps5debug, to look for the places in MISSING.md. Only reads. Usage: copy_program.py [--list] [host]
Writes ps5/program/ (ignored by git: game code, never to be shared). Needs the game open."""
import hashlib, json, socket, struct, sys, time
from pathlib import Path
args = [a for a in sys.argv[1:] if a != "--list"]
OUT = Path(__file__).resolve().parent.parent / "program"
BASE, STEP = 0x400000, 1 << 20

def program(maps):
    """The game's own mappings: from its base on, without a gap of more than 16 MB."""
    out, end = [], BASE
    for name, a, b, prot in sorted(maps, key=lambda m: m[1]):
        if a < BASE: continue
        if a > end + (16 << 20) or a >= 0x18000000: break  # the mods' places start there
        out.append((name, a, b, prot)); end = b
    return out

def demo():
    m = [("x", 0x1000, 0x2000, 1), ("code", BASE, BASE + 0x100, 5), ("data", BASE + 0x100, BASE + 0x200, 3), ("heap", 0x200000000, 0x200001000, 3)]
    assert [n for n, *_ in program(m)] == ["code", "data"]

demo()
if __name__ == "__main__":
    s = socket.create_connection((args[0] if args else "192.168.1.22", 744), 5); s.settimeout(15)
    def rx(n):
        b = bytearray()
        while len(b) < n:
            c = s.recv(min(n - len(b), 1 << 16))
            if not c: sys.exit("ps5debug closed the connection")
            b += c
        return bytes(b)
    def cmd(i, b=b""):
        s.sendall(struct.pack("<III", 0xffaabbcc, i, len(b)) + b)
        return struct.unpack("<I", rx(4))[0] == 0x80000000
    if not cmd(0xbdaa0001): sys.exit("no process list")
    ps = [(rx(32).split(b"\0")[0], struct.unpack("<I", rx(4))[0]) for _ in range(struct.unpack("<I", rx(4))[0])]
    game = [p for n, p in ps if n == b"eboot.bin"]
    if len(game) != 1: sys.exit(f"GTA VI is not running, or not alone: {game}")
    def read(a, n):
        return rx(n) if cmd(0xbdaa0002, struct.pack("<IQI", game[0], a, n)) else None
    head = read(BASE + 0x6c7c1d0, 16)
    if head != bytes.fromhex("554889e5415741565348 83ec184c8b3d".replace(" ", "")): sys.exit("not GTA VI 01.002.001")
    if not cmd(0xbdaa0004, struct.pack("<I", game[0])): sys.exit("no memory map")
    maps = []
    for _ in range(struct.unpack("<I", rx(4))[0]):
        name, a, b, _, prot = struct.unpack("<32sQQQH", rx(58))
        maps.append((name.split(b"\0")[0].decode(errors="replace"), a, b, prot))
    parts = program(maps)
    for name, a, b, prot in parts: print(f"{a:#x}-{b:#x} {(b - a) >> 10:8} KB prot {prot:o} {name}")
    if "--list" in sys.argv: sys.exit()
    OUT.mkdir(exist_ok=True)
    began, index = time.time(), []
    for name, a, b, prot in parts:
        file = OUT / f"{a:x}-{b:x}.bin"; bad = []
        with file.open("wb") as f:
            for at in range(a, b, STEP):
                n = min(STEP, b - at); got = read(at, n)
                if got is None: bad.append(hex(at)); got = bytes(n)
                f.write(got)
        index.append({"file": file.name, "start": a, "end": b, "prot": prot, "name": name, "unreadable": bad, "sha256": hashlib.sha256(file.read_bytes()).hexdigest()})
        print(file.name, "unreadable:", bad or "none", f"{time.time() - began:.0f} s", flush=True)
    (OUT / "index.json").write_text(json.dumps(index, indent=1))
