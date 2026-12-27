#!/usr/bin/env python3
"""Finds this port's addresses again in the copied program of another version of GTA VI (copy_program.py with
PS5_OTHER_VERSION). Only reads files on this computer. An address counts as found when its own code is there exactly
once, or when the code around the places that use it leads to one address only; everything else is left for a person.
Usage: find_version.py FOLDER [out.tsv]     find_version.py --demo   (the known version, moved about: the answers are known)
Needs numpy and capstone. Offsets inside the game's structures and the scripts are not looked at."""
import csv, json, re, struct, sys
from collections import Counter
from pathlib import Path
import capstone, numpy as np
from capstone import x86

PS5 = Path(__file__).resolve().parent.parent
BASE = 0x400000
MD = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64); MD.detail = True
SOURCES = {  # addresses that are written in the sources: file, name, address
    "loader/common.h": r"\b(PED_ID|EVENT|LOCK) = (0x[0-9a-f]+)",
    "mod/src/photos.rs": r"const (ALLOCATE|TOTAL|MAP|MAKE_TEXTURE|MAKE_DICTIONARY|ADD_TEXTURE|TEXTURE_KIND|VIEWS|DICTIONARIES): usize = (0x[0-9a-fA-F_]+)",
    "mod/src/menu.rs": r"const (MOVIES): usize = (0x[0-9a-fA-F_]+)",
    "mod/src/specs.rs": r"const (TABLE): usize = (0x[0-9a-fA-F_]+)",
    "mod/src/unlock.rs": r"const (LIST): usize = (0x[0-9a-fA-F_]+)",
    "split/paint.rs": r"static (ROOT|CREATE|GET|SET|CALL): AtomicU64 = AtomicU64::new\((0x[0-9a-fA-F_]+)\)",
}

def wanted():
    """(name, address, hash of a native or None)"""
    out = [(r["name"], int(r["ps5_rva"], 16), int(r["hash"], 16)) for r in rows("ps5-natives.tsv") if r["ps5_rva"]]
    out += [(f'{r["group"]}/{r["name"]}', int(r["ps5_rva"], 16), None) for r in rows("ps5-internals.tsv") if r["ps5_rva"]]
    for file, pattern in SOURCES.items():
        found = re.findall(pattern, (PS5 / file).read_text(encoding="utf-8"))
        assert len(found) == pattern.split(")")[0].count("|") + 1, file
        out += [(f"{file}:{n}", int(a.replace("_", ""), 16), None) for n, a in found]
    return out

def rows(name):
    with (PS5 / "data" / name).open(encoding="utf-8") as f: return list(csv.DictReader(f, delimiter="\t"))

def load(folder):
    first = min(json.loads((folder / "index.json").read_text()), key=lambda p: p["start"])
    # Not always at BASE: 01.003.001 lies elsewhere at every start. Everything here counts from the program's beginning.
    assert first["prot"] & 4 and not first["unreadable"], "the first piece is not the whole code"
    return (folder / first["file"]).read_bytes()

def signature(code, at, most, stop):
    """The instructions from `at` on, as bytes and a mask that leaves out every distance to somewhere else."""
    sig, mask = bytearray(), bytearray()
    for n, i in enumerate(MD.disasm(code[at:at + 16 * most], at)):
        if n == most: break
        keep = bytearray(b"\1" * i.size)
        far = any(o.type == x86.X86_OP_MEM and o.mem.base == x86.X86_REG_RIP for o in i.operands)
        if far: keep[i.disp_offset:i.disp_offset + 4] = bytes(4)
        if i.group(capstone.CS_GRP_CALL) or i.group(capstone.CS_GRP_JUMP):
            if i.imm_offset: keep[i.imm_offset:i.imm_offset + i.imm_size] = bytes(i.imm_size)
        sig += i.bytes; mask += keep
        if stop and i.mnemonic in ("ret", "ud2", "int3"): break
    return bytes(sig), bytes(mask)

def same(code, at, sig, mask):
    return bool(sig) and at + len(sig) <= len(code) and all(not k or a == b for a, b, k in zip(code[at:at + len(sig)], sig, mask))

def matches(code, sig, mask, most=9):
    """Where the signature is, at most `most` places."""
    runs = [(m.end() - m.start(), m.start()) for m in re.finditer(rb"\x01+", mask)]
    if not runs or max(runs)[0] < 5: return []
    n, start = max(runs)
    out, at, tries = [], code.find(sig[start:start + n]), 0
    want = np.frombuffer(sig, np.uint8); keep = np.frombuffer(mask, np.uint8).astype(bool)
    while at >= 0 and len(out) < most and tries < 200_000:
        a = at - start; tries += 1
        if a >= 0 and a + len(sig) <= len(code) and (np.frombuffer(code, np.uint8, len(sig), a)[keep] == want[keep]).all(): out.append(a)
        at = code.find(sig[start:start + n], at + 1)
    return [] if at >= 0 and len(out) < most else out  # not looked at everything: nothing is known

class Uses:
    """Every place in the code with a distance to one of `targets`: (place of the distance, target)."""
    def __init__(self, code, targets):
        self.at = {t: [] for t in targets}; sorted_ = np.array(sorted(targets), dtype=np.int64)
        for s in range(4):
            w = np.frombuffer(code, "<i4", (len(code) - s) // 4, s).astype(np.int64)
            to = w + np.arange(len(w), dtype=np.int64) * 4 + s + 4
            i = np.searchsorted(sorted_, to); i[i == len(sorted_)] = 0
            for k in np.nonzero(sorted_[i] == to)[0]: self.at[int(to[k])].append(int(k) * 4 + s)

def plausible(code, at):
    """An instruction ends with this distance: a call or jump, or an operand relative to the next instruction."""
    return code[at - 1] in (0xe8, 0xe9) or code[at - 1] & 0xc7 == 5 or code[at - 2] == 0x0f and code[at - 1] & 0xf0 == 0x80

def by_uses(old, new, places, most=24):
    """What the same code in `new` leads to, over some of the places in `old` that lead to the address."""
    votes = Counter()
    for at in [p for p in places if plausible(old, p)][:most]:
        sig, mask = signature(old, at + 4, 14, False)
        lead = 3 if old[at - 1] not in (0xe8, 0xe9) else 1
        sig, mask = old[at - lead:at + 4] + sig, b"\1" * lead + bytes(4) + mask
        found = matches(new, sig, mask, 2)
        if len(found) == 1:
            p = found[0] + lead
            votes[p + 4 + struct.unpack_from("<i", new, p)[0]] += 1
    return votes

def search(old, new, items):
    uses, out = Uses(old, {a for _, a, _ in items}), []
    for name, at, ident in items:
        body = []
        if at < len(old):
            for most in (60, 30, 15):  # a change further down does not matter
                body = matches(new, *signature(old, at, most, True), 9)
                if body: break
            if ident is not None:  # a native holds its own hash: that decides between equal ones
                key = struct.pack("<Q", ident); far = old.find(key, at, at + 0x2000) - at
                with_it = [b for b in body if new[b + far:b + far + 8] == key] if far >= 0 and len(body) < 9 else []  # nine: there may be more
                if with_it: body = with_it
                elif far >= 0:  # its hash in one place only, and the same code before and behind it
                    p = new.find(key); start = p - far
                    alone = p >= far and new.find(key, p + 1) < 0
                    body = [start] if alone and same(new, start, *signature(old, at, 15, True)) else []
        votes = by_uses(old, new, uses.at[at])
        top = votes.most_common(2); others = sum(votes.values()) - top[0][1] if top else 0
        clear = top[0][0] if top and top[0][1] >= 2 and top[0][1] >= 4 * others else None
        if len(body) == 1 and (not top or clear == body[0] or not others and top[0][0] == body[0]): found, how = body[0], "its own code" + (f", {top[0][1]} uses" if clear else "")
        elif clear is not None and (not body or clear in body): found, how = clear, f"{top[0][1]} of {sum(votes.values())} uses"
        else: found, how = None, f"code at {[hex(b) for b in body]}, uses lead to {[(hex(a), n) for a, n in top]}"
        out.append((name, at, found, how))
    return out

def moved(code, cut, gap, shift):
    """The code as another version might have it: `gap` bytes more at `cut`, all data `shift` further, all distances right."""
    size, b = len(code), np.frombuffer(code, np.uint8)
    new = b.copy()
    def by(rva): return np.where(rva >= size, shift, np.where(rva >= cut, gap, 0))
    for s in range(4):
        w = np.frombuffer(code, "<i4", (size - s) // 4, s).astype(np.int64)
        at = np.arange(len(w), dtype=np.int64) * 4 + s; to = at + 4 + w
        ok = (at > 2) & (to >= 0) & (to < 0xe7c8000)
        one, two = b[np.maximum(at - 1, 0)], b[np.maximum(at - 2, 0)]
        rel = (one == 0xe8) | (one == 0xe9) | ((two == 0x0f) & (one & 0xf0 == 0x80))
        ok &= (rel & (to < size)) | ((one & 0xc7) == 5)
        more = by(to) - by(at); k = np.nonzero(ok & (more != 0))[0]
        v = (w[k] + more[k]).astype("<i4").view(np.uint8).reshape(-1, 4)
        for j in range(4): new[at[k] + j] = v[:, j]
    return new[:cut].tobytes() + b"\xcc" * gap + new[cut:].tobytes()

def main():
    old, items = load(PS5 / "program"), wanted()
    if "--demo" in sys.argv:
        cut = old.index(b"\xcc" * 8 + b"\x55\x48\x89\xe5", 0x3000000) + 8 if b"\xcc" * 8 + b"\x55\x48\x89\xe5" in old[0x3000000:] else 0x6000000 // 16 * 16
        gap, shift = 0x1230, 0x25670
        new = moved(old, cut, gap, shift)
        right = lambda a: a + (shift if a >= len(old) else gap if a >= cut else 0)
        result = search(old, new, items)
        wrong = [r for r in result if r[2] not in (None, right(r[1]))]; missing = [r for r in result if r[2] is None]
        for r in missing: print("not found:", r[0], hex(r[1]), r[3])
        for r in wrong: print("WRONG:", r[0], hex(r[1]), hex(r[2]), r[3])
        print(f"{len(items)} addresses: {len(items) - len(wrong) - len(missing)} right, {len(missing)} left for a person, {len(wrong)} wrong")
        sys.exit(bool(wrong))
    if len(sys.argv) < 2: sys.exit(__doc__)
    result = search(old, load(Path(sys.argv[1]).expanduser()), items)
    with open(sys.argv[2] if len(sys.argv) > 2 else "/dev/stdout", "w", encoding="utf-8") as f:
        f.write("name\told\tnew\thow\n")
        for name, at, found, how in result: f.write(f"{name}\t{at:#x}\t{'' if found is None else hex(found)}\t{how}\n")
    print(f"{sum(r[2] is not None for r in result)} of {len(result)} found", file=sys.stderr)

if __name__ == "__main__": main()
