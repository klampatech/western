#!/usr/bin/env bash
# Concept art generation for the "voxel west" art-direction exploration.
# Each run() call: id + prompt.
# One --out per concept so a partial run still leaves per-concept files.
set -u

MMX=(node /home/kyle/.local/lib/node_modules/mmx-cli/dist/mmx.mjs)
OUT="/home/kyle/Development/western/concept-art/concepts"
mkdir -p "$OUT"

run() {
  local id="$1"
  local prompt="$2"
  echo "=== $id ==="
  "${MMX[@]}" image generate --prompt "$prompt" --aspect-ratio 16:9 \
    --out "$OUT/$id.png" --timeout 300 2>&1 | tail -3
  if [ -s "$OUT/$id.png" ]; then
    echo "OK $id $(stat -c %s "$OUT/$id.png") bytes"
  else
    echo "FAIL $id"
  fi
}

run 01-strata-mesa "Voxel art game concept: a vast desert plateau at golden hour, viewed from a low third-person camera angle slightly above the ground. The terrain is built entirely from large cubes but reads as GEOLOGY, not as blocks: a towering flat-topped mesa and canyon walls with strong horizontal sedimentary strata banding, each band a different hue. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Voxel surfaces have visible fine horizontal striation and weathered hand-painted texture, chunky but not toy-like, edges slightly chamfered. Long raking low sun, sharp cast shadows, heat dust in the air, distant buttes receding into haze. Sparse dead juniper and a dry arroyo cutting the floor. Cinematic, painterly, high detail, no characters, no text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NO plastic toy look, NO square-face character, NO floating cubes, NOT Minecraft, original art direction."

run 02-dusk-frontier-town "Voxel art game concept: a frontier town main street at blue hour after sunset, seen down the street axis in one-point perspective. False-front wooden buildings with plank facades, boardwalks, hitching posts, a water tower silhouette, telegraph poles with wires crossing the street. Warm sodium lamplight pools on dusty ground while the sky and rooftops sit in deep indigo shadow. Palette strictly: deep indigo #1d2745, sodium amber #ffb347, dusty ochre #a8834f, weathered timber brown #6b4a32, haze blue #46587a. Everything constructed from cubes but with hand-painted plank grain, worn edges, sag and lean in the facades. Light haze, lamp glow bloom, long cool shadows, silhouetted rooflines against a fading teal-to-orange sky. Atmospheric, moody, painterly, high detail, no characters in focus, no text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NOT Minecraft, original art direction."

run 03-alkali-flat-noon "Voxel art game concept: a blinding white alkali dry lake bed at harsh midday, cracked salt polygons stretching to a distant low horizon, a single weathered wagon and a dead cottonwood snag as scale, dust devils on the far ridge, bleached sun-bleached timber and rust. Palette strictly: bone white #f3efe6, pale dust beige #d9cdb6, cool sky-grey blue #9fb4bd, faded timber #ab8a6c, faint rust #b4603c. Built from cubes but with fine crack detail, salt crust texture and subtle heat shimmer washing out the horizon. Extreme high-key light, minimal shadows, bleached desaturated atmosphere, oppressive emptiness, fine art quality. No characters, no text, no HUD, no Minecraft logo, NO green grass, NO cartoon proportions, NOT Minecraft, original art direction."

run 04-haboob-dust-storm "Voxel art game concept: an enormous dust storm wall, a haboob, rolling over a desert plain and swallowing a small wooden frontier settlement, the leading edge of the dust wall towering far above the buildings, the town half-dissolved into ochre haze, a windmill and a telegraph line vanishing into the murk. Palette strictly: dust ochre #c98f3e, pale storm gold #e6b56a, deep brown shadow #6b4a2e, sun-blasted yellow #f2d78e, sickly green-grey haze #8f8a63. Cubic construction but with swirling volumetric dust, blowing grit streaks and softening edges with distance. Dramatic directional light raking from the left, sun glowing through the dust as a dim disc. Ominous, epic, painterly, high detail, no characters, no text, no HUD, no Minecraft logo, NO green grass, NOT Minecraft, original art direction."

run 05-irrigated-green-valley "Voxel art game concept: a narrow irrigated green valley cutting between towering red rock cliffs, the only lush place in the desert: alfalfa and wheat fields in strips, a windmill pumping water, a cluster of cottonwood trees with pale green canopies, a dirt irrigation ditch with real water reflecting the sky, a small adobe farmhouse with a shaded porch. Palette strictly: deep canyon red #8c3f28, field green #4a6b3a, crop yellow-green #93ad54, cottonwood pale green #a8c08a, water sky-blue #5f9ab0, adobe tan #c9a072. Cubic world with hand-painted foliage clumps, water shimmer, warm afternoon light, strong contrast between the green strip and the burning red walls either side. Bittersweet, painterly, high detail, no characters, no text, no HUD, no Minecraft logo, NOT Minecraft, original art direction."

run 06-night-camp-lantern "Voxel art game concept: night in the high desert, a tiny campfire and one kerosene lantern lighting a crude camp beside a wagon and a hitching rail, a rider's horse a dark silhouette, stars dense in the sky, a low ridge line blocking the horizon. Palette strictly: near-black blue #12141f, fire orange #ff8c3a, lantern gold #ffd07a, warm grey tent canvas #8a7f6d, cold indigo moonlit rock #39406b. Cubic construction with chunky warm-lit faces near the fire falling off into deep cold shadow, embers as tiny orange sparks rising, soft light bleed. Intimate, quiet, painterly, high detail, no text, no HUD, no Minecraft logo, NOT Minecraft, original art direction."

echo "=== done ==="
ls -la "$OUT"
