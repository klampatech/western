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

## ⚠️ CURRENT STATE — 2026-12-01

**Phase:** 0 — proof (scoped, **not started**)
**Repo:** `github.com/klampatech/western` (public) · local `~/Development/western`
**Canonical spec:** `docs/SPEC.md`
**Code written:** **none.** The repo contains a spec and its supporting docs.

### What exists

- `docs/SPEC.md` — the canonical specification (game-first shape, Layer 1 /
  Layer 2 split, scope ceiling, stack, architecture, 6 phases, risks,
  6 open questions, 11 decisions).
- `SPEC.md` — root stub pointing at `docs/SPEC.md`.
- `README.md`, `HANDOFF.md`, `.gitignore`, `rust-toolchain.toml`.
- `.github/workflows/ci.yml` — `spec-canonical` guard job.
- `tools/sync-spec-to-vault.sh` — regenerates the vault mirror from the spec.

### What does not exist

Any crate, any asset, any test, any build. `cargo build` has never run here.

### Playtest status

**Nothing is playable.** There is no build, no build system, and no client.
The first milestone to produce something a human can run is the Phase 0
playtest list in `docs/SPEC.md § 8`. Until one of those boxes is ticked by a
human who ran the thing, this project has produced no evidence that it works.

### The ONE next task

> **Get Kyle's answers to the six open questions in `docs/SPEC.md § 10`, and
> freeze the spec v1.**

Each question has a recommendation and is answerable in one word. The
questions are: browser vs native client; Rapier vs Havok physics; multiplayer
scope in the proof; what is in the Phase 0 slice; art direction; and
single-player-first vs multiplayer-first content.

Do not start building against an unfrozen spec. The six answers change the
Phase 0 plan (art direction especially — it changes the asset pipeline), and
art direction in particular is cheapest to settle *before* any content
production starts.

### Blockers / waiting on

- The six §10 answers from Kyle.
- Nothing else. Everything else in the spec is decided and recorded.

---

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
