#!/usr/bin/env bash
# Regenerate the vault mirror from the canonical spec.
#
# The repo is the source of truth. This script makes the vault a ONE-WAY
# mirror of docs/SPEC.md — it must never be the authority, because it lives
# outside the repo, cannot be enforced by CI, and has no review mechanism.
#
# Usage:
#   tools/sync-spec-to-vault.sh              # write the mirror (refuses if hand-edited)
#   FORCE=1 tools/sync-spec-to-vault.sh      # overwrite a hand-edited mirror
#   COMMIT=1 tools/sync-spec-to-vault.sh     # also commit + publish via gbrain
#
# Exit codes:
#   0  mirror written
#   2  usage error
#   3  mirror exists and lacks the sentinel (hand-edited) — refusing to overwrite
#   4  the canonical spec is missing
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SPEC="$REPO_ROOT/docs/SPEC.md"
VAULT="${VAULT_DIR:-$HOME/Obsidian}"
MIRROR="${MIRROR_PATH:-$VAULT/projects/western-survival-crafting-game.md}"

SENTINEL="<!-- generated-from: docs/SPEC.md — DO NOT EDIT BY HAND; run tools/sync-spec-to-vault.sh -->"

if [ ! -f "$SPEC" ]; then
  echo "error: canonical spec not found at $SPEC" >&2
  exit 4
fi

mkdir -p "$(dirname "$MIRROR")"

if [ -f "$MIRROR" ] && ! grep -qF "$SENTINEL" "$MIRROR"; then
  if [ "${FORCE:-0}" != "1" ]; then
    echo "error: $MIRROR exists but has no sentinel — it was hand-edited." >&2
    echo "       The vault is a mirror; hand-edits are drift. Re-run with FORCE=1" >&2
    echo "       to overwrite it, and fix the source of the drift instead." >&2
    exit 3
  fi
  echo "warn: FORCE=1 — overwriting a hand-edited mirror" >&2
fi

# `git rev-parse HEAD` prints "HEAD" to stdout even when it fails, so use
# --verify and capture separately — otherwise the SHA becomes "HEAD\nunknown"
# and the frontmatter breaks.
COMMIT_SHA="$(git -C "$REPO_ROOT" rev-parse --verify HEAD 2>/dev/null || true)"
COMMIT_SHA="${COMMIT_SHA:-unknown}"
SYNCED_AT="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

{
  cat <<EOF
---
type: project
title: Western Survival Crafting Game
status: active
priority: high
trust_tier: agent_written
repo: klampatech/western
path: $REPO_ROOT
synced_from_commit: "$COMMIT_SHA"
synced_at: "$SYNCED_AT"
---

$SENTINEL

EOF
  cat "$SPEC"
} > "$MIRROR.tmp"

mv "$MIRROR.tmp" "$MIRROR"

echo "wrote $MIRROR"
echo "  from   $SPEC"
echo "  commit $COMMIT_SHA"
echo "  synced $SYNCED_AT"

if [ "${COMMIT:-0}" = "1" ]; then
  if [ ! -x "$HOME/.hermes/scripts/vault-commit.sh" ]; then
    echo "error: vault-commit.sh not found — cannot commit through gbrain" >&2
    exit 2
  fi
  rel="${MIRROR#$VAULT/}"
  "$HOME/.hermes/scripts/vault-commit.sh" \
    "western: sync spec mirror from $COMMIT_SHA" "$rel"
  echo "committed + published $rel"
fi
