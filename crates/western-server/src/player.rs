//! The authoritative player: the server's copy, and the tick that owns it.
//!
//! This is the heart of **D30**. The player used to be the client's
//! alone — the client simulated it and the server had never heard of
//! it, so the spec's "the client holds no authoritative state" check
//! stayed unticked. Now the server runs the player too, with the same
//! `western-sim` code the client runs, and the client reconciles
//! toward what the server says.
//!
//! Three rules hold the model together:
//!
//! - The server never takes a position from a client. It takes a
//!   **wish** — which way the player wants to walk — and decides what
//!   happens to it.
//! - The server advances a player only when it has an input for it,
//!   one input per tick. A player with no inputs is a player whose
//!   state is not defined, and freezing it is more honest than
//!   guessing.
//! - The client's inputs are numbered and the server says which one it
//!   consumed, so the client can replay exactly the inputs the server
//!   has not seen yet.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use western_core::BlockId;
use western_core::player::RemotePlayer;
use western_core::player::{
    BlockEdit, ChangedChunk, JoinReply, JoinRequest, PlayerInput, PlayerRoster, PlayerState,
    WorldRevisions,
};
use western_sim::{Grounds, Physics, Player, TickRate, Vec3};
use western_world::chunk::{CHUNK_SIZE, ChunkPos};

use crate::world::World;

/// How many chunks around the player the server keeps as physics.
///
/// One ring is enough for the player to stand on; a second ring means
/// the ground a player is about to walk onto is already there. The
/// player walks at most a few blocks a second, so this is never the
/// thing that is slow.
const TERRAIN_RADIUS: i32 = 2;

/// One client, and the player the server owns for it.
pub struct PlayerSession {
    /// The server's number for this client.
    pub id: u32,
    physics: Physics,
    player: Player,
    /// The ground of each chunk around the player, as physics.
    ///
    /// This is the **shared** ground — the same one the client keeps —
    /// because the client and the server have to agree about where the
    /// ground is, or the player is pulled between two worlds.
    terrain: Grounds,
    /// The inputs the client has sent that the server has not used.
    queue: VecDeque<PlayerInput>,
    /// The last input the server used.
    last_input: u32,
    /// The highest input the server has taken.
    ///
    /// An input the server has already taken is not taken again. A
    /// client whose request failed on the way out will send the same
    /// inputs a second time, and the second copy must not move the
    /// player twice.
    taken: u32,
    /// The tick the server is on for this player.
    tick: u64,
    /// How far this player's published position is shifted.
    ///
    /// This is the negative control: a switch that turns the authority
    /// off, so the authority can be proved. It shifts the **published**
    /// position and not the simulation, so the server still simulates
    /// the truth and simply reports something else.
    desync: f32,
    /// The server tick at which this client last sent an input.
    ///
    /// A client that closes its browser does not tell the server it
    /// has gone, so the server has to notice by itself that the
    /// inputs have stopped. See `STALE_TICKS`.
    last_seen: u64,
}

/// How many ticks a client may be quiet for before the server forgets
/// it.
///
/// Five seconds at the server's sixty ticks a second. Long enough that
/// a slow request or a browser tab in the background is not mistaken
/// for a departure, and short enough that a player who has closed the
/// tab is gone before anyone has walked to the middle of the road to
/// look at them.
const STALE_TICKS: u64 = 300;

impl PlayerSession {
    /// Put a player into the world at a column the client asked for.
    ///
    /// The client asks for a *column*; the server decides where in
    /// that column the player actually stands, and puts the ground
    /// under it before the player exists — a player spawned before the
    /// ground is a player that falls through the world.
    pub fn spawn(id: u32, world: &mut World, request: &JoinRequest) -> Option<PlayerSession> {
        let x = request.x.round() as i32;
        let z = request.z.round() as i32;
        let surface = world.surface_height(x, z)?;

        let mut physics = Physics::new();
        let mut terrain = Grounds::new();
        // The ground around the spawn, so the player has somewhere to
        // stand on its very first tick.
        let here = ChunkPos::new(
            x.div_euclid(CHUNK_SIZE as i32),
            z.div_euclid(CHUNK_SIZE as i32),
        );
        for dz in -TERRAIN_RADIUS..=TERRAIN_RADIUS {
            for dx in -TERRAIN_RADIUS..=TERRAIN_RADIUS {
                let pos = ChunkPos::new(here.x + dx, here.z + dz);
                terrain.put(&mut physics, pos, world.chunk(pos));
            }
        }

        // A block above the surface, so the player falls onto it
        // rather than starting inside it.
        let feet = [request.x, surface + 1.0, request.z];
        let player = Player::spawn_at_feet(&mut physics, feet);

        Some(PlayerSession {
            id,
            physics,
            player,
            terrain,
            queue: VecDeque::new(),
            last_input: 0,
            taken: 0,
            tick: 0,
            desync: request.desync,
            last_seen: 0,
        })
    }

    /// Take an input from the client.
    ///
    /// An input the server has already taken is ignored. A client
    /// whose request failed on the way out will try again, and the
    /// second copy of an input must not move the player twice.
    pub fn input(&mut self, input: PlayerInput) {
        if input.seq <= self.taken {
            return;
        }
        self.taken = input.seq;
        self.queue.push_back(input);
    }

    /// Rebuild the ground of one chunk, because its blocks changed.
    ///
    /// The ground under a player is a collider built from the blocks
    /// when they joined. If somebody digs a hole under them, that
    /// collider is a lie — and the server would be simulating a world
    /// that no longer exists. So an edit rebuilds the ground of the
    /// chunk it touched, for every player standing on it.
    fn rebuild_ground(&mut self, world: &mut World, pos: ChunkPos) {
        // Only a player who **has** the ground of that chunk needs it
        // rebuilt. A player who does not have it must not be given it:
        // the ground of a chunk the player has never been told about
        // is not the player's to stand on.
        if !self.terrain.has(pos) {
            return;
        }
        self.terrain.put(&mut self.physics, pos, world.chunk(pos));
    }

    /// Run one tick, if there is an input to run it on.
    ///
    /// Returns whether the player moved. A player with no input does
    /// not move: the server advances a player only when it knows what
    /// the player wants, and standing still is the honest answer to
    /// "no news".
    pub fn tick(&mut self, world: &mut World) -> bool {
        let Some(input) = self.queue.pop_front() else {
            return false;
        };
        self.last_input = input.seq;
        self.player.wish(input.wish);
        self.player.set_sprinting(input.sprint);
        if input.jump {
            self.player.jump();
        }
        self.player.update(&mut self.physics, 1.0 / 60.0);
        self.tick += 1;
        self.refresh_ground(world);
        true
    }

    /// Where the player actually is, as the server publishes it.
    pub fn state(&self) -> PlayerState {
        let feet = self.player.position(&self.physics);
        PlayerState {
            tick: self.tick,
            last_input: self.last_input,
            // The desync shifts the *published* position only.
            position: [feet[0] + self.desync, feet[1], feet[2]],
            velocity: self.player.velocity(&self.physics),
            grounded: self.player.grounded(),
        }
    }

    /// Where the player is, without the lie.
    pub fn true_position(&self) -> Vec3 {
        self.player.position(&self.physics)
    }

    /// Keep the ground around the player in step with where it is.
    fn refresh_ground(&mut self, world: &mut World) {
        let feet = self.player.position(&self.physics);
        let here = ChunkPos::new(
            (feet[0].floor() as i32).div_euclid(CHUNK_SIZE as i32),
            (feet[2].floor() as i32).div_euclid(CHUNK_SIZE as i32),
        );

        for dz in -TERRAIN_RADIUS..=TERRAIN_RADIUS {
            for dx in -TERRAIN_RADIUS..=TERRAIN_RADIUS {
                let pos = ChunkPos::new(here.x + dx, here.z + dz);
                if self.terrain.has(pos) {
                    continue;
                }
                self.terrain.put(&mut self.physics, pos, world.chunk(pos));
            }
        }

        // The ground that has fallen out of range goes back.
        let stale: Vec<ChunkPos> = self
            .terrain
            .positions()
            .into_iter()
            .filter(|pos| {
                (pos.x - here.x).abs() > TERRAIN_RADIUS || (pos.z - here.z).abs() > TERRAIN_RADIUS
            })
            .collect();
        for pos in stale {
            self.terrain.remove(&mut self.physics, pos);
        }
    }
}

/// What the server did with an edit a client asked for.
///
/// The three answers are three different things, and the client is told
/// which one it got: an edit that was **made**, an edit that was
/// **refused**, and an edit that could not be **written down**. The
/// last one is not the same as the second — the world did not change,
/// but the reason is the server's problem, not the client's.
#[derive(Debug)]
pub enum EditOutcome {
    /// The edit was made and written down. The chunk is the one the
    /// server changed.
    Saved(Vec<u8>),
    /// The server would not make the edit: the client is not in the
    /// session, the position is outside the world, or the edit was not a
    /// break or a place.
    Refused,
    /// The edit could not be written down, so the world did not change.
    /// The world file is what makes the hole real, and a hole that
    /// cannot be remembered is not a hole.
    NotSaved(String),
}

impl EditOutcome {
    /// Whether the edit was made.
    pub fn is_saved(&self) -> bool {
        matches!(self, EditOutcome::Saved(_))
    }

    /// Whether the server refused the edit.
    pub fn is_refused(&self) -> bool {
        matches!(self, EditOutcome::Refused)
    }

    /// The chunk the server changed, if it made the edit.
    pub fn chunk(&self) -> Option<&[u8]> {
        match self {
            EditOutcome::Saved(chunk) => Some(chunk),
            _ => None,
        }
    }
}

/// The server's world: the terrain, and the players it owns.
///
/// The terrain and the players are locked separately. Generating a
/// chunk is slow enough to notice and the players are ticked sixty
/// times a second, so a player tick must not wait behind a chunk
/// being made — and the two locks are always taken in the same order
/// (players, then terrain) so that two threads cannot hold one each
/// and wait for the other.
pub struct ServerWorld {
    world: Mutex<World>,
    players: Mutex<Players>,
    /// The length of one tick, in seconds.
    dt: f32,
}

/// The players in the session.
#[derive(Default)]
struct Players {
    sessions: HashMap<u32, PlayerSession>,
    next_id: u32,
    /// The server's own clock, in ticks.
    ///
    /// It is the clock the players are timed against, so a player can
    /// be told how long it has been since it last spoke.
    tick: u64,
}

impl ServerWorld {
    /// A server world with no players in it.
    pub fn new(world: World, tick_rate: TickRate) -> ServerWorld {
        ServerWorld {
            world: Mutex::new(world),
            players: Mutex::new(Players {
                sessions: HashMap::new(),
                next_id: 1,
                tick: 0,
            }),
            dt: tick_rate.tick_seconds(),
        }
    }

    /// A client has joined: give it a player.
    ///
    /// The reply carries the authoritative position, and the client's
    /// prediction starts there — not where the client thought it was
    /// going to start.
    pub fn join(&self, request: &JoinRequest) -> Option<JoinReply> {
        let mut players = self.players.lock().unwrap_or_else(|e| e.into_inner());
        let mut world = self.world.lock().unwrap_or_else(|e| e.into_inner());

        let id = players.next_id;
        players.next_id += 1;
        let mut session = PlayerSession::spawn(id, &mut world, request)?;
        // A player that has just joined has not spoken yet, but it is
        // here, so it is given the benefit of the doubt.
        session.last_seen = players.tick;
        let position = session.player.position(&session.physics);
        players.sessions.insert(id, session);
        Some(JoinReply { id, position })
    }

    /// A client has sent an input.
    pub fn input(&self, id: u32, input: PlayerInput) -> bool {
        let mut players = self.players.lock().unwrap_or_else(|e| e.into_inner());
        match players.sessions.get_mut(&id) {
            Some(player) => {
                player.input(input);
                true
            }
            None => false,
        }
    }

    /// Where a player is, as the server says.
    pub fn state(&self, id: u32) -> Option<PlayerState> {
        let players = self.players.lock().unwrap_or_else(|e| e.into_inner());
        players.sessions.get(&id).map(|player| player.state())
    }

    /// Every other player in the session.
    pub fn roster(&self, id: u32) -> PlayerRoster {
        let players = self.players.lock().unwrap_or_else(|e| e.into_inner());
        PlayerRoster {
            players: players
                .sessions
                .iter()
                .filter(|(other, _)| **other != id)
                .map(|(other, player)| RemotePlayer {
                    id: *other,
                    position: player.state().position,
                })
                .collect(),
        }
    }

    /// Run one tick of every player, and forget the ones that have gone.
    ///
    /// A client that closes its browser does not send a goodbye, so its
    /// player would stand in the street for ever. The client draws
    /// every other player as a box, so a town that three people have
    /// all walked away from looks like a town with three pale columns
    /// standing in the road.
    pub fn tick(&self) {
        let mut players = self.players.lock().unwrap_or_else(|e| e.into_inner());
        let mut world = self.world.lock().unwrap_or_else(|e| e.into_inner());
        players.tick += 1;
        let now = players.tick;
        for player in players.sessions.values_mut() {
            // A player that moved had an input, so it is still here.
            if player.tick(&mut world) {
                player.last_seen = now;
            }
        }
        // And a player that has stopped talking is not here any more.
        let cutoff = now.saturating_sub(STALE_TICKS);
        players
            .sessions
            .retain(|_, player| player.last_seen >= cutoff);
    }

    /// How many players are in the session.
    pub fn player_count(&self) -> usize {
        self.players
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sessions
            .len()
    }

    /// A client has asked for a block to change.
    ///
    /// The **server** changes it. The client says what it wants and the
    /// server is the only copy of the world, so the edit is applied
    /// here, to the chunk the server owns; the ground under any player
    /// standing on that chunk is rebuilt, because their collider was
    /// built from the old blocks; and the changed chunk comes back, so
    /// the client draws what the server decided rather than what it
    /// hoped for.
    pub fn edit(&self, id: u32, edit: &BlockEdit) -> EditOutcome {
        let mut players = self.players.lock().unwrap_or_else(|e| e.into_inner());
        let mut world = self.world.lock().unwrap_or_else(|e| e.into_inner());

        if !players.sessions.contains_key(&id) {
            return EditOutcome::Refused;
        }
        let block = BlockId::from_raw(edit.block);

        // The server decides what an edit **means**. Replacing a block
        // with another block is not an edit — it is a way to erase a
        // wall without breaking it — so only a break (solid to air) or
        // a place (air to solid) is allowed.
        let Some(existing) = world.block_at(edit.x, edit.y, edit.z) else {
            return EditOutcome::Refused;
        };
        if existing.is_air() == block.is_air() {
            return EditOutcome::Refused;
        }

        let (pos, _) = match world.set_block(edit.x, edit.y, edit.z, block) {
            Ok(Some(made)) => made,
            Ok(None) => return EditOutcome::Refused,
            // The edit could not be written down, so the world did not
            // change. The server says so rather than letting a client
            // believe in a hole that is not there.
            Err(why) => return EditOutcome::NotSaved(why.to_string()),
        };

        for session in players.sessions.values_mut() {
            session.rebuild_ground(&mut world, pos);
        }

        EditOutcome::Saved(world.wire(pos))
    }

    /// The world's revision, and the chunks that changed since the
    /// revision the client saw.
    ///
    /// This is how a client learns about somebody else's edit without
    /// the server pushing anything: it asks what is new, and the usual
    /// answer is nothing.
    pub fn revisions(&self, since: u64) -> WorldRevisions {
        let world = self.world.lock().unwrap_or_else(|e| e.into_inner());
        WorldRevisions {
            revision: world.revision(),
            changed: world
                .changed_since(since)
                .into_iter()
                .map(|(pos, revision)| ChangedChunk {
                    x: pos.x,
                    z: pos.z,
                    revision,
                })
                .collect(),
        }
    }

    /// The encoded chunk at a position, as it travels to a client.
    pub fn chunk_bytes(&self, pos: ChunkPos) -> Vec<u8> {
        let mut world = self.world.lock().unwrap_or_else(|e| e.into_inner());
        world.wire(pos)
    }

    /// Where a player is, without the lie.
    pub fn true_position(&self, id: u32) -> Option<Vec3> {
        let players = self.players.lock().unwrap_or_else(|e| e.into_inner());
        players
            .sessions
            .get(&id)
            .map(|player| player.true_position())
    }

    /// The length of one tick, in seconds.
    pub fn tick_seconds(&self) -> f32 {
        self.dt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use western_world::terrain::{TerrainMaterials, TerrainParams};

    fn materials() -> TerrainMaterials {
        TerrainMaterials {
            red_rock: western_core::BlockId::from_raw(1),
            cap_rock: western_core::BlockId::from_raw(2),
            red_rock_pale: western_core::BlockId::from_raw(3),
            red_rock_dark: western_core::BlockId::from_raw(4),
            red_dirt: western_core::BlockId::from_raw(5),
            sand: western_core::BlockId::from_raw(6),
            alkali_white: western_core::BlockId::from_raw(7),
            cracked_stone: western_core::BlockId::from_raw(8),
            water: western_core::BlockId::from_raw(9),
            dry_grass: western_core::BlockId::from_raw(10),
        }
    }

    fn server_world() -> ServerWorld {
        ServerWorld::new(
            World::new(materials(), TerrainParams::default()),
            TickRate::DEFAULT,
        )
    }

    fn request(x: f32, z: f32) -> JoinRequest {
        JoinRequest { x, z, desync: 0.0 }
    }

    fn input(seq: u32, wish: [f32; 2]) -> PlayerInput {
        PlayerInput {
            seq,
            wish,
            jump: false,
            sprint: false,
        }
    }

    #[test]
    fn a_client_that_joins_gets_a_player_and_an_authoritative_spawn() {
        let server = server_world();
        let reply = server.join(&request(8.0, 8.0)).expect("the player joins");
        assert_eq!(reply.id, 1);
        assert!(
            reply.position[1] > 1.0,
            "the player was put at y={}",
            reply.position[1]
        );
        assert_eq!(server.player_count(), 1);
    }

    #[test]
    fn a_player_does_not_move_until_it_has_an_input() {
        let server = server_world();
        server.join(&request(8.0, 8.0)).unwrap();
        let before = server.state(1).unwrap().position;

        server.tick();
        server.tick();
        let after = server.state(1).unwrap().position;
        assert_eq!(before, after, "a player with no input does not move");
    }

    #[test]
    fn an_input_moves_the_player_the_way_the_client_asked() {
        let server = server_world();
        server.join(&request(8.0, 8.0)).unwrap();
        let before = server.state(1).unwrap().position;

        for seq in 1..=60 {
            server.input(1, input(seq, [1.0, 0.0]));
        }
        for _ in 0..60 {
            server.tick();
        }

        let after = server.state(1).unwrap().position;
        assert!(
            after[0] - before[0] > 1.0,
            "the player moved {} blocks",
            after[0] - before[0]
        );
    }

    #[test]
    fn the_server_says_which_input_it_consumed() {
        let server = server_world();
        server.join(&request(8.0, 8.0)).unwrap();
        server.input(1, input(7, [1.0, 0.0]));
        server.tick();
        assert_eq!(server.state(1).unwrap().last_input, 7);
    }

    #[test]
    fn the_inputs_are_used_in_the_order_they_arrived() {
        let server = server_world();
        server.join(&request(8.0, 8.0)).unwrap();
        server.input(1, input(1, [1.0, 0.0]));
        server.input(1, input(2, [1.0, 0.0]));
        server.tick();
        assert_eq!(server.state(1).unwrap().last_input, 1);
        server.tick();
        assert_eq!(server.state(1).unwrap().last_input, 2);
    }

    #[test]
    fn an_input_the_server_has_already_taken_is_ignored() {
        // A client whose request failed on the way out sends the same
        // inputs again. The second copy must not move the player
        // twice, and the server must say it is still on the same input.
        let server = server_world();
        server.join(&request(8.0, 8.0)).unwrap();
        server.input(1, input(1, [1.0, 0.0]));
        server.tick();
        let after_first = server.state(1).unwrap().position;

        // The client did not hear the answer, and sends it all again.
        server.input(1, input(1, [1.0, 0.0]));
        server.input(1, input(2, [1.0, 0.0]));
        server.tick();
        server.tick();

        assert_eq!(
            server.state(1).unwrap().last_input,
            2,
            "the server is not on the input it should be"
        );
        let after_second = server.state(1).unwrap().position;
        let moved = (after_second[0] - after_first[0]).abs();
        assert!(
            moved < 0.2,
            "the player moved {moved} blocks on a duplicate input"
        );
    }

    /// A client that has walked away is forgotten.
    ///
    /// A client that closes its browser does not say goodbye, so the
    /// server has to notice by itself. If it does not, the player
    /// stands in the street for ever — and the client draws every
    /// other player as a box, so the town ends up with pale columns
    /// in the road that nobody is standing in.
    #[test]
    fn a_player_that_stops_talking_is_forgotten() {
        let server = server_world();
        let reply = server.join(&request(0.0, 0.0)).expect("the player joins");
        assert_eq!(server.player_count(), 1);

        // The client keeps talking: the player stays.
        for seq in 1..=(STALE_TICKS as u32 + 10) {
            server.input(reply.id, input(seq, [0.0, 0.0]));
            server.tick();
        }
        assert_eq!(server.player_count(), 1, "a talking player was forgotten");

        // And then it stops: after a while the server lets it go.
        for _ in 0..STALE_TICKS + 1 {
            server.tick();
        }
        assert_eq!(server.player_count(), 0, "a player that left is still here");
    }

    /// The roster does not hold a player that has gone.
    #[test]
    fn the_roster_forgets_a_player_that_has_gone() {
        let server = server_world();
        let gone = server.join(&request(0.0, 0.0)).expect("the player joins");
        let here = server.join(&request(4.0, 0.0)).expect("the player joins");
        assert_eq!(server.roster(here.id).players.len(), 1);

        for _ in 0..STALE_TICKS + 1 {
            server.tick();
        }
        assert!(
            server.roster(here.id).players.is_empty(),
            "a player that has gone is still on the roster"
        );
        assert!(server.state(gone.id).is_none());
    }

    #[test]
    fn a_roster_holds_the_other_players_and_not_the_one_asking() {
        let server = server_world();
        server.join(&request(8.0, 8.0)).unwrap();
        server.join(&request(20.0, 8.0)).unwrap();

        let first = server.roster(1);
        assert_eq!(first.players.len(), 1);
        assert_eq!(first.players[0].id, 2);

        let second = server.roster(2);
        assert_eq!(second.players.len(), 1);
        assert_eq!(second.players[0].id, 1);
    }

    #[test]
    fn an_unknown_client_has_no_state_and_no_roster() {
        let server = server_world();
        assert!(server.state(99).is_none());
        assert!(!server.input(99, input(1, [0.0, 0.0])));
    }

    #[test]
    fn the_desync_shifts_the_published_position_and_not_the_world() {
        let server = server_world();
        let mut lying = request(8.0, 8.0);
        lying.desync = 3.0;
        server.join(&lying).unwrap();

        let published = server.state(1).unwrap().position;
        let truth = server.true_position(1).expect("the player is there");
        assert!(
            (published[0] - truth[0] - 3.0).abs() < 1e-4,
            "the published position is {published:?} and the truth is {truth:?}"
        );
    }

    #[test]
    fn the_player_lands_on_the_ground_rather_than_falling_through_it() {
        let server = server_world();
        server.join(&request(8.0, 8.0)).unwrap();
        let spawn = server.state(1).unwrap().position;

        for seq in 1..=120 {
            server.input(1, input(seq, [0.0, 0.0]));
            server.tick();
        }

        let rest = server.state(1).unwrap().position;
        assert!(
            rest[1] < spawn[1],
            "the player was at {spawn:?} and is now at {rest:?}"
        );
        assert!(
            server.state(1).unwrap().grounded,
            "the player should be standing on the ground"
        );
    }

    #[test]
    fn an_edit_changes_the_block_the_server_owns() {
        let server = server_world();
        let reply = server.join(&request(8.0, 8.0)).expect("the player joined");
        let surface = server
            .world
            .lock()
            .unwrap()
            .surface_height(8, 8)
            .expect("there is ground at 8, 8") as i32;

        // Break the block the player is standing on.
        let edit = BlockEdit {
            x: 8,
            y: surface - 1,
            z: 8,
            block: 0,
        };
        let outcome = server.edit(reply.id, &edit);
        let chunk = outcome.chunk().expect("the server made the edit");

        // The chunk that comes back is the server's copy, and the block
        // is gone from it.
        let wire = western_core::protocol::ChunkWire::decode(chunk).expect("the chunk decoded");
        let flat = western_core::protocol::chunk_to_flat(&wire).expect("the chunk unpacked");
        let index = |x: usize, z: usize| x + z * 16 + (surface as usize - 1) * 16 * 16;
        assert_eq!(
            flat[index(8, 8)],
            0,
            "the server still has the block the client broke"
        );
    }

    #[test]
    fn an_edit_is_a_revision_and_the_client_asks_for_it() {
        let server = server_world();
        let reply = server.join(&request(8.0, 8.0)).expect("the player joined");

        // Nothing has changed yet.
        let before = server.revisions(0);
        assert_eq!(before.revision, 0);
        assert!(before.changed.is_empty());

        let edit = BlockEdit {
            x: 8,
            y: 30,
            z: 8,
            block: 3,
        };
        server
            .edit(reply.id, &edit)
            .chunk()
            .expect("the server made the edit");

        // The edit is reported once, and only to a client that has not
        // seen it.
        let after = server.revisions(0);
        assert_eq!(after.revision, 1);
        assert_eq!(after.changed.len(), 1);
        assert_eq!(after.changed[0].revision, 1);

        let seen = server.revisions(after.revision);
        assert!(
            seen.changed.is_empty(),
            "a client that has already seen the edit was told about it again"
        );
    }

    #[test]
    fn a_client_that_is_not_in_the_session_cannot_edit() {
        let server = server_world();
        server.join(&request(8.0, 8.0)).expect("the player joined");

        let edit = BlockEdit {
            x: 8,
            y: 30,
            z: 8,
            block: 3,
        };
        assert!(
            server.edit(9999, &edit).is_refused(),
            "a client that never joined changed the world"
        );
        assert_eq!(server.revisions(0).revision, 0);
    }

    #[test]
    fn an_edit_outside_the_world_is_refused() {
        let server = server_world();
        let reply = server.join(&request(8.0, 8.0)).expect("the player joined");

        let edit = BlockEdit {
            x: 8,
            y: 9999,
            z: 8,
            block: 3,
        };
        assert!(server.edit(reply.id, &edit).is_refused());
        assert_eq!(server.revisions(0).revision, 0);
    }

    #[test]
    fn an_edit_that_overwrites_a_block_is_refused() {
        let server = server_world();
        let reply = server.join(&request(8.0, 8.0)).expect("the player joined");

        // Find a solid block in the chunk.
        let surface = server
            .world
            .lock()
            .unwrap()
            .surface_height(8, 8)
            .expect("there is ground at 8, 8") as i32;

        // Replacing a solid block with another solid block is not an
        // edit: it is a way to erase a wall without breaking it.
        let overwrite = BlockEdit {
            x: 8,
            y: surface - 1,
            z: 8,
            block: 3,
        };
        assert!(
            server.edit(reply.id, &overwrite).is_refused(),
            "the server let a solid block be silently replaced"
        );
        assert_eq!(server.revisions(0).revision, 0);

        // Breaking it is fine.
        let break_it = BlockEdit {
            x: 8,
            y: surface - 1,
            z: 8,
            block: 0,
        };
        assert!(server.edit(reply.id, &break_it).is_saved());
        assert_eq!(server.revisions(0).revision, 1);

        // And placing into the hole it left is fine too.
        let fill_it = BlockEdit {
            x: 8,
            y: surface - 1,
            z: 8,
            block: 3,
        };
        assert!(server.edit(reply.id, &fill_it).is_saved());
        assert_eq!(server.revisions(0).revision, 2);
    }
}
