//! The server: the owner of the world.
//!
//! Per `docs/SPEC.md` § 7 this is server-authoritative from day one.
//! A single-player session is *this server with one client connected* —
//! there is no separate offline build, so the single-player path and
//! the multiplayer path are the same code, and a second player can join
//! a world that already exists without anything being rewritten.

pub mod persist;
pub mod player;
pub mod serve;
pub mod session;
pub mod town;
pub mod world;

pub use persist::{EditLog, StoreError, StoredEdit};
pub use player::{EditOutcome, PlayerSession, ServerWorld};
pub use session::Session;
pub use world::World;
