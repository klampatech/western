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

## ⚠️ CURRENT STATE — 2026-12-01 (spec v1.1)

**Phase:** 0 — proof (scoped, **scaffolded, no system built yet**)
**Repo:** `github.com/klampatech/western` (public) · local `~/Development/western`
**Canonical spec:** `docs/SPEC.md` (v1.1 — all six open questions answered)
**Code written:** **the workspace and its first tested systems.** Five crates,
21 passing tests, `cargo fmt`/`clippy -D warnings` clean, wasm client builds.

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
- `assets/textures/atlas.png` + `atlas.json` — 16 materials, 32×32 tiles,
  committed output of the generator. Deterministic; CI regenerates and diffs.
- `assets/preview/atlas.html` — **the review sheet. Open this and look at
  it.** It is the artefact every art decision gets judged against.
- `docs/ASSET-PIPELINE.md` — the pipeline decision and its reasoning.
- `concept-art/` — nine art-direction exploration renders (1280x720), a
  contact sheet, a material proof, the verbatim prompts, the measured
  palette report, and the reproducible generation + measurement scripts.
- `docs/ART-DIRECTION.md` — the art-direction analysis and **the rulebook**
  (five rules). Recommended direction: *strata canyon town*. The renders are
  **exploration, not production assets**.

### What does not exist

Any world, any renderer, any netcode, any asset. The crates exist and are
tested, but they hold data structures and seams — not a game. There is no
terrain, no town, no client window, no texture.

### Playtest status

**Still nothing is playable.** There is now a build — but a build of data
structures and seams, not of a game. No world renders, no client opens, no
texture exists. The first milestone to produce something a human can run is
the Phase 0 playtest list in `docs/SPEC.md § 8`. Until one of those boxes is
ticked by a human who ran the thing, this project has produced no evidence
that it works.

One box *can* be ticked honestly already, because it is a fact rather than a
feeling: **the toolchain works.** Rust 1.95.0, five crates, 21 tests green,
`clippy -D warnings` clean, the client builds to `wasm32-unknown-unknown`,
and **Rapier builds to wasm too** — so the client's prediction layer can run
the server's own physics instead of an approximation. That is the one load-
bearing technical unknown from the spec, and it is closed.

### The ONE next task

> **Prove the terrain generator — by looking at it.**

Build a headless terrain proof-of-concept in `western-world`: generate one
chunk of stratified rock and mesa terrain with a heightmap and a biome map,
render it to a PNG from a test, and **actually look at the PNG**. Then decide
— by measurement — whether to adapt `world-factory`'s Voronoi + erosion
world-gen or write our own.

That is first because the spec marks every reuse claim a *candidate* until
proven, and terrain is the one every later system stands on: the mesher, the
lighting BFS, the town generator and the biomes all consume it. It also
needs nothing from Kyle, and it produces the first artefact a human can
look at — which is the difference between a project and a repository.

Two rules for the PoC, from the spec:
- **It must look like the west.** Stratified rock, mesa silhouettes, alkali
  flats. Not "a terrain". If the output reads as generic Minecraft hills,
  the PoC has failed even if it compiles.
- **It must be headless.** The generator has to render from a terminal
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
