# Concept Prompts — Voxel West Art Direction

Verbatim prompts used to generate the exploration renders, so any frame can be
reproduced. Model: **mmx image-01** (MiniMax), aspect **16:9**, 1280×720.

Model outputs are stochastic — re-running a prompt yields a different frame.
No seeds were pinned (`--seed` was not passed), so these are reproducible
*directions*, not reproducible *pixels*.

---

# The second set — interiors and iconic buildings (2026-12-02)

These six were generated for the **second pass of the town** (D37), and they
follow the first set's rules exactly: the same model (**mmx image-01**), the
same aspect (**16:9**), the same prompt grammar, and **the same two
palettes** — concept 09's red-rock palette for the exteriors and concept 02's
dusk palette for the interiors. That is what keeps the look from drifting: a
new reading is drawn with the palette of the reading it is meant to sit
beside.

`concept-art/generate-town.sh` generates them; `generate-town-10.sh` is the
retry for 10, whose first attempt failed.

## 10-false-front-facade

> **This is the second retry's prompt**, and it is the one on disk. The first
> attempt and the first retry both failed: the model would not give a false
> front — a flat plank wall carried above the roof line with a sign band
> across it. The second retry leads harder, the way the `CUBE WORLD` prefix
> fixed concept 03, and it worked. The first attempt's prompt is in
> `concept-art/generate-town.sh`, the first retry's in
> `concept-art/generate-town-10.sh` and the one that worked in
> `concept-art/generate-town-10b.sh`.

> CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. A close, straight-on view of ONE western false-front building, filling the frame, seen flat-on from the street. It is a plain flat wall of horizontal weathered planks that is TALLER at the front than the roof behind it, so it carries up above the roof line and ends in a stepped parapet with a cornice board along the top. Across the wall, high up, one long horizontal sign board of faded ochre paint. Below the sign, a row of tall square windows with dark frames and deep sills, and between them one tall door with a dark frame. Along the bottom of the wall a covered porch: a plank roof running out towards the viewer over a walkway, held up by square timber posts, with a plank rail along the front of the walkway. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Hand-painted weathered wood grain, sagging boards, a leaning post, a board of a different colour patched over a gap, chipped paint, rust bleeding from iron nails. Long raking low sun from the left, sharp cast shadows under the porch roof, warm light on the planks and deep violet shade in the recesses. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NO plastic toy look, NOT Minecraft, original art direction."

"${MMX[@]}" image generate --prompt "$PROMPT" --aspect-ratio 16:9 \
  --out "$OUT/10-false-front-facade.png" --timeout 300 2>&1 | tail -20

if [ -s "$OUT/10-false-front-facade.png" ]; then
  echo "OK 10 $(stat -c %s "$OUT/10-false-front-facade.png") bytes"
else
  echo "FAIL 10

**Palette:** the same as concept 09 for the exteriors and concept 02 for
the interiors — the two palettes of the first set, so the look cannot drift.
**Purpose:** the reference the second pass of the town was built against (D37).

## 11-saloon-interior

> Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. The interior of a frontier saloon at night, seen from just inside the door down the length of the room. A long wooden bar runs down the right with a plank top, brass foot rail, and rows of bottles and jars on shelves behind it, with a tall mirror and a framed picture on the back wall. Rough plank walls and a boarded floor, a cast-iron wood stove with a stovepipe elbowing up to the ceiling, a staircase to a second-floor balcony at the far end, round tables with stools scattered on the left, a card game in progress, a hung lantern on a bracket throwing warm light, a wall of wanted posters, a swinging door with a leather curtain, an open window showing a deep indigo dusk street. Palette strictly: deep indigo #1d2745, sodium amber #ffb347, dusty ochre #a8834f, weathered timber brown #6b4a32, haze blue #46587a. Warm lamplight pools on the floor and bar top, everything beyond the lamps falling into deep indigo shadow, amber lamp glow bloom, long cool shadows. Hand-painted weathered wood grain, scuffed floorboards, tarnished brass, dusty bottles, smoke stain on the ceiling. Atmospheric, moody, painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction.

**Palette:** the same as concept 09 for the exteriors and concept 02 for
the interiors — the two palettes of the first set, so the look cannot drift.
**Purpose:** the reference the second pass of the town was built against (D37).

## 12-general-store-interior

> Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. The interior of a frontier general store, seen from the door looking in. A plank counter across the near end with a brass balance scale on it and a ledger book, floor-to-ceiling shelves along both walls stacked with sacks, tins, bolts of cloth, boxes and jars, a barrel of nails and a pile of picks and shovels by the wall, a plank ceiling with a hanging oil lamp, a counter door with a hinged flap, a window to the street with dust on the glass and a bright bar of daylight outside, a rat-hole and a patched board on the floor. Palette strictly: deep indigo #1d2745, sodium amber #ffb347, dusty ochre #a8834f, weathered timber brown #6b4a32, haze blue #46587a. Warm lamplight on the counter and the near shelves, the far end of the store in deep indigo shadow, amber lamp glow, cool daylight through the street window, dust motes in the light. Hand-painted weathered wood grain, scuffed floorboards, worn sackcloth, rust on the tins, faded labels. Atmospheric, moody, painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction.

**Palette:** the same as concept 09 for the exteriors and concept 02 for
the interiors — the two palettes of the first set, so the look cannot drift.
**Purpose:** the reference the second pass of the town was built against (D37).

## 13-livery-stable

> Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. A large timber livery stable on the edge of a frontier town, seen from three-quarter view across a dusty corral yard. A tall barn of heavy weathered plank with a broad hayloft door up in the gable on a rope-and-pulley beam, a wide stall door below, a lean-to shed with a sloping tin roof along the side, a low fence of rough rails around a corral, a stone water trough, a haystack, a parked wagon with spoked wheels, a stack of firewood, a tin water tank on legs. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Hand-painted weathered wood grain with wide boards, rust-bleeding tin roof with a patched panel, bleached fence rails, sun-bleached hay, long raking low sun from the left throwing a hard shadow across the yard, warm light on the barn face and violet shade under the lean-to, heat dust in the air. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction.

**Palette:** the same as concept 09 for the exteriors and concept 02 for
the interiors — the two palettes of the first set, so the look cannot drift.
**Purpose:** the reference the second pass of the town was built against (D37).

## 14-blacksmith

> Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. A frontier blacksmith shop, seen from the street at three-quarter view. A plank building with a wide open-fronted forge bay showing a glowing brick forge, a coal and iron pile, a chimney of stacked stone rising above the roof, a lean-to hood over the forge, an anvil on a stump, a rack of horseshoes, a half-built wagon frame on trestles, a quench trough, a horseshoe sign hanging from a bracket over the door, tongs and a hammer on the wall. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Hand-painted weathered wood grain, sooted bricks, orange forge glow spilling out onto the dirt, rust, hammered iron, long raking low sun from the left, warm sun on the front and violet shade inside the bay, the forge glow warm against the cool shade. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction.

**Palette:** the same as concept 09 for the exteriors and concept 02 for
the interiors — the two palettes of the first set, so the look cannot drift.
**Purpose:** the reference the second pass of the town was built against (D37).

## 15-town-skyline

> Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. The skyline of a frontier town seen from the open desert outside it, at golden hour. A timber water tower on a tall braced frame with a tank and a spout, a windmill with a wheel of pale canvas vanes, a church with a plank steeple and a small belfry, a tall mine headframe with a hoist wheel, a row of false-front buildings behind, telegraph poles with wires crossing the sky, a thin column of chimney smoke. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Silhouettes dark against a teal-to-orange sky, long raking low sun, warm rim light on the west edges of every structure and deep violet shadow on the east, heat dust in the air, distant buttes receding into haze, scrub and cactus at the foot. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction.

**Palette:** the same as concept 09 for the exteriors and concept 02 for
the interiors — the two palettes of the first set, so the look cannot drift.
**Purpose:** the reference the second pass of the town was built against (D37).


---

## 01-strata-mesa

> Voxel art game concept: a vast desert plateau at golden hour, viewed from a low third-person camera angle slightly above the ground. The terrain is built entirely from large cubes but reads as GEOLOGY, not as blocks: a towering flat-topped mesa and canyon walls with strong horizontal sedimentary strata banding, each band a different hue. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Voxel surfaces have visible fine horizontal striation and weathered hand-painted texture, chunky but not toy-like, edges slightly chamfered. Long raking low sun, sharp cast shadows, heat dust in the air, distant buttes receding into haze. Sparse dead juniper and a dry arroyo cutting the floor. Cinematic, painterly, high detail, no characters, no text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NO plastic toy look, NO square-face character, NO floating cubes, NOT Minecraft, original art direction.

**Measured:** 0.00% saturated green. Palette landed within RGB 16–33 of 4 of 5 intended
hexes; the sky teal `#6fa8a7` missed (nearest dominant was warm `#a9856f`, dist 88) —
the model drifted the sky warm rather than teal.
**Verdict:** strongest geology read. The mesa *is* the landmark.

---

## 02-dusk-frontier-town

> Voxel art game concept: a frontier town main street at blue hour after sunset, seen down the street axis in one-point perspective. False-front wooden buildings with plank facades, boardwalks, hitching posts, a water tower silhouette, telegraph poles with wires crossing the street. Warm sodium lamplight pools on dusty ground while the sky and rooftops sit in deep indigo shadow. Palette strictly: deep indigo #1d2745, sodium amber #ffb347, dusty ochre #a8834f, weathered timber brown #6b4a32, haze blue #46587a. Everything constructed from cubes but with hand-painted plank grain, worn edges, sag and lean in the facades. Light haze, lamp glow bloom, long cool shadows, silhouetted rooflines against a fading teal-to-orange sky. Atmospheric, moody, painterly, high detail, no characters in focus, no text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction.

**Measured:** 0.00% saturated green. Indigo `#1d2745` landed at dist 8.4 — near-exact.
Haze blue `#46587a` at dist 19. Sodium amber `#ffb347` is present as *lamp* accents
but is a small pixel share, so dominant-bucket matching missed it (nearest bucket
dist 170) — this is a measurement artifact, not a palette miss.
**Verdict:** reads unmistakably as a western town. Zero green.

---

## 03-alkali-flat-noon

**Attempt 1** (low-poly salt plates, not cubes):

> Voxel art game concept: a blinding white alkali dry lake bed at harsh midday, cracked salt polygons stretching to a distant low horizon, a single weathered wagon and a dead cottonwood snag as scale, dust devils on the far ridge, bleached sun-bleached timber and rust. Palette strictly: bone white #f3efe6, pale dust beige #d9cdb6, cool sky-grey blue #9fb4bd, faded timber #ab8a6c, faint rust #b4603c. Built from cubes but with fine crack detail, salt crust texture and subtle heat shimmer washing out the horizon. Extreme high-key light, minimal shadows, bleached desaturated atmosphere, oppressive emptiness, fine art quality. No characters, no text, no HUD, no Minecraft logo, NO green grass, NO cartoon proportions, NOT Minecraft, original art direction.

**Result:** the model rendered *irregular polygonal* salt crust — a low-poly
landscape, not a cube world. Concept survived; the voxel requirement did not.
**Attempt 2** (hard cube language) and **attempt 3** ("CUBE WORLD." prefix, all
elements cubic) were generated to force it back.

---

## 04-haboob-dust-storm

> Voxel art game concept: an enormous dust storm wall, a haboob, rolling over a desert plain and swallowing a small wooden frontier settlement, the leading edge of the dust wall towering far above the buildings, the town half-dissolved into ochre haze, a windmill and a telegraph line vanishing into the murk. Palette strictly: dust ochre #c98f3e, pale storm gold #e6b56a, deep brown shadow #6b4a2e, sun-blasted yellow #f2d78e, sickly green-grey haze #8f8a63. Cubic construction but with swirling volumetric dust, blowing grit streaks and softening edges with distance. Dramatic directional light raking from the left, sun glowing through the dust as a dim disc. Ominous, epic, painterly, high detail, no characters, no text, no HUD, no Minecraft logo, NO green grass, NOT Minecraft, original art direction.

**Measured:** 0.00% saturated green. Best palette fidelity of the set: 4 of 5
intended hexes within RGB 10–36 (`#f2d78e` → `#fbdb91`, dist 10.3). The
green-grey haze `#8f8a63` missed (dist 76) — the model went warm-only.
**Verdict:** most dramatic, but reads **post-apocalyptic rather than western**.
The town dissolved; there is no frontier to speak of. Strong *mood* reference,
weak *genre* reference.

---

## 05-irrigated-green-valley

> Voxel art game concept: a narrow irrigated green valley cutting between towering red rock cliffs, the only lush place in the desert: alfalfa and wheat fields in strips, a windmill pumping water, a cluster of cottonwood trees with pale green canopies, a dirt irrigation ditch with real water reflecting the sky, a small adobe farmhouse with a shaded porch. Palette strictly: deep canyon red #8c3f28, field green #4a6b3a, crop yellow-green #93ad54, cottonwood pale green #a8c08a, water sky-blue #5f9ab0, adobe tan #c9a072. Cubic world with hand-painted foliage clumps, water shimmer, warm afternoon light, strong contrast between the green strip and the burning red walls either side. Bittersweet, painterly, high detail, no characters, no text, no HUD, no Minecraft logo, NOT Minecraft, original art direction.

**Measured:** **7.15% saturated green** — the only concept with meaningful green,
and it is **contiguous agricultural strips** (green field band + yellow crop band
+ tree clusters), not scattered. Intended field green `#4a6b3a` landed at dist 49
(the render went brighter/yellower — `#a6bc60`); canyon red `#8c3f28` at dist 28.
**Verdict:** the only render that puts green *in a place* rather than *on
everything*. That is the mechanic the art direction is after.

---

## 06-night-camp-lantern

> Voxel art game concept: night in the high desert, a tiny campfire and one kerosene lantern lighting a crude camp beside a wagon and a hitching rail, a rider's horse a dark silhouette, stars dense in the sky, a low ridge line blocking the horizon. Palette strictly: near-black blue #12141f, fire orange #ff8c3a, lantern gold #ffd07a, warm grey tent canvas #8a7f6d, cold indigo moonlit rock #39406b. Cubic construction with chunky warm-lit faces near the fire falling off into deep cold shadow, embers as tiny orange sparks rising, soft light bleed. Intimate, quiet, painterly, high detail, no text, no HUD, no Minecraft logo, NOT Minecraft, original art direction.

**Measured:** 0.00% saturated green. Near-black base `#12141f` at dist 13. The
fire/lantern accents are again small-share, so dominant matching missed them.
**Verdict:** the strongest *genre* read of the set — covered wagon, horses,
campfire. Also the darkest and sparsest; crushed shadows lose silhouette detail.

---

## 07-player-scale-town

> Voxel art game concept, over-the-shoulder third-person player view at ground level: a lone rider on a blocky voxel horse seen from behind and slightly above, looking down a dusty frontier town main street at low golden sun, wooden false-front storefronts, a water tower, hitching posts, telegraph poles, a low butte behind the town. The rider is a low-poly human figure with natural proportions and a coat and hat, NOT a square-headed Minecraft character. The horse is built from cubic blocks with a chunky sculpted body. Palette strictly: dust ochre #b08046, sun-bleached timber #c9a072, deep violet shadow #4a3357, sky teal #6fa8a7, warm gold light #f0c070. Strong backlit rim light, long cast shadows down the street axis, visible dust motes, warm haze. The scale relationship between rider, horse, buildings and butte must be clearly readable. Voxel art, cube world, cinematic game key art, no text, no HUD, no Minecraft logo, NO bright green grass, NOT Minecraft, original art direction.

**Two failures, both informative:**
1. The prompt explicitly said "NOT a square-headed Minecraft character" and the
   model **produced a square-headed blocky figure anyway** — head, shoulders,
   torso and limbs all read as cuboids.
2. The horse did not separate from the rider; the mass reads as a person
   standing in the street, so horse scale was never established.
3. A small artist watermark appeared bottom-right (cropped in the final asset).

**Verdict:** this is the single most important render in the set, because it
shows the *character* is the last Minecraft leak — not the world. A negative
prompt does not stop it; the character has to be built as a non-voxel figure
(or the model has to be given a different visual grammar).

---

## 08-material-proof

> Extreme close-up material sample sheet for a voxel game: a flat grid of square texture swatches, each swatch a hand-painted 64x64-style texture filling a square, showing sun-bleached weathered wood plank with grain and nail holes, cracked alkali salt crust, horizontal red sandstone striation, rusted riveted iron, cracked adobe mud plaster, worn saddle leather with stitching, dry straw bunchgrass, dusty alkali-white clay, sun-faded barn-red painted boards, tarnished brass. Arranged in a neat 5x2 grid with visible thin dark gaps between squares, flat front-on view, even lighting, no perspective. Every swatch shows brush-stroke irregularity and hand-painted imperfection, NOT pixel art, NOT 16x16 texel grids, no Minecraft-style green grass top, no dirt-with-grass-side block, no text, no labels, no letters, no numbers.

**Measured:** 15 swatches in a 5×3 grid (not the 5×2 requested — the model
over-filled the frame). Textures present: cracked plaster, red-orange weathered
paint, rusted riveted plate, fractured red paint, dark pitted metal, weathered
planks, cracked adobe, straw matting, bleached boards, charred wood, cracked
stone, yellow-ochre paint, brick-red cracked paint.
**Verdict:** **zero pixel-art look, zero grass-top-dirt-side blocks.** The
hand-painted material target is achievable with this model. Note it rendered
*photoreal-leaning* textures — the atlas may need a stylisation pass, and
straw/leather/brass came out as approximations.
