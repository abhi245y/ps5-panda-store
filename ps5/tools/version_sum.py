#!/usr/bin/env python3
"""The check of the game's version (loader/version.h), run on copies of the game's memory.

  --write        makes loader/version_table.h from the copy of 01.002.001 in ps5/program (sums only, no bytes of the game)
  (nothing)      runs the C code itself: our copy, patched copies of it, and copies that must be refused
  --other FOLDER also a copy of another version, which must be refused
"""
import csv, re, subprocess, sys, tempfile
from pathlib import Path
PS5 = Path(__file__).resolve().parent.parent
TABLE = PS5 / "loader/version_table.h"
source = (PS5 / "loader/version.h").read_text()
TABLES, SIZE = (int(x, 16) for x in re.search(r"TABLES = (0x[0-9a-f]+), TABLES_SIZE = (0x[0-9a-f]+)", source).groups())
GAME, PAGE, BLOCK, START = 0x400000, 4096, 65536, 64
# Written in the source and not in the tables of ps5/data: function, where it is used.
MORE = {0x6c7c1d0: "loader/common.h", 0x1753b30: "payload/main.c, the screen", 0x8ddf110: "split/paint.rs", 0x1d4f9b0: "split/paint.rs",
        0x1d49810: "split/paint.rs", 0x1d4c170: "split/paint.rs", 0x1d516d0: "split/paint.rs", 0x8f669f0: "mod/src/photos.rs",
        0x8f66a00: "mod/src/photos.rs", 0x8f66a10: "mod/src/photos.rs", 0x1bcbcd0: "mod/src/photos.rs", 0x3fcf5d0: "mod/src/photos.rs",
        0x3fcfb00: "mod/src/photos.rs", 0x6b700: "shophelp.rs", 0x21cb260: "shophelp.rs", 0x21c65a0: "shophelp.rs", 0x21cc510: "shophelp.rs",
        0x6d52730: "shophelp.rs", 0x6d52820: "shophelp.rs", 0x5fbdb0: "shophud.rs"}
# Tables of functions behind the read-only block, with the bytes that are pointers into the code.
VTABLES = {0xa3b7e50: 64, 0xa0e5e90: 64, 0xa0e5d70: 24, 0xa398c50: 24, 0xa3b0c00: 64}


def sum_of(data):
    total = 0xcbf29ce484222325
    for b in data:
        total = (total ^ b) * 0x100000001b3 & 0xffffffffffffffff
    return total & 0xffffffff


def copy(folder):
    """Code and read-only block of a copy, the first two parts of the program."""
    parts = sorted((p for p in folder.glob("*-*.bin") if re.fullmatch(r"[0-9a-f]+-[0-9a-f]+", p.stem)), key=lambda p: int(p.name.split("-")[0], 16))[:2]
    return parts[0].read_bytes(), parts[1].read_bytes()


def at(folder, rva, n):
    for p in folder.glob("*-*.bin"):
        if re.fullmatch(r"[0-9a-f]+-[0-9a-f]+", p.stem):
            start, end = (int(x, 16) for x in p.stem.split("-"))
            if start <= rva + GAME < end:
                with p.open("rb") as f:
                    f.seek(rva + GAME - start)
                    b = f.read(n)
                    assert len(b) == n, p
                    return b


def table(name, items, width):
    return f"#define {name} \\\n    " + ", \\\n    ".join(", ".join(items[i:i + width]) for i in range(0, len(items), width)) + "\n"


def rows(name):
    return csv.DictReader((PS5 / "data" / name).open(encoding="utf-8"), delimiter="\t")


code, tables = copy(PS5 / "program")
behind = {a: at(PS5 / "program", a, n) for a, n in VTABLES.items()}
assert len(code) == TABLES and len(tables) == SIZE
if "--write" in sys.argv:
    used = {int(r["ps5_rva"], 16) for r in rows("ps5-natives.tsv") if r["ps5_rva"]}
    used |= {int(r["ps5_rva"], 16) for r in rows("ps5-internals.tsv") if r["ps5_rva"] and r["kind"] != "global"}
    used = sorted({a for a in used if a < TABLES} | set(MORE))  # code only
    places = [(a, START, code[a:a + START]) for a in used] + [(a, len(b), b) for a, b in sorted(behind.items())]
    TABLE.write_text("/* Made by ../tools/version_sum.py --write. Sums of the game's data and code and of what the mod uses of it. */\n"
                     + table("PAGE_SUMS", [f"0x{sum_of(tables[p:p + PAGE]):08x}" for p in range(0, SIZE, PAGE)], 8)
                     + table("CODE_SUMS", [f"0x{sum_of(code[p:p + BLOCK]):08x}" for p in range(0, TABLES, BLOCK)], 8)
                     + table("PLACES", [f"{{0x{a:x}, {n}, 0x{sum_of(b):08x}}}" for a, n, b in places], 4))
    print(len(places), "places")
    sys.exit()

first = 0x6b700
patched = bytearray(tables); patched[0x5000] ^= 1; patched[0xA00000] ^= 1
half = bytearray(tables); half[SIZE // 2:] = tables[SIZE // 2 - 8:-8]  # eight bytes more in the middle
changed = bytearray(code); changed[first + 40] ^= 1
many = bytearray(code)
for a in [int(a, 16) for a in re.findall(r"\{(0x[0-9a-f]+), 64, ", TABLE.read_text())][:40]:
    many[a] ^= 1
moved = bytearray(code); moved[0x1000000:] = code[0x1000000 - 8:-8]
elsewhere = bytearray(code); elsewhere[0x5000000 + 7] ^= 1
cases = [("ours", code, tables, True), ("two patched bytes", code, bytes(patched), True), ("eight bytes more in the middle", code, bytes(half), False),
         ("patched, and another mod in one function", bytes(changed), bytes(patched), True), ("patched, and 40 functions changed", bytes(many), bytes(patched), False), ("nothing there", code, bytes(SIZE), False),
         ("patched, and the code moved", bytes(moved), bytes(patched), False), ("patched, also in code the mod does not use", bytes(elsewhere), bytes(patched), True)]
if "--other" in sys.argv:
    cases.append(("the other version", *copy(Path(sys.argv[sys.argv.index("--other") + 1]).expanduser()), False))
with tempfile.TemporaryDirectory(dir=PS5 / "program") as d:
    d = Path(d)
    (d / "check.c").write_text("""#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define GAME UINT64_C(0x400000)
#define OTHER "refused: another version, %s"
static char which_game[40] = "a copy";
static void say(const char *f, ...) { va_list a; va_start(a, f); vprintf(f, a); va_end(a); puts(""); }
#define tell say
static FILE *code, *tables, *behind;
static bool read_game(uint64_t at, void *out, uint32_t n);
#include "%s"
static bool read_game(uint64_t at, void *out, uint32_t n) {
    at -= GAME;
    FILE *f = at < TABLES ? code : at < TABLES + TABLES_SIZE ? tables : behind;
    return !fseek(f, (long)(at < TABLES ? at : at < TABLES + TABLES_SIZE ? at - TABLES : at - TABLES - TABLES_SIZE), SEEK_SET) && fread(out, 1, n, f) == n;
}
int main(int n, char **a) { (void)n; code = fopen(a[1], "rb"); tables = fopen(a[2], "rb"); behind = fopen(a[3], "rb"); return known_version() ? 0 : 3; }
""" .replace("%s\"\nstatic bool read", f"{PS5}/loader/version.h\"\nstatic bool read"))
    subprocess.run(["cc", "-O2", "-Wall", "-Werror", "-o", d / "check", d / "check.c"], check=True)
    with (d / "behind").open("wb") as f:
        for a, b in behind.items():
            f.seek(a - TABLES - SIZE); f.write(b)
    for name, c, t, good in cases:
        (d / "code").write_bytes(c); (d / "tables").write_bytes(t[:SIZE].ljust(SIZE, b"\0"))
        r = subprocess.run([d / "check", d / "code", d / "tables", d / "behind"], capture_output=True, text=True)
        lines = r.stdout.splitlines()
        print(f"{name}: {'starts' if r.returncode == 0 else 'refused'}" + (f" ({lines[-1]})" if lines else ""))
        assert (name == "ours") == (not lines), r.stdout  # ours is known by the one sum
        assert r.returncode == (0 if good else 3), r.stdout + r.stderr
print("PASSED")
