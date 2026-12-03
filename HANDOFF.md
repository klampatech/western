# HANDOFF

Session continuity for `western`. **New entries on top. Old entries stay.**

---

```
╔══════════════════════════════════════════════════════════════════════╗
║  READ THIS FIRST — EVERY WORK SESSION                                ║
║                                                                      ║
║  1. READ  docs/SPEC.md   ← canonical spec, source of truth           ║
║  2. READ  this file      ← current state + the ONE next task         ║
║  3. DO    the ONE next task below. Nothing else.                     ║
║  4. UPDATE docs/SPEC.md + this file BEFORE you commit.               ║
║                                                                      ║
║  Never push to main. Branch → PR → review → merge.                  ║
╚══════════════════════════════════════════════════════════════════════╝
```

---

## ⚠️ CURRENT STATE — 2026-12-03 (the town's parts joined by numbers — D42, D43)

**Phase:** 0 — proof. The town is on the world and the town now
**fits together**. Kyle walked the town and sent **seven pictures**
with five complaints, and every one of them was a *relationship
between two things* — so every one of them is now a **number in the
town** rather than something to be eyeballed.

**What changed, in Kyle's order:**

1. **The steeple was off centre and looked odd.** It was not off
   centre: it sat **six tenths of a block past the front wall**, which
   pushed the whole tower towards the viewer and off the peak of the
   gable. It now stands flush with the facade, on the gable's top step,
   and every part of it is over roof.
2. **The porch overhangs floated, and some of them cut through the
   church.** The porch was **one roof down the whole street**, so it
   had to clear the tallest sign band and the lowest window frame on
   that street and hung over the short buildings; and it started at a
   line of its own, not at the walls. Now **each porch is its own
   building's porch** — at that building's eaves height, over that
   building's frontage, standing on **posts**, with its inner edge
   **in the wall**.
3. **White columns in the middle of the road.** They were not town
   geometry: the town's own boxes were dumped and measured, and the
   road corridor holds nothing tall and pale in it. They were **other
   players** — the client draws every other player as a box (**D21**
   is still open on what a player should look like), and a client that
   closes its browser never said so, so its player stood in the street
   for ever. A player that has sent no input for **five seconds** is
   now forgotten.
4. **The fencing criss-crossed in front of the church.** The fence
   stood *along* the west walk with its rail overhanging its own posts
   by a block and a half at each end. It now **closes the road** at
   the north end, with the rail ending at its posts.
5. **The buildings on the church side did not butt up to the
   boardwalk.** They did not: the west row's shopfronts were two to
   three blocks short of the walk. Every building now **says where its
   own front face is** (`Building::front`), the walk is built against
   it, and the west row was moved east onto the same **front line** as
   the church. One number decides where the wall is *and* where the
   walk's edge is, so they cannot drift apart; a building that has
   drifted is a hard error when the town is built.
6. **The blacksmith's horseshoes floated in the doorway.** They hung
   in the middle of the forge bay with nothing behind them. They hang
   on the back wall now, in the sight line of the open bay.
7. **The town felt cluttered.** The steps that used to sit in the
   middle of the road are now a **stone step down to each door**,
   set into the boardwalk; the litter is trodden to the kerb; the
   barrels, crates and firewood stand against the shopfronts under the
   porch instead of out in the walk; the hitching rails and the lamps
   are on the walk and not in the road; and the well's curb no longer
   hangs over the kerb.

**Repo:** `github.com/klampatech/western` (public) · local
`~/Development/western` · branch `feature/town-fixes`
**Dev server:** `http://100.95.111.112:8099/` — the server serves the
**release** client by default (`--client-profile debug` for the slow
one). It serves the release wasm at
`target/wasm32-unknown-unknown/release/western_client_bg.wasm`, and the
served bytes were hashed against the file on disk and **match**
(`5db99902da21ba59e170a8fa310a685fb2489331c049a3cb41b000b3434b8a3b`).
**To restart it:** `kill <pid> && cd ~/Development/western &&
./target/debug/western-server --serve --addr 0.0.0.0:8099` — a rebuild
does **not** change what a running server runs, so it must be
restarted after every change.
**World file:** `.world/edits.wed` — **206 edits**, 4,540 bytes,
unchanged by the captures (every capture URL carries `?edit=0`).

### What was verified, and how

- **Native:** `cargo fmt --all` clean, `cargo clippy --workspace
  --all-targets -- -D warnings` clean, `cargo test --workspace` —
  **236 pass, 0 fail** (227 before this change — the old handoff's
  "223" was already stale). Nine of those are new: seven town tests
  and two player tests.
- **The town's geometry, in numbers.** The town's boxes were dumped
  and measured: every street-fronting building's front face is on its
  side's front line (west **38.4**, east **46.0**), the boardwalk runs
  from each front line to its kerb (**38.4..40.5** west, **44..46**
  east), **no porch board overlaps a building**, **nothing stands in
  the road** (the corridor between the kerbs holds nothing taller than
  a kerb stone), the steeple's footprint is inside the gable's top
  step, the three horseshoes touch the blacksmith's back wall, and the
  fence's rail ends at its posts.
- **In the browser, on a restarted server and the release client.**
  The same camera, before and after: `?cam=42,23,-14&look=34,29,-24`
  (the church) and `?cam=39,23,-6&look=38,24,-20` (the west
  boardwalk). The steeple now rises out of the gable's peak with
  nothing hanging in front of it; the porch's boards start in the wall
  and stand on posts over a walk that the shopfronts meet exactly; the
  road holds nothing but kerb stones; and the fence closes the north
  end of the street. The pictures are in `docs/proofs/`.
- **The ghost player, over the wire.** Two clients joined; one kept
  sending inputs and one said nothing. The roster the talking client
  saw held **2** players, and **1** after 6.8 seconds of the other
  client's silence — the one that remained was an unrelated browser
  client, and the silent one was gone.
- **The client was not changed** — the town is server-owned and the
  ghost fix is server-side — so the wasm was rebuilt and the served
  bytes were hashed against the file on disk to prove the server is
  serving the current build.

### The ONE next task

**Give the second channel a light model, so the interiors are not
black.** A detail box has **no light model at all**: its faces take
the shade of the direction they face, so a room's inside wall is a
wall's shade — thirty per cent — and the saloon's bar is a hole in a
dark box. The fix is an ambient floor (or a sky-visibility term) for
the boxes, and it is a **renderer** change, not a town one.

Do **not** start: the pale ground reading as tiling (an atlas
decision), the shadow pass for the second channel (it needs the same
light model first), or the player walking through walls (a
whole-project gap — the collision is a height map of the ground).

---

## ⚠️ CURRENT STATE — 2026-12-02 (PR #19 — the town, and a second pass on it)

**Phase:** 0 — proof. **The world has a town on it, and the town has a
street.** The country is still generated and the edits are still written
down (**D35**), and a chunk carries a **second channel**: a list of
**detail boxes** that are not voxels, which the mesher turns into extra
quads. The town is **hand-authored** — because D31's order is that the
town is built by hand *before* anything that varies it is written, and
the spec's named failure mode is a generator that produces noise rather
than a town. The **second pass** (**D37**) rebuilt the street against
the concept art: boardwalks down both sides, parapets over the
shopfronts, sign boards over the doors, framed windows, porch roofs,
lamps on the kerb, a hollow saloon with a bar in it, and a church and a
windmill on the skyline.
**Repo:** `github.com/klampatech/western` (public) · local `~/Development/western`
**Dev server:** `http://100.95.111.112:8099/` — the server serves the
**release** client by default (`--client-profile debug` for the slow
one). A debug wasm meshes a chunk seven times slower, and the mesher
runs on the browser's main thread, so the dev server used to freeze for
half a second after every edit.
**World file:** `.world/edits.wed` by default — see **"How to pick
this up"**, because the file on disk right now holds the **99 edits
from the proof**, and there is a pit in the country because of it.
**The town:** planted at the start, on the flat bench between two dry
washes at **x 34..52, z −27..−5**. The street runs north–south down
**x = 43**, and the town is on the **east** side of it. `--no-town`
takes it away; that is the control.
**Canonical spec:** `docs/SPEC.md` (**D36** added; §7 and §8 updated)

### The walk's list — what Kyle saw, and what is done

Kyle walked the town on his Mac and sent a video (133 seconds, pulled
off the machine with `scp`). His notes plus mine, in the order they
were worth doing. **Four are done in this branch; four are not.**

**DONE**

1. **The church's steeple floated on a smaller peak.** The gable's
   last step was a **zero-width box**, which drew nothing, so the
   gable ended in a flat ridge and the steeple stood on it like a flag
   on a post. The gable now has four real steps and the top one is
   exactly as wide as the steeple.
2. **The windmill needed refining.** Its wheel was sixteen **tangential
   paddles** round a hub of less than a block and a half — a thin star
   — and it stood behind the west row of buildings, where a player on
   the street could not see it at all. It now has sixteen **radial
   sails** with a rim round their tips, a tail vane, a gallery with a
   rail, and it stands on the open ground at the north-west with the
   water tower, where it is on the skyline. Its wheel faces **south**,
   because the sun is in the west and a little to the south, and a
   wheel facing away from the sun is always a dark shape.
3. **Textures flashed along the buildings and steps.** This had two
   causes, and both are fixed.
   - A hundred of the town's boxes had a face exactly coplanar with
     the ground they stood on, and two coplanar surfaces fight for the
     depth test — which one wins changes as the camera moves, so the
     texture flashes. That is D40's rule, in the mesher, not the town.
   - The atlas was packed with no gutter and the client samples it
     linearly, so every texture edge took a half-pixel of the tile next
     door — and that half-pixel moved with the camera too. That is
     D41's gutter.
4. **The town had a blank end.** The road stopped dead and the first
   thing on the left was a bare gable wall. The road now runs on past
   the south end and thins out into the country, and the town's sign
   goes across the road on two posts, so a player walking up reads the
   town before they are in it.

**NOT DONE — the list to work through**

5. **The interiors are too dark.** A detail box has **no light model**
   at all: its faces take the shade of the direction they face, so a
   room's inside wall is a wall's shade — thirty per cent. The fix is
   a light model for the second channel (an ambient floor, or a
   sky-visibility term), and it is a renderer change, not a town one.
6. **The pale ground reads as tiling.** The block seams show as a
   grid a block wide, so the street looks like a tiled floor rather
   than dust. This is the atlas's sand texture, so the fix is an asset
   decision, not a code one.
7. **Nothing casts a shadow.** Detail boxes are not cells in a grid,
   so the porch roof shades nothing and no building shades the street
   beside it. The voxels have a real shadow pass; the second channel
   has none.
8. **The player walks through walls.** The collision is a **height map
   of the ground**, so nothing blocks a player — the buildings and the
   cliffs alike. This is a whole-project gap, not a town one.

### What landed (PR #19)

- **The second channel.** `western_core::protocol::DetailBox` is new: a
  centre, a size, a material and a turn — thirty bytes on the wire.
  The chunk wire format gains a section after the runs, and the
  **run-length-encoded voxel payload is untouched**: it is still the
  world. The mesher (`crates/western-client/src/mesher.rs`) turns the
  boxes into extra quads in the *same* mesh, so the renderer does not
  know or care which is which.
- **A detail box's material is a block id, not a tile.** The client
  resolves it through the same block table and atlas manifest a voxel
  face uses, so a detail box and a block of the same material show the
  same texture — including the per-position variant. One code path
  draws a town and a dropped barrel.
- **A face is divided into cells of at most one block.** A whole-block
  cell shows the whole tile, so the material repeats once a block
  rather than being stretched down the face; a smaller cell shows the
  part of the tile that fits, at the tile's own scale — so the edge of
  a board a fifth of a block thick shows a fifth of the tile's height.
- **The town is data, and it is written by hand.**
  `crates/western-server/src/town.rs` is new: a `Piece` (centre, size,
  material, and what the weather does to it), a `Building` (a list of
  pieces in the building's own frame), and a list of **placements**.
  The blueprint format is **boxes at more than one scale** — the
  general store is 8 blocks wide, a window frame is a fifth of a block,
  a telegraph wire a sixteenth.
- **The town stands on the ground that is actually there.** Each
  building's base is the surface under its own middle, so the town sits
  on the country rather than floating over it.
- **The main street is on the east side of the road.** The sun is in
  the west, so a shopfront that faces west is lit and one that faces
  east is in the shade. The general store, the saloon and the stable —
  the ones with signs and painted boards — are on the lit side. This
  was decided by **looking at the picture**, not by reading a rule.
- **Wear is geometry, not a texture.** A piece can be **gone** (a sign
  that has fallen) or **patched** (a board over the tin). The weather is
  stamped per building from the world's seed and the building's name,
  with the **same generator the terrain uses**
  (`western_world::terrain::Rng`, now public), so the same world gives
  the same weathering every time the server starts.
- **A box that crosses a chunk boundary goes in every chunk it
  touches.** A street is longer than a chunk, and a box that belonged
  to one chunk alone would vanish the moment that chunk went out of
  range. The copies are the same geometry in the same place, so the
  second copy loses the depth test and nothing is drawn twice.
- **THE SECOND PASS (D37).** The first town had walls and a roof and
  no *street*. The picture showed it: a western main street is a row
  of **false fronts over a boardwalk**.
  - **The street has boardwalks** — a plank walk down each side, raised
    off the dirt, on posts, with a rail, steps down to the street, and
    a **porch roof** leaning from the shopfronts out over the walk.
  - **A false front is a flat wall carried above the roof line**, and
    it is capped with a **parapet** and a stepped cornice.
  - **A sign is a board over the door**, not a stripe across the front.
  - **An opening with a frame is a window.** The frames are dark
    timber, so a pale window reads against a pale wall.
  - **The buildings are hollow** — the walls are panels and the middle
    is empty, so the saloon has a bar, a back bar of bottles, tables
    and a stove in it, and you can see them through the glass.
  - **The road is pale dust and the ground is red.**
  - **The church and the windmill** — a stepped gable, a steeple and a
    cross; a braced tower and a wheel.

### What was verified, and how

- **Native:** `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets -- -D warnings` clean, `cargo test --workspace` — **223
  pass, 0 fail** (220 before this change).
- **Over the wire:** the town puts **557 detail boxes** into the
  world's chunks; the `--no-town` control puts **none**. Each chunk
  grows by exactly **thirty bytes a box**: chunk (2,−2) from 1,998 to
  8,088 (203 boxes), chunk (2,−1) from 2,641 to 8,071 (181), chunk
  (1,−1) from 3,469 to 5,299 (61), chunk (3,−1) from 2,903 to 4,103
  (40), chunk (2,0) from 2,201 to 3,221 (34), chunk (1,−2) from 1,944
  to 2,874 (31), chunk (3,−2) from 2,261 to 2,471 (7).
- **In the browser, the town is a picture and the control is not.** Two
  servers of the same country — one with the town, one with
  `--no-town` — and the same camera
  (`?cam=42,23,5&look=42,24,-27`). The strong difference (channel
  delta > 60) is **157,088 pixels** in a 780×437 frame. The difference
  is a picture of a street and nothing else: the mesa, the sky and the
  ground around it are untouched. The pictures are in `docs/proofs/`.
  **The client's log panel is HTML**: hide `#panel` and `#log` with
  `document.getElementById('panel').style.display='none'` before a
  capture, or the picture is half log.
- **The client prints its frame time.** The panel line under the
  canvas reads `standing at x, y, z · 43.7 ms/frame (23 fps)`. The
  mesher runs on the browser's main thread, so that number is the one
  that says whether the world is drawable at a walking pace. In the
  capture harness (software rendering) the town costs about **18 ms a
  frame** over the same view without it — 43 against 24 — and on a
  real GPU the absolute number will be far better while the
  difference stays.
  - **The cost is in the draw, not the mesher.** The frame time is
    flat from the first second (60 ms while the chunks load, then 44
    ms steady), so it is not the meshing of the boxes.
  - **The town's 557 boxes become 15,496 quads** — about 28 a box,
    because every face is split into cells of no more than one block
    so the material repeats instead of stretching. That is the number
    that grows with the generator, and it is the one to watch.
    Everything the mesher draws, it draws: there is no occlusion
    pass, so the underside of a boardwalk is drawn too.
- **A capture must not change the world it measures.** A click on the
  canvas is an edit, and the browser takes the mouse to take the
  picture — so the capture was chewing holes in the world it was
  photographing (forty-seven spurious edits, found in
  `.world/edits.wed` around the town). The client now has **`?edit=0`**
  beside its other diagnostic switches, and **every capture URL carries
  it**. The forty-seven edits were taken back out; the backup is at
  `.world/edits.wed.captures-backup` and the file is back to the
  ninety-nine the earlier proof left.
- **The weathering is visible in the wire.** The general store's sign
  and the sheriff's sign are **gone**; the assay office's sign and the
  saloon's are not. Three roofs carry a patch of another material. The
  same seed gives the same town: the server was restarted and the
  weathering did not move.
- **A defect was caught by looking at a picture.** The first layout put
  the general store, the saloon and the stable on the **west** side of
  the street, which is the side the sun is not on: their shopfronts
  came out almost black. The town was moved to the east side and the
  shopfronts read. Nothing in the code was wrong; the picture was.
- **A second defect was caught by the wire.** The street is 28 blocks
  long and its box was in the chunk at its middle, so it was drawn
  only when *that* chunk was loaded. It now goes in every chunk it
  touches.
- **Two more defects were caught by the picture.** The sign band was
  the width of the whole front — a stripe, not a sign — and the window
  frames were the same pale board as the wall, so a window was a pale
  rectangle on a pale wall. The frames are dark timber now, and the
  sign is a board over the door.

### Unverified / not done

- **The generator that varies the town does not exist.** The town is
  placed by hand and that is deliberate, but it is half of D31's rule
  1 and the half the spec's failure condition is about.
- **Detail boxes cast no shadows and have no ambient occlusion.** They
  are not made of cells in a grid, so there are no corners to darken
  and nothing to cast. A building therefore does not shade the street
  beside it.
- **A face whose extent is not a whole number of blocks shows a cut of
  the tile** rather than a perfect repeat. The window frames are whole
  numbers of blocks on purpose; a quarter-block trim would show a
  quarter of the tile.
- **The town is placed, not found.** It is on the flat bench between
  two washes because that ground is flat; there is no rule yet that
  says where a town goes, and the site would move if the terrain
  generator changed.
- **The buildings do not collide.** The collision is a **height map**
  of the ground, so the player walks straight through a wall — and that
  is a whole-project gap, not a town one: the terrain's cliffs do not
  block a player either. **Kyle will hit this on his walk.**
- **Detail boxes cast no shadows**, so the porch roof shades nothing
  and a building does not shade the street beside it.
- **The interiors are dim**, because the sun does not reach them and
  there are no other lights yet.
- **The town's edits are not versioned and not shared.**
  each have their own file; there is no way to merge them.
- **The client's prediction still leads the server by ~0.3 s** (20–40
  inputs in flight) over plain HTTP on a software-rendered browser. That
  is the transport's latency, and it shrinks when the transport changes;
  it is *not* a divergence — the two agree at the same input.
- **WebTransport** — not started. **Horse, NPC, sky, headless CI
  playtest** — not started.

### Playtest status

**A human can walk down a frontier street.** Walk down it: the road is
pale dust between red ground, a plank boardwalk runs down each side
with a rail and steps down to the street, a porch roof leans out over
the walk from the false fronts, the shopfronts have framed windows and a
sign board over the door, the telegraph line runs down the kerb with the
wire between the poles, lamps stand on the kerb, the saloon has a bar
you can see through the window, and the church steeple and the windmill
are on the skyline.

**Kyle is walking it as this lands**, and his notes are the newest
task. The picture was judged by looking at it and measured against the
`--no-town` control, so the town is the difference and nothing else.

**He will walk through walls.** The collision is a height map of the
ground, so a building does not stop a player — that is a whole-project
gap and it is the first thing he will trip over.

### The ONE next task

> **Write the thing that varies the town.**

D31 settled the shape of this, so the next session does not re-decide
it. The town is hand-authored and it reads; what is missing is the
**generator** — the layout grammar and the structure templates that
turn *a* town into *towns*: the main street axis, the plots fronting
it, the boardwalks, the hitching posts, the telegraph line, and the
building types beyond the frontier street (the mine headframe, the ore
claims and the rail spur are Phase 1).

**Kyle's notes from his walk come first.** He said he would walk it and
give detailed notes on what he can see; anything he says is the newest
task, and the generator is what is left when the notes are done.

Two things the generator must respect, all learned here: the buildings
stand on **the ground that is actually there**; the **shopfronts face
the sun** (the sun is in the west, so the lit side of the street is
the east side); and the town is a **street of false fronts over
boardwalks**, not a row of boxes beside a strip of dirt.

The failure mode the spec names is *"if the town generator produces
noise rather than a town, Phase 0 has failed regardless of what else
works"*, so the generator has to produce **towns, not noise**. The
hand-authored town is the thing it has to match: it is the reference
picture, and the grammar's job is to place that street somewhere else
on different ground and have it read the same way.

Two things the generator must respect, both learned here: the buildings
stand on **the ground that is actually there** (each one on the surface
under its own middle), and the **shopfronts face the sun** — the sun is
in the west, so the lit side of the street is the east side.

**Do not** start the horse, the NPC, the sky, WebTransport, or the
headless CI playtest. One task.

### How to pick this up

1. `git checkout main && git pull` — `main` carries the server
   authority (#12), the diagnostic switches (#13), the art direction
   (#14), the server-owned edits with the collision and arch fixes
   (#15), the decisions order (#16), the handoff fix (#17), **the
   persistence work (#18)** and **the town (#19)**. **This file is
   current on `main`.**
2. `bash tools/build-client.sh`, then
   `cargo run -p western-server -- --serve --addr 0.0.0.0:8099`.
   The dev server re-reads client files per request, so a **client**
   rebuild needs no restart — but a rebuild of the **server** does, because
   a long-running process holds the code it was started with. A rebuilt
   server binary shows as `(deleted)` under `ps -eo pid,lstart,cmd`.
3. **The world file is `.world/edits.wed`, and it is not empty.** It
   holds the **99 edits from the proof**, so there is a pit at
   `x 10..13, z 10..13` and a notch at `5,31,7` in the country the
   town stands in. Move it aside or delete it for a clean world:
   `rm -rf .world`. `--world <path>` puts it elsewhere and
   `--no-world` turns persistence off entirely (that is the pre-D35
   behaviour, and it is the right one for a throwaway experiment).
4. **The town is planted by default.** `--no-town` takes it away and
   gives the country back; that is the control the proof pictures were
   taken against.
5. **Hash the served wasm against the file on disk** before trusting
   any capture. A stale served build looks exactly like a current one,
   and it has silently invalidated two before/after comparisons in this
   project already. A rebuild of the current commit on 2026-12-02
   hashed `2628b9c559faadb2729165d45971577979e8d7c6e031d752a1d3c843a95832ac`,
   and that is what the server was serving.
6. **A hidden tab's `requestAnimationFrame` does not run.** A second
   browser tab that is not the visible one gets no frames, so its
   client produces no inputs and its player does not move. Use a
   *separate browser session* per client, and `Target.activateTarget`
   on the tab you want visible.
7. **A player who reloads the page leaves a ghost.** The server keeps
   a player until it is restarted, so a second capture of the same view
   has a figure standing in it. Restart the server between captures.
8. The diagnostic switches, all in the URL: `?desync=3` (the server
   publishes a lie), `?reconcile=0` (the client ignores the server),
   `?others=0` (the client does not draw the other players),
   `?cam=x,y,z&look=x,y,z` (the camera anywhere), `?debug=1|2|3`,
   `?fog=0`.

### Settled since the last handoff

- **A chunk grows a second channel, and the first town is built by hand
  (D36).** The chunk wire format gains a list of detail boxes after the
  runs; the voxel payload is untouched. The mesher turns them into extra
  quads in the same mesh. A face is divided into cells of at most one
  block, so the material repeats once a block and a thin board shows a
  thin slice of the tile. The town is hand-authored and stands on the
  ground that is actually there; its shopfronts face the sun; its wear
  is geometry stamped from the world's seed with the terrain's own
  generator. Rejected, with reasons, in the spec: a voxel-bitmap
  template format (it cannot express the scale hierarchy), sub-voxel
  geometry *inside* the voxel grid (it would break the wire format and
  the mesher for no gain), weathering as a texture, and writing the
  generator first.
- **The world is a file, not a memory (D35).** The edits are written
  down as they are made and read back when the server starts; the
  ground is still generated; the log is a delta against the generator,
  so it survives a change to the terrain; a file from another world is
  refused rather than mixed in; and an edit that cannot be written down
  is not an edit. Rejected, with reasons, in the spec: saving whole
  chunks (they go stale when the generator changes), a database, and
  caching chunks on the client (the client owns nothing, D24).

### Still open

- **The sky** — the haze is done (**D28**); the sky *behind* the world is
  still a flat teal. A gradient, a sun, a horizon band: none blocked,
  none next.
- **The character** — the open question, and where Blender/MCP becomes
  necessary (**D21**). The renders proved a negative prompt cannot fix
  a square-headed minifig; this needs a three-way prototype.
- **Props** — the detail-box channel is where they live (**D31**), and
  the town brings the first ones: hitching posts, a water tower, a
  telegraph line. **Lantern, barrel and the rest are not built.**
- **WebGPU** — the second backend behind the `Renderer` trait (**D23**).
  Not a game milestone; a technical parity one.

### Blockers / waiting on

- **Nothing is blocked.**

---
## ⚠️ SUPERSEDED — 2026-12-02 (after PR #18 — the world is a file)

**Phase:** 0 — proof. **The world survives the server.** The server
writes its edits down as it makes them and reads them back when it
starts, so the hole a player digs is still a hole after the server
restarts and after the page is reloaded. The ground is still
**generated** — the country comes from the generator every time, and
only the *edits* are remembered. That is why the log is a **delta
against the generator** and not a copy of it (**D35**): when the
terrain generator changes, the edits stay true and a saved chunk would
not.
**Repo:** `github.com/klampatech/western` (public) · local `~/Development/western`
**Dev server:** `http://100.95.111.112:8099/` — the server serves the
**release** client by default (`--client-profile debug` for the slow
one). A debug wasm meshes a chunk seven times slower, and the mesher
runs on the browser's main thread, so the dev server used to freeze for
half a second after every edit.
**World file:** `.world/edits.wed` by default — see **"How to pick
this up"**, because the file on disk right now holds the **99 edits
from the proof**, and there is a pit in the country because of it.
**Canonical spec:** `docs/SPEC.md` (**D35** added; §7 and §8 updated)

### What landed (PR #18)

- **The edits are written down.** `crates/western-server/src/persist.rs`
  is new: an **append-only log** of edits — a four-byte magic, the
  world's seed, and one fixed 22-byte record per edit, appended and
  flushed to the disk as each edit is made. The world stays the
  server's business (`crates/western-server/src/world.rs`):
  `World::set_block` writes the edit down **before** it reports it as
  done, and the generator asks *"has this chunk been edited?"* before
  it generates, so the stored edits go back on top of the fresh ground.
- **A file from another world is refused, not mixed in.** The log
  records the world's seed; a file whose seed is not this world's stops
  the server with a message that says which worlds and what to do. A
  file that is not a world file at all is refused the same way, and is
  never overwritten. A write that did not finish leaves a torn record
  at the end of the file: the tail is skipped, and the server says how
  many bytes it skipped.
- **An edit that cannot be written down is not an edit.** The block
  goes back, the revision does not move on, and the client is told
  `the edit was not saved` with a 500 — a hole the server cannot
  remember is not a hole.
- **Persistence is on by default.** The dev server keeps its world in
  `.world/edits.wed` and prints the path and the number of edits when
  it starts. `--world <path>` moves it; `--no-world` turns it off, and
  that is the world this project had before D35.

### What was verified, and how

- **Native:** `cargo fmt --all --check` clean, `cargo clippy --workspace
  --all-targets -- -D warnings` clean, `cargo test --workspace` — **210
  pass, 0 fail** (199 before this change).
- **Over the wire, the hole survives a restart of the server.** The
  break was made through `/block/edit`; the world file grew from 8
  bytes to 30; the server was killed and started again, and it read the
  file back (`the world's edits are in .world/edits.wed — 1 edits`). The
  block at `5,31,7` was still air, and the revision was still 1.
- **The negative control is one switch away.** Two servers of the same
  country — one with a world file, one with `--no-world` — differed in
  **exactly one block** for that first break: the block that was dug.
  With 99 edits in the file they differ in **exactly 99 blocks**, every
  one of them air in the persisted world and solid in the forgotten one,
  and all of them inside the excavated region. The revisions agree:
  99 against 0.
- **In the browser, the hole is a picture and the control is not.** Two
  browser sessions, the same camera
  (`?cam=14.5,34.6,14.5&look=11.5,31,11.5`), one against the
  persisted server and one against the `--no-world` server. The strong
  difference (channel delta > 60) is **112,347 pixels**; the noise
  floor, from a baseline pair of the same view with nothing happening
  in between, is **166 pixels** — a ratio of 677. The difference is the
  excavation and nothing else: the mesa, the sky and the ground around
  it are untouched. The pictures are in `docs/proofs/`.
- **The page reloads and the hole is still there.** A full reload of
  the page — a new client, a new join, a new fetch of the chunk — and
  the excavation is in the picture.
- **A defect was caught by the test, not by reading the code.** The
  first version of the persistence test went **red**: `chunk_mut`
  generated a chunk without asking the log whether it had been edited,
  so a chunk that was about to be *changed* started from the wrong
  ground — and a break would have landed on a block that was not
  there. There is now one place that generates and applies, and the
  test is green.

### Unverified / not done

- **The world file is not versioned and not shared.** Two servers each
  have their own file; there is no way to merge them, and no history
  beyond the append-only log itself.
- **The log is read end to end at startup,** and a world with a million
  edits has a million records. Fine for a proof, not for a shipped game.
- **The client's prediction still leads the server by ~0.3 s** (20–40
  inputs in flight) over plain HTTP on a software-rendered browser. That
  is the transport's latency, and it shrinks when the transport changes;
  it is *not* a divergence — the two agree at the same input.
- **WebTransport** — not started. **Town, horse, NPC, headless CI
  playtest** — not started.

### Playtest status

**A human can dig a hole, reload the page, and the hole is still
there.** The other player's body and the other player's edits are
already there from the last milestone, and now the edits outlive the
server. The picture was judged by looking at it and measured: the
difference between the persisted world and the forgotten one is the
excavation and nothing else.

### The ONE next task

> **Hand-author the first town — the frontier street — and give a chunk
> a second channel of detail boxes.**

D31 settled the shape of this, so the next session does not re-decide
it. The art direction is **09, *strata canyon town***, the **irrigated
valley** is in the first slice, and the town is built by
**hand-authoring one town first** — the blueprints are **boxes at more
than one scale**, so a chunk grows a **second channel of detail boxes**
(position, size, material, rotation) that the mesher turns into extra
quads. **The detail-box channel and the block-edit channel are the same
wire-format change, so do them together** — the block-edit half is
done (D32), and the detail-box half is what is left. Wear is a
generation step, stamped per building from the same seeded RNG, and
the **frontier street** is the first town type: a street, its plots,
hitching posts, a water tower, a telegraph line.

The failure mode the spec names is *"if the town generator produces
noise rather than a town, Phase 0 has failed regardless of what else
works"*, so: **one town, by hand, looked at in the browser and fixed —
before anything that varies it is written.**

**Do not** start the horse, the NPC, the sky, WebTransport, or the
headless CI playtest. One task.

### How to pick this up

1. `git checkout main && git pull` — `main` carries the server
   authority (#12), the diagnostic switches (#13), the art direction
   (#14), the server-owned edits with the collision and arch fixes
   (#15), the decisions order (#16), the handoff fix (#17), and **the
   persistence work (#18)**. **This file is current on `main`.**
2. `bash tools/build-client.sh`, then
   `cargo run -p western-server -- --serve --addr 0.0.0.0:8099`.
   The dev server re-reads client files per request, so a **client**
   rebuild needs no restart — but a rebuild of the **server** does, because
   a long-running process holds the code it was started with. A rebuilt
   server binary shows as `(deleted)` under `ps -eo pid,lstart,cmd`.
3. **The world file is `.world/edits.wed`, and it is not empty.** It
   holds the **99 edits from the proof**, so there is a pit at
   `x 10..13, z 10..13` and a notch at `5,31,7` in the country you are
   about to build a town in. Move it aside or delete it for a clean
   world: `rm -rf .world`. `--world <path>` puts it elsewhere and
   `--no-world` turns persistence off entirely (that is the pre-D35
   behaviour, and it is the right one for a throwaway experiment).
4. **Hash the served wasm against the file on disk** before trusting
   any capture. A stale served build looks exactly like a current one,
   and it has silently invalidated two before/after comparisons in this
   project already. A rebuild of the current commit on 2026-12-02
   hashed `501497f783f543704c89f6e94784f0cf8e98f82af56787209f2a4b7d9bf6ef4e`,
   and that is what the server was serving.
5. **A hidden tab's `requestAnimationFrame` does not run.** A second
   browser tab that is not the visible one gets no frames, so its
   client produces no inputs and its player does not move. Use a
   *separate browser session* per client, and `Target.activateTarget`
   on the tab you want visible.
6. The diagnostic switches, all in the URL: `?desync=3` (the server
   publishes a lie), `?reconcile=0` (the client ignores the server),
   `?others=0` (the client does not draw the other players),
   `?cam=x,y,z&look=x,y,z` (the camera anywhere), `?debug=1|2|3`,
   `?fog=0`.

### Settled since the last handoff

- **The world is a file, not a memory (D35).** The edits are written
  down as they are made and read back when the server starts; the
  ground is still generated; the log is a delta against the generator,
  so it survives a change to the terrain; a file from another world is
  refused rather than mixed in; and an edit that cannot be written down
  is not an edit. Rejected, with reasons, in the spec: saving whole
  chunks (they go stale when the generator changes), a database, and
  caching chunks on the client (the client owns nothing, D24).

### Still open

- **The sky** — the haze is done (**D28**); the sky *behind* the world is
  still a flat teal. A gradient, a sun, a horizon band: none blocked,
  none next.
- **The character** — the open question, and where Blender/MCP becomes
  necessary (**D21**). The renders proved a negative prompt cannot fix
  a square-headed minifig; this needs a three-way prototype.
- **Props** — proposed as box models, not built. **D31** puts them in
  the detail-box channel, so they come with the town.
- **WebGPU** — the second backend behind the `Renderer` trait (**D23**).
  Not a game milestone; a technical parity one.

### Blockers / waiting on

- **Nothing is blocked.**

---
## ⚠️ SUPERSEDED — 2026-12-02 (after PRs #12–#16 — all merged)

**Phase:** 0 — proof. **The server owns the player and the edits now,
and the client reconciles against it.** The spec's "the client holds no
authoritative state" architecture check is **ticked, honestly**, and a
second browser sees the first player's body **and the first player's
edits** — with the same collision, because the ground lives in one
place that both use. The ground is a **stack of solid runs** per column,
not one solid column: air is air, so an arch is an arch.
**Repo:** `github.com/klampatech/western` (public) · local `~/Development/western`
**Dev server:** `http://100.95.111.112:8099/` — the server serves the
**release** client by default (`--client-profile debug` for the slow
one). A debug wasm meshes a chunk seven times slower, and the mesher
runs on the browser's main thread, so the dev server used to freeze for
half a second after every edit.
**Canonical spec:** `docs/SPEC.md` (**D30–D34** added; §7 and §8 updated)

### Verified on 2026-12-02, after the last merge

- **199 tests pass** on `main` at `42c66c3`, `cargo fmt --all --check`
  clean, `cargo clippy --workspace --all-targets -D warnings` clean,
  and all three CI jobs green on the push.
- **The arch works on the fresh build.** A floating block was placed at
  `8,34,10` by one client; another client walked from `8,31,12` to
  `8,26,1` — straight through the block's column, in the browser and
  through the server's own wire protocol. The block is at y=34; the
  player walked at y=26. Air under a floating block is air.
- **The dev server was restarted** on the current build, because the one
  that was running had been serving a build from before the collision
  fix.

### Merged, in stack order (2026-12-02)

| PR | What it landed | Merge commit |
|---|---|---|
| #12 | The server owns the player, and the client reconciles against it | `e428af7` |
| #13 | The diagnostic switches are a family, and they are tested | `fb0487c` |
| #14 | The art direction is chosen, and the town has a shape (D31) | `be5466e` |
| #15 | The server owns the edits, and the ground follows them (D32–D34) | `f874b2d` |
| #16 | The decisions log reads newest-first again | `42c66c3` |

Kyle approved all five by tapping Approve (empty-body reviews, authored
by the app) and the agent merged them in stack order, each merged tree
verified byte-identical to the tree that was approved.

### What landed (PR #12 — **merged** into `main` as `e428af7`)

- **The server owns the player.** `crates/western-server/src/player.rs`
  is new: a `PlayerSession` per client, owning a `western-sim` player,
  its ground, and its input queue. The server advances each player on
  its own **60 Hz clock, one input per tick**, and publishes an
  authoritative state: feet, velocity, grounded, and **the number of
  the last input it consumed**.
- **The client predicts and reconciles.**
  `crates/western-client/src/reconcile.rs` is new: the client keeps the
  record of what it sent and **where its own prediction put the player
  after each input**. When the server answers, the client compares the
  server's answer with **its own answer for that same input**, rewinds
  to the server's answer, replays the inputs the server has not seen,
  and eases the camera over the difference (a correction over two
  blocks snaps instead — that is not lag, it is a different world).
- **The transport is HTTP, over the dev server that already exists.**
  `POST /player/join`, `POST /player/input?id=`, `GET /player/roster?id=`.
  The input wire format is `WPI1` + a run of 17-byte inputs; the state
  is `WPS1`. **D29's decision stands: WebTransport is the shipped
  build's transport, not this milestone's.**
- **A second client sees the first one's player**, drawn as a box
  (`crates/western-client/src/figure.rs`) at the server's authoritative
  position.

### What was verified, and how

- **Native:** `cargo fmt --all`, `cargo test --workspace` (**176 pass,
  0 fail**), `cargo clippy --workspace --all-targets -- -D warnings`
  clean.
- **The served bytes are the built bytes.** The wasm served by the dev
  server and the wasm on disk hashed identically
  (`9a25fab2020800a846f656369f3c2930c739bf3ad77a676dbb3274ffce61e291`).
- **The browser, by driving the real page.** The client produces
  **60.4 inputs/second** and the server consumes **59.8/second**; the
  client's own answer for an input and the server's answer **for the
  same input** agree to **0.000 blocks** through thirty seconds of
  walking, and the page shows both numbers.
- **Negative control — the server lies.** `?desync=3` shifts the
  *published* position three blocks and not the simulation. With the
  correction on, the client **follows the lie** (4.500 where the truth
  is 1.500). With `?desync=3&reconcile=0`, the same server publishing
  the same lie leaves the client **3.000 blocks apart** and the panel
  says `ignored`. One switch between the two runs, and that switch is
  the reconciliation.
- **Negative control — the other player is really drawn.** Two browser
  sessions; with the other players switched off (`?others=0`), **571
  pixels of one frame change** (max channel delta 388) and every one is
  in the other player's box, 28×21 pixels at the middle of the picture.
- **Three defects were found by looking, not by reading**, and all three
  are permanent tests now: the client's record of its own answers was
  not updated when a correction replayed the inputs (the reported error
  stuck at a constant 1.087 and never came down); a request that failed
  on the way out **dropped its inputs** (156 inputs in flight against a
  server consuming 60/second — the two simulations came permanently
  apart); and the server took the same input twice.

### Unverified / not done

- **Block editing does not exist yet**, so the *"and the same edits"*
  half of the architecture check is still ahead of the code.
- **The client's prediction leads the server by ~0.3 s** (20–40 inputs
  in flight) over plain HTTP on a software-rendered browser. That is the
  transport's latency, and it shrinks when the transport changes; it is
  *not* a divergence — the two agree at the same input.
- **The start-up transient**: the server generates the ground under a
  joining player, which holds up its tick for about a second, so the
  client starts ~1 s ahead and the first correction is a real one
  (~0.14 blocks measured). It settles.
- **WebTransport** — not started. **Persistence across a reload** — not
  started. **Town, horse, NPC, headless CI playtest** — not started.

### Playtest status

**A human can open two browser tabs and watch one player move in the
other.** The player is a body, the world is bigger than one chunk, and
the *server* owns the body — the client predicts and is corrected. That
is three of the Phase 0 boxes and both architecture checks, with the
"same edits" half of one still to do.

The picture was judged by looking at it and measured: the other player's
body is 571 pixels of one frame, and the ground behind it is untouched.

### The ONE next task

> **Reload the page — and the world is still there.**

The next unticked box in the Phase 0 playtest list, and the one the
town depends on. Right now the server *generates* the terrain on demand
and keeps it in memory, so an edit survives as long as the server runs
and the chunk stays cached — but not a restart, and not a chunk the
server has not made yet. **Persistence** is the last thing between this
build and a world that is *the same world* for everybody.

Scope: the server keeps the edited chunks somewhere durable (a file per
world, or one file of edits), the generator asks "has this chunk been
edited?" before it generates, and the page reload shows the same hole
where you left it. The proof: break a block, reload, and the hole is
still there — in the server's copy, and in a second client's copy.

**Do not** start the town, the detail boxes, the sky, the horse, the
NPC, or WebTransport. One task.

**What D31 settled for the road after this one** (so the next session does
not re-decide it): the art direction is **09, *strata canyon town***, the
**irrigated valley** is in the first slice, and the town is built by
**hand-authoring one town first** — the blueprints are **boxes at more than
one scale**, so a chunk grows a **second channel of detail boxes**, wear is
stamped by the generator, and the **frontier street** is the first town
type. The detail-box channel and the block-edit channel are the same wire
format change, so do them together.

### How to pick this up

1. `git checkout main && git pull` — `main` carries the server
   authority (#12), the diagnostic switches (#13), the art direction
   (#14), the server-owned edits with the collision and arch fixes
   (#15), and the spec's decision order (#16). **This file is current on
   `main`.**
2. `bash tools/build-client.sh`, then
   `cargo run -p western-server -- --serve --addr 0.0.0.0:8099`.
   The dev server re-reads client files per request and caches the
   world, so a client rebuild needs no restart. **On 2026-12-02 the
   server was left running on `0.0.0.0:8099`, built from `main`** — if
   it is gone, start it again.
3. **Hash the served wasm against the file on disk** before trusting
   any capture. A stale served build looks exactly like a current one,
   and it has silently invalidated two before/after comparisons in this
   project already. **Check the server binary too:** a long-running
   process holds the code it was started with, so a rebuild does *not*
   change what it serves — only a restart does. On 2026-12-02 the
   server was found serving a build from before the collision fix, with
   the binary deleted out from under it.
4. **A hidden tab's `requestAnimationFrame` does not run.** A second
   browser tab that is not the visible one gets no frames, so its
   client produces no inputs and its player does not move. Use a
   *separate browser session* per client, and `Target.activateTarget`
   on the tab you want visible.
5. The diagnostic switches, all in the URL: `?desync=3` (the server
   publishes a lie), `?reconcile=0` (the client ignores the server),
   `?others=0` (the client does not draw the other players),
   `?cam=x,y,z&look=x,y,z` (the camera anywhere), `?debug=1|2|3`.

### Settled since the last handoff

- **The art direction — CHOSEN (D31).** Kyle picked **09, *strata canyon
  town*** on 2026-12-02, with the five-rule rulebook as the contract. The
  Phase 0 art-direction box is ticked. The renders are saved and tracked in
  git: `concept-art/concepts/*.png` are the nine at 1280×720,
  `concept-art/_shortlist.png` is a Discord-sized three-up (1156×1280),
  `concept-art/_contact-sheet-chat.png` is all nine, and
  `docs/ART-DIRECTION.md` is the write-up. *Show Kyle the sheets rather
  than describing them:* on 2026-12-02 he asked where the images were,
  because they had been generated, committed, and then left sitting on his
  disk without ever being posted.

### Still open

- **The sky** — the haze is done (**D28**); the sky *behind* the world is
  still a flat teal. A gradient, a sun, a horizon band: none blocked,
  none next.
- **The character** — the open question, and where Blender/MCP becomes
  necessary (**D21**). The renders proved a negative prompt cannot fix
  a square-headed minifig; this needs a three-way prototype.
- **Props** — proposed as box models, not built.
- **WebGPU** — the second backend behind the `Renderer` trait (**D23**).
  Not a game milestone; a technical parity one.

### Blockers / waiting on

- **PRs #12, #13, #14 and #15 are merged** — the server authority
  (**D30**), the diagnostic switches, the art direction (**D31**), and
  the server-owned edits with the collision and arch fixes (**D32–D34**).
- **Nothing is blocked.** Kyle approved all four; the art direction was
  the last thing waiting on him, and it is settled.

---

## ⚠️ SUPERSEDED — 2026-12-01 (after PRs #7, #8, #9 — all merged)

**Phase:** 0 — proof. **A human can now walk in the world: the country
streams to the horizon, the player has a body, and the far edge of the
world dissolves into the sky.**
**Repo:** `github.com/klampatech/western` (public) · local `~/Development/western`
**Canonical spec:** `docs/SPEC.md` (**D23–D29** added)

### Merged on 2026-12-01

| PR | What | Merge commit |
|---|---|---|
| #7 | The world streams — more than one chunk, and no seam | `656044f` |
| #8 | The player has a body, and the camera is its eyes | `3482e05` |
| #9 | The far country washes toward the sky | `da9e14c` |
| #10 | The handoff, and D29 (the transport decision) | `ba58687` |

Kyle approved all three by tapping Approve (empty-body reviews, authored
by the app) and the agent merged them in stack order, each merged tree
verified byte-identical to the tree that was approved.
**Code written:** five crates, **121 passing tests**, `cargo fmt` and
`clippy -D warnings` clean, the client builds to wasm, and **a browser
window shows the mesa country with the camera in it — the country
keeps going to the horizon in every direction, a player walks on it,
and the far edge of the world dissolves into the sky.**

### What exists now

- `crates/western-client` — the browser client. A **greedy mesher** with
  ambient occlusion and per-corner cast shadows, a **WebGL2 renderer**
  behind the `Renderer` trait, a **camera** (mouse look), a **player**
  that walks on the terrain (**D27**), and a `ClientWorld` that builds
  from what the server sent. The **haze** lives in the renderer
  (**D28**).
- `crates/western-server` — the dev server (`--serve`). It generates the
  terrain with the real generator, encodes it with the real wire format,
  and serves the wasm, the glue, the atlas, the block table, the chunk and
  an HTML shell.
- `crates/western-core` — the atlas manifest and the wire format, declared
  once so the writer and the reader cannot drift.
- `assets/web/index.html` — the page.
- `tools/build-client.sh` — builds the client **and** the wasm-bindgen glue
  (a client that builds but has no glue cannot start).

### How to run it

```bash
cd ~/Development/western
bash tools/build-client.sh          # builds the wasm and the glue
cargo run -p western-server -- --serve --addr 0.0.0.0:8099
# then open http://127.0.0.1:8099/
```

**The dev server reads the client's files per request**, so a rebuilt
client is served the moment it is rebuilt — reload the page and you get
the new build. It used to read them at startup, which meant a rebuild
was invisible until the server was restarted, and a stale build looks
exactly like a current one.

`?debug=1|2|3` shows the atlas, the light and the texture coordinates.
`?cam=x,y,z&look=x,y,z` puts the camera anywhere.

### The player has a body (D27)

- The player is a **Rapier capsule in `western-sim`** — the crate that
  builds to both native and wasm, so the client's prediction and the
  server's simulation are the same code. The camera is the player's
  eyes; the camera no longer flies.
- Every chunk that arrives brings its **ground** with it (one fixed
  collider per column); every chunk that goes takes its ground away.
- The walk is responsive because the **horizontal velocity is set
  outright** and the vertical is left to gravity.
- Measured in the browser: **walks at 3.4 blocks a second, sprints at
  4.7**, jumps, lands, and **stops dead at the foot of a step** — it
  cannot walk through rock. Negative control: with the wall's
  colliders removed, the test reports *the player walked through the
  wall to x=18.3*.
- The physics runs at a **fixed step**, so the speed does not depend on
  the frame rate.

### What does not exist

**No town, no block editing, no persistence, no netcode, no character.**
The camera flies through rock. There is no second player.
The world **stops in a hard line** at the edge of the loaded chunks —
there is no fog yet, so the horizon is a cut rather than a distance
(the fog model is the open question the streamed world just forced).

### The streamed world (D26)

- The server generates **any chunk on demand** and caches it:
  `/chunk.bin?x=3&z=-2`.
- The client keeps a **square of chunks around the camera** (5×5 wanted,
  one ring more kept so the world does not appear and disappear at every
  border) and **drops the ones left behind**. The rules live in plain
  Rust (`crates/western-client/src/stream.rs`) — testable without a
  browser and without a server.
- A chunk's **mesh is built from the whole world**, so the ambient
  occlusion and the cast shadow cross the seam. A chunk is **re-meshed at
  most once** after it first arrives, when the last of its eight
  neighbours turns up.
- Each chunk has **its own GPU buffers**, so a chunk arriving costs that
  one chunk, not the whole world's geometry.
- Measured in the browser: **34 chunks live at once**, **51 fps** at
  780×437 under *software* rendering; chunks arrive ahead of the camera
  and are dropped behind it.

**Proof that the seam is real** (the discipline: break it on purpose and
look): meshing each chunk in isolation put a visible line of wrong light
along every chunk border — 7,894 pixels of difference in one frame. The
same frame without the fault was solid. The probe is gone; a regression
test (`the_mesh_of_a_chunk_reaches_into_its_neighbour`) guards it.

### Playtest status

**A human can open a browser tab and fly around a world that is bigger
than one chunk.** That is the first thing a human can run, and it is two
Phase 0 boxes honestly ticked. It is not a game yet: nothing can be
changed, nothing persists, there is no town, and the camera has no body.

The picture was judged by looking at it, and measured: the sky reads
exactly the palette's `#6fa8a7`, the shade pulls toward the palette's
violet `#4a3357`, and the sunlit rock is within 58 RGB units of the
canyon red `#b5502b`.

### The ONE next task

> **The server owns the player — and the client reconciles against it.**

Right now the player is a prediction with nothing to reconcile against:
the client simulates it, the server has never heard of it, and the
spec's "the client holds no authoritative state" check is **unticked**
because ticking it on a technicality would be a lie. Everything else in
the multiplayer path is downstream of this, and it is the last thing
standing between "a world you can walk in" and "a world other people
can be in".

Scope: the server runs the same `western-sim` player the client runs
(same crate, same code — the reason Rapier was chosen); the server
publishes the authoritative position; the client predicts and corrects.

**The transport question is decided — D29.** The stack says WebTransport
and the stack stands, but WebTransport needs a **secure context** and
the dev server is plain HTTP over Tailscale. So the authority model is
proved over HTTP first, and the transport swaps to WebTransport when
the game is served over TLS. The swap touches the transport and not the
model: the messages, the ownership and the reconciliation are the same
either way. Do not re-open this.

**What "the server owns the player" means here, concretely:**
- The server runs the **same `western-sim` player** the client runs —
  the same crate, compiled native and wasm. The client's copy is a
  prediction with nothing to reconcile against, and that is the gap.
- The client sends what it wants to do; the server answers with where
  the player actually is; the client **reconciles toward the server's
  answer** instead of trusting its own guess.
- The client keeps predicting locally (the input must feel instant) —
  the server's answer corrects the prediction, it does not replace it.
- Done means the spec's **"the client holds no authoritative state"**
  check can be ticked honestly, and a second client sees the same
  player.

### How to pick this up

1. `git checkout main && git pull` — `main` carries the streamed
   world, the player body, the haze, and this handoff (the merged-PR
   table below names the commits; `git log --oneline -5` shows the
   tip). This file is current on `main`.
2. `bash tools/build-client.sh`, then
   `cargo run -p western-server -- --serve --addr 0.0.0.0:8099`.
   The dev server re-reads client files per request and caches the
   world, so a client rebuild needs no restart.
3. **Hash the served wasm against the file on disk** before trusting
   any capture. A stale served build looks exactly like a current one,
   and it has silently invalidated two before/after comparisons in this
   project already.
4. The world's edge is 48 blocks from the camera at the spawn; the
   haze covers it and is derived from the streaming radius. If the
   radius changes, the haze follows it and a test says so.

### Still open

- **The sky** — the haze is done (**D28**); the sky *behind* the world is
  still a flat teal. A gradient, a sun, a horizon band: none blocked,
  none next.
- **The art direction** — the direction has to be chosen from the
  concept art before content production, because the direction changes
  the asset pipeline and the pipeline is expensive to build twice.
  **Waiting on Kyle.** Recommendation on the table: *strata canyon town*.
- **The character** — the open question, and where Blender/MCP becomes
  necessary (**D21**). The renders proved a negative prompt cannot fix
  a square-headed minifig; this needs a three-way prototype.
- **Props** — proposed as box models, not built.
- **WebGPU** — the second backend behind the `Renderer` trait (**D23**).
  Not a game milestone; a technical parity one.

### Blockers / waiting on

- **Kyle: choose the art direction** (one decision, unblocks the asset
  pipeline's shape). Recommendation on the table: *strata canyon town*.
  Not chased.
- Nothing else is blocked.

---

## ⚠️ SUPERSEDED — 2026-12-01 (spec v1.1)

**Phase:** 0 — proof (scoped, **scaffolded, no system built yet**)
**Repo:** `github.com/klampatech/western` (public) · local `~/Development/western`
**Canonical spec:** `docs/SPEC.md` (v1.1 — all six open questions answered)
**Code written:** **the workspace, its first tested systems, and a terrain
generator that renders.** Five crates, 53 passing tests, `cargo fmt`/
`clippy -D warnings` clean, wasm client builds, and a 44×44-column region of
mesa country rendered to a PNG.

### What exists

- `docs/SPEC.md` — the canonical specification (game-first shape, Layer 1 /
  Layer 2 split, scope ceiling, stack, architecture, 6 phases, risks,
  resolved questions, **15 decisions**).
- `SPEC.md` — root stub pointing at `docs/SPEC.md`.
- `README.md`, `HANDOFF.md`, `.gitignore`, `rust-toolchain.toml`, `LICENSE`.
- `.github/workflows/ci.yml` — `workflow-lint`, `spec-canonical`, and a
  `build` job that auto-activates when the Cargo workspace lands.
- `tools/sync-spec-to-vault.sh` — regenerates the vault mirror from the spec.
- `Cargo.toml` — the workspace root. Five crates under `crates/`:
  `western-core` (the registry seam), `western-world` (chunks + heightmaps),
  `western-sim` (tick clock + Rapier physics), `western-server` (session +
  clients), `western-client` (renderer trait; builds to wasm32).
- `tools/asset-gen/` — the asset generator. **Textures are generated, not
  painted**: the art-direction rules are measured build failures.
- `assets/textures/atlas.png` + `atlas.json` — 21 materials in 4 variants
  each, 32×32 tiles in a 512×512 grid, committed output of the generator.
  Deterministic; CI regenerates and diffs. 252 art-direction checks pass.
- `assets/preview/terrain.png` — **the terrain, rendered. Open this and look
  at it.** Flat-topped mesas with erosion benches, a butte, a bone cap
  rock, tilted strata, green only in drainage. Produced by
  `cargo run -p asset-gen -- render-terrain`.
- `assets/preview/atlas.html` — **the review sheet. Open this and look at
  it.** It is the artefact every art decision gets judged against.
- `docs/ASSET-PIPELINE.md` — the pipeline decision and its reasoning.
- `concept-art/` — nine art-direction exploration renders (1280x720), a
  contact sheet, a material proof, the verbatim prompts, the measured
  palette report, and the reproducible generation + measurement scripts.
- `docs/ART-DIRECTION.md` — the art-direction analysis, **the rulebook**
  (five texture rules) and **three world rules** (W1–W3) that building the
  terrain taught. Recommended direction: *strata canyon town*. The concept
  renders are **exploration, not production assets**.

### What does not exist

**No town, no client window, no netcode, no character.** The crates are
tested and there is now a terrain generator with an atlas behind it, but
that is still not a game: there is nothing to walk into, nothing to see from
inside, and nothing to do. The renderer is a *preview* rasteriser, not the
game's GPU renderer.

### Playtest status

**Still nothing is playable.** There is a build, there is now a *picture*
of a world, and Kyle has approved that picture — but there is no world a
human can walk into, no client that opens, and no town. The terrain
preview is evidence about the *art*, not evidence that the *game* works.
The first milestone to produce something a human can run is the browser
client, which is now the one next task. Until one of the Phase 0 playtest
boxes in `docs/SPEC.md § 8` is ticked by a human who ran the thing, this
project has produced no evidence that it works.

One box *can* be ticked honestly already, because it is a fact rather than a
feeling: **the toolchain works.** Rust 1.95.0, five crates, 21 tests green,
`clippy -D warnings` clean, the client builds to `wasm32-unknown-unknown`,
and **Rapier builds to wasm too** — so the client's prediction layer can run
the server's own physics instead of an approximation. That is the one load-
bearing technical unknown from the spec, and it is closed.

### The ONE next task

> **Get the world into a browser — the first thing a human can run.**

The terrain exists, the textures exist, the art direction is approved, and
there is still **no window**. Everything after this point — the town, the
NPC, the horse, block editing, playtest — needs a client to happen in. So
the next milestone is the client.

Scope for the next PR:
- A **greedy mesher with ambient occlusion**, on the client, over the chunk
  the server sends (`western-client`). The mesher is the first thing that
  turns voxels into geometry, and it is where the "not Minecraft" promise is
  either kept or lost.
- A **WebGPU renderer** behind the `Renderer` trait that has been sitting
  there since the scaffold. The trait exists; this is its first real
  backend.
- A **dev server** that serves the wasm, the atlas and an HTML shell, and
  streams the chunk to the client.
- A **camera you can move** — WASD and mouse look — so the render can be
  judged *in motion* rather than in a still. The static preview cannot
  show whether the world reads well to walk through, and walking is the
  whole game.

Success is: a browser window showing the mesa country from PR #5, with the
camera in it. Not a game yet — a world you can look around in, which is the
first thing a human can run.

Two rules for it:
- **The client never generates terrain.** It receives chunks. That is the
  server-authoritative split, and it is the thing that makes a second
  client work later.
- **One honest sun.** The preview rasteriser's three face shades and its
  cast shadows are the reference. The GPU renderer must not quietly add
  ambient fill to make it prettier — that is exactly the rule the
  art-direction workbook exists to hold.
  test, because that is how it will be iterated on.

**One thing it will need:** a way to *see* the terrain. The asset pipeline
already proved the pattern — generate headlessly, render to a PNG, open it,
look at it. A small voxel rasteriser serves both the terrain preview and
the prop previews the asset pipeline still owes, so build that once.

### Still open on the asset side

- **Props.** Proposed as box models (data, not meshes) but **not built**.
  A lantern, a barrel, a water trough, a wagon wheel.
- **The character.** The open question. It needs a three-way prototype
  render — voxelised minifig, non-voxel rigged figure, stylised low-poly —
  before it can be decided by anything other than argument. It is also the
  only thing that might make Blender necessary.

### Blockers / waiting on

- **Kyle: approve PR #1** (spec v1.1).
- **Kyle: confirm the art direction.** Grover's recommendation is *strata
  canyon town* and the deliverable that matters is the five-rule rulebook.
  D15 makes this a Phase 0 deliverable; it gates the asset pipeline, not the
  engine. If the recommendation stands, it becomes D16 as written.
- **Kyle: the player-character treatment** (minifig / non-voxel rigged /
  stylised low-poly). The concept renders show a voxelised human reads as a
  minifig regardless of the prompt, so this needs a three-way prototype
  render, not an argument.
- Nothing else. Everything else in the spec is decided and recorded.

### Open PRs

- **PR #1** — the canonical spec (v1.1). Base `main`.
- **PR #2** — the art-direction concept set and rulebook. Base
  `docs/initial-spec`, stacked on PR #1.
- **PR #3** — the Rust workspace scaffold. Base `docs/initial-spec`,
  stacked on PR #1.

All three are authored by the GitHub App, all green, and **none of them is
merged.** Kyle merges.

## Template

New entries go directly below this line, newest first.

```markdown
### YYYY-MM-DD — short title

- What landed (be specific: PR numbers, files, what actually works).
- What was verified and how (playtest, screenshot, CI — not "compiles").
- What is in progress / broken / unverified (say so plainly).
- Spec drift: what changed in docs/SPEC.md, or "none".
- Next task: ONE task, not a list.
```

---

## Log

### 2026-12-01 — The browser client (PR #6)

- **The first thing a human can run.** Rust → wasm, served by the Rust
  server; a browser window showing the mesa country with the camera in it,
  walking with WASD and looking with the mouse. Verified by driving the
  real page in a real browser and looking at the frames — and by
  measuring the colours.
- **The client owns nothing** (**D24**): it fetches the manifest, the
  block table, one chunk and the atlas pixels. The chunk is 4,727 bytes
  on the wire and meshes to 2,684 faces. This is the server-authoritative
  split arriving early, so single-player and multiplayer stay the same
  code.
- **WebGL2 first, WebGPU next** (**D23**): the verification browser has no
  WebGPU adapter, so a WebGPU client could not be proved before handover.
- **The lighting matches the approved palette** (**D25**): the mesher owns
  the light, the renderer owns the palette, the sky measures exactly
  `#6fa8a7`, the shade is the palette's violet `#4a3357`.
- **Four bugs that only a picture could catch** — each is now a test: the
  atlas was flipped twice and sampled the empty half of the grid; the
  quads were wound the wrong way and the GPU drew the inside of the world;
  the shadow ray started inside the block and made a checkerboard of false
  shadows; the shadow was cast per face, so a terrace step's shadow edge
  snapped on and off.
- **Not yet:** collision, block editing, persistence, more than one chunk,
  the town, the netcode, the character.
- Spec drift: **D23, D24, D25** added; §5's rendering row corrected; §7's
  verified facts extended; §8's playtest list honestly half-ticked; §10
  gained the sky/fog question.
- Next task: **the client fetches the chunks around the camera.**

### 2026-12-01 — Spec v1.1: the six questions answered, Phase 0 re-scoped

- Kyle answered all six open questions in `#western-game`. Recorded as
  **D12–D15**; §10 became a resolved-questions table.
- **Physics is Rapier**; `specialists-web` is out of scope as a source
  (Kyle: *"I wouldn't even look at specialists-web honestly"*). §5 and §6
  updated; the reuse table loses a row and gains a scoping note.
- **Architecture is Minecraft-style client/server from the first commit** —
  no separate offline build; single-player is a server session with one
  client. Multiplayer *features* are later; the *architecture* is now. This
  was a reframe of §7, so the consequences were traced: §8's acceptance list
  split into *single-player experience* (the target) and *architecture
  checks* (must hold, not the target).
- **Phase 0 slice confirmed** — one butte, one town, one NPC, one horse,
  block editing, a single-player session, chosen small so it scales. The rule
  for the slice is now explicit: every system in it must be one later phases
  *extend*, not replace.
- **Art direction is settled by concept art** (Grover) as a Phase 0
  deliverable, living in `concept-art/` with the write-up in
  `docs/ART-DIRECTION.md`.
- **Playtest status: nothing playable — no code has been written.**
- Next task: scaffold the Rust workspace and get it building.

### 2026-12-01 — Repo created, spec v1 written

- Created `~/Development/western`, `git init -b main`, public repo
  `klampatech/western`. Local dir, GitHub remote, and `docs/SPEC.md` all
  agree; root `SPEC.md` is a stub pointer.
- **Spec v1 written in the game-first shape** per Kyle's 2026-12-01 decision
  (one great western game, not a reusable engine; Layer 1 generic core /
  Layer 2 western, with the split doubling as the scope ceiling).
- Prior analysis recovered from the 2026-11-28 session and folded in: prior
  art with numbers (Far Worlds, Rezcraft, Veloren), the thin-core
  architecture, the difficulty ranking, and the effort shape (6–8 weeks proof
  / 9–15 months shippable sandbox / years for "everything").
- **Reuse audit performed** against `world-factory` (Rust world-gen, Voronoi +
  erosion + 37 biomes; history sim), `specialists-browser` (WASM + Rust server
  + multiplayer in prod; IndexedDB part store), `specialists-web` (Babylon 9.20
  + Havok 1.3.14 + ggrs + WebTransport + Rust-Rapier), and `minecraft-clone`
  (a July JS/Three.js prototype — reference only). Every reuse claim in the
  spec is marked **candidate** with its confidence; none is promised.
- 11 decisions recorded (D1–D11), 6 open questions with recommendations, 6
  phases with playtest acceptance criteria, 10 risks with mitigations.
- **Playtest status: nothing playable — no code has been written.**
- Next task: get the six §10 answers and freeze spec v1.

---

## Conventions

- **New entries on top**, dated `YYYY-MM-DD`. Old entries stay unless they
  are actively wrong.
- **4–5 bullets max** per entry. If an entry needs more, the work was not
  broken down small enough.
- **Say what was verified, and how.** "Compiles" is not "works". Name the
  playtest, the screenshot, or the CI run.
- **Name the unverified explicitly.** A commit that exists looks finished; the
  difference between "written" and "verified" is the whole difference between
  a productive next session and a second round of the same debugging.
- **One next task, not a list.** A list of equal-priority tasks is a list
  where the next session picks the easiest one.
- **Keep one live-state block.** If a later change invalidates this one, put
  the new state in a new block at the top and mark the old one
  **SUPERSEDED** rather than deleting it.
- **The spec is canonical.** `docs/SPEC.md` wins over this file, over the
  vault, and over anything said in chat. If they disagree, the spec is right
  and the others are stale.
- **Every PR updates `docs/SPEC.md`.** Check the per-PR checklist before
  opening the PR.
