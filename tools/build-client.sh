#!/usr/bin/env bash
# Build the browser client.
#
# Two steps, and the second one is the one people forget: `cargo build`
# produces a wasm module, but a browser cannot load a wasm module that
# talks to JavaScript without the glue that wasm-bindgen generates. A
# client that builds but has no glue is a client that cannot start.
#
# The wasm-bindgen version is pinned to the one in Cargo.lock, because the
# CLI and the crate must be the same version or the glue does not match
# the module.
set -euo pipefail

cd "$(dirname "$0")/.."

TARGET=wasm32-unknown-unknown
OUT=target/$TARGET/debug

echo "building the client for $TARGET"
cargo build --target $TARGET -p western-client

BINDGEN_VERSION=$(awk '/^name = "wasm-bindgen"$/{getline; print $3; exit}' Cargo.lock | tr -d '"')
echo "generating the glue with wasm-bindgen $BINDGEN_VERSION"

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "wasm-bindgen-cli is not installed." >&2
  echo "  cargo install wasm-bindgen-cli --version $BINDGEN_VERSION --locked" >&2
  exit 1
fi

# The tool prints "wasm-bindgen 0.2.130"; take the version, not the name.
INSTALLED=$(wasm-bindgen --version | awk '{print $NF}' | tr -d 'v')
if [ "$INSTALLED" != "$BINDGEN_VERSION" ]; then
  echo "wasm-bindgen $INSTALLED is installed, but the crate is $BINDGEN_VERSION." >&2
  echo "  cargo install wasm-bindgen-cli --version $BINDGEN_VERSION --locked --force" >&2
  exit 1
fi

wasm-bindgen --target web --out-dir "$OUT" "$OUT/western_client.wasm"

echo
echo "client built:"
ls -la "$OUT"/western_client.js "$OUT"/western_client_bg.wasm
echo
echo "run it with: cargo run -p western-server -- --serve"
