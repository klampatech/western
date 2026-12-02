//! The player: a capsule that stands on the terrain.
//!
//! The player is the one body in the world that a person controls, and
//! it is the body whose simulation has to be **the same on both sides**:
//! the server runs it authoritatively and the client runs it as a
//! prediction, and if the two disagree the player sees the world rubber-
//! band under them.
//!
//! So the player lives here, in `western-sim`, and both the server and
//! the client call it. That is the whole reason the physics engine is
//! Rapier and lives in a crate that compiles to both native and wasm.

use rapier3d::prelude::RigidBodyHandle;

use crate::physics::{Physics, Vec3};

/// How tall the player is, in blocks.
///
/// A player is 1.8 blocks tall, with the eyes at 1.62 — the same as
/// Minecraft's, because the numbers that feel right are the numbers
/// people already have in their hands.
pub const PLAYER_HEIGHT: f32 = 1.8;
/// The eye height above the player's feet.
pub const EYE_HEIGHT: f32 = 1.62;
/// The radius of the player's capsule.
pub const PLAYER_RADIUS: f32 = 0.3;

/// How fast the player walks, in blocks per second.
pub const WALK_SPEED: f32 = 4.3;
/// How fast the player sprints.
pub const SPRINT_SPEED: f32 = 5.6;
/// How fast the player falls — the terminal velocity.
pub const TERMINAL_SPEED: f32 = 50.0;
/// How high the player jumps, in blocks.
pub const JUMP_SPEED: f32 = 8.4;

/// The player.
pub struct Player {
    body: RigidBodyHandle,
    /// The direction the player wants to go, in the horizontal plane.
    /// It is a *wish*, not a movement: the world decides what happens.
    wish: [f32; 2],
    /// Whether the player wants to jump this tick.
    wants_jump: bool,
    /// Whether the player is sprinting.
    sprinting: bool,
    /// Whether the player was on the ground last tick.
    ///
    /// This is how Minecraft does it, and it is the right way round: a
    /// player who walks off a ledge can still jump for a moment, which
    /// is what a person expects and what makes a ledge feel fair.
    was_grounded: bool,
}

impl Player {
    /// Put a player into the world.
    pub fn spawn(physics: &mut Physics, position: Vec3) -> Player {
        let body =
            physics.spawn_capsule(position, PLAYER_RADIUS, PLAYER_HEIGHT / 2.0 - PLAYER_RADIUS);
        Player {
            body,
            wish: [0.0, 0.0],
            wants_jump: false,
            sprinting: false,
            was_grounded: false,
        }
    }

    /// Put a player into the world with its **feet** at a point.
    ///
    /// The body is a capsule, so its centre is half a player above its
    /// feet. Spelling that out once means the server and the client
    /// start their simulations in the same place: a player spawned a
    /// hundredth of a block apart on the two sides begins its whole
    /// simulation apart, and the reconciliation spends its whole life
    /// correcting a difference that never happened.
    pub fn spawn_at_feet(physics: &mut Physics, feet: Vec3) -> Player {
        Player::spawn(physics, [feet[0], feet[1] + (PLAYER_HEIGHT / 2.0), feet[2]])
    }

    /// The direction the player wants to walk, in the horizontal plane.
    ///
    /// The direction is *not* normalised: a wish of `[1.0, 0.0]` and a
    /// wish of `[2.0, 0.0]` both mean "as fast as possible that way",
    /// and the caller is the only one who knows whether the player is
    /// walking or sprinting.
    pub fn wish(&mut self, direction: [f32; 2]) {
        self.wish = direction;
    }

    /// Ask the player to jump.
    pub fn jump(&mut self) {
        self.wants_jump = true;
    }

    /// Is the player sprinting?
    pub fn set_sprinting(&mut self, sprinting: bool) {
        self.sprinting = sprinting;
    }

    /// Run one tick of the player's simulation.
    ///
    /// The horizontal velocity is set outright, the way a walking
    /// character controller does it — the player answers to the keys
    /// immediately, and the vertical velocity is left to gravity. This
    /// is what makes the game feel like the ground rather than like a
    /// boat.
    pub fn update(&mut self, physics: &mut Physics, dt: f32) {
        let speed = if self.sprinting {
            SPRINT_SPEED
        } else {
            WALK_SPEED
        };

        // The wish is a direction, not a speed: it is normalised so
        // that walking diagonally is not faster than walking straight.
        let (wx, wz) = (self.wish[0], self.wish[1]);
        let length = (wx * wx + wz * wz).sqrt();
        let (vx, vz) = if length > 0.0 {
            (wx / length * speed, wz / length * speed)
        } else {
            (0.0, 0.0)
        };

        let vertical = physics.linvel(self.body).map(|v| v[1]).unwrap_or(0.0);

        if self.wants_jump && self.was_grounded {
            physics.set_linvel(self.body, [vx, JUMP_SPEED, vz]);
        } else {
            // Falling faster than the terminal velocity is not
            // physical, and it is how a player ends up tunnelling
            // through the floor.
            let vy = vertical.clamp(-TERMINAL_SPEED, TERMINAL_SPEED);
            physics.set_linvel(self.body, [vx, vy, vz]);
        }
        self.wants_jump = false;

        physics.step();

        // On the ground means: not moving up, and not falling fast.
        // A player standing still has a velocity of nearly zero; a
        // player falling has a large negative one.
        let after = physics.linvel(self.body).map(|v| v[1]).unwrap_or(0.0);
        self.was_grounded = after <= 0.05 && after > -6.0;

        let _ = dt;
    }

    /// Where the player's feet are.
    ///
    /// The physics body's position is the middle of the capsule, so the
    /// feet are half a player lower. Everything outside this module
    /// wants the feet: the camera wants the eyes, and the eyes are
    /// measured from the feet.
    pub fn position(&self, physics: &Physics) -> Vec3 {
        let centre = physics.position(self.body).unwrap_or([0.0, 0.0, 0.0]);
        [centre[0], centre[1] - (PLAYER_HEIGHT / 2.0), centre[2]]
    }

    /// Where the player's eyes are.
    pub fn eye(&self, physics: &Physics) -> Vec3 {
        let feet = self.position(physics);
        [feet[0], feet[1] + EYE_HEIGHT, feet[2]]
    }

    /// The player's velocity.
    pub fn velocity(&self, physics: &Physics) -> Vec3 {
        physics.linvel(self.body).unwrap_or([0.0, 0.0, 0.0])
    }

    /// Put the player back into a known state.
    ///
    /// This is what a client needs to **reconcile**. The server's
    /// answer says where the player was, how fast it was going and
    /// whether it was on the ground; the client rewinds its prediction
    /// to that state and replays the inputs the server has not seen
    /// yet. Without a rewind the client could only ever *add* to its
    /// own guess, and a guess that has run away cannot be corrected —
    /// only made worse.
    ///
    /// The position is the player's **feet**, like everywhere else in
    /// this module.
    pub fn restore(
        &mut self,
        physics: &mut Physics,
        position: Vec3,
        velocity: Vec3,
        grounded: bool,
    ) {
        let centre = [
            position[0],
            position[1] + (PLAYER_HEIGHT / 2.0),
            position[2],
        ];
        physics.set_position(self.body, centre);
        physics.set_linvel(self.body, velocity);
        self.was_grounded = grounded;
    }

    /// Is the player on the ground?
    pub fn grounded(&self) -> bool {
        self.was_grounded
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Terrain;
    use western_world::chunk::{CHUNK_SIZE, Chunk, ChunkPos};

    /// A chunk with a flat surface at the given height.
    fn flat_chunk(height: usize) -> Chunk {
        let mut blocks = vec![0u16; CHUNK_SIZE * 128 * CHUNK_SIZE];
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                for y in 0..=height {
                    blocks[(y * CHUNK_SIZE + z) * CHUNK_SIZE + x] = 1;
                }
            }
        }
        Chunk::from_flat(ChunkPos::new(0, 0), &blocks)
    }

    /// A world with flat ground, and a player above it.
    fn world_with_player() -> (Physics, Player) {
        let mut physics = Physics::new();
        let terrain = Terrain::from_chunk(&flat_chunk(20));
        physics.insert_terrain(&terrain);
        let player = Player::spawn(&mut physics, [8.0, 30.0, 8.0]);
        (physics, player)
    }

    #[test]
    fn the_player_lands_on_the_ground_and_stays_there() {
        let (mut physics, mut player) = world_with_player();

        for _ in 0..200 {
            player.update(&mut physics, 1.0 / 60.0);
        }

        let feet = player.position(&physics);
        // The ground's surface is at 21; the player's feet rest on it.
        assert!(
            (feet[1] - 21.0).abs() < 0.1,
            "the player came to rest at {} instead of 21",
            feet[1]
        );
        assert!(
            player.grounded(),
            "the player should be standing on the ground"
        );
    }

    #[test]
    fn the_player_walks_and_stops_where_it_was_put() {
        let (mut physics, mut player) = world_with_player();
        for _ in 0..100 {
            player.update(&mut physics, 1.0 / 60.0);
        }
        let start = player.position(&physics);

        player.wish([1.0, 0.0]);
        for _ in 0..60 {
            player.update(&mut physics, 1.0 / 60.0);
        }
        let walked = player.position(&physics);

        assert!(
            walked[0] - start[0] > 2.0,
            "the player walked {} blocks in a second",
            walked[0] - start[0]
        );
    }

    #[test]
    fn the_player_does_not_walk_through_a_wall() {
        let mut physics = Physics::new();
        // A wall across the middle of the chunk.
        let mut blocks = vec![0u16; CHUNK_SIZE * 128 * CHUNK_SIZE];
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                for y in 0..=20 {
                    blocks[(y * CHUNK_SIZE + z) * CHUNK_SIZE + x] = 1;
                }
            }
        }
        for y in 0..128 {
            blocks[(y * CHUNK_SIZE + 8) * CHUNK_SIZE + 8] = 1;
        }
        let chunk = Chunk::from_flat(ChunkPos::new(0, 0), &blocks);
        physics.insert_terrain(&Terrain::from_chunk(&chunk));

        let mut player = Player::spawn(&mut physics, [4.0, 30.0, 8.0]);
        for _ in 0..100 {
            player.update(&mut physics, 1.0 / 60.0);
        }
        player.wish([1.0, 0.0]);
        for _ in 0..200 {
            player.update(&mut physics, 1.0 / 60.0);
        }

        let feet = player.position(&physics);
        assert!(
            feet[0] < 8.0,
            "the player walked through the wall to x={}",
            feet[0]
        );
    }

    #[test]
    fn the_player_jumps_and_comes_back_down() {
        let (mut physics, mut player) = world_with_player();
        for _ in 0..200 {
            player.update(&mut physics, 1.0 / 60.0);
        }
        let standing = player.position(&physics)[1];

        player.jump();
        let mut highest = standing;
        for _ in 0..120 {
            player.update(&mut physics, 1.0 / 60.0);
            highest = highest.max(player.position(&physics)[1]);
        }
        assert!(
            highest > standing + 1.0,
            "the jump only reached {highest} from {standing}"
        );

        for _ in 0..200 {
            player.update(&mut physics, 1.0 / 60.0);
        }
        let back = player.position(&physics)[1];
        assert!(
            (back - standing).abs() < 0.2,
            "the player landed at {back} instead of {standing}"
        );
    }

    #[test]
    fn a_player_can_be_rewound_to_a_known_state() {
        let (mut physics, mut player) = world_with_player();
        for _ in 0..200 {
            player.update(&mut physics, 1.0 / 60.0);
        }
        player.wish([1.0, 0.0]);
        for _ in 0..60 {
            player.update(&mut physics, 1.0 / 60.0);
        }
        assert!(player.position(&physics)[0] > 12.0, "the player walked");

        // The server says: here, at rest, on the ground.
        player.restore(&mut physics, [8.0, 21.0, 8.0], [0.0, 0.0, 0.0], true);

        let feet = player.position(&physics);
        assert!((feet[0] - 8.0).abs() < 0.01, "the player is at {feet:?}");
        assert!((feet[1] - 21.0).abs() < 0.01, "the player is at {feet:?}");
        assert!(player.grounded(), "the player was put on the ground");
        assert_eq!(player.velocity(&physics), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_rewound_player_replays_the_same_way() {
        // This is the whole basis of the reconciliation: the client
        // rewinds to the server's answer and replays the inputs the
        // server has not seen, and the result has to land where the
        // client's own prediction landed. If a replay is not
        // reproducible, every reconciliation introduces a new error.
        let (mut physics, mut player) = world_with_player();
        for _ in 0..200 {
            player.update(&mut physics, 1.0 / 60.0);
        }

        // The state the run starts from, captured exactly — a replay
        // from a *different* state is not a replay.
        let start = (
            player.position(&physics),
            player.velocity(&physics),
            player.grounded(),
        );

        let run = |player: &mut Player, physics: &mut Physics| {
            player.wish([1.0, 0.0]);
            for _ in 0..30 {
                player.update(physics, 1.0 / 60.0);
            }
            player.position(physics)
        };

        let first = run(&mut player, &mut physics);

        player.restore(&mut physics, start.0, start.1, start.2);
        let second = run(&mut player, &mut physics);

        for axis in 0..3 {
            assert!(
                (first[axis] - second[axis]).abs() < 0.01,
                "the replay landed at {second:?} instead of {first:?}"
            );
        }
    }
}
