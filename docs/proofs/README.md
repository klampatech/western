# The proofs

Pictures that are evidence, not decoration. Each one is the **same
camera** in every arm, so the difference between two of them is the
thing under test and nothing else.

## `persistence-after-restart.png` — the hole, after the server restarted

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

## The numbers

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
