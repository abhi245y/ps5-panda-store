#!/usr/bin/env python3
"""The one-byte "Close game fix" (by Eizovoid, from the console's PPSA38500.xml) for a running
GTA VI 01.002.001, through ps5debug. Shows the code there; writes only with --write OLD, where
OLD is the byte seen before. Usage: closefix.py [--write 00] [host]"""
import socket, struct, subprocess, sys, tempfile
args = sys.argv[1:]
old = bytes.fromhex(args.pop(args.index("--write") + 1)) if "--write" in args else None
if old is not None: args.remove("--write")
s = socket.create_connection((args[0] if args else __import__("os").environ["PS5_HOST"], 744), 5); s.settimeout(8)
def rx(n):
    b = b""
    while len(b) < n:
        c = s.recv(n - len(b))
        if not c: sys.exit("ps5debug closed the connection")
        b += c
    return b
def ok(): return struct.unpack("<I", rx(4))[0] == 0x80000000
def cmd(i, b=b""): s.sendall(struct.pack("<III", 0xffaabbcc, i, len(b)) + b); return ok()
assert cmd(0xbdaa0001)
ps = [(rx(32).split(b"\0")[0], struct.unpack("<I", rx(4))[0]) for _ in range(struct.unpack("<I", rx(4))[0])]
print("frame generation running:", [n.decode() for n, _ in ps if b"mvfg" in n] or "no")
game = [p for n, p in ps if n == b"eboot.bin"]
if len(game) != 1: sys.exit(f"GTA VI is not running, or not alone: {game}")
print("GTA VI pid:", game[0])  # A game started again is a new one, without the fix.
def read(a, n):
    if not cmd(0xbdaa0002, struct.pack("<IQI", game[0], a, n)): sys.exit(f"cannot read {a:#x}")
    return rx(n)
FIX = 0x69743b2
# Is an address in that file absolute, or counted from 0x400000? "No Vignette" has known bytes there.
known = [b for b in (0, 0x400000) if read(b + 0xe724cd, 6).hex() in ("0f8530010000", "e93101000090")]
print("base:", [hex(b) for b in known])
if len(known) != 1: sys.exit("not the expected game version")
at = known[0] + FIX
code = read(at - 48, 80)
print("byte now:", code[48:49].hex(), "| around:", code[40:58].hex(" "))
for skip in range(12):  # the right start is the one where the listings agree
    with tempfile.NamedTemporaryFile() as f:
        f.write(code[skip:]); f.flush()
        out = subprocess.run(["objdump", "-D", "-b", "binary", "-mi386:x86-64", f"--adjust-vma={at - 48 + skip:#x}", f.name], capture_output=True, text=True).stdout.splitlines()
    if skip in (0, 5, 11): print(f"-- from {skip}", *[l for l in out if ":\t" in l][6 - skip // 3:18], sep="\n")
if old is None: sys.exit()
if code[48:49] != old: sys.exit("not the byte you expected: nothing written")
if not cmd(0xbdaa0003, struct.pack("<IQI", game[0], at, 1)): sys.exit("write refused")
s.sendall(b"\x01")
if not ok(): sys.exit("write failed")
print("written, now:", read(at, 1).hex())
