//! The browser client. Compiles to `wasm32-unknown-unknown`.
//!
//! The client is a **view**, an **input source**, and a **prediction
//! layer** — never an owner of the world. It receives chunks, predicts
//! the local player, and reconciles. Every one of those responsibilities
//! is behind a trait or a pure function so the client can be tested
//! headlessly, which is how the screenshot harness will drive it.

pub mod camera;
pub mod diagnostics;
pub mod figure;
pub mod mesher;
pub mod player;
pub mod reconcile;
pub mod render;
pub mod stream;
pub mod world;

#[cfg(target_arch = "wasm32")]
pub mod app;

pub use camera::{Camera, CameraSettings, Input, Keys};
pub use figure::player_mesh;
pub use mesher::{Mesh, Mesher};
pub use player::LocalPlayer;
pub use reconcile::{InputHistory, Reconciliation};
pub use render::{ChunkMesh, NullRenderer, PlayerMesh, RenderFrame, Renderer};
pub use stream::{ChunkPlan, Geometry};
pub use world::ClientWorld;
