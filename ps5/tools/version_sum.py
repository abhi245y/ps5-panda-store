#!/usr/bin/env python3
"""Is the sum by which the payload knows the game's version the one of the copied program? It runs the C code itself."""
import re, subprocess, tempfile
from pathlib import Path
PS5 = Path(__file__).resolve().parent.parent
source = (PS5 / "loader/common.h").read_text()
at, size = (int(x, 16) for x in re.search(r"TABLES = (0x[0-9a-f]+), TABLES_SIZE = (0x[0-9a-f]+)", source).groups())
want = re.search(r"TABLES_SUM UINT64_C\((0x[0-9a-f]+)\)", source)[1]
code = re.search(r"static uint64_t sum_of\(.*?\n}\n", source, re.S)[0]
copy = PS5 / f"program/{at + 0x400000:x}-{at + 0x400000 + size:x}.bin"
assert copy.stat().st_size == size
with tempfile.TemporaryDirectory() as d:
    c = Path(d) / "sum.c"
    c.write_text("#include <stdint.h>\n#include <stdio.h>\n" + code + """
int main(int n, char **a) { static unsigned char part[1 << 20]; uint64_t sum = UINT64_C(0xcbf29ce484222325); size_t got;
    FILE *f = fopen(a[1], "rb"); while ((got = fread(part, 1, sizeof(part), f))) sum = sum_of(sum, part, got); printf("%#llx", (unsigned long long)sum); }""")
    subprocess.run(["cc", "-O2", "-o", f"{d}/sum", c], check=True)
    got = subprocess.run([f"{d}/sum", copy], check=True, capture_output=True, text=True).stdout
assert got == want, f"the copy has {got}, the payload wants {want}"
print("the same:", got)
