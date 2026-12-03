#!/usr/bin/env bash
# A second retry of concept 10.
#
# The first attempt and the first retry both failed: the model would not
# give a false front — a flat plank wall carried above the roof line
# with a sign band across it. The prompt now leads harder, the way the
# "CUBE WORLD" prefix fixed concept 03.
set -u

MMX=(node /home/kyle/.local/lib/node_modules/mmx-cli/dist/mmx.mjs)
OUT="/home/kyle/Development/western/concept-art/concepts"

PROMPT="CUBE WORLD. Every single element in this image is a visible cube or rectangular block on a clear grid. A close, straight-on view of ONE western false-front building, filling the frame, seen flat-on from the street. It is a plain flat wall of horizontal weathered planks that is TALLER at the front than the roof behind it, so it carries up above the roof line and ends in a stepped parapet with a cornice board along the top. Across the wall, high up, one long horizontal sign board of faded ochre paint. Below the sign, a row of tall square windows with dark frames and deep sills, and between them one tall door with a dark frame. Along the bottom of the wall a covered porch: a plank roof running out towards the viewer over a walkway, held up by square timber posts, with a plank rail along the front of the walkway. Palette strictly: burnt sienna #b5502b, pale sandstone #e6c08a, dusty rose #c98a72, deep violet shadow #4a3357, sky teal #6fa8a7. Hand-painted weathered wood grain, sagging boards, a leaning post, a board of a different colour patched over a gap, chipped paint, rust bleeding from iron nails. Long raking low sun from the left, sharp cast shadows under the porch roof, warm light on the planks and deep violet shade in the recesses. Painterly, high detail, no characters, no readable text, no HUD, no Minecraft logo, NO bright green grass, NO cartoon proportions, NO plastic toy look, NOT Minecraft, original art direction."

"${MMX[@]}" image generate --prompt "$PROMPT" --aspect-ratio 16:9 \
  --out "$OUT/10-false-front-facade.png" --timeout 300 2>&1 | tail -20

if [ -s "$OUT/10-false-front-facade.png" ]; then
  echo "OK 10 $(stat -c %s "$OUT/10-false-front-facade.png") bytes"
else
  echo "FAIL 10"
fi
