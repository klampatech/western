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

/// A position or direction in simulation space.
pub type Vec3 = [f32; 3];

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
