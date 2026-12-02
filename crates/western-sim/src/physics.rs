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

use western_world::chunk::{CHUNK_SIZE, Chunk, ChunkPos};

/// A position or direction in simulation space.
pub type Vec3 = [f32; 3];

/// The ground of one chunk, as physics.
pub struct Terrain {
    /// Where the chunk is in the world.
    pub pos: ChunkPos,
    /// The height of each column, row by row: `z * CHUNK_SIZE + x`.
    pub heights: Vec<f32>,
}

/// A terrain that has been put into a physics world, and can be taken
/// out of it again.
pub struct TerrainHandle {
    body: RigidBodyHandle,
    colliders: Vec<rapier3d::prelude::ColliderHandle>,
}

impl Terrain {
    /// The ground of a chunk, from the blocks in it.
    ///
    /// The height of a column is the top of its highest solid block:
    /// the player stands on the surface, and everything below it is
    /// solid ground.
    pub fn from_chunk(chunk: &Chunk) -> Terrain {
        let mut heights = Vec::with_capacity(CHUNK_SIZE * CHUNK_SIZE);
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                // The height of a column is the *top* of its highest
                // block: a block at y=21 makes the ground 22 high.
                let height = chunk.height_at(x, z).map(|h| (h + 1) as f32).unwrap_or(0.0);
                heights.push(height);
            }
        }
        Terrain {
            pos: chunk.pos(),
            heights,
        }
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
        let mut colliders = Vec::with_capacity(terrain.heights.len());
        for (index, height) in terrain.heights.iter().enumerate() {
            let column_x = index % CHUNK_SIZE;
            let column_z = index / CHUNK_SIZE;
            // A column with no ground in it has no collider.
            if *height <= 0.0 {
                continue;
            }
            let mut collider = ColliderBuilder::cuboid(0.5, height / 2.0, 0.5).build();
            collider.set_translation(vector([
                origin_x + column_x as f32 + 0.5,
                height / 2.0,
                origin_z + column_z as f32 + 0.5,
            ]));
            colliders.push(self.world.insert_collider(collider, Some(body)));
        }

        TerrainHandle { body, colliders }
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

    /// The height of the ground at a column, in blocks.
    ///
    /// This is the **collision**, not the picture: the ground is built
    /// from the top of each column, so a block floating in the air
    /// makes the whole column solid. The server shares the
    /// simplification, which is what makes the two agree — and this is
    /// how you can see it.
    pub fn height_at(&self, x: i32, z: i32) -> Option<f32> {
        let pos = ChunkPos::new(
            x.div_euclid(CHUNK_SIZE as i32),
            z.div_euclid(CHUNK_SIZE as i32),
        );
        let ground = self.terrain.get(&pos)?;
        let local_x = x.rem_euclid(CHUNK_SIZE as i32) as usize;
        let local_z = z.rem_euclid(CHUNK_SIZE as i32) as usize;
        // The heights are stored z-major: the column at (x, z) is at
        // `z * CHUNK_SIZE + x`.
        ground
            .terrain
            .heights
            .get(local_z * CHUNK_SIZE + local_x)
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_stale_handle_reports_nothing_rather_than_panicking() {
        let physics = Physics::new();
        assert!(physics.position(RigidBodyHandle::invalid()).is_none());
    }
}
