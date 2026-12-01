# The Asset Pipeline

**Decision D18 (2026-12-01).** The game's textures are **generated, not
painted**, from code in `tools/asset-gen`. Props are **boxes**, described as
data. Blender is **not** installed and **no Blender MCP** is used. The
character treatment is still open and is the one thing that might change
this.

This document is the "what do we need" answer. It is also the thing the next
person reads before touching `assets/`.

---

## Why generated textures, not painted ones

The art direction (`docs/ART-DIRECTION.md`) is **five rules**. Grover's
concept renders are beautiful, but they are raster exploration — the
honesty note at the end of that document says so, and it is right.

A mood board cannot enforce anything. **A build failure can.**

So the rulebook became a palette, a set of painters, and a set of checks:

| Rule | How it is enforced |
|---|---|
| No saturated grass-green on untended ground | Measured per material. A material that is not explicitly allowed to be green fails the build if *any* of its pixels are saturated green. |
| Hand-painted textures, never pixel art | Measured as "not flat": every material must carry real tonal variation relative to its own brightness. |
| Muted, not candy | Mean saturation is capped at 0.65, calibrated against the art direction's own measured hero palette. |
| Scale hierarchy | A modelling concern — see below. |
| One sun, honest shadows | A lighting concern — see below. |

That is the whole argument. Not "procedural is prettier than painted" — it
is not. **Procedural is more honest than painted**, because a rule you can
measure is a rule that survives the next person, and a rule that lives in
somebody's head does not.

The honest limit: a human artist would make better *hero* assets than this.
What this buys is that the **bulk** — every plank, every stone, every board
of every fence — is consistent, weathering is free to dial, and the art
direction cannot quietly rot while somebody is having fun in the terrain
generator.

## What is in the pipeline today

```
tools/asset-gen/          the source
  src/noise.rs            deterministic, tileable noise
  src/materials.rs        the palette and the painters
  src/atlas.rs            atlas + manifest
  src/check.rs            the rulebook, measured
  src/preview.rs          the review sheet
assets/textures/          the committed output
  atlas.png               256x256, 16 tiles of 32x32
  atlas.json              which tile is which material
assets/preview/
  atlas.html              the review sheet — open this
```

**Everything is deterministic.** The same command produces byte-identical
output on every machine, which is verified three ways in CI: the atlas is
regenerated and diffed against the committed file, and the generator has
its own tests for noise determinism and tiling.

### Variants, because one tile per material is a mistake

Every material carries **four tiles**, and the game picks between them by
hashing the block's world position. One tile per material means every
block of a type shows the identical picture, and a cliff face becomes a
wall of identical bricks — which is exactly the "Minecraft bundle of
defaults" the rulebook argues against, one layer down from where anyone
would have noticed it. The manifest lists each material's tiles; the game
never hardcodes an index.

The atlas is a 512×512 grid of 32×32 tiles — 256 slots for 21 materials,
room to grow without a format change.

### Tileability is not optional

A texture that does not tile has a visible seam every time two blocks sit
side by side, and no amount of art direction hides that. Every painter
wraps at its edges, and the noise functions are written so that the lattice
wraps exactly.

The trick that makes the noise look organic rather than blocky is worth
knowing about if you touch `noise.rs`: **value noise on a square lattice
produces axis-aligned square features**, and at low frequency those read as
blocks, not as material. Each octave is therefore *sheared* by an integer
amount. An integer shear keeps the noise tileable — the coordinate shift
across a tile edge stays a whole number of lattice cells — while
decorrelating the octave from the axes.

### The review sheet

`assets/preview/atlas.html` is the point of the whole thing. Every rule in
this project is the same rule: **look at it**. A generator that compiles but
produces generic Minecraft hills has failed, and the only way to know is to
open the sheet and look.

It was reviewed twice during the first build, and both rounds found real
problems that no automated check would have caught: ochre paint reading as
a flat yellow plank, cracked stone reading as worms, the cactus reading as
lawn green. The automated checks passed on the first attempt. The eye did
not.

## Props: boxes, and why Blender is not needed

**Not yet built — this is the proposed shape.**

A voxel game with a scale-hierarchy rule wants props that are *made of
boxes at more than one scale*: a building with quarter-block window frames
and eighth-block roof shingles, a lantern smaller than the world module.
That is exactly what a **box model** is — a list of axis-aligned boxes with
per-face UVs.

Box models are:

- **expressive enough** for this art direction, which is built on "CUBE
  WORLD. Every single element is a visible cube or rectangular block on a
  clear grid" (Grover's finding — the phrase that actually worked)
- **diffable in git**, because they are data
- **renderable headlessly**, so a prop can be looked at without a game
- **able to express scale hierarchy natively**, because the boxes *are* the
  scale hierarchy

So the proposal is: **props as JSON, plus a small box rasteriser for the
preview.** No Blender, no 3D application, no dependency.

## What the terrain preview added

`asset-gen render-terrain` draws a 44×44-column region of generated
terrain isometrically in software — one sun, cast shadows, textured from
the real atlas — and writes `assets/preview/terrain.png`. It exists because
a generator can satisfy every numeric check and still produce a lump, so
the terrain has to be *looked at*. It is also how the pipeline gets
feedback at the level of a scene: the cap rock's colour was measured out
of the rendered PNG, not out of the palette.

The renderer is a preview, not the game's renderer. The game renders on
the GPU behind the `Renderer` trait; this one runs in a terminal.

## Why not Blender MCP

MCP is the wrong tool for this, and it is worth being precise about why.

**Blender MCP drives Blender's live UI.** It is genuinely good at
exploratory, conversational modelling — an LLM and a human iterating on a
model together in a real session. But this pipeline needs to be
**scripted and reproducible**: CI has to regenerate the assets and fail if
they drifted. A live interactive session is not reproducible by
construction, and it does not run unattended.

**Blender headless is the same tool with the property we need.**
`blender --background --python tools/props/build.py` is fully scripted,
fully reproducible, and runs in CI. If we need Blender, that is the way to
drive it.

**And the more important point: we probably do not need Blender for props
at all.** Box models cover props. Blender earns its place only for the
character — skinning, rigging, animation — which is the one open question
in this document.

So: **no Blender MCP. Blender headless, if and only if the character
decision needs it.** That is a decision about a thing we have not decided
yet, so it is a decision not to install 500 MB of software yet.

Installing Blender later is cheap: it is one download, and it does not
change anything else in this pipeline.

## What is NOT solved by this pipeline

- **The character.** The concept renders say a voxelised human reads as a
  minifig no matter what the prompt asks for — one prompt said *"NOT a
  square-headed Minecraft character"* and produced a square-headed blocky
  figure anyway. This needs a **three-way prototype render**: voxelised
  minifig, non-voxel rigged figure, stylised low-poly. Until that
  comparison exists, it is an argument, and arguments do not settle
  art direction.
- **Hero assets.** The first two or three blocks a player sees in the game
  — the butte, the town, the horse — deserve human attention on top of the
  generated baseline. The pipeline makes that affordable, because the other
  two hundred materials are free.
- **Audio.** Out of scope here. The spec says original audio, and the same
  "generated or commissioned, but original" rule applies.
- **Mipmapping and atlas padding.** The current atlas has no edge padding,
  so mipmaps would bleed between tiles. The fix is either padding or
  nearest filtering with a half-texel UV inset. This is a renderer
  decision, not an asset decision, and it is not yet made.

## How to use it

```bash
# regenerate the atlas, the manifest and the review sheet
cargo run -p asset-gen -- build --out assets/textures

# just run the art-direction rules and report
cargo run -p asset-gen -- check
```

Then open `assets/preview/atlas.html` and look at it.

If you change a palette, change it in `materials.rs` — not in the PNG. The
committed PNG is output. CI will tell you if you forget.

## The rules for touching this

1. **Change the code, not the PNG.** `assets/` is generated output.
2. **Look at the sheet.** A passing check is not a good texture.
3. **If you add a material, add its check.** A new material inherits the
   green rule, the flat rule and the saturation rule automatically — that is
   the point.
4. **Do not add saturated green.** If a material needs green, say so
   explicitly in `allows_green`, and be able to justify it.
