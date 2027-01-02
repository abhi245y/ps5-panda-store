#!/usr/bin/env python3
"""Makes pictures of what the PS5's menu puts on the screen, on a computer: drawlist.py OUT-FOLDER LIST.txt...
The lists come from the stand-in game (PS5_LISTS=folder, ../mod/src/menu.rs). BACKGROUND=picture.png lays them over a
picture of the game. The font is a similar one, not the game's own: letters are a little different there. Needs Pillow."""
import os, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
W, H, S = 1920, 1080, 2  # drawn twice as large, then made smaller: smooth edges
LIKE = {1: ["Montserrat-Regular", "NotoSans-Regular", "OpenSans-Regular"], 16: ["NotoSans-ExtraCondensedBold", "OpenSans-Bold"], 3: ["NotoSans-Black", "OpenSans-Bold"]}
def font(bold, size, found={}):
    if (bold, size) not in found:
        names = LIKE.get(bold, []) + ["DejaVuSans"]
        every = found.setdefault("files", {f.stem: f for d in ("/usr/share/fonts", Path.home() / ".local/share/fonts") for f in Path(d).rglob("*.ttf")})
        file = next((every[n] for n in names if n in every), None)
        found[bold, size] = ImageFont.truetype(str(file), size) if file else ImageFont.load_default(size)
    return found[bold, size]
def button(d, cx, cy, size, number):  # a likeness only: the game draws its own picture there
    r, light, dark = size * .47, (238, 240, 244, 255), (21, 23, 28, 255); pen = dict(fill=dark, width=round(size * .09)); k = r * .42
    if number in (34, 35, 36, 37):
        d.rounded_rectangle((cx - r, cy - r * .62, cx + r, cy + r * .62), r * .35, fill=light)
        d.text((cx, cy), {34: "L1", 35: "L2", 36: "R1", 37: "R2"}[number], fill=dark, font=font(16, round(size * .42)), anchor="mm"); return
    d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=light)
    if number == 30: d.line((cx - k, cy - k, cx + k, cy + k), **pen); d.line((cx + k, cy - k, cx - k, cy + k), **pen)
    if number == 31: d.ellipse((cx - k, cy - k, cx + k, cy + k), outline=dark, width=pen["width"])
def colour(argb): return (argb >> 16 & 255, argb >> 8 & 255, argb & 255, argb >> 24)
def picture(lines, back):
    img = back.copy()
    for line in lines:
        kind, rest = line.rstrip("\n").split(" ", 1)
        if kind == "S":
            x, y, w, h, rx, ry, fill, edge, thick = rest.split()
            x, y, w, h, rx, ry, thick = (float(v) * S for v in (x, y, w, h, rx, ry, thick)); box = (x, y, x + w, y + h)
            over = Image.new("RGBA", img.size); d = ImageDraw.Draw(over); a, b = colour(int(fill, 16)), colour(int(edge, 16))
            pen = dict(fill=a if a[3] else None, outline=b if thick else None, width=round(thick))
            if rx in (-2 * S, -3 * S):  # a fade: the same strips as in ../split/drawlist.rs
                down = rx == -3 * S; long = (h if down else w) / S; wide = 36 if long > 744 else 12; n = max(1, min(62, int(long / wide)))
                for i in range(n):
                    t = (i + .5) / n; t = t * t * (3 - 2 * t); c = tuple(int(p + (q - p) * t + .5) for p, q in zip(a, b)); at, to = i * wide * S, (long if i == n - 1 else (i + 1) * wide) * S
                    d.rectangle((x, y + at, x + w - 1, y + to - 1) if down else (x + at, y, x + to - 1, y + h - 1), fill=c)
            elif rx == -4 * S: d.polygon([(x, y), (x + w, y), (x + w - ry, y + h), (x, y + h)], fill=a, outline=b if thick else None, width=round(thick) or 1)
            elif rx == -5 * S: d.line([(x, y + .55 * h), (x + .36 * w, y + h), (x + w, y)], fill=b, width=round(thick), joint="curve")
            elif rx < 0:
                for a in ((x, y, x + w, y + h), (x + w, y, x, y + h)): d.line(a, fill=b, width=round(thick))
            elif rx * 2 >= w - 1 and ry * 2 >= h - 1: d.ellipse(box, **pen)
            else: d.rounded_rectangle(box, min(rx, w / 2, h / 2), **pen)
            img.alpha_composite(over)
        elif kind == "I":
            x, y, size, number = rest.split(); button(ImageDraw.Draw(img), float(x) * S, float(y) * S, float(size) * S, int(number))
        elif kind == "P":
            x, y, w, h, file = rest.split(" ", 4); x, y, w, h = (round(float(v) * S) for v in (x, y, w, h))
            img.paste(Image.open(file).convert("RGB").resize((w, h), Image.LANCZOS), (x, y))
        else:
            x, y, w, h, size, rgb, align, bold, text = rest.split(" ", 8)
            x, y, w, h = (float(v) * S for v in (x, y, w, h)); f = font(int(bold), int(size) * S)
            at = {"0": (x, "l"), "1": (x + w / 2, "m"), "2": (x + w, "r")}[align]
            ImageDraw.Draw(img).text((at[0], y + h / 2), text, fill=colour(int(rgb, 16) | 255 << 24), font=f, anchor=at[1] + "m")
    return img.resize((W, H), Image.LANCZOS).convert("RGB")
def main(out, *lists):
    out = Path(out); out.mkdir(parents=True, exist_ok=True)
    back = os.environ.get("BACKGROUND")
    back = (Image.open(back).convert("RGBA") if back else Image.new("RGBA", (W, H), (70, 92, 104, 255))).resize((W * S, H * S))
    for f in map(Path, lists):
        picture(f.read_text().splitlines(), back).save(out / (f.stem + ".png")); print(out / (f.stem + ".png"))
if __name__ == "__main__":
    if len(sys.argv) < 3: sys.exit(__doc__)
    main(*sys.argv[1:])
