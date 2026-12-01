# AGENTS.md — Contract for AI agents working in this repo

You are an agent (Claude Code, Codex, T3, or a Hermes subagent) working on
`western`. This file is auto-loaded as system-prompt-level context. Read it
before you touch anything, and follow it exactly.

---

## The four-step loop

1. **READ** `docs/SPEC.md` — the canonical specification, source of truth for
   everything: vision, scope, stack, architecture, phases, decisions, open
   questions.
2. **READ** `HANDOFF.md` — the current state and **the ONE next task**. Do
   that task. Not the second one. Not the third.
3. **DO** the work.
4. **UPDATE** `docs/SPEC.md` **and** `HANDOFF.md` **before you commit.**

## Hard rules

- **Never push to `main`.** Branch → PR → review → merge. Kyle merges; you
  never approve your own work and never merge.
- **Every PR must land with `docs/SPEC.md` updated.** A PR that ships code
  without updating the spec is incomplete — it left the load-bearing artifact
  stale, and the next session re-does finished work. Check the per-PR
  checklist before you open the PR.
- **Never write an offline or single-player-only code path.** The world lives
  on the server; the client is a view plus input plus prediction. A
  single-player session *is* a server session with one connected client
  (decision D13). If you find yourself adding a path that works without the
  server, that is the rewrite this architecture exists to prevent.
- **No secrets, ever.** No tokens, no keys, no `.env` contents, no
  credentials in committed files or in the transcript. `.env*` and `*.pem` are
  gitignored.
- **No Mojang/Minecraft code, textures, sounds, models, or fonts.** Ever.
  Minecraft's *design* is the reference for Layer 1; nothing else is. This is
  a legal constraint, not a style preference — see `docs/SPEC.md` § 2.
- **No skipped smoke tiers.** If you can run it, run it. If you cannot run
  it, say so in the handoff — do not describe a thing as working when it was
  never executed.
- **No blind copy-paste from another project.** `world-factory`,
  `specialists-browser`, and `specialists-web` are *candidate* sources for
  reuse, not things to lift wholesale. Verify the API surface before you
  build on it.
- **Never claim a milestone is done without a human having run the thing.**
  "Compiles" is not "works". "Tests pass" is not "fun".

## The scope ceiling

Layer 1 is a generic Minecraft-like survival core. Layer 2 is the western.
The rule that decides which is which:

> If a system would feel equally at home in any generic survival game, it is
> Layer 1. If it only makes sense in a western, it is Layer 2.

Layer 1 is built once and stays deliberately unwesternized. Layer 2 is the
game.

**Before adding a feature, ask which layer it belongs to, and whether it is
on the explicit non-goal list in `docs/SPEC.md` § 2.** If it is on the
non-goal list, it is out — the list exists because the project dies of
scope, not of effort.

## Before you open a PR

- [ ] `docs/SPEC.md` updated: new decisions appended to the decisions log
      (D-numbered, one paragraph each, with what was rejected), milestone
      status flipped, acceptance criteria marked, new dependencies pinned
- [ ] `HANDOFF.md` updated: new entry on top, dated, 4–5 bullets, stating
      what was verified and how, and naming the ONE next task
- [ ] The spec's per-PR checklist satisfied
- [ ] CI green on the branch
- [ ] The diff contains only files you meant to touch

## Where things live

| Path | What |
|---|---|
| `docs/SPEC.md` | The canonical spec. Never edit the root `SPEC.md` — it is a pointer. |
| `HANDOFF.md` | Session log + live state + the one next task |
| `crates/` | `western-core`, `western-world`, `western-server`, `western-client`, `western-sim` |
| `assets/` | Original textures, models, audio. Nothing derived from any other game. |
| `tools/` | Asset pipeline, screenshot + playtest harness, vault sync |
| `.github/workflows/ci.yml` | `spec-canonical` guard; `build` job auto-activates when `Cargo.toml` lands |

## Environment

- Rust pinned by `rust-toolchain.toml` (1.95.0). The `wasm32-unknown-unknown`
  target is required for the client crate.
- One core, two targets: a native server binary and a `wasm32` client. If you
  add a second language for any part of the simulation, you have broken a
  spec decision — say so and get it changed in the spec first.
