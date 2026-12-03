#!/usr/bin/env bash
# Concept art, second set: interiors and iconic buildings.
#
# The look must not drift, so this set uses the SAME model (mmx image-01),
# the SAME prompt grammar, and the SAME two palettes as the first set:
#
#   exterior palette = concept 09 "synthesis" (red rock canyon town, one warm
#                      low sun, violet shadows) — the recommended direction
#   interior palette = concept 02 "dusk frontier town" (indigo, sodium amber,
#                      dusty ochre, weathered timber, haze blue)
#
# Every prompt repeats the rulebook: no saturated grass green, hand-painted
# textures, scale hierarchy, one sun with honest shadows, everything weathered.
set -u

MMX=(node /home/kyle/.local/lib/node_modules/mmx-cli/dist/mmx.mjs)
OUT="/home/kyle/Development/western/concept-art/concepts"
mkdir -p "$OUT"

run() {
  local id="$1"
  local prompt="$2"
  echo "=== $id ==="
  "${MMX[@]}" image generate --prompt "$prompt" --aspect-ratio 16:9 \
    --out "$OUT/$id.png" --timeout 300 2>&1 | tail -2
  if [ -s "$OUT/$id.png" ]; then
    echo "OK $id $(stat -c %s "$OUT/$id.png") bytes"
  else
    echo "FAIL $id"
  fi
}

# 10 — the false front, straight on. The single most useful reference for
# hand-placing: it says where the cornice, the sign band, the porch posts,
# the window heads and the door head go, and how deep the porch is.
run 10-false-front-facade "Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. The flat elevation of a two-storey wooden false-front building on a frontier main street, seen straight on from the road, filling the frame. The facade is a flat wall of weathered plank boards with a tall parapet cornice across the top, stepped and dentil-bracketed, and a horizontal painted sign board band running across the facade just above the ground-floor doors, the sign board a faded ochre paint over board with worn lettering. Below the sign band, tall narrow doors with a heavy frame and a small step, and square-paned windows with deep frames and sills; above, a row of tall upper windows with frames and a lintel board. A covered porch runs the length of the facade, a plank deck raised a third of a block above the street on square timber posts every two blocks, with a railing and two steps down to the street. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Hand-painted weathered wood grain, sagging boards, a leaning post, a patched board of a different colour, chipped paint, rust bleeding from iron nails. Long raking low sun from the left, sharp cast shadows across the porch deck, warm light on the west-facing boards and violet shade in the recesses. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NO plastic toy look, NOT Minecraft, original art direction."

# 11 — the saloon interior. The iconic interior of the west: a long bar,
# a back bar of bottles and mirrors, tables, a stove, a stair.
run 11-saloon-interior "Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. The interior of a frontier saloon at night, seen from just inside the door down the length of the room. A long wooden bar runs down the right with a plank top, brass foot rail, and rows of bottles and jars on shelves behind it, with a tall mirror and a framed picture on the back wall. Rough plank walls and a boarded floor, a cast-iron wood stove with a stovepipe elbowing up to the ceiling, a staircase to a second-floor balcony at the far end, round tables with stools scattered on the left, a card game in progress, a hung lantern on a bracket throwing warm light, a wall of wanted posters, a swinging door with a leather curtain, an open window showing a deep indigo dusk street. Palette strictly: deep indigo #1d2745, sodium amber #ffb347, dusty ochre #a8834f, weathered timber brown #6b4a32, haze blue #46587a. Warm lamplight pools on the floor and bar top, everything beyond the lamps falling into deep indigo shadow, amber lamp glow bloom, long cool shadows. Hand-painted weathered wood grain, scuffed floorboards, tarnished brass, dusty bottles, smoke stain on the ceiling. Atmospheric, moody, painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction."

# 12 — the general store interior. Shelves, counter, a scale, sacks.
run 12-general-store-interior "Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. The interior of a frontier general store, seen from the door looking in. A plank counter across the near end with a brass balance scale on it and a ledger book, floor-to-ceiling shelves along both walls stacked with sacks, tins, bolts of cloth, boxes and jars, a barrel of nails and a pile of picks and shovels by the wall, a plank ceiling with a hanging oil lamp, a counter door with a hinged flap, a window to the street with dust on the glass and a bright bar of daylight outside, a rat-hole and a patched board on the floor. Palette strictly: deep indigo #1d2745, sodium amber #ffb347, dusty ochre #a8834f, weathered timber brown #6b4a32, haze blue #46587a. Warm lamplight on the counter and the near shelves, the far end of the store in deep indigo shadow, amber lamp glow, cool daylight through the street window, dust motes in the light. Hand-painted weathered wood grain, scuffed floorboards, worn sackcloth, rust on the tins, faded labels. Atmospheric, moody, painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction."

# 13 — the livery stable. The iconic outbuilding: a big barn with a hayloft
# door, a lean-to, a corral, a water trough.
run 13-livery-stable "Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. A large timber livery stable on the edge of a frontier town, seen from three-quarter view across a dusty corral yard. A tall barn of heavy weathered plank with a broad hayloft door up in the gable on a rope-and-pulley beam, a wide stall door below, a lean-to shed with a sloping tin roof along the side, a low fence of rough rails around a corral, a stone water trough, a haystack, a parked wagon with spoked wheels, a stack of firewood, a tin water tank on legs. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Hand-painted weathered wood grain with wide boards, rust-bleeding tin roof with a patched panel, bleached fence rails, sun-bleached hay, long raking low sun from the left throwing a hard shadow across the yard, warm light on the barn face and violet shade under the lean-to, heat dust in the air. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction."

# 14 — the blacksmith. Forge, chimney, anvil, horseshoe sign.
run 14-blacksmith "Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. A frontier blacksmith shop, seen from the street at three-quarter view. A plank building with a wide open-fronted forge bay showing a glowing brick forge, a coal and iron pile, a chimney of stacked stone rising above the roof, a lean-to hood over the forge, an anvil on a stump, a rack of horseshoes, a half-built wagon frame on trestles, a quench trough, a horseshoe sign hanging from a bracket over the door, tongs and a hammer on the wall. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Hand-painted weathered wood grain, sooted bricks, orange forge glow spilling out onto the dirt, rust, hammered iron, long raking low sun from the left, warm sun on the front and violet shade inside the bay, the forge glow warm against the cool shade. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction."

# 15 — the skyline. The iconic silhouettes a western town is read by.
run 15-town-skyline "Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. The skyline of a frontier town seen from the open desert outside it, at golden hour. A timber water tower on a tall braced frame with a tank and a spout, a windmill with a wheel of pale canvas vanes, a church with a plank steeple and a small belfry, a tall mine headframe with a hoist wheel, a row of false-front buildings behind, telegraph poles with wires crossing the sky, a thin column of chimney smoke. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Silhouettes dark against a teal-to-orange sky, long raking low sun, warm rim light on the west edges of every structure and deep violet shadow on the east, heat dust in the air, distant buttes receding into haze, scrub and cactus at the foot. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction."

echo "=== done ==="
ls -la "$OUT"
