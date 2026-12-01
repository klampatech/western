//! The western asset generator.
//!
//! The game's textures are **generated, not painted**. That is a decision,
//! and it is the decision that makes the art direction enforceable: the
//! rulebook in `docs/ART-DIRECTION.md` becomes a palette and a set of
//! checks, and a texture that violates it fails the build rather than
//! offending somebody's eye two years from now.
//!
//! It also makes the whole asset set reproducible from source. `assets/` is
//! committed output; this crate is the source; CI regenerates and diffs.
//!
//! What is generated here is the **texture** half of the art. Models are
//! boxes (see the props work), and the character is still an open question.
//!
//! Run it:
//!
//! ```text
//! cargo run -p asset-gen -- build --out assets/textures
//! ```

pub mod atlas;
pub mod check;
pub mod materials;
pub mod preview;
pub mod voxel;

pub use atlas::{Atlas, GRID, TILE_SIZE, Tile};
pub use materials::{MATERIALS, Material};
pub use voxel::{Canvas, TileRef, TileSet};
