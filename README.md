# western

**One great western survival crafting game.**

A voxel survival-crafting game set in a dry American frontier: claim land,
raise cattle, haul water, hunt, trade at a post, and live with the law.
Built in Rust, played in a browser.

> **Working title.** `western` is a working title, not a product decision.
> The final name is TBD.

## Status

**Early implementation.** The workspace exists, the terrain generator
works, and the textures are generated rather than painted — but there is
still no game to play.

| | |
|---|---|
| Canonical spec | [`docs/SPEC.md`](docs/SPEC.md) — **the source of truth** |
| Session log | [`HANDOFF.md`](HANDOFF.md) |
| The terrain | [`assets/preview/terrain.png`](assets/preview/terrain.png) — rendered by `cargo run -p asset-gen -- render-terrain` |
| The art rules | [`docs/ART-DIRECTION.md`](docs/ART-DIRECTION.md) |
| Phase | 0 — proof (6–8 weeks), in progress |
| Discussion | Discord `#western-game` |

## What the game is

Two layers, with a hard boundary between them:

- **Layer 1 — a generic Minecraft-like survival core.** Voxel world and
  streaming, movement and physics, block break/place, inventory and crafting,
  survival needs, day/night, biomes, entities, persistence. Deliberately
  *not* western.
- **Layer 2 — the western.** Ranching and cattle, horses, revolvers and lever
  guns, trade posts and towns, water scarcity, heat and dust, law and
  reputation, a working frontier economy.

The rule: **if a system would feel equally at home in any generic survival
game, it is Layer 1. If it only makes sense in a western, it is Layer 2.**

## The shape of the thing

- Rust workspace, one core, two targets: a native server and a `wasm32`
  browser client.
- 16×16×256 voxel sections, `u16` block palette, server-authoritative edits.
- Greedy meshing with AO on the client; sky and block lighting computed
  server-side and shipped with chunks.
- WebGPU via wgpu, renderer behind a trait.
- WebTransport: datagrams for entity state, reliable stream for block edits.
- **Our own** world-gen: feature-based landforms — flat-topped mesas with
  erosion benches, buttes, tilted strata, a bone cap rock, dry washes and
  green only in drainage. Rejected: adapting `world-factory`'s Voronoi +
  erosion generator, which produces land that is not mesa country.
- Textures **generated, not painted**, from a Rust generator whose output is
  checked against the art-direction rules at build time.
- Towns from hand-authored structure templates and a layout grammar.

## Legal

Minecraft is not open source. Minecraft's *design* is the reference for
Layer 1; **no Mojang code, textures, sounds, models, or fonts are used, now
or later.** All assets are original.

## Layout

```
crates/          western-core | western-world | western-server | western-client | western-sim
assets/textures/ generated texture atlas + manifest (committed output)
assets/preview/  review sheets and the terrain render (committed output)
tools/asset-gen/ the texture generator, the terrain preview renderer, vault sync
docs/SPEC.md     the canonical specification
HANDOFF.md       session log and live state
```

## Contributing

Branch → PR → review → merge. No direct pushes to `main`.

**Every PR that ships code, decisions, or architecture must land with
`docs/SPEC.md` updated.** A PR that leaves the spec stale is incomplete — the
next session reads stale docs and re-does finished work.

## License

See [`LICENSE`](LICENSE) — content and code are original work. No Mojang
assets are included or derived from.
