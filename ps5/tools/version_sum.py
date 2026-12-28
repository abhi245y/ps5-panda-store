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
GAME, PAGE, START = 0x400000, 4096, 16


def sum_of(data):
    total = 0xcbf29ce484222325
    for b in data:
        total = (total ^ b) * 0x100000001b3 & 0xffffffffffffffff
    return total & 0xffffffff


def copy(folder):
    """Code and read-only block of a copy, the first two parts of the program."""
    parts = sorted((p for p in folder.glob("*-*.bin") if re.fullmatch(r"[0-9a-f]+-[0-9a-f]+", p.stem)), key=lambda p: int(p.name.split("-")[0], 16))[:2]
    return parts[0].read_bytes(), parts[1].read_bytes()


def rows(name):
    return csv.DictReader((PS5 / "data" / name).open(encoding="utf-8"), delimiter="\t")


code, tables = copy(PS5 / "program")
assert len(code) == TABLES and len(tables) == SIZE
if "--write" in sys.argv:
    used = {int(r["ps5_rva"], 16) for r in rows("ps5-natives.tsv") if r["ps5_rva"]}
    used |= {int(r["ps5_rva"], 16) for r in rows("ps5-internals.tsv") if r["ps5_rva"] and r["kind"] != "global"}
    used = sorted(a for a in used if a < TABLES)  # code only
    lines = [", ".join(f"0x{sum_of(tables[p:p + PAGE]):08x}" for p in range(q, min(q + 8 * PAGE, SIZE), PAGE)) for q in range(0, SIZE, 8 * PAGE)]
    starts = [", ".join(f"{{0x{a:x}, 0x{sum_of(code[a:a + START]):08x}}}" for a in used[i:i + 4]) for i in range(0, len(used), 4)]
    TABLE.write_text("/* Made by ../tools/version_sum.py --write. Sums of the game's data and of the functions the mod uses. */\n"
                     "#define PAGE_SUMS \\\n    " + ", \\\n    ".join(lines) + "\n#define STARTS \\\n    " + ", \\\n    ".join(starts) + "\n")
    print(len(lines) * 8, "pages or fewer,", len(used), "functions")
    sys.exit()

first = int(re.search(r"STARTS \\\n\s+\{(0x[0-9a-f]+)", TABLE.read_text())[1], 16)
patched = bytearray(tables); patched[0x5000] ^= 1; patched[0xA00000] ^= 1
half = bytearray(tables); half[SIZE // 2:] = tables[SIZE // 2 - 8:-8]  # eight bytes more in the middle
changed = bytearray(code); changed[first] ^= 1
cases = [("ours", code, tables, True), ("two patched bytes", code, bytes(patched), True), ("eight bytes more in the middle", code, bytes(half), False),
         ("patched, and a function changed", bytes(changed), bytes(patched), False), ("nothing there", code, bytes(SIZE), False)]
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
static FILE *code, *tables;
static bool read_game(uint64_t at, void *out, uint32_t n);
#include "%s"
static bool read_game(uint64_t at, void *out, uint32_t n) {
    at -= GAME;
    FILE *f = at < TABLES ? code : tables;
    return !fseek(f, (long)(at < TABLES ? at : at - TABLES), SEEK_SET) && fread(out, 1, n, f) == n;
}
int main(int n, char **a) { (void)n; code = fopen(a[1], "rb"); tables = fopen(a[2], "rb"); return known_version() ? 0 : 3; }
""" .replace("%s\"\nstatic bool read", f"{PS5}/loader/version.h\"\nstatic bool read"))
    subprocess.run(["cc", "-O2", "-Wall", "-Werror", "-o", d / "check", d / "check.c"], check=True)
    for name, c, t, good in cases:
        (d / "code").write_bytes(c); (d / "tables").write_bytes(t[:SIZE].ljust(SIZE, b"\0"))
        r = subprocess.run([d / "check", d / "code", d / "tables"], capture_output=True, text=True)
        lines = r.stdout.splitlines()
        print(f"{name}: {'starts' if r.returncode == 0 else 'refused'}" + (f" ({lines[-1]})" if lines else ""))
        assert r.returncode == (0 if good else 3), r.stdout + r.stderr
print("PASSED")
