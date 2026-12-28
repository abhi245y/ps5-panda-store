#!/usr/bin/env python3
"""The shop's photographs as one file for the PS5: photos.py CATALOG photos.bin
CATALOG is the folder plugins/catalog of PandaMart's own release for the PC. Neither it nor the result belongs in this repository.

The file: "PSPH", u32 how many, then for each u32 key and u32 number, by key; zeros up to 4096; then the pictures by number. Each is
640 x 384 dots in BC1, in the PS5's tiles of 4 KB (as KEYS' tools/gen_photos.py, own work): 122,880 bytes. The 360 lines of a
photograph are stretched to 384, whole tiles, and the menu shows them at 16 to 9 again."""
import io, re, struct, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image
W, H, HEAD = 640, 384, 4096
NAMED = {"pt-diablo-roofing": "DIABLO_GARAGE", "pt-pegassi-residences-garage": "PEGASSI_GARAGE"}
# A phone call's notice lies over the lower right corner of these two (Bonita Court Garage, Bayside Apartment): cut to 16:9 above it.
CUT = {0x1d2920c4: (37, 0, 602, 318), 0x242f09fb: (37, 0, 602, 318)}

def places():
    """For each block of 4 x 4 dots, row by row, its place in the tiled picture."""
    y, x = np.mgrid[0:H // 4, 0:W // 4]
    bits = [(x, 0), (y, 0), (y, 1), (x, 1), (x, 2), (y, 2), (x, 3), (y, 3), (x, 4)]
    return ((y // 16 * (W // 128) + x // 32) * 512 + sum(((a >> b) & 1) << i for i, (a, b) in enumerate(bits))).ravel()

def main(catalog, out):
    source = (Path(__file__).resolve().parents[2] / "apps/larp/src/shopentry.rs").read_text()
    files = {}
    for f in sorted(Path(catalog).glob("*/*.png")):
        name = f.stem
        if name in NAMED:
            name = re.search(NAMED[name] + r": u32 = 0x([0-9a-fA-F_]+)", source)[1].replace("_", "").lower()
        if re.fullmatch("[0-9a-f]{8}", name):
            assert int(name, 16) not in files, f
            files[int(name, 16)] = f
    at = places()
    assert sorted(at) == list(range(W * H // 16))
    assert 8 + 8 * len(files) <= HEAD
    with open(out, "wb") as o:
        table = b"".join(struct.pack("<II", k, i) for i, k in enumerate(sorted(files)))
        o.write((struct.pack("<4sI", b"PSPH", len(files)) + table).ljust(HEAD, b"\0"))
        for key in sorted(files):
            png = io.BytesIO()
            whole = Image.open(files[key]).convert("RGB")
            (whole.crop(CUT[key]) if key in CUT else whole).resize((W, H), Image.Resampling.LANCZOS).save(png, "PNG")
            dds = subprocess.run(["magick", "png:-", "-alpha", "off", "-define", "dds:compression=dxt1", "-define", "dds:mipmaps=0", "dds:-"], input=png.getvalue(), check=True, capture_output=True).stdout
            assert dds[:4] == b"DDS " and dds[84:88] == b"DXT1" and len(dds) == 128 + W * H // 2
            blocks, tiled = np.frombuffer(dds, "<u8", offset=128), np.empty(W * H // 16, "<u8")
            tiled[at] = blocks
            assert (tiled[at] == blocks).all()
            o.write(tiled.tobytes())
    print(len(files), "photographs,", Path(out).stat().st_size, "bytes")

def back(pack, key, out):
    """One photograph out of the file again, to look at: photos.py --back photos.bin KEY out.png"""
    b = Path(pack).read_bytes()
    table = dict(struct.iter_unpack("<II", b[8:8 + 8 * struct.unpack_from("<I", b, 4)[0]]))
    start = HEAD + table[int(key, 16)] * (W * H // 2)
    head = struct.pack("<4s7I44x2I4s5I5I", b"DDS ", 124, 0x81007, H, W, W * H // 2, 0, 0, 32, 4, b"DXT1", 0, 0, 0, 0, 0, 0x1000, 0, 0, 0, 0)
    assert len(head) == 128
    blocks = np.frombuffer(b, "<u8", W * H // 16, start)[places()]
    Image.open(io.BytesIO(head + blocks.tobytes())).convert("RGB").resize((640, 360)).save(out)

if __name__ == "__main__":
    back(*sys.argv[2:]) if sys.argv[1] == "--back" else main(*sys.argv[1:])
