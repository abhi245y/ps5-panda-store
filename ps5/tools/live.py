#!/usr/bin/env python3
"""Compares addresses found in the copied program with the running game: read only, a few KB.
Usage: live.py [host]. GTA VI 01.002.001 in story mode, ps5debug on port 744."""
import socket, struct, sys, time
sys.stdout.reconfigure(line_buffering=True)
END = time.time() + 45  # stops between two reads, never inside one
BASE = 0x400000
s = socket.create_connection((sys.argv[1] if len(sys.argv) > 1 else __import__("os").environ["PS5_HOST"], 744), 5); s.settimeout(10)
def rx(n):
    b = bytearray()
    while len(b) < n:
        s.setsockopt(socket.IPPROTO_TCP, socket.TCP_QUICKACK, 1)  # the answer comes in two parts; without this each read waits 40 ms
        c = s.recv(n - len(b))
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
    if time.time() > END: sys.exit("stopped after 45 s, the rest is not read")
    if not 0x10000 <= a < 1 << 47: return None
    return rx(n) if cmd(0xbdaa0002, struct.pack("<IQI", game[0], a, n)) else None
def q(a): b = read(a, 8); return struct.unpack("<Q", b)[0] if b else 0
def d(a): b = read(a, 4); return struct.unpack("<I", b)[0] if b else None
if (read(BASE + 0x6c7c1d0, 4) or b"") != b"\x55\x48\x89\xe5": sys.exit("not GTA VI 01.002.001")
info = q(BASE + 0xdcdbcb0)
print(f"PLAYER_INFO {info:#x}, handle at +0x9c {d(info + 0x9c):#x}" if info else "PLAYER_INFO null")
if info:
    # 0x1ADFF60 repeated: the player's handle to its holder, whose +0x18 is the entity the money functions take
    h = d(info + 0x9c) or 0
    b = read(q(BASE + 0xdcece58) + ((h & 0x1ffff) * d(BASE + 0xdcece4c) + 0x26) * 2, 2)
    i, pool = struct.unpack("<H", b)[0] if b else 0xffff, q(BASE + 0xdcece68)
    if h & 0x3e0000 == 0x60000 and i != 0xffff and pool:
        holder = q(pool + 0x260) + i * q(pool + 0x268); entity = q(holder + 0x18)
        print(f"  holder {holder:#x}, entity {entity:#x}: +8 {d(entity + 8) or 0:#x}, +0xc {d(entity + 0xc) or 0:#x} (0xa1212100 as in an inventory?)")
    else: print("  no holder")
# places inside a record, as shoprooms.rs entity_place() and vehicles_near() read them on the PC
if info:
    def place(e):
        b = read(e, 0x90)
        if not b: return "unreadable"
        x, y, z = struct.unpack_from("<fff", b, 0x70); i, j = struct.unpack_from("<hh", b, 0x7c)
        return f"at ({x + i * 32:.2f} {y + j * 32:.2f} {z:.2f}), model key {q(struct.unpack_from('<Q', b, 0x20)[0] + 0x60):#x}, handle +0x9c {d(e + 0x9c) or 0:#x}"
    print("player:", place(info), "(compare with where he stands)")
    b = read(q(BASE + 0xd827180), 0x30); storage, stride, room = struct.unpack_from("<QII", b); f = read(struct.unpack_from("<Q", b, 0x20)[0], 4 * room) or b""
    for i in [i for i in range(len(f) // 4) if struct.unpack_from("<I", f, 4 * i)[0] & 0x1ffff == 0x1ffff][:5]: print(f"vehicle {i}:", place(storage + i * stride))
inv = q(BASE + 0xdcdbca8)
if inv:
    n, table = d(inv + 0x77c8), q(inv + 0x77d0)
    ids = []
    for g in range(min(n or 0, 16)):
        b = read(table + g * 0x110, 0x110) or bytes(0x110)
        ids += [(struct.unpack_from("<I", b, 16 + i * 16)[0], struct.unpack_from("<Q", b, 24 + i * 16)[0]) for i in range(16) if table and b[i] < 0x80]
    print(f"INVENTORIES {inv:#x}: {n} groups, {len(ids)} inventories")
    for k, ptr in ids:
        if ptr and k == 1 or ptr and k >> 24 == 0xb0: print(f"  id {k:#x} at {ptr:#x}, its own id fields {[hex(d(ptr + o) or 0) for o in (8, 12)]}, items at {q(ptr + 0x10):#x}")
db = q(BASE + 0xdcedb10)
if db:
    # as the game's own lookup 0x5704A80 reads it: rows of 0x68 bytes, sorted by key
    table, count = q(db + 0x58), struct.unpack("<H", read(db + 0x60, 2))[0]
    print(f"ITEM_DB {db:#x}: table {table:#x}, count {count}")
    for name, key in (("currency_cash", 0x7c407083), ("known vehicle", 0x6b73f22b), ("house donor", 0x01c675fb)):
        lo, hi = 0, count
        while lo < hi:
            mid = (lo + hi) // 2; k = d(table + mid * 0x68)
            if k is None: sys.exit("  a row cannot be read")
            lo, hi = (mid + 1, hi) if k < key else (lo, mid)
        row = read(table + lo * 0x68, 0x68) if lo < count else None
        found = bool(row) and struct.unpack_from("<I", row)[0] == key
        print(f"  {name} {key:#x}: {'found at row ' + str(lo) if found else 'NOT found'}", row.hex(" ", 8) if found else "")
db = q(BASE + 0xdcf0030)
if db:
    # the mod's own way (shop.rs record() and lend_costs): the PC's offsets and row sizes
    print(f"ITEM_DB {db:#x}")
    for at, size in ((0x18, 0x40), (0x30, 0x28), (0x48, 0x28)):
        table, count = q(db + at), struct.unpack("<H", read(db + at + 8, 2))[0]
        print(f"  +{at:#x}: {count} rows of {size:#x} at {table:#x}")
        for name, key in (("currency_cash", 0x7c407083), ("known vehicle", 0x6b73f22b), ("house donor", 0x01c675fb)):
            lo, hi = 0, count
            while lo < hi:
                mid = (lo + hi) // 2; k = d(table + mid * size)
                if k is None: sys.exit("  a row cannot be read")
                lo, hi = (mid + 1, hi) if k < key else (lo, mid)
            row = read(table + lo * size, size) if lo < count else None
            found = bool(row) and struct.unpack_from("<I", row)[0] == key
            print(f"    {name}: {'row ' + str(lo) + ': ' + row.hex(' ', 8) if found else 'not in it'}")
            if found and size == 0x40: r = q(table + lo * size + 0x20); print(f"      record {r:#x}: {(read(r, 0x40) or b'').hex(' ', 8)}")
# the pools: flags at +0x20, mask at +0x28. Bits 17 and up of a flag are the generation of the slot.
owners = {"blips": 0xe769488, "interiors": 0xc57ece8, **{f"type {i}": 0xe799500 + 8 * i for i in (1, 2, 3, 4, 5, 6, 8, 9, 10, 12, 13, 14)}}
for name, at in owners.items():
    b = read(q(BASE + at), 0x30)
    if not b: print(f"pool {name}: none"); continue
    storage, stride, room = struct.unpack_from("<QII", b); flags, mask = struct.unpack_from("<QI", b, 0x20)
    f = read(flags, 4 * min(room, 2048)) or b""
    live = [i for i in range(len(f) // 4) if struct.unpack_from("<I", f, 4 * i)[0] & mask == mask]
    print(f"pool {name}: {room} of {stride:#x} at {storage:#x}, mask {mask:#x}, +0x10 {struct.unpack_from('<i', b, 0x10)[0]}, live {len(live)}" + (" of the first 2048" if room > 2048 else ""))
    if name == "blips":
        for i in live[:3]: print(f"  blip {i}: handle {d(storage + i * stride + 0x140) or 0:#x} (slot {i} << 8 with its generation {struct.unpack_from('<I', f, 4 * i)[0] >> 24:#x})")
    elif live: print("  first live record's vtable:", hex((q(storage + live[0] * stride) or BASE) - BASE))
    if name in ("type 2", "type 3", "type 4") and live:
        # an entity's type byte at +0x30 must be the pool's own number (2 vehicle, 3 ped, 4 object)
        print("  type bytes:", sorted({(read(storage + i * stride + 0x30, 1) or b"?")[0] for i in live[:40]}))
# the doors: what shopdoors.rs listed() reads
head = read(BASE + 0xb053e48, 16)
if head:
    groups, table = struct.unpack("<I4xQ", head); good = bad = held = 0; sample = []
    print(f"doors: {groups} groups at {table:#x}")
    n = min(groups, 256) if groups <= 4096 else 0
    rows = (read(table, n * 0x110) if n else None) or b""
    for g in range(len(rows) // 0x110):
        row = rows[g * 0x110:][:0x110]
        for i in range(16):
            if row[i] & 0x80 or good + bad >= 40: continue
            ident, record = struct.unpack_from("<QQ", row, 0x10 + 16 * i); r = read(record, 0x101)
            if not r or struct.unpack_from("<Q", r, 0x10)[0] != ident: bad += 1; continue
            good += 1; handle = struct.unpack_from("<I", r, 0x2c)[0]
            if handle & 0x1ffff != 0x1ffff:
                held += 1; sample.append(f"  door {ident:#x}: handle {handle:#x} slot {handle & 0x1ffff}, flags {struct.unpack_from('<I', r, 0x34)[0]:#x}, ratios {r[0xea:0xf2].hex()}, mode {r[0x100]}")
    print(f"  records with their own id: {good}, without: {bad}, with an object: {held}"); print("\n".join(sample[:5]))
