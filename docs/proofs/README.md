# The proofs

Pictures that are evidence, not decoration. Each one is the **same
camera** in every arm, so the difference between two of them is the
thing under test and nothing else.

## The second pass — the town with a street on it

D37 rebuilt the town against the concept art: boardwalks down both
sides, parapets over the shopfronts, sign boards over the doors, framed
windows, porch roofs, lamps on the kerb, a hollow saloon with a bar in
it, and a church and a windmill on the skyline.

### `town-pass2-street.png` — looking north up the street

The camera stands at the south end, at (42, 23, 5), and looks north up
the street. The boardwalks run down both sides with their rails and
their posts; the telegraph poles and their wires cross the sky; the
windmill is on the skyline in the distance.

### `town-pass2-control-no-town.png` — the same view, with the town taken away

The negative control: the same country, the same camera, served by a
server started with `--no-town`.

### `town-pass2-shopfront.png` — a shopfront across the street

The general store's false front: the pale boards, the dark window
frames, the sign board over the door, the porch roof over the walk and
the lamp on the kerb.

### `town-pass2-saloon-window.png` — the saloon's inside, through the glass

The bar, the back bar of bottles on their shelves, the table and the
stair, seen through the window of a building whose walls are panels
and whose middle is empty.

### `town-pass2-diff.png` — the difference between the two

Every pixel where the two differ, in white, over the dimmed picture.
The white is the town.

### The second pass's numbers

- **557 detail boxes** across the town's chunks, where the `--no-town`
  control has **none**.
- Each chunk grows by exactly **thirty bytes a box**: chunk (2,−2)
  from 1,998 to 8,088 (203 boxes), chunk (2,−1) from 2,641 to 8,071
  (181), chunk (1,−1) from 3,469 to 5,299 (61), chunk (3,−1) from 2,903
  to 4,103 (40), chunk (2,0) from 2,201 to 3,221 (34), chunk (1,−2) from
  1,944 to 2,874 (31), chunk (3,−2) from 2,261 to 2,471 (7).
- **157,088 pixels** of strong difference (channel delta > 60) in a
  780×437 frame, out of 340,860.

### The first pass — the town, from the south end of the street

The camera stands in the street at (43, 23, −6) and looks north up it.
The shopfronts on the right are lit — the sun is in the west, and they
face west. The telegraph poles and their wires run down the left kerb,
and the road is dirt.

## `town-control-no-town.png` — the same view, with the town taken away

The negative control: the same country, the same camera, served by a
server started with `--no-town`. The ground is bare, because nothing
put the town there.

## `town-detail.png` — close on the general store

The same street, close up: the plaster wall, the dusty glass, the
stone step and the weathered plank of the balcony above.

## `town-diff.png` — the difference between the two

Every pixel where the two differ, in white, over the dimmed picture.
The white is the town: the buildings, the street and the telegraph
line. The scattered marks along the bottom are the scrolling log
overlay, which is not the same text in the two arms.

## The town's numbers

- **169 detail boxes** in the town's five chunks, where the control
  server has **none**.
- Each chunk grows by exactly **thirty bytes a box**: chunk (2,−2)
  from 1,931 to 3,851 (64 boxes), (2,−1) from 2,641 to 4,981 (78),
  (3,−1) from 2,903 to 3,233 (11), (3,−2) from 2,261 to 2,531 (9),
  (2,0) from 2,201 to 2,411 (7).
- **303,059 pixels** of strong difference (channel delta > 60) in the
  band above the log overlay, out of 588,800.

## The persistence pictures

### `persistence-after-restart.png` — the hole, after the server restarted

The world with a world file: the server was killed, started again, and
read its edits back. The excavation in the middle of the picture is the
hole the players dug before the restart.

## `persistence-control-no-world-file.png` — the same view, no world file

The negative control: the same country, the same camera, served by a
server started with `--no-world`. The ground is whole, because nothing
remembered the hole.

## `persistence-diff.png` — the difference between the two

Every pixel where the two differ, in white, over the dimmed picture.
The white region is the excavation. The scattered marks are the
scrolling log overlay, which is not the same text in the two arms.

## The persistence numbers

- **112,347 pixels** of strong difference (channel delta > 60) between
  the two arms, in the region above the log overlay.
- **166 pixels** of the same measurement on a *baseline pair* — the same
  view captured twice with nothing happening in between. The client
  renders every frame, so two captures are never identical by default,
  and that 166 is the noise floor.
- Over the wire, the two servers' chunk (0,0) differ in **exactly 99
  blocks** — every one of them air in the persisted world and solid in
  the forgotten one, and all of them inside the excavated region.

## How to take these again

```bash
cd ~/Development/western
cargo run -p western-server -- --serve --addr 0.0.0.0:8099          # with a world file
cargo run -p western-server -- --serve --addr 0.0.0.0:8098 --no-world  # the control
```

The town has the same shape of control, with `--no-town` in place of
`--no-world`:

```bash
cargo run -p western-server -- --serve --addr 0.0.0.0:8099           # with the town
cargo run -p western-server -- --serve --addr 127.0.0.1:8098 --no-town  # the control
```

and the camera for the town pictures is:

```
http://127.0.0.1:8099/?cam=43,26,-6&look=43,25,-22
```

Then open two browser sessions at the same camera — the camera is the
player's eyes, so `?cam=` chooses the column the player joins in and
`?look=` chooses where they look:

```
http://<host>:8099/?cam=14.5,34.6,14.5&look=11.5,31,11.5
http://<host>:8098/?cam=14.5,34.6,14.5&look=11.5,31,11.5
```

Take the baseline pair first — the same view twice, nothing happening in
between — or the measurement will be measuring the frame and not the
world.
