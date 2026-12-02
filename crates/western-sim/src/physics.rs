//! Physics — the Rapier-backed simulation of everything that moves.
//!
//! Decision **D12** settled on Rapier: one physics engine, in the one
//! language the core is already written in, running on both the server and
//! the client. That last part matters — the client predicts the local
//! player with *this same code* and reconciles against the server, so a
//! physics engine that only works on the server would mean the prediction
//! layer is a different simulation from the authoritative one.
//!
//! This module is a thin wrapper, deliberately. The point of it in the
//! scaffold is to prove the engine choice compiles, links and behaves, so
//! that the rest of the simulation is written against a known-good seam.

use rapier3d::prelude::{
    ColliderBuilder, PhysicsWorld as RapierWorld, RigidBodyBuilder, RigidBodyHandle, Vector,
};

use std::collections::HashMap;

use western_world::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk, ChunkPos};

/// A position or direction in simulation space.
pub type Vec3 = [f32; 3];

/// The ground of one chunk, as physics.
pub struct Terrain {
    /// Where the chunk is in the world.
    pub pos: ChunkPos,
    /// The columns of the chunk, row by row: `z * CHUNK_SIZE + x`.
    pub columns: Vec<Column>,
}

/// One solid run in a column: the blocks from `bottom` up to `top`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// The lowest block of the run.
    pub bottom: f32,
    /// The height of the top of the run: a run of the one block at
    /// y=21 has a bottom of 21 and a top of 22.
    pub top: f32,
}

/// A column of the ground: its solid runs, from the bottom up.
///
/// A column is **not** one solid thing from the bottom of the world to
/// its top. It is a stack of runs, with air in between — and that is
/// the difference between an arch and a wall. The legs of an arch are
/// runs, the space under the lintel is **air**, and the lintel is a run
/// of its own: so a player can walk under the arch, and can stand on a
/// block that floats.
pub struct Column {
    /// The solid runs, from the bottom of the column up.
    pub runs: Vec<Run>,
}

/// A terrain that has been put into a physics world, and can be taken
/// out of it again.
pub struct TerrainHandle {
    body: RigidBodyHandle,
    colliders: Vec<rapier3d::prelude::ColliderHandle>,
}

impl Terrain {
    /// The ground of a chunk, from the blocks in it.
    pub fn from_chunk(chunk: &Chunk) -> Terrain {
        let mut columns = Vec::with_capacity(CHUNK_SIZE * CHUNK_SIZE);
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                columns.push(Column::from_chunk(chunk, x, z));
            }
        }
        Terrain {
            pos: chunk.pos(),
            columns,
        }
    }
}

impl Column {
    /// The solid runs of one column of a chunk.
    ///
    /// The bottom run always reaches the bottom of the world: the
    /// ground is the floor, and a player who mines it out stands on
    /// the world floor rather than falling out of the world.
    fn from_chunk(chunk: &Chunk, x: usize, z: usize) -> Column {
        let mut runs = Vec::new();
        let mut start: Option<usize> = None;
        for y in 0..CHUNK_HEIGHT {
            let solid = chunk
                .get(x, y, z)
                .map(|block| !block.is_air())
                .unwrap_or(false);
            match (solid, start) {
                (true, None) => start = Some(y),
                (false, Some(from)) => {
                    runs.push(Run {
                        bottom: from as f32,
                        top: y as f32,
                    });
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(from) = start {
            runs.push(Run {
                bottom: from as f32,
                top: CHUNK_HEIGHT as f32,
            });
        }
        if let Some(first) = runs.first_mut() {
            first.bottom = 0.0;
        }
        Column { runs }
    }

    /// The height of the surface of the column: the top of its
    /// highest run.
    pub fn surface(&self) -> Option<f32> {
        self.runs.last().map(|run| run.top)
    }
}

/// The physics simulation for a session.
pub struct Physics {
    world: RapierWorld,
}

/// Rapier's world is not `Debug`, so this is hand-written rather than
/// derived — the body count is the useful part to print anyway.
impl std::fmt::Debug for Physics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Physics")
            .field("bodies", &self.world.bodies.len())
            .field("colliders", &self.world.colliders.len())
            .finish()
    }
}

impl Default for Physics {
    fn default() -> Self {
        Self::new()
    }
}

impl Physics {
    /// A physics world with ordinary downward gravity.
    pub fn new() -> Self {
        Self {
            world: RapierWorld::new(),
        }
    }

    /// Spawn a dynamic sphere — a dropped boulder, a rolling barrel, a
    /// thrown object — and return the handle to it.
    pub fn spawn_sphere(&mut self, position: Vec3, radius: f32) -> RigidBodyHandle {
        let body = RigidBodyBuilder::dynamic()
            .translation(vector(position))
            .build();
        let collider = ColliderBuilder::ball(radius).build();
        self.world.insert(body, collider).0
    }

    /// Spawn a fixed cuboid — terrain, a building, a wall. Fixed bodies do
    /// not move and cost nothing to simulate.
    pub fn spawn_static_cuboid(&mut self, half_extents: Vec3) -> RigidBodyHandle {
        let body = RigidBodyBuilder::fixed().build();
        let collider =
            ColliderBuilder::cuboid(half_extents[0], half_extents[1], half_extents[2]).build();
        self.world.insert(body, collider).0
    }

    /// Spawn a capsule — the player, or any body that stands upright.
    pub fn spawn_capsule(
        &mut self,
        position: Vec3,
        radius: f32,
        half_height: f32,
    ) -> RigidBodyHandle {
        let body = RigidBodyBuilder::dynamic()
            .translation(vector(position))
            // A player does not topple over, and it does not spin when
            // it walks into a wall.
            .lock_rotations()
            .build();
        let collider = ColliderBuilder::capsule_y(half_height, radius).build();
        self.world.insert(body, collider).0
    }

    /// Put the world's terrain into the physics.
    ///
    /// The terrain is a fixed body with one cuboid per column: the
    /// ground the player stands on, from the bottom of the world up to
    /// the surface. It is fixed, so it costs nothing to simulate — the
    /// world is not going anywhere.
    pub fn insert_terrain(&mut self, terrain: &Terrain) -> TerrainHandle {
        let body = RigidBodyBuilder::fixed().build();
        let origin_x = terrain.pos.x as f32 * CHUNK_SIZE as f32;
        let origin_z = terrain.pos.z as f32 * CHUNK_SIZE as f32;

        let body = self.world.insert_body(body);
        let mut colliders = Vec::with_capacity(terrain.columns.len());
        for (index, column) in terrain.columns.iter().enumerate() {
            let column_x = index % CHUNK_SIZE;
            let column_z = index / CHUNK_SIZE;
            // Each solid run of the column is one collider: the run of
            // the ground, the run of an arch's leg, the lintel over the
            // arch's head. The air between them is air.
            for run in &column.runs {
                let height = run.top - run.bottom;
                if height <= 0.0 {
                    continue;
                }
                let mut collider = ColliderBuilder::cuboid(0.5, height / 2.0, 0.5).build();
                collider.set_translation(vector([
                    origin_x + column_x as f32 + 0.5,
                    (run.bottom + run.top) / 2.0,
                    origin_z + column_z as f32 + 0.5,
                ]));
                colliders.push(self.world.insert_collider(collider, Some(body)));
            }
        }

        TerrainHandle { body, colliders }
    }

    /// How many colliders the world has.
    pub fn collider_count(&self) -> usize {
        self.world.colliders.len()
    }

    /// Take the terrain out of the physics again.
    pub fn remove_terrain(&mut self, handle: &TerrainHandle) {
        for collider in &handle.colliders {
            self.world.remove_collider(*collider);
        }
        self.world.remove_body(handle.body);
    }

    /// The velocity of a body.
    pub fn linvel(&self, handle: RigidBodyHandle) -> Option<Vec3> {
        self.world.bodies.get(handle).map(|body| {
            let v = body.linvel();
            [v.x, v.y, v.z]
        })
    }

    /// Set the velocity of a body — used to walk the player, and to
    /// correct a body the client predicted differently from the server.
    pub fn set_linvel(&mut self, handle: RigidBodyHandle, velocity: Vec3) -> bool {
        match self.world.bodies.get_mut(handle) {
            Some(body) => {
                body.set_linvel(vector(velocity), true);
                true
            }
            None => false,
        }
    }

    /// Advance the simulation by one step.
    pub fn step(&mut self) {
        self.world.step();
    }

    /// Where a body is right now, or `None` if the handle is stale.
    pub fn position(&self, handle: RigidBodyHandle) -> Option<Vec3> {
        self.world.bodies.get(handle).map(|body| {
            let t = body.translation();
            [t.x, t.y, t.z]
        })
    }

    /// Set where a body is. Used to correct a body the client predicted
    /// differently from the server.
    pub fn set_position(&mut self, handle: RigidBodyHandle, position: Vec3) -> bool {
        match self.world.bodies.get_mut(handle) {
            Some(body) => {
                body.set_translation(vector(position), true);
                true
            }
            None => false,
        }
    }
}

fn vector(v: Vec3) -> Vector {
    Vector::new(v[0], v[1], v[2])
}

/// The ground of the chunks around a player.
///
/// The ground is the **collision**: it is built from the blocks, so a
/// chunk whose blocks changed has to bring its ground with it, or the
/// player walks through a block that is standing right there.
///
/// The client and the server each keep a copy of the ground — and they
/// have to **agree**, or the player is pulled between two worlds and
/// the reconciliation spends its life fighting. So there is one of
/// these, in one place, and both use it.
#[derive(Default)]
pub struct Grounds {
    terrain: HashMap<ChunkPos, Ground>,
}

/// One chunk's ground: the heights it is built from, and the physics
/// that carries them.
struct Ground {
    terrain: Terrain,
    handle: TerrainHandle,
}

impl Grounds {
    /// An empty set of grounds.
    pub fn new() -> Grounds {
        Grounds {
            terrain: HashMap::new(),
        }
    }

    /// Put a chunk's ground into the physics, replacing whatever was
    /// there.
    ///
    /// The new ground goes in **before** the old ground comes out: a
    /// player standing on the changed blocks is never standing on
    /// nothing for a frame. The new ground catches them, and then the
    /// old ground is taken away.
    pub fn put(&mut self, physics: &mut Physics, pos: ChunkPos, chunk: &Chunk) {
        let terrain = Terrain::from_chunk(chunk);
        let handle = physics.insert_terrain(&terrain);
        let old = self.terrain.insert(pos, Ground { terrain, handle });
        if let Some(old) = old {
            physics.remove_terrain(&old.handle);
        }
    }

    /// Take a chunk's ground away.
    pub fn remove(&mut self, physics: &mut Physics, pos: ChunkPos) {
        if let Some(old) = self.terrain.remove(&pos) {
            physics.remove_terrain(&old.handle);
        }
    }

    /// Is there ground for this chunk?
    pub fn has(&self, pos: ChunkPos) -> bool {
        self.terrain.contains_key(&pos)
    }

    /// The chunks that have ground.
    pub fn positions(&self) -> Vec<ChunkPos> {
        self.terrain.keys().copied().collect()
    }

    /// The height of the surface at a column, in blocks.
    ///
    /// This is the top of the column's highest solid run — the ground
    /// the player stands on. The **collision** is the runs themselves,
    /// not this number: the air under an arch is air, and a block
    /// floating in the air is a platform you can stand on.
    pub fn height_at(&self, x: i32, z: i32) -> Option<f32> {
        let pos = ChunkPos::new(
            x.div_euclid(CHUNK_SIZE as i32),
            z.div_euclid(CHUNK_SIZE as i32),
        );
        let ground = self.terrain.get(&pos)?;
        let local_x = x.rem_euclid(CHUNK_SIZE as i32) as usize;
        let local_z = z.rem_euclid(CHUNK_SIZE as i32) as usize;
        // The columns are stored z-major: the column at (x, z) is at
        // `z * CHUNK_SIZE + x`.
        ground
            .terrain
            .columns
            .get(local_z * CHUNK_SIZE + local_x)
            .and_then(|column| column.surface())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use western_core::BlockId;

    #[test]
    fn a_spawned_body_is_where_it_was_put() {
        let mut physics = Physics::new();
        let handle = physics.spawn_sphere([1.0, 2.0, 3.0], 0.5);

        let position = physics.position(handle).expect("the body exists");
        assert!((position[0] - 1.0).abs() < 1e-5);
        assert!((position[1] - 2.0).abs() < 1e-5);
        assert!((position[2] - 3.0).abs() < 1e-5);
    }

    #[test]
    fn gravity_pulls_a_dynamic_body_down() {
        let mut physics = Physics::new();
        let handle = physics.spawn_sphere([0.0, 10.0, 0.0], 0.5);

        for _ in 0..60 {
            physics.step();
        }

        let after = physics.position(handle).expect("the body exists");
        assert!(
            after[1] < 10.0,
            "a dynamic body should have fallen, but it is at y={}",
            after[1]
        );
    }

    #[test]
    fn a_fixed_body_does_not_move() {
        let mut physics = Physics::new();
        let handle = physics.spawn_static_cuboid([1.0, 1.0, 1.0]);

        for _ in 0..60 {
            physics.step();
        }

        let after = physics.position(handle).expect("the body exists");
        assert!(
            after[1].abs() < 1e-5,
            "a fixed body must not move, but it is at y={}",
            after[1]
        );
    }

    #[test]
    fn a_body_can_be_teleported() {
        let mut physics = Physics::new();
        let handle = physics.spawn_sphere([0.0, 0.0, 0.0], 0.5);

        assert!(physics.set_position(handle, [5.0, 6.0, 7.0]));
        let position = physics.position(handle).expect("the body exists");
        assert!((position[0] - 5.0).abs() < 1e-5);
        assert!((position[1] - 6.0).abs() < 1e-5);
    }

    /// A chunk with a hole dug into one column, and a block floating
    /// over the hole: the arch.
    fn an_arch() -> Chunk {
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        // The ground: solid from 0 to 19, so the surface is at y=20.
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                for y in 0..20 {
                    chunk.set(x, y, z, BlockId::from_raw(1));
                }
            }
        }
        // The column at (8, 8) is dug out from 20 to 24, and a block
        // floats over the hole at 25: an arch.
        for y in 20..25 {
            chunk.set(8, y, 8, BlockId::from_raw(0));
        }
        chunk.set(8, 25, 8, BlockId::from_raw(1));
        chunk
    }

    /// The player's capsule, as the game spawns it.
    fn player_at(physics: &mut Physics, position: Vec3) -> RigidBodyHandle {
        physics.spawn_capsule(position, 0.3, 0.6)
    }

    #[test]
    fn the_air_under_an_arch_is_air() {
        let mut physics = Physics::new();
        let terrain = Terrain::from_chunk(&an_arch());
        physics.insert_terrain(&terrain);

        // A player in the hole beside the arch's column, walking into
        // the hole. Under the old model — one solid column to the top
        // of the highest block — the lintel made the whole column
        // solid, and the player walked into a wall.
        let player = player_at(&mut physics, [7.4, 21.0, 8.5]);
        for _ in 0..120 {
            // The game sets the walking velocity every tick, so the
            // player keeps pushing against the ground.
            physics.set_linvel(player, [3.0, 0.0, 0.0]);
            physics.step();
        }

        let after = physics.position(player).expect("the player exists");
        assert!(
            after[0] > 9.2,
            "the player should have walked under the arch, but it is at x={}",
            after[0]
        );
    }

    #[test]
    fn a_block_that_floats_is_a_platform() {
        let mut physics = Physics::new();
        let terrain = Terrain::from_chunk(&an_arch());
        physics.insert_terrain(&terrain);

        // A player dropped onto the floating block.
        let player = player_at(&mut physics, [8.5, 30.0, 8.5]);
        for _ in 0..120 {
            physics.step();
        }

        let after = physics.position(player).expect("the player exists");
        assert!(
            after[1] > 26.0 && after[1] < 27.5,
            "the player should have landed on the floating block, but it is at y={}",
            after[1]
        );
    }

    #[test]
    fn the_ground_still_holds_a_player() {
        let mut physics = Physics::new();
        let terrain = Terrain::from_chunk(&an_arch());
        physics.insert_terrain(&terrain);

        // A player dropped on the plain ground beside the arch.
        let player = player_at(&mut physics, [4.5, 30.0, 4.5]);
        for _ in 0..120 {
            physics.step();
        }

        let after = physics.position(player).expect("the player exists");
        assert!(
            (after[1] - 20.9).abs() < 0.2,
            "the player should have landed on the ground at y=20.9, but it is at y={}",
            after[1]
        );
    }

    #[test]
    fn the_ground_costs_one_collider_a_column() {
        // Flat ground: one collider a column, as before.
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                for y in 0..20 {
                    chunk.set(x, y, z, BlockId::from_raw(1));
                }
            }
        }
        let mut physics = Physics::new();
        physics.insert_terrain(&Terrain::from_chunk(&chunk));
        assert_eq!(physics.collider_count(), CHUNK_SIZE * CHUNK_SIZE);

        // The arch adds **one** collider — the lintel — and the space
        // under it is air, not a wall.
        let mut physics = Physics::new();
        physics.insert_terrain(&Terrain::from_chunk(&an_arch()));
        assert_eq!(physics.collider_count(), CHUNK_SIZE * CHUNK_SIZE + 1);
    }

    #[test]
    fn a_stale_handle_reports_nothing_rather_than_panicking() {
        let physics = Physics::new();
        assert!(physics.position(RigidBodyHandle::invalid()).is_none());
    }
}
