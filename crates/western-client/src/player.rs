//! The client's copy of the local player.
//!
//! The client does not own the player — the server does. What the
//! client has is a **prediction**: the same simulation, run locally, so
//! that the camera moves the instant a key is pressed instead of a
//! round trip later. When the server's authoritative state arrives, the
//! prediction is corrected against it.
//!
//! That is why this is a thin wrapper over `western-sim` and not a
//! second implementation of the same physics. The player the client
//! predicts and the player the server owns are the same code, which is
//! the only way a prediction can be right.

use std::collections::HashMap;

use western_sim::{Physics, Player, Terrain, TerrainHandle};
use western_world::chunk::ChunkPos;

use crate::camera::{Camera, Input};

/// How long one physics step is, in seconds.
///
/// The simulation runs at a fixed rate whatever the frame rate is: a
/// player who walks at four blocks a second walks at four blocks a
/// second on a slow machine and on a fast one.
pub const FIXED_STEP: f32 = 1.0 / 60.0;

/// The direction the player wants to walk, in the horizontal plane.
///
/// Forward is where the camera looks, so the keys are in the camera's
/// frame: the player walks where they are looking, and strafes
/// sideways along the camera's right.
pub fn wish_direction(input: &Input, camera: &Camera) -> [f32; 2] {
    let forward = camera.forward();
    let right = camera.right();
    let mut wish = [0.0f32, 0.0];
    if input.keys.forward {
        wish[0] += forward.x;
        wish[1] += forward.z;
    }
    if input.keys.back {
        wish[0] -= forward.x;
        wish[1] -= forward.z;
    }
    if input.keys.right {
        wish[0] += right.x;
        wish[1] += right.z;
    }
    if input.keys.left {
        wish[0] -= right.x;
        wish[1] -= right.z;
    }
    wish
}

/// The local player: a body, and the ground it stands on.
pub struct LocalPlayer {
    physics: Physics,
    player: Player,
    /// The ground of each chunk, so a chunk that goes out of range can
    /// take its ground with it.
    terrain: HashMap<ChunkPos, TerrainHandle>,
    /// The time left over from the last frame.
    accumulator: f32,
}

impl LocalPlayer {
    /// Put a player into the world, standing on the ground at the given
    /// spot.
    pub fn new(spawn: [f32; 3]) -> LocalPlayer {
        let mut physics = Physics::new();
        // The player's body is spawned a little above the ground: the
        // physics puts it exactly where it is asked to be, and a
        // player spawned inside the floor is a player stuck in the
        // floor.
        let player = Player::spawn(&mut physics, [spawn[0], spawn[1] + 1.0, spawn[2]]);
        LocalPlayer {
            physics,
            player,
            terrain: HashMap::new(),
            accumulator: 0.0,
        }
    }

    /// A chunk arrived: put its ground into the physics.
    pub fn on_chunk(&mut self, pos: ChunkPos, chunk: &western_world::chunk::Chunk) {
        if self.terrain.contains_key(&pos) {
            return;
        }
        let handle = self.physics.insert_terrain(&Terrain::from_chunk(chunk));
        self.terrain.insert(pos, handle);
    }

    /// A chunk went out of range: take its ground away.
    pub fn on_chunk_gone(&mut self, pos: ChunkPos) {
        if let Some(handle) = self.terrain.remove(&pos) {
            self.physics.remove_terrain(&handle);
        }
    }

    /// Where the player's eyes are.
    pub fn eye(&self) -> [f32; 3] {
        self.player.eye(&self.physics)
    }

    /// Where the player's feet are.
    pub fn position(&self) -> [f32; 3] {
        self.player.position(&self.physics)
    }

    /// Is the player on the ground?
    pub fn grounded(&self) -> bool {
        self.player.grounded()
    }

    /// Run the player's simulation for one frame.
    ///
    /// The physics runs at a fixed step, so the frame rate decides how
    /// many steps happen, not how long each one is.
    pub fn update(&mut self, input: &Input, camera: &Camera, delta_seconds: f32) {
        self.player.wish(wish_direction(input, camera));
        self.player.set_sprinting(input.keys.sprint);

        if input.keys.jump {
            self.player.jump();
        }

        self.accumulator += delta_seconds.min(0.25);
        while self.accumulator >= FIXED_STEP {
            self.player.update(&mut self.physics, FIXED_STEP);
            self.accumulator -= FIXED_STEP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Keys;

    #[test]
    fn strafing_right_agrees_with_turning_right() {
        // The two have to agree, or the controls feel backwards: turn
        // right and the world slides left; strafe right and the world
        // must slide left too.
        let camera = Camera::looking_at(glam::Vec3::ZERO, glam::Vec3::new(0.0, 0.0, 1.0));
        let right = camera.right();

        let mut input = Input::default();
        input.keys.right = true;
        let wish = wish_direction(&input, &camera);

        let strafed = glam::Vec3::new(wish[0], 0.0, wish[1]);
        assert!(
            strafed.dot(right) > 0.001,
            "strafing right asked to walk {strafed:?}, which is not towards the camera's right {right:?}"
        );
    }

    #[test]
    fn walking_forward_asks_to_walk_along_the_view() {
        let camera = Camera::looking_at(glam::Vec3::ZERO, glam::Vec3::new(0.0, 0.0, 1.0));
        let input = Input {
            keys: Keys {
                forward: true,
                ..Keys::default()
            },
            ..Input::default()
        };
        let wish = wish_direction(&input, &camera);
        let forward = camera.forward();
        assert!(
            (wish[0] - forward.x).abs() < 0.001 && (wish[1] - forward.z).abs() < 0.001,
            "forward asked to walk {wish:?}, which is not along the view"
        );
    }

    #[test]
    fn standing_still_asks_to_walk_nowhere() {
        let camera = Camera::default();
        let input = Input::default();
        assert_eq!(wish_direction(&input, &camera), [0.0, 0.0]);
    }
}
