#!/usr/bin/env python3
"""Measure concept renders: saturated-green fraction, palette drift vs intended hexes."""
import glob
import os
import colorsys
from PIL import Image

CONCEPTS = "/home/kyle/Development/western/concept-art/concepts"

# Intended palettes from the prompts (art direction targets)
INTENDED = {
    "01-strata-mesa": ["#b5502b", "#e6c08a", "#c98a72", "#4a3357", "#6fa8a7"],
    "02-dusk-frontier-town": ["#1d2745", "#ffb347", "#a8834f", "#6b4a32", "#46587a"],
    "03-alkali-flat-noon": ["#f3efe6", "#d9cdb6", "#9fb4bd", "#ab8a6c", "#b4603c"],
    "04-haboob-dust-storm": ["#c98f3e", "#e6b56a", "#6b4a2e", "#f2d78e", "#8f8a63"],
    "05-irrigated-green-valley": ["#8c3f28", "#4a6b3a", "#93ad54", "#a8c08a", "#5f9ab0", "#c9a072"],
    "06-night-camp-lantern": ["#12141f", "#ff8c3a", "#ffd07a", "#8a7f6d", "#39406b"],
}


def rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def dist(c1, c2):
    return sum((a - b) ** 2 for a, b in zip(c1, c2)) ** 0.5


def sat_green_frac(img):
    """Fraction of pixels that are 'Minecraft signature' green: hue 70-160deg, sat>0.35, val>0.25."""
    img = img.convert("RGB").resize((256, 144))
    px = list(img.getdata())
    n = len(px)
    strong = 0
    for r, g, b in px:
        h, s, v = colorsys.rgb_to_hsv(r / 255, g / 255, b / 255)
        deg = h * 360
        if 70 <= deg <= 160 and s > 0.35 and v > 0.25:
            strong += 1
    return strong / n


def dominant(img, k=6):
    img = img.convert("RGB").resize((200, 113))
    q = img.quantize(colors=k, method=Image.MEDIANCUT).convert("RGB")
    counts = sorted(q.getcolors(), reverse=True)
    total = sum(c for c, _ in counts)
    return [(c / total, col) for c, col in counts]


def nearest_intended(img, intended):
    """For each intended hex, find the closest dominant color in the render."""
    doms = dominant(img, 12)
    out = []
    for hexs in intended:
        target = rgb(hexs)
        best = min(doms, key=lambda dc: dist(dc[1], target))
        out.append((hexs, "#%02x%02x%02x" % best[1], dist(best[1], target), best[0]))
    return out


for f in sorted(glob.glob(f"{CONCEPTS}/*.png")):
    name = os.path.basename(f).replace(".png", "")
    img = Image.open(f)
    gf = sat_green_frac(img)
    print(f"\n=== {name}  ({img.size[0]}x{img.size[1]}) ===")
    print(f"  saturated-green pixel fraction: {gf*100:.2f}%")
    for ihex, close, d, share in nearest_intended(img, INTENDED.get(name, [])):
        print(f"  intended {ihex} -> nearest dominant {close}  dist={d:6.1f}  (share {share*100:.1f}%)")
    print("  top dominant colors:")
    for share, col in dominant(img, 6):
        print(f"    #{col[0]:02x}{col[1]:02x}{col[2]:02x}  {share*100:5.1f}%")
