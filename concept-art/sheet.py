#!/usr/bin/env python3
"""Build the concept contact sheet + strict palette measurement.

Palette check uses nearest-pixel search over a subsampled grid (not dominant
buckets) so small accents like a sodium lamp or a campfire are measured, and
reports the share of pixels within a tolerance of each intended hex.
"""
import glob
import os
import colorsys
import json
from PIL import Image, ImageDraw, ImageFont

CONCEPTS = "/home/kyle/Development/western/concept-art/concepts"
SHEET = "/home/kyle/Development/western/concept-art/_contact-sheet.png"

INTENDED = {
    "01-strata-mesa": ["#b5502b", "#e6c08a", "#c98a72", "#4a3357", "#6fa8a7"],
    "02-dusk-frontier-town": ["#1d2745", "#ffb347", "#a8834f", "#6b4a32", "#46587a"],
    "03-alkali-flat-noon": ["#f3efe6", "#d9cdb6", "#9fb4bd", "#ab8a6c", "#b4603c"],
    "04-haboob-dust-storm": ["#c98f3e", "#e6b56a", "#6b4a2e", "#f2d78e", "#8f8a63"],
    "05-irrigated-green-valley": ["#8c3f28", "#4a6b3a", "#93ad54", "#a8c08a", "#5f9ab0", "#c9a072"],
    "06-night-camp-lantern": ["#12141f", "#ff8c3a", "#ffd07a", "#8a7f6d", "#39406b"],
    "07-player-scale-town": ["#b08046", "#c9a072", "#4a3357", "#6fa8a7", "#f0c070"],
    "08-material-proof": [],
    "09-synthesis-redrock-town": ["#b5502b", "#e6c08a", "#c98a72", "#4a3357", "#6fa8a7", "#a8834f"],
}

LABELS = {
    "01-strata-mesa": "01 STRATA MESA — geology over blocks",
    "02-dusk-frontier-town": "02 DUSK FRONTIER TOWN — light is the subject",
    "03-alkali-flat-noon": "03 ALKALI FLAT — emptiness as aesthetic",
    "04-haboob-dust-storm": "04 HABOOB — threat as the subject",
    "05-irrigated-green-valley": "05 IRRIGATED VALLEY — green is earned",
    "06-night-camp-lantern": "06 NIGHT CAMP — intimacy vs enormity",
    "07-player-scale-town": "07 PLAYER SCALE — human/horse/town/butte",
    "08-material-proof": "08 MATERIAL PROOF — hand-painted swatches",
    "09-synthesis-redrock-town": "09 SYNTHESIS — strata canyon town",
}

TOL = 60  # RGB euclidean tolerance for "this intended color is present"


def rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def sat_green(img):
    img = img.convert("RGB").resize((320, 180))
    px = list(img.getdata())
    strong = sum(1 for r, g, b in px
                 if 70 <= colorsys.rgb_to_hsv(r / 255, g / 255, b / 255)[0] * 360 <= 160
                 and colorsys.rgb_to_hsv(r / 255, g / 255, b / 255)[1] > 0.35
                 and colorsys.rgb_to_hsv(r / 255, g / 255, b / 255)[2] > 0.25)
    return strong / len(px)


def palette_check(img, intended):
    """Share of pixels within TOL of each intended hex, plus nearest actual color."""
    sm = img.convert("RGB").resize((320, 180))
    px = list(sm.getdata())
    n = len(px)
    rows = []
    for hexs in intended:
        t = rgb(hexs)
        hits = 0
        best = (1e9, None)
        for p in px:
            d = sum((a - b) ** 2 for a, b in zip(p, t)) ** 0.5
            if d < best[0]:
                best = (d, p)
            if d <= TOL:
                hits += 1
        rows.append({
            "intended": hexs,
            "nearest_actual": "#%02x%02x%02x" % best[1],
            "nearest_dist": round(best[0], 1),
            "share_within_tol": round(hits / n * 100, 2),
        })
    return rows


files = sorted(glob.glob(f"{CONCEPTS}/*.png"))
report = {}
for f in files:
    name = os.path.basename(f).replace(".png", "")
    img = Image.open(f)
    report[name] = {
        "size": list(img.size),
        "saturated_green_pct": round(sat_green(img) * 100, 2),
        "palette": palette_check(img, INTENDED.get(name, [])),
    }
    print(name, report[name]["saturated_green_pct"], "% green")
    for r in report[name]["palette"]:
        print("   ", r)

with open("/home/kyle/Development/western/concept-art/palette-report.json", "w") as fh:
    json.dump(report, fh, indent=2)

# ---------------------------------------------------------------- contact sheet
VOID = (18, 16, 20)
INK = (233, 226, 214)
AMBER = (230, 160, 70)
DIM = (140, 130, 122)
BORDER = (58, 50, 44)

cols, cell, pad, top, labelh = 2, 620, 26, 92, 40
rows = (len(files) + cols - 1) // cols
W = pad * 2 + cols * cell + (cols - 1) * pad
H = top + rows * (cell + labelh) + pad
sheet = Image.new("RGB", (W, H), VOID)
d = ImageDraw.Draw(sheet)

try:
    f_title = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 26)
    f_lab = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 15)
    f_sub = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 13)
except OSError:
    f_title = f_lab = f_sub = ImageFont.load_default()

d.text((pad, 22), "VOXEL WEST — ART DIRECTION EXPLORATION", font=f_title, fill=INK)
d.text((pad, 58), "mmx image-01  ·  9 concept readings  ·  exploration renders, "
                  "NOT production assets  ·  no Mojang assets used",
       font=f_sub, fill=DIM)

for i, f in enumerate(files):
    r, c = divmod(i, cols)
    x = pad + c * (cell + pad)
    y = top + r * (cell + labelh)
    im = Image.open(f).convert("RGB")
    # letterbox into the cell preserving aspect
    scale = cell / max(im.size)
    im = im.resize((int(im.size[0] * scale), int(im.size[1] * scale)), Image.LANCZOS)
    ox = x + (cell - im.size[0]) // 2
    oy = y + (cell - im.size[1]) // 2
    sheet.paste(im, (ox, oy))
    d.rectangle([x - 1, y - 1, x + cell + 1, y + cell + 1], outline=BORDER, width=1)
    name = os.path.basename(f).replace(".png", "")
    d.text((x, y + cell + 10), LABELS.get(name, name), font=f_lab, fill=AMBER)
    g = report[name]["saturated_green_pct"]
    d.text((x, y + cell + 26), f"sat-green {g:.2f}%  ·  1280x720", font=f_sub, fill=DIM)

sheet.save(SHEET)
print("\nsheet:", SHEET, sheet.size)

# chat-sized copy
sheet.resize((1400, int(H * 1400 / W)), Image.LANCZOS).save(
    "/home/kyle/Development/western/concept-art/_contact-sheet-chat.png")
print("chat copy written")
