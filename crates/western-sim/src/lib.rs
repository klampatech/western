//! The simulation that the server owns and the client predicts.
//!
//! Everything that *moves* lives here: the player, livestock, wildlife,
//! NPC schedules, and the economy tick. The client keeps a prediction
//! copy of the local player; the server keeps the truth. Both run the
//! same code, which is what makes reconciliation possible.

pub mod physics;
pub mod player;
pub mod tick;

pub use physics::{Grounds, Physics, Terrain, TerrainHandle, Vec3};
pub use player::Player;
pub use tick::{SimTick, TickRate};
