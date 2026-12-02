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
//!
//! The prediction is not just run: it is *audited*. Every tick the
//! client produces an input, applies it, and records where its own
//! prediction put the player. When the server answers, the client
//! compares the server's answer with its own answer for the same input,
//! rewinds to the server's answer and replays the inputs the server has
//! not seen. See `crate::reconcile`.

use western_core::player::{PlayerInput, PlayerState};
use western_sim::{Grounds, Physics, Player};
use western_world::chunk::ChunkPos;

use crate::camera::{Camera, Input};
use crate::reconcile::{CameraOffset, InputHistory, Reconciliation, decide, distance};

/// How long one physics step is, in seconds.
///
/// The simulation runs at a fixed rate whatever the frame rate is: a
/// player who walks at four blocks a second walks at four blocks a
/// second on a slow machine and on a fast one.
///
/// It is also the rate the **server** runs at. One input is one tick
/// on both sides, which is what makes the client's replay land on the
/// server's answer instead of near it.
pub const FIXED_STEP: f32 = 1.0 / 60.0;

/// The direction the player wants to walk, in the horizontal plane.
///
/// Forward is where the camera looks, so the keys are in the camera's
/// frame: the player walks where they are looking, and strafes
/// sideways along the camera's right.
pub fn wish_direction(input: &Input, camera: &Camera) -> [f32; 2] {
    let forward = camera.forward();
    let right = camera.right();
    let mut wish = [0.0f32; 2];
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

/// The local player: a body, the ground it stands on, and the record of
/// what it has told the server.
pub struct LocalPlayer {
    physics: Physics,
    player: Player,
    /// The ground of each chunk, so a chunk that goes out of range can
    /// take its ground with it.
    ///
    /// This is the **shared** ground — the same one the server keeps —
    /// because the client and the server have to agree about where the
    /// ground is, or the player is pulled between two worlds.
    terrain: Grounds,
    /// The time left over from the last frame.
    accumulator: f32,
    /// What the client has sent, and what it thought each input would do.
    history: InputHistory,
    /// The inputs produced since the client last spoke to the server.
    unsent: Vec<PlayerInput>,
    /// The number of the next input.
    seq: u32,
    /// Whether the jump key was down last frame.
    jump_held: bool,
    /// Whether a jump is waiting for a tick to take it.
    jump_pending: bool,
    /// The camera's offset from the player, while a correction eases.
    offset: CameraOffset,
    /// Whether the client corrects its prediction at all.
    ///
    /// This is the negative control: a switch that turns the fix off,
    /// so the fix can be proved.
    reconcile: bool,
    /// What the client last did about a difference.
    last: Reconciliation,
    /// How far apart the client's prediction and the server's answer
    /// were, in blocks.
    error: f32,
}

impl LocalPlayer {
    /// Put a player into the world, with its feet at an exact place.
    ///
    /// The place is exact because the server owns the player: the
    /// client's prediction has to start where the server says the
    /// player is, or the two simulations begin apart and stay apart.
    pub fn at(feet: [f32; 3]) -> LocalPlayer {
        let mut physics = Physics::new();
        let player = Player::spawn_at_feet(&mut physics, feet);
        LocalPlayer {
            physics,
            player,
            terrain: Grounds::new(),
            accumulator: 0.0,
            history: InputHistory::default(),
            unsent: Vec::new(),
            seq: 0,
            jump_held: false,
            jump_pending: false,
            offset: CameraOffset::default(),
            reconcile: true,
            last: Reconciliation::Agreed,
            error: 0.0,
        }
    }

    /// Turn the reconciliation on or off.
    pub fn set_reconcile(&mut self, on: bool) {
        self.reconcile = on;
    }

    /// A chunk arrived: put its ground into the physics.
    pub fn on_chunk(&mut self, pos: ChunkPos, chunk: &western_world::chunk::Chunk) {
        if self.terrain.has(pos) {
            return;
        }
        self.terrain.put(&mut self.physics, pos, chunk);
    }

    /// A chunk changed: the ground under it changed too.
    ///
    /// The ground is the **collision**, and the blocks it is built from
    /// are the blocks the world is made of — so when a block is placed
    /// or broken, the ground has to be built again or the player walks
    /// through the block that is standing right there.
    ///
    /// The new ground goes in **before** the old ground comes out, so
    /// a player standing on the changed blocks is never standing on
    /// nothing for a frame: the new ground catches them, and then the
    /// old ground is taken away.
    pub fn on_chunk_edited(&mut self, pos: ChunkPos, chunk: &western_world::chunk::Chunk) {
        self.terrain.put(&mut self.physics, pos, chunk);
    }

    /// The height of the ground the client has for a column, in blocks.
    ///
    /// This is the **collision**, not the picture: the ground is built
    /// from the top of each column, so a block floating in the air
    /// makes the whole column solid. The server shares the
    /// simplification, which is what makes the two agree — and this is
    /// how you can see it.
    pub fn ground_height(&self, x: i32, z: i32) -> Option<f32> {
        self.terrain.height_at(x, z)
    }

    /// A chunk went out of range: take its ground away.
    pub fn on_chunk_gone(&mut self, pos: ChunkPos) {
        self.terrain.remove(&mut self.physics, pos);
    }

    /// Where the player's eyes are, as the camera sees them.
    ///
    /// The offset is the correction the camera is easing away, so this
    /// is not quite the physics — it is the physics, a moment ago.
    pub fn eye(&self) -> [f32; 3] {
        let eye = self.player.eye(&self.physics);
        let offset = self.offset.get();
        [eye[0] + offset[0], eye[1] + offset[1], eye[2] + offset[2]]
    }

    /// Where the player's feet are, as the physics has them.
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
    /// many steps happen, not how long each one is. Each step produces
    /// one **input** — one wish, one jump, one sprint — and the input
    /// is what the server is told, one input per server tick.
    pub fn update(&mut self, input: &Input, camera: &Camera, delta_seconds: f32) {
        let wish = wish_direction(input, camera);
        let sprint = input.keys.sprint;

        // The jump is an edge and not a state: holding the key down is
        // not a request to jump on every tick. The edge waits for a
        // tick to take it, so a frame that runs no ticks does not
        // swallow it.
        if input.keys.jump && !self.jump_held {
            self.jump_pending = true;
        }
        self.jump_held = input.keys.jump;

        self.accumulator += delta_seconds.min(0.25);
        while self.accumulator >= FIXED_STEP {
            self.seq += 1;
            let jump = self.jump_pending;
            self.jump_pending = false;

            let player_input = PlayerInput {
                seq: self.seq,
                wish,
                jump,
                sprint,
            };
            self.apply(&player_input);
            self.player.update(&mut self.physics, FIXED_STEP);

            // The prediction, and what it says about where the player
            // is. The comparison the reconciliation makes is between
            // this and the server's answer for the same input.
            let predicted = self.player.position(&self.physics);
            self.history.record(player_input, predicted);
            self.unsent.push(player_input);

            self.accumulator -= FIXED_STEP;
        }
    }

    /// The inputs produced since the client last spoke to the server.
    pub fn take_unsent(&mut self) -> Vec<PlayerInput> {
        std::mem::take(&mut self.unsent)
    }

    /// Put inputs back at the front of the queue.
    ///
    /// A request that did not reach the server has not been *sent*: the
    /// server has not seen those inputs, and the player it owns is
    /// still waiting for them. Dropping them would leave the two
    /// simulations permanently apart — the client would have applied
    /// inputs the server never heard of — so a failed request puts its
    /// inputs back and tries again.
    pub fn unsend(&mut self, inputs: &[PlayerInput]) {
        if inputs.is_empty() {
            return;
        }
        let mut restored = inputs.to_vec();
        restored.append(&mut self.unsent);
        self.unsent = restored;
    }

    /// How many inputs are still waiting for the server's answer.
    pub fn in_flight(&self) -> usize {
        self.history.in_flight()
    }

    /// The last input the client produced.
    pub fn produced(&self) -> u32 {
        self.history.produced()
    }

    /// The last input the server confirmed.
    pub fn acknowledged(&self) -> u32 {
        self.history.acknowledged()
    }

    /// The server has spoken: correct the prediction toward it.
    ///
    /// The correction is a rewind and a replay: the player's state is
    /// put back to the server's answer and the inputs the server has
    /// not seen are played again on top of it. The result is the
    /// prediction the client *should* have made, and the difference
    /// between it and the prediction it did make is what the camera
    /// eases away.
    pub fn reconcile(&mut self, state: &PlayerState) -> Reconciliation {
        // The fair comparison: the server's answer is about an input
        // the client has already produced, so the client's own answer
        // for that same input is what it is compared with.
        let error = self
            .history
            .predicted_at(state.last_input)
            .map(|predicted| distance(predicted, state.position))
            .unwrap_or(0.0);
        self.error = error;

        if !self.reconcile {
            // The negative control: the client hears the server and
            // does nothing about it. Its own guess is the only truth
            // the player has, and the two drift apart.
            self.history.acknowledge(state.last_input);
            self.last = Reconciliation::Ignored { error };
            return self.last;
        }

        let before = self.player.position(&self.physics);
        self.player.restore(
            &mut self.physics,
            state.position,
            state.velocity,
            state.grounded,
        );
        let pending = self.history.acknowledge(state.last_input);
        for sent in pending {
            self.apply(&sent.input);
            self.player.update(&mut self.physics, FIXED_STEP);
            // The replay is the client's own answer for this input, on
            // the corrected trajectory. The record has to say so.
            let position = self.player.position(&self.physics);
            self.history.repredict(sent.input.seq, position);
        }
        let after = self.player.position(&self.physics);

        self.last = decide(error);
        match self.last {
            // Too far to ease: the camera goes where the player is.
            Reconciliation::Snapped { .. } => self.offset.clear(),
            _ => {
                let shift = [
                    before[0] - after[0],
                    before[1] - after[1],
                    before[2] - after[2],
                ];
                self.offset.shifted(shift);
            }
        }
        self.last
    }

    /// Where the client's own prediction put the player after the input
    /// numbered `seq`.
    ///
    /// This is the client's own answer for a particular input, and it
    /// is what the server's answer for the *same* input is compared
    /// with. Comparing the server's answer with the client's answer
    /// for a *later* input compares two different moments and looks
    /// like a disagreement when there is none.
    pub fn predicted_at(&self, seq: u32) -> Option<[f32; 3]> {
        self.history.predicted_at(seq)
    }

    /// What the client last did about a difference.
    pub fn last_reconciliation(&self) -> Reconciliation {
        self.last
    }

    /// How far apart the prediction and the server's answer were.
    pub fn error(&self) -> f32 {
        self.error
    }

    /// Let the camera's correction ease away.
    pub fn ease(&mut self, delta_seconds: f32) {
        self.offset.decay(delta_seconds);
    }

    /// Apply an input to the prediction.
    fn apply(&mut self, input: &PlayerInput) {
        self.player.wish(input.wish);
        self.player.set_sprinting(input.sprint);
        if input.jump {
            self.player.jump();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Keys;

    /// A chunk whose ground is flat at the given height.
    fn flat_chunk(height: usize) -> western_world::chunk::Chunk {
        use western_world::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk};
        let mut blocks = vec![0u16; CHUNK_SIZE * CHUNK_HEIGHT * CHUNK_SIZE];
        for y in 0..=height {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    blocks[y * CHUNK_SIZE * CHUNK_SIZE + z * CHUNK_SIZE + x] = 1;
                }
            }
        }
        Chunk::from_flat(western_world::chunk::ChunkPos::new(0, 0), &blocks)
    }

    /// A flat chunk with one extra block on top of the column at (9, 8).
    fn chunk_with_a_block_at_9_21_8() -> western_world::chunk::Chunk {
        use western_world::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk};
        let mut blocks = vec![0u16; CHUNK_SIZE * CHUNK_HEIGHT * CHUNK_SIZE];
        for y in 0..=20 {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    blocks[y * CHUNK_SIZE * CHUNK_SIZE + z * CHUNK_SIZE + x] = 1;
                }
            }
        }
        blocks[21 * CHUNK_SIZE * CHUNK_SIZE + 8 * CHUNK_SIZE + 9] = 1;
        Chunk::from_flat(western_world::chunk::ChunkPos::new(0, 0), &blocks)
    }

    /// The bug, and the fix.
    ///
    /// The ground is the **collision**, and it is built from the blocks.
    /// When a block is placed or broken, the ground has to be built
    /// again — or the player walks straight through a block that is
    /// standing right there, and floats inside it.
    #[test]
    fn an_edited_chunk_brings_its_new_ground() {
        use western_world::chunk::ChunkPos;

        let mut player = LocalPlayer::at([8.5, 21.0, 8.5]);
        player.on_chunk(ChunkPos::new(0, 0), &flat_chunk(20));

        // The ground the client has: the top of the column.
        assert_eq!(player.ground_height(9, 8), Some(21.0));

        // The bug: the chunk changed, but the ground did not — so the
        // column the block was placed on is still 21 high, and the
        // player walks through the block.
        player.on_chunk(ChunkPos::new(0, 0), &chunk_with_a_block_at_9_21_8());
        assert_eq!(
            player.ground_height(9, 8),
            Some(21.0),
            "the ground followed an edit that did not come through the edit path"
        );

        // The fix: an edit brings its ground with it.
        player.on_chunk_edited(ChunkPos::new(0, 0), &chunk_with_a_block_at_9_21_8());
        assert_eq!(
            player.ground_height(9, 8),
            Some(22.0),
            "the block that was placed is not solid to the client"
        );

        // The other columns are untouched.
        assert_eq!(player.ground_height(1, 1), Some(21.0));
    }

    /// The air under a block that was placed is **air**.
    ///
    /// The ground used to be a solid column from the bottom of the
    /// world to the top of the column: so a block placed over a hole
    /// made the whole column solid, and an arch was a wall. The ground
    /// is a stack of **runs** now, so the air under a floating block is
    /// air, and a player can walk into it.
    #[test]
    fn the_air_under_a_placed_block_is_air() {
        use western_world::chunk::ChunkPos;

        // A chunk with the ground at 21, a hole dug out under the
        // column at (9, 8), and a block floating over the hole.
        let mut blocks = vec![0u16; 16 * 128 * 16];
        for y in 0..=20 {
            for z in 0..16 {
                for x in 0..16 {
                    blocks[y * 16 * 16 + z * 16 + x] = 1;
                }
            }
        }
        for y in 21..25 {
            blocks[y * 16 * 16 + 8 * 16 + 9] = 0;
        }
        blocks[25 * 16 * 16 + 8 * 16 + 9] = 1;
        let arch = western_world::chunk::Chunk::from_flat(ChunkPos::new(0, 0), &blocks);

        let mut player = LocalPlayer::at([8.4, 21.0, 8.5]);
        player.on_chunk(ChunkPos::new(0, 0), &arch);

        // The player walks into the hole beside the floating block.
        // Under the old model — one solid column to the top of the
        // highest block — the block made the whole column solid, and
        // the player walked into a wall.
        let mut input = Input::default();
        input.keys.forward = true;
        let camera = Camera::looking_at(
            glam::Vec3::new(8.4, 21.0, 8.5),
            glam::Vec3::new(9.4, 21.0, 8.5),
        );
        for _ in 0..120 {
            player.update(&input, &camera, 1.0 / 60.0);
        }

        let feet = player.position();
        assert!(
            feet[0] > 9.6,
            "the player should have walked under the block, but it is at x={}",
            feet[0]
        );
    }

    /// The negative control: a chunk that did not change leaves the
    /// ground alone, and the ground is not put in twice.
    #[test]
    fn a_chunk_that_did_not_change_leaves_the_ground_alone() {
        use western_world::chunk::ChunkPos;

        let mut player = LocalPlayer::at([8.5, 21.0, 8.5]);
        player.on_chunk(ChunkPos::new(0, 0), &flat_chunk(20));
        assert_eq!(player.ground_height(9, 8), Some(21.0));

        // The same chunk arriving again is not a change.
        player.on_chunk(ChunkPos::new(0, 0), &flat_chunk(20));
        assert_eq!(player.ground_height(9, 8), Some(21.0));

        // And the ground is still there: the player does not fall.
        let camera = Camera::default();
        for _ in 0..30 {
            player.update(&Input::default(), &camera, 1.0 / 60.0);
        }
        let resting = player.position()[1];
        assert!(
            (resting - 21.0).abs() < 0.2,
            "the player is not standing on the ground: {resting}"
        );
    }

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

    #[test]
    fn a_player_starts_exactly_where_it_is_put() {
        let player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let feet = player.position();
        assert!(
            (feet[0] - 8.0).abs() < 0.001
                && (feet[1] - 24.0).abs() < 0.001
                && (feet[2] - 8.0).abs() < 0.001,
            "the player is at {feet:?}"
        );
    }

    #[test]
    fn a_frame_produces_one_input_per_tick() {
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let camera = Camera::default();
        let input = Input::default();

        // Six ticks' worth of time.
        player.update(&input, &camera, 6.0 * FIXED_STEP);
        let unsent = player.take_unsent();
        assert_eq!(unsent.len(), 6, "six ticks, six inputs");
        assert_eq!(unsent[0].seq, 1);
        assert_eq!(unsent[5].seq, 6);
    }

    #[test]
    fn the_inputs_are_numbered_and_never_repeat() {
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let camera = Camera::default();
        let input = Input::default();

        player.update(&input, &camera, 3.0 * FIXED_STEP);
        let first = player.take_unsent();
        player.update(&input, &camera, 3.0 * FIXED_STEP);
        let second = player.take_unsent();

        assert_eq!(first[0].seq, 1);
        assert_eq!(second[0].seq, 4, "the numbering carries on");
        assert_eq!(player.produced(), 6);
    }

    #[test]
    fn a_jump_is_an_edge_and_not_a_state() {
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let camera = Camera::default();
        let mut input = Input::default();
        input.keys.jump = true;

        // The key is held down for a whole second: the player jumps
        // once, not sixty times.
        player.update(&input, &camera, 1.0);
        let unsent = player.take_unsent();
        let jumps = unsent.iter().filter(|i| i.jump).count();
        assert_eq!(
            jumps, 1,
            "the key was held for a second and jumped {jumps} times"
        );
    }

    #[test]
    fn a_jump_that_arrives_between_ticks_is_not_swallowed() {
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let camera = Camera::default();
        let mut input = Input::default();

        // A frame that runs no ticks at all — the key is pressed and
        // released between two frames.
        input.keys.jump = true;
        player.update(&input, &camera, 0.001);
        assert!(player.take_unsent().is_empty(), "no tick ran");

        player.update(&input, &camera, 2.0 * FIXED_STEP);
        let unsent = player.take_unsent();
        assert!(
            unsent.iter().any(|i| i.jump),
            "the jump was swallowed by the frame that ran no ticks"
        );
    }

    #[test]
    fn the_server_answer_is_taken_over_the_clients_own_guess() {
        // The negative control, in miniature: the client hears the
        // server and jumps to where the server says it is.
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let camera = Camera::default();
        let mut input = Input::default();
        input.keys.forward = true;

        player.update(&input, &camera, 1.0);
        let unsent = player.take_unsent();
        let last = unsent.last().expect("there were inputs").seq;

        // The server says the player is somewhere else entirely.
        let state = PlayerState {
            tick: 60,
            last_input: last,
            position: [20.0, 24.0, 8.0],
            velocity: [0.0, 0.0, 0.0],
            grounded: true,
        };
        let outcome = player.reconcile(&state);

        assert!(
            matches!(outcome, Reconciliation::Snapped { .. }),
            "{outcome:?}"
        );
        let feet = player.position();
        assert!(
            (feet[0] - 20.0).abs() < 0.01,
            "the player is at {feet:?} and the server said 20"
        );
    }

    #[test]
    fn a_client_that_does_not_reconcile_keeps_its_own_guess() {
        // The other half of the negative control: with the correction
        // switched off, the two disagree and the client stays where it
        // thinks it is.
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        player.set_reconcile(false);
        let camera = Camera::default();
        let mut input = Input::default();
        input.keys.forward = true;

        player.update(&input, &camera, 1.0);
        let unsent = player.take_unsent();
        let last = unsent.last().expect("there were inputs").seq;
        let before = player.position();

        let state = PlayerState {
            tick: 60,
            last_input: last,
            position: [20.0, 24.0, 8.0],
            velocity: [0.0, 0.0, 0.0],
            grounded: true,
        };
        let outcome = player.reconcile(&state);

        assert!(
            matches!(outcome, Reconciliation::Ignored { .. }),
            "the outcome was {outcome:?}"
        );
        let after = player.position();
        assert!(
            (after[0] - before[0]).abs() < 0.001,
            "the client moved to {after:?} and should not have"
        );
    }

    #[test]
    fn a_request_that_failed_is_sent_again() {
        // A request that did not reach the server has not been sent.
        // Dropping its inputs would leave the two simulations
        // permanently apart: the client would have applied inputs the
        // server never heard of.
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let camera = Camera::default();
        player.update(&Input::default(), &camera, 3.0 * FIXED_STEP);

        let lost = player.take_unsent();
        assert_eq!(lost.len(), 3, "three inputs were produced");

        // The request failed. The inputs go back.
        player.unsend(&lost);

        let again = player.take_unsent();
        assert_eq!(again.len(), 3, "the inputs were dropped instead of kept");
        assert_eq!(again[0].seq, lost[0].seq, "and they came back in order");
        assert_eq!(again[2].seq, lost[2].seq);
    }

    #[test]
    fn a_failed_request_keeps_its_place_in_the_queue() {
        // The inputs that failed have to go back *in front*: an input
        // that reaches the server after a later one would make the
        // server's order and the client's order disagree.
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let camera = Camera::default();
        player.update(&Input::default(), &camera, 3.0 * FIXED_STEP);

        let lost = player.take_unsent();
        player.update(&Input::default(), &camera, 3.0 * FIXED_STEP);
        player.unsend(&lost);

        let again = player.take_unsent();
        let numbers: Vec<u32> = again.iter().map(|input| input.seq).collect();
        assert_eq!(
            numbers,
            vec![1, 2, 3, 4, 5, 6],
            "the queue is out of order: {numbers:?}"
        );
    }

    #[test]
    fn a_correction_updates_the_clients_own_answers() {
        // After a correction the client's record holds the answers from
        // the corrected trajectory. If it did not, every later
        // disagreement would be measured against a trajectory the
        // client has already abandoned, and the error would never come
        // back down.
        let mut player = LocalPlayer::at([8.0, 24.0, 8.0]);
        let camera = Camera::default();
        let mut input = Input::default();
        input.keys.forward = true;

        player.update(&input, &camera, 1.0);
        let unsent = player.take_unsent();
        let last = unsent.last().expect("there were inputs").seq;

        // The server says the player is somewhere else entirely, and
        // has seen every input but the last.
        let state = PlayerState {
            tick: 60,
            last_input: last - 1,
            position: [20.0, 24.0, 8.0],
            velocity: [0.0, 0.0, 0.0],
            grounded: true,
        };
        player.reconcile(&state);

        // The client's own answer for the input the server has not
        // seen is now the replayed one: it starts from the server's
        // answer, not from the old guess.
        let replayed = player.predicted_at(last);
        assert!(
            replayed.is_some(),
            "the client's answer for the replayed input is missing"
        );
        let replayed = replayed.expect("there is an answer");
        assert!(
            replayed[0] > 19.0,
            "the replayed answer is {replayed:?} and does not start from the server's answer"
        );
    }
}
