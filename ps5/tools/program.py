"""The copied program (copy_program.py) by RVA, with a disassembler, for the search of the places that missing.py lists."""
import csv, json, struct, subprocess, tempfile
from pathlib import Path
PS5 = Path(__file__).resolve().parent.parent
BASE = 0x400000
PARTS = [(p["start"] - BASE, (PS5 / "program" / p["file"]).read_bytes(), p["prot"]) for p in json.loads((PS5 / "program/index.json").read_text())]
CODE = PARTS[0][1]

def read(rva, n):
    for start, data, _ in PARTS:
        if start <= rva and rva + n <= start + len(data): return data[rva - start:rva - start + n]
    return None
def u64(rva): b = read(rva, 8); return struct.unpack("<Q", b)[0] if b else None
def natives():
    with (PS5 / "data/ps5-natives.tsv").open(encoding="utf-8") as f:
        return [(r["name"], int(r["hash"], 16), int(r["ps5_rva"], 16) if r["ps5_rva"] else None) for r in csv.DictReader(f, delimiter="\t")]
def dis(rva, n=0x100):
    with tempfile.NamedTemporaryFile() as f:
        f.write(read(rva, n)); f.flush()
        out = subprocess.run(["objdump", "-D", "-b", "binary", "-mi386:x86-64", "-Mintel", f"--adjust-vma={rva:#x}", f.name], capture_output=True, text=True).stdout
    return [l for l in out.splitlines() if ":\t" in l]
def find(pattern, data=CODE):
    out, at = [], data.find(pattern)
    while at >= 0: out.append(at); at = data.find(pattern, at + 1)
    return out
