#!/usr/bin/env python3
"""Discord-friendly contact sheet + a 3-up 'shortlist' sheet."""
from PIL import Image, ImageDraw, ImageFont

CONCEPTS = "/home/kyle/Development/western/concept-art/concepts"
VOID = (18, 16, 20)
INK = (233, 226, 214)
AMBER = (230, 160, 70)
DIM = (140, 130, 122)
BORDER = (58, 50, 44)

LABELS = {
    "01-strata-mesa": "01 STRATA MESA — geology over blocks",
    "02-dusk-frontier-town": "02 DUSK FRONTIER TOWN — light is the subject",
    "03-alkali-flat-noon": "03 ALKALI FLAT — emptiness as aesthetic",
    "04-haboob-dust-storm": "04 HABOOB — threat as the subject",
    "05-irrigated-green-valley": "05 IRRIGATED VALLEY — green is earned",
    "06-night-camp-lantern": "06 NIGHT CAMP — intimacy vs enormity",
    "07-player-scale-town": "07 PLAYER SCALE — the character leak",
    "08-material-proof": "08 MATERIAL PROOF — hand-painted swatches",
    "09-synthesis-redrock-town": "09 SYNTHESIS — strata canyon town  ★ RECOMMENDED",
}

ORDER = list(LABELS.keys())


def font(path, size):
    try:
        return ImageFont.truetype(path, size)
    except OSError:
        return ImageFont.load_default()


F_TITLE = font("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 26)
F_LAB = font("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 15)
F_SUB = font("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 13)


def build(ids, out, width, title, subtitle, cols):
    cell = int(width * 0.46)
    pad = 24
    top = 96
    labelh = 38
    rows = (len(ids) + cols - 1) // cols
    H = top + rows * (cell + labelh) + pad
    W = pad * 2 + cols * cell + (cols - 1) * pad
    sheet = Image.new("RGB", (W, H), VOID)
    d = ImageDraw.Draw(sheet)
    d.text((pad, 22), title, font=F_TITLE, fill=INK)
    d.text((pad, 58), subtitle, font=F_SUB, fill=DIM)
    for i, name in enumerate(ids):
        r, c = divmod(i, cols)
        x = pad + c * (cell + pad)
        y = top + r * (cell + labelh)
        im = Image.open(f"{CONCEPTS}/{name}.png").convert("RGB")
        sc = cell / max(im.size)
        im = im.resize((int(im.size[0] * sc), int(im.size[1] * sc)), Image.LANCZOS)
        sheet.paste(im, (x + (cell - im.size[0]) // 2, y + (cell - im.size[1]) // 2))
        d.rectangle([x - 1, y - 1, x + cell + 1, y + cell + 1], outline=BORDER, width=1)
        d.text((x, y + cell + 10), LABELS[name], font=F_LAB, fill=AMBER)
    sheet.save(out)
    print(out, sheet.size)
    return out


build(ORDER,
      "/home/kyle/Development/western/concept-art/_contact-sheet-chat.png",
      1180,
      "VOXEL WEST — ART DIRECTION EXPLORATION",
      "mmx image-01 · 9 readings · exploration renders, NOT production assets · no Mojang assets",
      2)

build(["09-synthesis-redrock-town", "05-irrigated-green-valley", "07-player-scale-town"],
      "/home/kyle/Development/western/concept-art/_shortlist.png",
      1180,
      "VOXEL WEST — SHORTLIST",
      "recommended direction · the green mechanic · the character-leak finding",
      2)
