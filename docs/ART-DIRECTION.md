# What Does a Voxel West Look Like? — Art Direction Exploration

**Status:** Phase 0 deliverable (spec §10 Q5 — art direction is open and must be
settled by mock-ups before content production).
**Date:** 2026-12-01
**Author:** Grover (creative)

## Recommendation

**Adopt reading 09 — "strata canyon town": red sandstone strata, wooden frontier
architecture, one warm low sun, violet shadows.** It is the synthesis of the two
concepts that survived contact with the renderer (01's geology, 02's town), it
reads unmistakably as a western without a single cowboy cliché, and it
satisfies the "not Minecraft" test on the two axes that matter: **zero saturated
grass green** and **readable scale hierarchy**.

The five cross-cutting rules below are the real deliverable. The renders are
how those rules were found.

## The question, and the actual failure mode

> What does a voxel west look like that doesn't look like Minecraft?

The trap is answering this as a *texture* question. "Minecraft-y" is not
"voxel + trees + sky" — Minecraft is a specific **bundle of defaults** that
happen to be built out of cubes:

| Minecraft default | Why it reads "Minecraft" |
|---|---|
| 16×16 pixel textures, ~1 texel per block face | Everything looks like a toy photographed close up |
| Cubic grass-topped dirt | The green cube *is* the brand; a saturated grass-green top face is the single strongest signal |
| Pure saturated palette, high value contrast | Green/lime against bright blue sky, no atmospheric perspective |
| Uniform block size on a 1m grid | No scale hierarchy — a house, a boulder and a tree occupy the same volume, so nothing reads as architecture |
| Flat ambient-occlusion cube shading | The world has no sun, so it has no time of day and no mood |
| Cartoon proportions, big head, square body | Reads as a minifig, not a person in a landscape |

So the anti-Minecraft answer is a set of **rules about how the world is lit,
scaled, textured and aged** — not a colour swap.

## The nine renders

| # | Reading | Rule it argues for | Verdict |
|---|---|---|---|
| 01 | Strata mesa | Geology over blocks; strata banding is the landmark | **Keep** — geology works |
| 02 | Dusk frontier town | Light is the subject; one-point street axis | **Keep** — architecture works |
| 03 | Alkali flat | Emptiness as aesthetic | Keep as *mood* — needed two retries to be voxel at all |
| 04 | Haboob | Threat as the subject | Keep as *mood* — reads post-apocalyptic, not western |
| 05 | Irrigated green valley | Green is **earned** by scarcity | **Keep** — the only concept with green in a *place* |
| 06 | Night camp | Intimacy vs enormity | Keep as *mood* — strongest genre read, but very dark |
| 07 | Player scale | Human/horse/town/butte scale hierarchy | **Most informative failure** — see below |
| 08 | Material proof | Hand-painted textures, not pixel art | **Proves the atlas target is achievable** |
| 09 | Synthesis | 01 × 02 — strata canyon town | **Recommended** |

### What the renders proved (measured, not eyeballed)

**1. Green can be eliminated without losing the west.** Saturated-green pixel
fraction across the set:

- 01, 02, 03, 04, 06, 07, 08, 09: **0.00%**
- 05: **7.15%** — and it is *contiguous agricultural strips*, not scattered

The single most powerful anti-Minecraft lever is not a palette swap; it is
**removing saturated green from untended ground entirely**. Seven of nine
renders land at literally zero.

**2. The palette follows the prompt closely when the subject is solid form.**
Nearest-pixel measurement against the intended hexes:

| Concept | intended hexes within RGB 60 of the render | notes |
|---|---|---|
| 01 | 5 of 5 | sky teal missed (dist 37) — model drifted the sky warm |
| 02 | 5 of 5 | indigo landed at dist **2.0**; sodium amber is a lamp accent, 0.09% share |
| 03 | 5 of 5 | bone white landed at dist **1.0**, 72% of pixels |
| 04 | 4 of 5 | green-grey haze missed (dist 63) — went warm-only |
| 05 | 6 of 6 | best overall; field green went brighter/yellower (dist 16) |
| 06 | 3 of 5 | the two misses are small-share accents — measurement artifact |
| 07 | 4 of 5 | sky teal missed (dist 59) |
| 09 | 6 of 6 | canyon red dist **3.0**, dusty rose dist **2.4**, violet shadow dist 9.5 |

The intended hexes are **instructions, not guarantees** — but drift is small
where the model has a solid shape to colour. The measured worst case is 63 RGB
units (haboob's green-grey haze), and that was a colour we explicitly asked for
and did not want.

**3. The character is the last Minecraft leak — and a negative prompt does not
fix it.** Concept 07's prompt said, explicitly: *"NOT a square-headed Minecraft
character"*. The model produced a **square-headed blocky figure anyway** — head,
shoulders, torso and limbs all cuboids. It also failed to separate the horse
from the rider, so horse scale never established.

This is the single most important result in the set: **the world can be
differentiated by art direction, but the player character cannot be
differentiated by asking nicely.** A voxelised human is inherently a minifig.
The options are (a) a non-voxel rigged figure against a voxel world, (b) a
heavily stylised low-poly figure with natural proportions and no cube grammar
at all, or (c) accept the minifig and spend the budget on everything else.
This needs a prototype, not a prompt.

**4. "Voxel" is not a stable instruction.** Concept 03 was requested twice
before the model produced a genuine cube world — the first pass came back as
*irregular polygonal salt crust* (a low-poly landscape), the second as
*stylised blocky ruins with smooth ground*. The phrase that worked was blunt
and leading: **"CUBE WORLD. Every single element in this image is a visible
cube or rectangular block on a clear grid."** If we brief a human artist or a
different pipeline, expect the same ambiguity — "voxel" means "blocky" to a
lot of models and artists, not "on a grid".

**5. The hand-painted texture target is achievable.** Concept 08 rendered 15
swatches with **no pixel-art look, no 16×16 texel grid, and no grass-top-dirt-side
block**. Textures that came through: cracked plaster, weathered red-orange
paint, rusted riveted plate, fractured paint, pitted dark metal, weathered
planks, cracked adobe, straw matting, bleached boards, charred wood, cracked
stone, ochre paint, brick-red cracked paint. Caveat: they lean *photoreal* —
a stylisation pass will be needed, and straw/leather/brass arrived as
approximations rather than the requested materials.

## The rulebook — five rules that survive any winner

1. **No saturated grass-green on untended ground.** Green is reserved for
   water, irrigation and cultivated fields, in specific patches. Untended
   ground is straw, ochre, alkali white or sage. Measured: 0.00% green in seven
   of nine renders.
2. **Hand-painted textures, never pixel art.** Brush-stroke irregularity, not a
   texel grid. Proven achievable (concept 08). Weathering in every texture —
   no pristine surfaces.
3. **Scale hierarchy — not everything is one cube.** Buildings need ¼- and
   ⅛-block detail (window frames, roof shingles, porch posts); terrain needs
   at least three distinct voxel sizes; props (lantern, rifle, barrel) need a
   smaller module than the world. Minecraft's uniform 1m grid is the root cause
   of the "toy" read. Verified working in 09: tiny figures, crates and poles
   against large canyon walls.
4. **One sun, honest shadows, real atmospheric perspective.** A single
   directional light, long violet shadows, distant terrain desaturating toward
   the sky colour. Minecraft's flat AO has no atmosphere, which is why its
   vistas look like cardboard.
5. **Everything is weathered.** Boards sag, paint fades, metal rust-bled, the
   ground is worn into paths by hooves and boots. This does double duty: it
   kills the plastic-toy read *and* sells "survival crafting" with no UI.

### Green as a mechanic (why 05 matters)

A wholly brown western is its own trap — it becomes "post-apocalyptic
survival game" and drops the cattle, irrigation and farmland that make it a
*western*. Reading 05 proposes green as a **scarce, meaningful resource**:
green means *water means life means you found the valley*. That turns a
palette choice into a **gameplay-readable language**, which is worth more than
a handsome sky. Its 7.15% green was in contiguous strips — that is the target
behaviour, not an accident.


## World rules — what building the terrain taught us

The five rules above are about *textures*. Building the terrain generator
forced three more, and they turned out to be the rules that decide whether
the game reads as the west. Each one is here because it was measured, not
because it sounds right.

**W1 — Green follows the water, not a noise threshold.** A threshold on
the surface noise put green on **45% of the ground** — the west became a
meadow and the rulebook's central claim was dead. The rule that works is
mechanical: green grows where the ground is *lower than its surroundings*
— a drainage, a seep, the floor of a wash — and nowhere else. Under 16%
of the surface, and it means something when you find it.

**W2 — Every mesa wears a pale cap rock.** The mesa top is not red dirt.
It is bone-coloured sandstone, fine-grained and *never banded*, because a
flat bench is a weathered surface, not a section through rock. This is the
single most recognisable feature of the country: without it the land is
generic hills in the right colours, and with it the land is immediately
somewhere specific.

**W3 — The strata are tilted.** A band boundary that is perfectly level
reads as a painted stripe. The bands are displaced by a slow warp, so a
cliff face shows geology that has been tilted and eroded — the difference
between a layer cake and a rock.

### How these were found

None of the three came from an argument. They came from rendering the
terrain and measuring it: `asset-gen render-terrain` draws a 44×44-column
region in software, one sun, cast shadows, textured from the real atlas.
Five cycles of render → critique → fix. The cap rock is the clearest
example — it *looked* like concrete, so it was measured, and it came back
`#938975` at saturation 0.20 against a cream target of `#d8b98a` at 0.36.
The banding pattern was desaturating it. Judging by eye would have missed
that and blamed the palette.

## Rejected on purpose

- **Wild-west movie poster / sepia rifle-and-stars** — pastiche, not a place.
- **Stylised cartoon western** — cute is the opposite of scarcity and heat.
- **Photoreal hyper-detailed** — wrong for a voxel grid, unaffordable in
  browser VRAM.
- **Zombie-western / dystopian** — reading 04 drifted here on its own; a
  different game.

## Open questions this does not answer

- **Player character treatment** — the biggest one, per finding 3 above.
  Voxelised minifig, non-voxel rigged figure, or stylised low-poly? Needs a
  prototype render of all three side by side.
- Texture atlas resolution and authoring tool (Blender? Aseprite? procedural
  in-engine?) — an art-pipeline decision, not art direction.
- Sky/fog model: gradient shader, cubemap, or voxel skybox.
- Whether 03's alkali flat and 04's haboob are *biomes* in the shipped game
  (both read as mood references, and both are cheap to build from 09's base).

## Files

- `concept-art/concepts/*.png` — the nine renders, 1280×720
- `concept-art/_contact-sheet.png` — full review sheet
- `concept-art/_contact-sheet-chat.png` — chat-sized copy
- `concept-art/prompts.md` — every prompt verbatim, with measurements
- `concept-art/palette-report.json` — measured palette + green data
- `concept-art/generate*.sh` — reproducible generation
- `concept-art/sheet.py` / `measure.py` — the measurement + sheet pipeline

## Honesty note

These are **raster exploration renders** made with mmx image-01 to choose a
direction. They are not production assets, they are not art, and no pixel in
them ships. The palette hexes were *supplied in the prompts* — they are
instructions the model largely followed (see the drift table), not colours
sampled from a real artist. Any winner must be rebuilt by a human artist from
the rulebook, not upscaled from a PNG.
