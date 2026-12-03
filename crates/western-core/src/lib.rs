//! Shared types for the western survival crafting game.
//!
//! This crate is Layer 1 of the two-layer design in `docs/SPEC.md` § 2:
//! everything in here is *generic survival vocabulary* — blocks, items,
//! recipes, world data. Nothing in this crate may know what a revolver or
//! a Hereford cow is. That rule is what keeps Layer 1 reusable and the
//! western specific to Layer 2.

pub mod atlas;
pub mod block;
pub mod item;
pub mod noise;
pub mod player;
pub mod protocol;

pub use atlas::{AtlasManifest, MaterialEntry};
pub use block::{Block, BlockId, BlockRegistry, RegistryError};
pub use item::{Item, ItemId, ItemRegistry};
pub use player::{JoinReply, JoinRequest, PlayerInput, PlayerRoster, PlayerState, RemotePlayer};
pub use protocol::{BlockEntry, BlockTable, ChunkWire, DetailBox};
