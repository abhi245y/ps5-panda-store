#!/usr/bin/env python3
"""Copies the running GTA VI 01.002.001's own program (code and data) from the PS5's memory, through
ps5debug, to look for the places that missing.py lists. Only reads. Needs the game open.
Usage: copy_program.py [--list] [--data NAME | --all NAME | --add NAME ADDRESS.. | --aux NAME] [host]
Without a name: the whole program into ps5/program/. --data NAME: only its writable data, --all NAME: also
the game's heaps (about 5.5 GB, the largest one last), into ps5/program/snap-NAME/, with maps.json.
All of it is ignored by git: game code and data, never to be shared. --add puts the whole mapping
around each address into a copy that exists, --aux the area of the script programs (3 GB).
PS5_OTHER_VERSION=NAME copies the program of a version nobody has looked at yet, into ~/ps5-game-copies/NAME, with a pause
after each piece, and refuses 01.002.001.
Both only make sense in the same run of the game. Ctrl-C or SIGTERM stops between two reads."""
import hashlib, json, signal, socket, struct, sys, time
from pathlib import Path
args = [a for a in sys.argv[1:] if a != "--list"]
MODE = next((a for a in ("--data", "--all", "--add", "--aux") if a in args), None)
MORE = MODE in ("--add", "--aux")  # to a copy that exists
LABEL = args.pop(args.index(MODE) + 1) if MODE else None
if MODE: args.remove(MODE)
WANTED = [int(a, 16) for a in args if a.startswith("0x")]; args = [a for a in args if not a.startswith("0x")]
if LABEL is not None and not LABEL.replace("-", "").isalnum(): sys.exit("a name of letters, digits and -")
OUT = Path(__file__).resolve().parent.parent / "program"
OTHER = __import__("os").environ.get("PS5_OTHER_VERSION")
if OTHER is not None:
    if MODE or not OTHER.replace("-", "").isalnum(): sys.exit("another version: only the program, into a folder of letters, digits and -")
    OUT = Path.home() / "ps5-game-copies" / OTHER
if LABEL: OUT /= f"snap-{LABEL}"
BASE, STEP = 0x400000, 1 << 20

def program(maps):
    """The game's own mappings: from its base on, without a gap of more than 16 MB."""
    out, end = [], BASE
    for name, a, b, prot in sorted(maps, key=lambda m: m[1]):
        if a < BASE: continue
        if a > end + (16 << 20) or a >= 0x18000000: break  # the mods' places start there
        out.append((name, a, b, prot)); end = b
    return out

def writable(maps): return [m for m in maps if m[3] & 3 == 3 and m[1] >= BASE and m[2] < 1 << 47]

def heaps(maps): return sorted((m for m in writable(maps) if m[0] == ""), key=lambda m: m[2] - m[1])

def joined(maps):
    """Neighbours as one piece: this area is thousands of small mappings."""
    out = []
    for name, a, b, prot in sorted(maps, key=lambda m: m[1]):
        if out and out[-1][2] == a and out[-1][3] == prot: out[-1] = (name, out[-1][1], b, prot)
        else: out.append((name, a, b, prot))
    return out

def demo():
    assert joined([("x", 8, 9, 3), ("x", 4, 8, 3), ("x", 10, 12, 3), ("x", 12, 13, 1)]) == [("x", 4, 9, 3), ("x", 10, 12, 3), ("x", 12, 13, 1)]
    m = [("x", 0x1000, 0x2000, 1), ("code", BASE, BASE + 0x100, 5), ("data", BASE + 0x100, BASE + 0x200, 3), ("", 0x200000000, 0x200001000, 3)]
    assert [n for n, *_ in program(m)] == ["code", "data"]
    assert [n for n, *_ in writable(m)] == ["data", ""] and len(heaps(m)) == 1 and [n for n, *_ in writable(program(m))] == ["data"]

demo()
if __name__ == "__main__":
    s = socket.create_connection((args[0] if args else __import__("os").environ["PS5_HOST"], 744), 5); s.settimeout(15)
    def rx(n):
        b = bytearray()
        while len(b) < n:
            s.setsockopt(socket.IPPROTO_TCP, socket.TCP_QUICKACK, 1)  # without this each read waits 40 ms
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
    known = head == bytes.fromhex("554889e5415741565348 83ec184c8b3d".replace(" ", ""))
    if known == (OTHER is not None): sys.exit("this is GTA VI 01.002.001" if known else "not GTA VI 01.002.001")
    if not cmd(0xbdaa0004, struct.pack("<I", game[0])): sys.exit("no memory map")
    maps = []
    for _ in range(struct.unpack("<I", rx(4))[0]):
        name, a, b, _, prot = struct.unpack("<32sQQQH", rx(58))
        maps.append((name.split(b"\0")[0].decode(errors="replace"), a, b, prot))
    parts = program(maps) if MODE is None else writable(program(maps)) + (heaps(maps) if MODE == "--all" else [])
    if OTHER:  # 01.003.001 lies elsewhere at every start (0x18880000 on 2026-12-27); its pieces have this name
        parts = sorted((m for m in maps if m[0] == "executable"), key=lambda m: m[1])
        if not parts or parts[0][3] != 5 or any(a[2] != b[1] for a, b in zip(parts, parts[1:])): sys.exit("the program is not one block that begins with its code")
        if parts[-1][2] - parts[0][1] > 400 << 20: sys.exit("more than 400 MB: too much for the program")
    if MORE and not (OUT / "maps.json").exists(): sys.exit(f"there is no copy {LABEL}")
    if MODE == "--aux": parts = joined(m for m in writable(maps) if m[0].startswith("(aux"))
    if MODE == "--add":
        parts = [m for m in maps if any(m[1] <= a < m[2] for a in WANTED)]
        nowhere = [hex(a) for a in WANTED if not any(m[1] <= a < m[2] for m in maps)]
        if nowhere or not WANTED: sys.exit(f"nothing is mapped at {nowhere}")
    stopped = []
    for sig in (signal.SIGINT, signal.SIGTERM): signal.signal(sig, lambda *_: stopped.append(1))
    for name, a, b, prot in parts: print(f"{a:#x}-{b:#x} {(b - a) >> 10:8} KB prot {prot:o} {name}")
    if "--list" in sys.argv: sys.exit()
    OUT.mkdir(parents=True, exist_ok=(not MODE or MORE) and OTHER is None)
    if OTHER or MODE and not MORE: (OUT / "maps.json").write_text(json.dumps([dict(zip(("name", "start", "end", "prot"), m)) for m in maps], indent=1))
    began, index = time.time(), json.loads((OUT / "index.json").read_text()) if MORE and (OUT / "index.json").exists() else []
    for name, a, b, prot in parts:
        file = OUT / f"{a:x}-{b:x}.bin"; part = file.with_suffix(".part"); bad = []  # .bin only once it is whole
        digest = hashlib.sha256()
        with part.open("wb") as f:
            for at in range(a, b, STEP):
                if stopped: sys.exit(f"stopped at {at:#x}, {part.name} is not whole")
                n = min(STEP, b - at); got = read(at, n)
                if prot & 4 and at == a and got is not None and not any(got):  # 14.42 with ps5debug-ng, 2026-12-27: "ok", and zeros
                    sys.exit("the code reads as zeros: this console does not give it")
                if got is None: bad.append(hex(at)); got = bytes(n)
                digest.update(got)
                if OTHER: time.sleep(0.25)  # the game goes on in between
                if got.count(0) == n: f.seek(n, 1)  # empty memory takes no room on the disk
                else: f.write(got)
            f.truncate(b - a)
        part.replace(file); index = [i for i in index if i["file"] != file.name]
        index.append({"file": file.name, "start": a, "end": b, "prot": prot, "name": name, "unreadable": bad, "sha256": digest.hexdigest()})
        (OUT / "index.json").write_text(json.dumps(index, indent=1))
        print(file.name, "unreadable:", bad or "none", f"{time.time() - began:.0f} s", flush=True)
