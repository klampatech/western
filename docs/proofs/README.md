# The proofs

Pictures that are evidence, not decoration. Each one is the **same
camera** in every arm, so the difference between two of them is the
thing under test and nothing else.

## The town's parts joined by numbers — D42

Kyle walked the town and sent seven pictures. Every complaint was a
*relationship between two things*, so every one of them is now a
number in the town. Each pair below is the **same camera** in both
arms: the **before** arm is the previous commit's build, the **after**
arm is this one, and the difference between them is the change and
nothing else.

### `town-church2-before.png` / `town-church2-after.png` — the steeple

The camera stands in the road at (42, 23, −18) and looks up at the
church's tower. **Before**, the steeple stood six tenths of a block
*past* the front wall, which pushed the whole tower towards the
viewer and off the peak of the gable — which is what read as "off
centre". **After**, it stands flush with the facade, on the gable's
top step, with every part of it over roof.

### `town-porch-before.png` / `town-porch-after.png` — the west boardwalk

The camera stands on the west walk at (39, 23, −6) and looks north.
**Before**, one porch roof ran the length of the street at a height
that fitted nothing, and the shopfronts stood two to three blocks
short of the walk. **After**, each porch is its own building's porch
at its own eaves height, standing on posts, its inner edge in the
wall; the shopfronts stand on the walk's edge; and the pale slab on
the boards is the step down to the sheriff's door.

### `town-street-before.png` / `town-street-after.png` — the street from the south

The camera stands at (42, 23, 2) and looks north up the street.
**Before**, the west row stood back from the walk and the road held
the town sign's posts, the lamps and the steps. **After**, both rows
stand on their front lines, the porch roofs lean out of the walls, and
the road holds nothing but the kerb stones trodden to its edge.

### `town-fence-after.png` — the north end of the street

The fence now closes the **road** at the north end, with its rail
ending at its posts. It used to stand along the west walk in front of
the church, with the rail overhanging the posts by a block and a half
at each end — which is how a fence reads as two fences crossing.

### `town-bay-after.png` — the blacksmith's forge bay

The three horseshoes hang on the **back wall** of the open bay, in the
sight line of the doorway. They used to hang in the middle of the bay
with nothing behind them, so from the street they were three slabs of
iron floating in the doorway.

### The pair images

`town-church-pair.png`, `town-porch-pair.png` and `town-street-pair.png`
are the before arm above the after arm, for the picture rather than the
number.

---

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

### The walk's fixes — what Kyle saw in the video

Kyle walked the town and sent a video. These are the pictures for the
four things that came out of it, each one the **same camera** in every
arm, so the difference between two of them is the thing under test and
nothing else.

Three arms, all serving **the same town**:

- `fixes-before-*` — the client before the two texture fixes: no
  coplanar rule, no atlas gutter.
- `fixes-coplanar-*` — the new mesher (the coplanar rule) but the old
  atlas, with no gutter.
- `fixes-after-*` — the new mesher and the new atlas.

### `fixes-after-skyline.png` — the north end of the street

The windmill on the skyline with the water tower: sixteen radial sails
with a rim round their tips, a tail vane, and a gallery with a rail,
standing on the open ground at the north-west where a player can see
it. It used to stand behind the west row of buildings, where the
roofline cut across it.

### `fixes-after-steeple.png` — the church

The gable's four steps, and the steeple standing on the top one, with
the cross above it. The gable's last step used to be a zero-width box
that drew nothing, so the gable ended in a flat ridge and the steeple
stood on it like a flag on a post.

### `fixes-after-southend.png` — the town's south end

The road runs on past the town and thins out into the country, and the
town's sign goes across the road on two posts. It used to stop dead at
a wall of gable ends.

### `fixes-after-walk.png` — the street

The boardwalk down the east side with its rails and posts, the
shopfronts, the kerb lamps and the telegraph line.

### The two texture fixes, measured

| camera | the coplanar rule alone | the atlas gutter alone |
|---|---|---|
| walk | 0 | 400 |
| skyline | 0 | 462 |
| south end | 399 | 697 |
| the church | 0 | 697 |

Strong-differing pixels (channel delta > 60) in a 780×437 frame, out
of 340,860. The **baseline** — the same view captured twice in the
same arm, nothing happening in between — is **0** pixels.

The coplanar rule changes almost nothing in a *still*, and that is the
point: the fight it removes only shows when the camera moves, so a
still cannot show it either way. The gutter shows in a still, because
the seam is always there.

### `fixes-diff-gutter-*.png` — where the gutter changed the picture

Every pixel where the atlas with a gutter differs from the atlas
without one, in white, over the dimmed picture. The white is along the
edges of the surfaces: the boardwalk's planks against the ground, the
window frames against the plaster, the road against the kerb.

## The first pass — the town, from the south end of the street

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
