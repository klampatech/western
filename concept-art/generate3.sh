#!/usr/bin/env bash
# Round 3: retry 03 with hard cube language, render the synthesis direction.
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

run 03-alkali-flat-noon "CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid, like a chunky voxel game. A white alkali dry lake bed where the ground itself is made of flat cubic salt tiles arranged into stepped cracked plate patterns, all edges perfectly straight and blocky, no smooth surfaces anywhere. Blocky cubic dead tree made of stacked cube trunk segments, blocky cubic wagon, blocky cubic mesa on the horizon, blocky cubic clouds in a blocky sky. High-key bleached midday, bone white #f3efe6, pale dust beige #d9cdb6, cool sky grey blue #9fb4bd, faded timber brown #ab8a6c, faint rust #b4603c. Straight block edges, crisp corners, visible cube grid, sparse and empty, no grass, no characters, no text, no HUD, no watermark, NOT Minecraft, original voxel art direction."

run 09-synthesis-redrock-town "Voxel art game concept: a frontier town built in a red sandstone canyon, seen from an elevated three-quarter view looking down the main street axis. The canyon walls are stacked horizontal sedimentary strata bands in burnt sienna and pale sandstone; the town sits at their base with false-front wooden buildings, a water tower, telegraph poles, a water tower, hitching posts, a mine headframe on the ridge behind. Golden hour low sun raking down the canyon, long violet shadows in the canyon floor, warm dust haze, layered depth from the foreground street to the far butte. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7, weathered timber #a8834f. Everything built from cubes with visible hand-painted striation and plank grain, clear scale hierarchy between a walking figure, the buildings and the canyon walls. No bright green grass, no cartoon proportions, no text, no HUD, no watermark, NOT Minecraft, original art direction, cinematic game key art."

echo "=== done ==="
ls -la "$OUT"
