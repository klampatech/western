#!/usr/bin/env bash
# Round 2: fix 03 (came out non-voxel), add player-scale + material proof.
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

run 03-alkali-flat-noon "Voxel art game concept, ALL geometry built from visible cubes and rectangular blocks: a blinding white alkali dry lake bed at harsh midday, the ground made of flat cubic salt plates arranged in stepped cracked polygonal plates, cube-built low mesas on the horizon, a blocky dead cottonwood snag built from cubic trunk segments, a small blocky weathered wagon in the middle distance, dust devils. Palette strictly: bone white #f3efe6, pale dust beige #d9cdb6, cool sky-grey blue #9fb4bd, faded timber #ab8a6c, faint rust #b4603c. Cubic surfaces have fine salt crust texture, sharp cube edges, minimal shadows, bleached high-key desaturated atmosphere, oppressive emptiness. Voxel art, cube world, block grid visible, fine art quality, no characters, no text, no HUD, no Minecraft logo, NO green grass, NO cartoon proportions, NOT Minecraft, original art direction."

run 07-player-scale-town "Voxel art game concept, over-the-shoulder third-person player view at ground level: a lone rider on a blocky voxel horse seen from behind and slightly above, looking down a dusty frontier town main street at low golden sun, wooden false-front storefronts, a water tower, hitching posts, telegraph poles, a low butte behind the town. The rider is a low-poly human figure with natural proportions and a coat and hat, NOT a square-headed Minecraft character. The horse is built from cubic blocks with a chunky sculpted body. Palette strictly: dust ochre #b08046, sun-bleached timber #c9a072, deep violet shadow #4a3357, sky teal #6fa8a7, warm gold light #f0c070. Strong backlit rim light, long cast shadows down the street axis, visible dust motes, warm haze. The scale relationship between rider, horse, buildings and butte must be clearly readable. Voxel art, cube world, cinematic game key art, no text, no HUD, no Minecraft logo, NO bright green grass, NOT Minecraft, original art direction."

run 08-material-proof "Extreme close-up material sample sheet for a voxel game: a flat grid of square texture swatches, each swatch a hand-painted 64x64-style texture filling a square, showing sun-bleached weathered wood plank with grain and nail holes, cracked alkali salt crust, horizontal red sandstone striation, rusted riveted iron, cracked adobe mud plaster, worn saddle leather with stitching, dry straw bunchgrass, dusty alkali-white clay, sun-faded barn-red painted boards, tarnished brass. Arranged in a neat 5x2 grid with visible thin dark gaps between squares, flat front-on view, even lighting, no perspective. Every swatch shows brush-stroke irregularity and hand-painted imperfection, NOT pixel art, NOT 16x16 texel grids, no Minecraft-style green grass top, no dirt-with-grass-side block, no text, no labels, no letters, no numbers."

echo "=== done ==="
ls -la "$OUT"
