#!/usr/bin/env python3
"""Finds this port's functions in a version of GTA VI whose code cannot be read (01.003.001 on system 14.42 gives zeros).
The readable block holds the program's table of all functions (.eh_frame_hdr, .eh_frame): where each begins, its size, how it
saves registers. The same runs of functions are in both versions, nearly always in the same order; that lines them up.
Only reads files on this computer. Usage: match_functions.py FOLDER [out.tsv]     match_functions.py --demo
`sure`: inside a run of equal functions. `near`: changed, but between two sure neighbours with as many functions on both sides.
Neither is a proof that the function still does the same: natives must also be looked up by their hash in the running game."""
import bisect, json, random, struct, sys
from pathlib import Path

RUN = 6  # so many equal functions one after another, there once only, are an anchor

def table(folder):
    """[(start, (size, unwinding))] counted from the program's beginning, and the end of the code."""
    index = sorted(json.loads((folder / "index.json").read_text()), key=lambda p: p["start"])
    at = index[1]["start"] - index[0]["start"]; d = (folder / index[1]["file"]).read_bytes()
    assert d[:4] == b"\x01\x1b\x03\x3b", "not the table of functions"
    out = []
    for i in range(struct.unpack_from("<I", d, 8)[0]):
        start, entry = struct.unpack_from("<ii", d, 12 + 8 * i)
        length = struct.unpack_from("<I", d, entry)[0]
        out.append((start + at, (struct.unpack_from("<I", d, entry + 12)[0], d[entry + 16:entry + 4 + length])))
    return out, at

def rising(pairs):
    """The longest part of the pairs (sorted by the first) in which the second rises too."""
    tails, last, back = [], [], []
    for n, (_, j) in enumerate(pairs):
        p = bisect.bisect_left(tails, j)
        tails[p:p + 1] = [j]; last[p:p + 1] = [n]; back.append(last[p - 1] if p else -1)
    n, out = last[-1] if last else -1, []
    while n >= 0: out.append(pairs[n]); n = back[n]
    return out[::-1]

def match(a, b):
    """{index in a: (index in b, "sure" or "near")} for two lists of (size, unwinding)."""
    def runs(t):
        seen = {}
        for i in range(len(t) - RUN + 1):
            k = hash(tuple(t[i:i + RUN])); seen[k] = -1 if k in seen else i
        return seen
    other, several = runs(b), {}
    for i, j in rising(sorted((i, other[k]) for k, i in runs(a).items() if i >= 0 and other.get(k, -1) >= 0)):
        for d in range(RUN): several.setdefault(i + d, set()).add(j + d)
    sure = {i: min(j) for i, j in several.items() if len(j) == 1}
    taken = set(sure.values())
    for step in (1, -1):
        for i, j in sorted(sure.items(), reverse=step < 0):
            i += step; j += step
            while 0 <= i < len(a) and 0 <= j < len(b) and i not in sure and j not in taken and a[i] == b[j]:
                sure[i] = j; taken.add(j); i += step; j += step
    out, known = {i: (j, "sure") for i, j in sure.items()}, sorted(sure)
    for x, y in zip(known, known[1:]):
        if y - x == sure[y] - sure[x]: out.update((x + d, (sure[x] + d, "near")) for d in range(1, y - x))
    return out

def demo():
    """A made-up program: some functions changed, some taken out, some new. The right answers are known."""
    r = random.Random(4); a = [(int(r.paretovariate(0.7) * 16), bytes([r.randrange(6)])) for _ in range(20_000)]
    b, right = [], {}
    for i, f in enumerate(a):
        x = r.random()
        if x < 0.002: continue
        if x > 0.998: b.append((r.randrange(16, 4000), b"n"))
        right[i] = len(b); b.append((f[0] + 16, f[1]) if 0.5 < x < 0.53 else f)
    got = match(a, b); wrong = {k: [i for i, (j, how) in got.items() if how == k and right.get(i) != j] for k in ("sure", "near")}
    assert not wrong["sure"] and len(got) > 19_000, (len(got), len(wrong["sure"]))
    return f"{len(got)} of {len(a)} matched, wrong: {len(wrong['sure'])} sure, {len(wrong['near'])} near"

def main():
    import find_version
    (a, end), (b, _) = table(Path(__file__).resolve().parent.parent / "program"), table(Path(sys.argv[1]).expanduser())
    found, starts, count = match([f for _, f in a], [f for _, f in b]), [s for s, _ in a], {}
    with open(sys.argv[2] if len(sys.argv) > 2 else "/dev/stdout", "w", encoding="utf-8") as f:
        f.write("name\told\tnew\thow\n")
        for name, at, _ in find_version.wanted():
            i = bisect.bisect_right(starts, at) - 1; new, how = None, "data" if at >= end else "not found"
            if at < end and at - starts[i] < max(a[i][1][0], 1) and i in found:
                j, how = found[i]; new = b[j][0] + at - starts[i]
                if at != starts[i]: how += ", inside it" if a[i][1] == b[j][1] else ", inside a changed one"
            count[how] = count.get(how, 0) + 1
            f.write(f"{name}\t{at:#x}\t{'' if new is None else hex(new)}\t{how}\n")
    print(f"functions: {len(a)} and {len(b)}, matched {len(found)}; our places: {count}", file=sys.stderr)

if __name__ == "__main__":
    if "--demo" in sys.argv: print(demo())
    elif len(sys.argv) < 2: sys.exit(__doc__)
    else: demo(); main()
