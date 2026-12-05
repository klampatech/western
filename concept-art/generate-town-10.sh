#!/usr/bin/env bash
# A retry of concept 10, whose first attempt failed.
set -u

MMX=(node /home/kyle/.local/lib/node_modules/mmx-cli/dist/mmx.mjs)
OUT="/home/kyle/Development/western/concept-art/concepts"

PROMPT="Voxel art game concept: CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. The flat elevation of a two-storey wooden false-front building on a frontier main street, seen straight on from the road, filling the frame. The facade is a flat wall of weathered plank boards with a tall parapet cornice across the top, stepped and dentil-bracketed, and a horizontal painted sign board band running across the facade just above the ground-floor doors, the sign board a faded ochre paint over board. Below the sign band, tall narrow doors with a heavy frame and a small step, and square-paned windows with deep frames and sills; above, a row of tall upper windows with frames and a lintel board. A covered porch runs the length of the facade, a plank deck raised a third of a block above the street on square timber posts every two blocks, with a railing and two steps down to the street. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Hand-painted weathered wood grain, sagging boards, a leaning post, a patched board of a different colour, chipped paint, rust bleeding from iron nails. Long raking low sun from the left, sharp cast shadows across the porch deck, warm light on the west-facing boards and violet shade in the recesses. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NO plastic toy look, NOT Minecraft, original art direction."

"${MMX[@]}" image generate --prompt "$PROMPT" --aspect-ratio 16:9 \
  --out "$OUT/10-false-front-facade.png" --timeout 300 2>&1 | tail -2

if [ -s "$OUT/10-false-front-facade.png" ]; then
  echo "OK 10 $(stat -c %s "$OUT/10-false-front-facade.png") bytes"
else
  echo "FAIL 10"
fi
