//! Which chunks the client wants, and when their mesh must be rebuilt.
//!
//! This is the rule half of streaming, and it is deliberately not
//! browser code: it is plain Rust with plain tests, so the decisions
//! about what to fetch, what to keep and what to re-mesh can be
//! checked without a browser and without a server.
//!
//! The rules are:
//!
//! - The client wants the chunks in a square around where it is.
//! - It keeps one ring more than it wants, so a player walking does
//!   not make the world appear and disappear at every chunk border.
//! - A chunk's mesh is built from the whole world, so when a chunk
//!   arrives, its neighbours' meshes are out of date — but only until
//!   every neighbour is there. A chunk is re-meshed at most once after
//!   it first arrives.

/// How many chunks around the player are wanted, in every direction.
///
/// The haze is tied to this: the fog's job is to hide the edge of the
/// streamed world, so when the world streams further, the haze moves
/// out with it and the picture stays the same.
pub const STREAM_RADIUS: i32 = 2;

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use western_world::chunk::ChunkPos;

use crate::mesher::Mesh;
use crate::render::ChunkMesh;
use crate::world::ClientWorld;

/// How far the client looks, in chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkPlan {
    radius: i32,
}

impl ChunkPlan {
    /// A plan that keeps `radius` chunks around the centre in every
    /// direction.
    pub fn new(radius: i32) -> ChunkPlan {
        ChunkPlan {
            radius: radius.max(0),
        }
    }

    /// How many chunks around the centre the client wants.
    pub fn radius(&self) -> i32 {
        self.radius
    }

    /// Every chunk the client wants around a centre.
    ///
    /// Nearest first, so that the world fills in from the middle out
    /// rather than appearing at its edges.
    pub fn wanted(&self, center: ChunkPos) -> Vec<ChunkPos> {
        let mut wanted =
            Vec::with_capacity(((2 * self.radius + 1) * (2 * self.radius + 1)) as usize);
        for ring in 0..=self.radius {
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    // Only the edge of the ring: the middle was added
                    // by an earlier, smaller ring.
                    if dx.abs() != ring && dz.abs() != ring {
                        continue;
                    }
                    wanted.push(ChunkPos::new(center.x + dx, center.z + dz));
                }
            }
        }
        wanted
    }

    /// The chunks it wants but does not have.
    pub fn missing(&self, center: ChunkPos, have: &BTreeSet<ChunkPos>) -> Vec<ChunkPos> {
        self.wanted(center)
            .into_iter()
            .filter(|pos| !have.contains(pos))
            .collect()
    }

    /// The chunks it has but no longer wants.
    ///
    /// The ring it keeps is one wider than the ring it wants, so the
    /// world does not flicker at the border of what is loaded.
    pub fn droppable(&self, center: ChunkPos, have: &BTreeSet<ChunkPos>) -> Vec<ChunkPos> {
        let keep = self.radius + 1;
        have.iter()
            .copied()
            .filter(|pos| {
                let dx = (pos.x - center.x).abs();
                let dz = (pos.z - center.z).abs();
                dx > keep || dz > keep
            })
            .collect()
    }

    /// Does a chunk have all eight of its neighbours?
    ///
    /// A chunk without its neighbours is meshed with the world beyond
    /// it missing, which shows as a seam of wrong light along the
    /// border — so it is meshed again when the last neighbour arrives.
    pub fn is_complete(&self, pos: ChunkPos, have: impl Fn(ChunkPos) -> bool) -> bool {
        neighbours(pos).iter().all(|n| have(*n))
    }
}

/// One chunk's geometry, and the revision that says whether it is
/// current.
struct ChunkGeometry {
    revision: u64,
    mesh: Rc<Mesh>,
}

/// The client's geometry for the chunks it has.
///
/// The world arrives a chunk at a time, and a chunk's geometry depends
/// on its neighbours: the ambient occlusion of a corner and the sun's
/// shadow both reach across the border. So a chunk that arrives is
/// meshed at once, and the neighbours that were waiting for it are
/// meshed again — each of them exactly once, when the last of their
/// neighbours turns up.
pub struct Geometry {
    plan: ChunkPlan,
    meshes: BTreeMap<ChunkPos, ChunkGeometry>,
    /// The chunks whose mesh was built without all their neighbours.
    incomplete: BTreeSet<ChunkPos>,
    /// The chunks waiting to be meshed again, one per frame.
    pending: Vec<ChunkPos>,
    /// Bumped every time anything changes, so a caller can tell
    /// whether the list of chunks it is drawing is still current.
    generation: u64,
}

impl Geometry {
    /// An empty set of geometry.
    pub fn new(plan: ChunkPlan) -> Geometry {
        Geometry {
            plan,
            meshes: BTreeMap::new(),
            incomplete: BTreeSet::new(),
            pending: Vec::new(),
            generation: 0,
        }
    }

    /// A chunk has arrived: mesh it, and re-mesh any neighbour that
    /// was waiting for it.
    ///
    /// Returns the chunks whose geometry changed.
    pub fn on_chunk(&mut self, world: &ClientWorld, pos: ChunkPos) -> Vec<ChunkPos> {
        let mut changed = Vec::new();

        if let Some(mesh) = world.mesh_chunk(pos) {
            self.set_mesh(world, pos, mesh);
            changed.push(pos);
        }

        // A neighbour that was meshed without this chunk has a seam
        // down its border. Now that the chunk is here, it can be
        // meshed properly — once.
        //
        // What makes a chunk complete is the world's **data**, not what
        // has been meshed: a chunk's geometry depends on the blocks
        // around it, and those blocks arrive with their neighbours.
        for neighbour in neighbours(pos) {
            if !self.incomplete.contains(&neighbour) {
                continue;
            }
            let complete = self.plan.is_complete(neighbour, |p| world.has(p));
            if !complete {
                continue;
            }
            if let Some(mesh) = world.mesh_chunk(neighbour) {
                self.set_mesh(world, neighbour, mesh);
                self.incomplete.remove(&neighbour);
                changed.push(neighbour);
            }
        }

        changed
    }

    /// A chunk's blocks changed: re-mesh it **and its neighbours**.
    ///
    /// The neighbours matter. A chunk's mesh is built from the world
    /// around it, so the ambient occlusion and the cast shadow along
    /// its border belong to the blocks next door. Edit a block on the
    /// border and the neighbour's light is a lie until it is meshed
    /// again — the same seam the negative control measures, arriving
    /// from the other direction.
    pub fn on_chunk_edited(&mut self, world: &ClientWorld, pos: ChunkPos) -> Vec<ChunkPos> {
        let mut changed = Vec::new();

        // The edited chunk is meshed **at once**: the player must see
        // their own edit straight away.
        if let Some(mesh) = world.mesh_chunk(pos) {
            self.set_mesh(world, pos, mesh);
            changed.push(pos);
        }

        // The neighbours are **queued**, not meshed now. Four chunks of
        // re-meshing in one frame is a visible hitch — measured: the
        // edit's work came to 50ms in one frame — and the light along
        // a border settles in a frame or two anyway. So they are meshed
        // one per frame, and no frame pays for all of them at once.
        for neighbour in neighbours(pos) {
            if !world.has(neighbour) {
                continue;
            }
            if !self.pending.contains(&neighbour) {
                self.pending.push(neighbour);
            }
        }

        changed
    }

    /// Mesh one of the chunks that was waiting to be meshed.
    ///
    /// One chunk per frame: the work is the same, but no frame pays
    /// for all of it at once.
    pub fn drain_pending(&mut self, world: &ClientWorld) -> Option<ChunkPos> {
        let pos = self.pending.pop()?;
        if let Some(mesh) = world.mesh_chunk(pos) {
            self.set_mesh(world, pos, mesh);
        }
        Some(pos)
    }

    /// A chunk has gone: forget its geometry.
    pub fn on_chunk_gone(&mut self, pos: ChunkPos) {
        self.meshes.remove(&pos);
        self.incomplete.remove(&pos);
        self.generation += 1;
    }

    /// The geometry to draw, in a stable order.
    pub fn chunks(&self) -> Vec<ChunkMesh> {
        self.meshes
            .iter()
            .map(|(pos, geometry)| ChunkMesh {
                pos: *pos,
                revision: geometry.revision,
                mesh: geometry.mesh.clone(),
            })
            .collect()
    }

    /// Has anything changed since this was last asked?
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Mesh a chunk and remember it.
    fn set_mesh(&mut self, world: &ClientWorld, pos: ChunkPos, mesh: Mesh) {
        let complete = self.plan.is_complete(pos, |p| world.has(p));
        if !complete {
            self.incomplete.insert(pos);
        }
        self.generation += 1;
        self.meshes.insert(
            pos,
            ChunkGeometry {
                // A chunk that is re-meshed gets a new revision, so a
                // renderer can tell that the geometry changed even
                // when the number of quads did not.
                revision: self.generation,
                mesh: Rc::new(mesh),
            },
        );
    }
}

/// The eight chunks around a chunk.
pub fn neighbours(pos: ChunkPos) -> [ChunkPos; 8] {
    let mut out = Vec::with_capacity(8);
    for dz in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dz == 0 {
                continue;
            }
            out.push(ChunkPos::new(pos.x + dx, pos.z + dz));
        }
    }
    out.try_into().expect("eight neighbours")
}

/// The chunk a world coordinate is in.
pub fn chunk_at(x: i32, z: i32, chunk_size: i32) -> ChunkPos {
    ChunkPos::new(x.div_euclid(chunk_size), z.div_euclid(chunk_size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(positions: &[ChunkPos]) -> BTreeSet<ChunkPos> {
        positions.iter().copied().collect()
    }

    #[test]
    fn the_wanted_chunks_are_a_square_around_the_centre() {
        let plan = ChunkPlan::new(1);
        let wanted = plan.wanted(ChunkPos::new(0, 0));
        assert_eq!(wanted.len(), 9, "a radius of one is nine chunks");
        assert!(wanted.contains(&ChunkPos::new(0, 0)));
        assert!(wanted.contains(&ChunkPos::new(1, 1)));
        assert!(wanted.contains(&ChunkPos::new(-1, -1)));
        assert!(!wanted.contains(&ChunkPos::new(2, 0)), "not two away");
    }

    #[test]
    fn the_wanted_chunks_are_nearest_first() {
        let plan = ChunkPlan::new(2);
        let wanted = plan.wanted(ChunkPos::new(0, 0));
        assert_eq!(wanted[0], ChunkPos::new(0, 0), "the centre comes first");
        // The second ring starts at index 9 (the first nine are the
        // radius-one square).
        assert_eq!(wanted[9].x.abs().max(wanted[9].z.abs()), 2);
    }

    #[test]
    fn a_radius_of_two_is_twenty_five_chunks() {
        assert_eq!(ChunkPlan::new(2).wanted(ChunkPos::new(0, 0)).len(), 25);
        assert_eq!(ChunkPlan::new(3).wanted(ChunkPos::new(0, 0)).len(), 49);
    }

    #[test]
    fn the_missing_chunks_are_the_ones_it_does_not_have() {
        let plan = ChunkPlan::new(1);
        let have = set(&[ChunkPos::new(0, 0), ChunkPos::new(1, 0)]);
        let missing = plan.missing(ChunkPos::new(0, 0), &have);
        assert_eq!(missing.len(), 7);
        assert!(!missing.contains(&ChunkPos::new(0, 0)));
        assert!(!missing.contains(&ChunkPos::new(1, 0)));
    }

    #[test]
    fn a_chunk_it_has_but_does_not_want_is_only_dropped_once_it_is_really_far() {
        let plan = ChunkPlan::new(1);
        let have = set(&[
            ChunkPos::new(0, 0),
            ChunkPos::new(2, 0), // one ring beyond the wanted ring
            ChunkPos::new(5, 0), // well beyond it
        ]);
        let droppable = plan.droppable(ChunkPos::new(0, 0), &have);
        assert_eq!(droppable, vec![ChunkPos::new(5, 0)], "only the far one");
    }

    #[test]
    fn a_chunk_is_complete_when_all_eight_neighbours_are_there() {
        let plan = ChunkPlan::new(2);
        let centre = ChunkPos::new(0, 0);
        let mut have = set(&[centre]);
        assert!(!plan.is_complete(centre, |p| have.contains(&p)));

        for n in neighbours(centre) {
            have.insert(n);
        }
        assert!(plan.is_complete(centre, |p| have.contains(&p)));
    }

    #[test]
    fn a_chunk_has_eight_neighbours_and_no_more() {
        let n = neighbours(ChunkPos::new(0, 0));
        assert_eq!(n.len(), 8);
        assert!(!n.contains(&ChunkPos::new(0, 0)), "not itself");
        assert!(n.contains(&ChunkPos::new(1, 0)));
        assert!(n.contains(&ChunkPos::new(-1, -1)));
    }

    /// A chunk with one solid block in it.
    fn chunk_wire(pos: ChunkPos) -> western_core::protocol::ChunkWire {
        let mut blocks = vec![0u16; 16 * 128 * 16];
        blocks[10] = 1;
        western_core::protocol::chunk_from_flat(pos.x, pos.z, &blocks, &[0, 1])
    }

    fn world_with(chunks: &[ChunkPos]) -> ClientWorld {
        let mut world = ClientWorld::new(
            western_core::protocol::BlockTable {
                blocks: vec![
                    western_core::protocol::BlockEntry {
                        id: 0,
                        name: "air".to_string(),
                    },
                    western_core::protocol::BlockEntry {
                        id: 1,
                        name: "red_rock".to_string(),
                    },
                ],
            },
            western_core::AtlasManifest {
                atlas: "atlas.png".to_string(),
                tile_size: 32,
                gutter: 0,
                grid: 4,
                variants: 2,
                materials: vec![western_core::MaterialEntry {
                    name: "red_rock".to_string(),
                    description: String::new(),
                    tiles: vec![0, 1],
                    transparent: false,
                    allows_green: false,
                }],
            },
        );
        for pos in chunks {
            world.insert(&chunk_wire(*pos)).unwrap();
        }
        world
    }

    #[test]
    fn a_chunk_that_arrives_is_meshed() {
        let mut geometry = Geometry::new(ChunkPlan::new(1));
        let world = world_with(&[ChunkPos::new(0, 0)]);

        let changed = geometry.on_chunk(&world, ChunkPos::new(0, 0));
        assert_eq!(changed, vec![ChunkPos::new(0, 0)]);
        assert_eq!(geometry.chunks().len(), 1);
        // One block, six faces.
        assert_eq!(geometry.chunks()[0].mesh.quads.len(), 6);
    }

    #[test]
    fn a_neighbour_is_meshed_again_when_the_last_one_arrives() {
        let mut geometry = Geometry::new(ChunkPlan::new(1));

        // The centre chunk arrives on its own: it cannot be meshed
        // properly, because its neighbours are not there yet.
        let mut world = world_with(&[ChunkPos::new(0, 0)]);
        geometry.on_chunk(&world, ChunkPos::new(0, 0));
        let first_revision = geometry.chunks()[0].revision;

        // Its neighbours arrive one at a time. It is re-meshed only
        // when the last of the eight is there.
        let mut last = None;
        for n in neighbours(ChunkPos::new(0, 0)) {
            world.insert(&chunk_wire(n)).unwrap();
            let changed = geometry.on_chunk(&world, n);
            if changed.contains(&ChunkPos::new(0, 0)) {
                last = Some(n);
            }
        }

        assert_eq!(last, Some(ChunkPos::new(1, 1)), "the last neighbour");
        let revision = geometry
            .chunks()
            .iter()
            .find(|chunk| chunk.pos == ChunkPos::new(0, 0))
            .unwrap()
            .revision;
        assert_ne!(revision, first_revision, "it was meshed again");
    }

    #[test]
    fn a_chunk_is_only_meshed_again_once() {
        let mut geometry = Geometry::new(ChunkPlan::new(1));
        let world = world_with(&[ChunkPos::new(0, 0)]);
        geometry.on_chunk(&world, ChunkPos::new(0, 0));

        let mut world = world_with(&[ChunkPos::new(0, 0)]);
        for n in neighbours(ChunkPos::new(0, 0)) {
            world.insert(&chunk_wire(n)).unwrap();
        }
        // Every neighbour is here at once: the centre is re-meshed
        // once, not once per neighbour.
        let mut remeshes = 0;
        for n in neighbours(ChunkPos::new(0, 0)) {
            let changed = geometry.on_chunk(&world, n);
            if changed.contains(&ChunkPos::new(0, 0)) {
                remeshes += 1;
            }
        }
        assert_eq!(remeshes, 1, "the centre was re-meshed {remeshes} times");
    }

    #[test]
    fn a_chunk_that_goes_away_forgets_its_geometry() {
        let mut geometry = Geometry::new(ChunkPlan::new(1));
        let world = world_with(&[ChunkPos::new(0, 0)]);
        geometry.on_chunk(&world, ChunkPos::new(0, 0));
        assert_eq!(geometry.chunks().len(), 1);

        geometry.on_chunk_gone(ChunkPos::new(0, 0));
        assert_eq!(geometry.chunks().len(), 0);
    }

    #[test]
    fn a_world_coordinate_is_in_the_right_chunk() {
        assert_eq!(chunk_at(0, 0, 16), ChunkPos::new(0, 0));
        assert_eq!(chunk_at(15, 15, 16), ChunkPos::new(0, 0));
        assert_eq!(chunk_at(16, 0, 16), ChunkPos::new(1, 0));
        assert_eq!(chunk_at(-1, -1, 16), ChunkPos::new(-1, -1));
    }
}
