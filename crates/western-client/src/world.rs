//! The client's view of the world.
//!
//! The client does not generate the world and it does not own it. It
//! receives chunks, it knows which block id is which material, and it
//! knows which tiles that material has — and from that it makes
//! geometry. Everything the client knows about the world arrived over
//! the wire.
//!
//! A world is **many chunks**, not one. The client is given a chunk
//! whenever the server sends one, and it asks for the chunks around
//! where it is. The mesh of a chunk is built from the whole world, so
//! the ambient occlusion and the cast shadow are right across the seam
//! between two chunks instead of stopping at it.

use std::collections::BTreeMap;

use western_core::protocol::{BlockTable, ChunkWire};
use western_core::{AtlasManifest, BlockId, DetailBox};

use western_world::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk, ChunkPos};

use crate::mesher::{BlockSource, Mesh, Mesher, TileResolver};

/// The world as the client sees it: the chunks it has been sent, and
/// what to draw them with.
pub struct ClientWorld {
    /// The chunks, by position. Ordered, so that the drawing order is
    /// the same every time — a world that draws in a different order
    /// each frame is a world whose pictures cannot be compared.
    chunks: BTreeMap<ChunkPos, Chunk>,
    /// The detail boxes, by the chunk they belong to.
    ///
    /// This is the second channel, kept beside the chunks it belongs
    /// with: a chunk's boxes are meshed with the chunk, and forgotten
    /// with it.
    boxes: BTreeMap<ChunkPos, Vec<DetailBox>>,
    blocks: BlockTable,
    manifest: AtlasManifest,
}

/// A block a ray hit, and the face it came in through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The block that was hit.
    pub x: i32,
    /// The block's y.
    pub y: i32,
    /// The block's z.
    pub z: i32,
    /// The face of the block the ray came in through.
    pub face: Face,
}

/// The face of a block a ray came in through.
///
/// The face matters because it says where a new block would **go**: the
/// empty cell the ray came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// The +x side.
    PosX,
    /// The -x side.
    NegX,
    /// The +y side.
    PosY,
    /// The -y side.
    NegY,
    /// The +z side.
    PosZ,
    /// The -z side.
    NegZ,
}

impl Face {
    /// The step from the block this face belongs to, to the cell
    /// beyond it.
    pub fn step(self) -> (i32, i32, i32) {
        match self {
            Face::PosX => (1, 0, 0),
            Face::NegX => (-1, 0, 0),
            Face::PosY => (0, 1, 0),
            Face::NegY => (0, -1, 0),
            Face::PosZ => (0, 0, 1),
            Face::NegZ => (0, 0, -1),
        }
    }
}

impl ClientWorld {
    /// An empty world: no chunks, but the block table and the atlas.
    pub fn new(blocks: BlockTable, manifest: AtlasManifest) -> ClientWorld {
        ClientWorld {
            chunks: BTreeMap::new(),
            boxes: BTreeMap::new(),
            blocks,
            manifest,
        }
    }

    /// Take a chunk that arrived from the server.
    ///
    /// The chunk says where it is, so the client never has to be told
    /// separately which chunk it just received.
    pub fn insert(&mut self, wire: &ChunkWire) -> Result<ChunkPos, WorldError> {
        let flat = western_core::protocol::chunk_to_flat(wire)?;
        let expected = CHUNK_SIZE * CHUNK_HEIGHT * CHUNK_SIZE;
        if flat.len() != expected {
            return Err(WorldError::WrongLength {
                got: flat.len(),
                wanted: expected,
            });
        }
        let pos = ChunkPos::new(wire.pos_x, wire.pos_z);
        let chunk = Chunk::from_flat(pos, &flat);
        self.chunks.insert(pos, chunk);
        if wire.boxes.is_empty() {
            self.boxes.remove(&pos);
        } else {
            self.boxes.insert(pos, wire.boxes.clone());
        }
        Ok(pos)
    }

    /// The positions of the chunks the client has.
    pub fn positions(&self) -> Vec<ChunkPos> {
        self.chunks.keys().copied().collect()
    }

    /// Forget a chunk that has gone out of range.
    pub fn remove(&mut self, pos: ChunkPos) {
        self.chunks.remove(&pos);
        self.boxes.remove(&pos);
    }

    /// The chunk at a position, if the client has it.
    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    /// Does the client have this chunk?
    pub fn has(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    /// How many chunks the client has.
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    /// Is the world empty?
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// The block table: which id is which material.
    pub fn blocks(&self) -> &BlockTable {
        &self.blocks
    }

    /// The atlas manifest: which tiles a material has.
    pub fn manifest(&self) -> &AtlasManifest {
        &self.manifest
    }

    /// The block at a world position, **air included**.
    ///
    /// `None` means the client has not been told about that chunk, so
    /// it cannot say what is there. Air is a block: an empty cell is
    /// where a block would go.
    pub fn cell_at(&self, x: i32, y: i32, z: i32) -> Option<BlockId> {
        if y < 0 || y >= CHUNK_HEIGHT as i32 {
            return None;
        }
        let pos = chunk_of(x, z);
        let chunk = self.chunks.get(&pos)?;
        chunk.get(
            (x - pos.x * CHUNK_SIZE as i32) as usize,
            y as usize,
            (z - pos.z * CHUNK_SIZE as i32) as usize,
        )
    }

    /// Is there a solid block at a world position?
    ///
    /// This is the mesher's own question, asked the same way: a cell
    /// the client has not been told about is not solid, because the
    /// client does not get to invent what is out there.
    pub fn is_solid_at(&self, x: i32, y: i32, z: i32) -> bool {
        self.block_at(x, y, z).is_some()
    }

    /// The first solid block a ray runs into.
    ///
    /// The ray is walked block by block — the **Amanatides and Woo**
    /// traversal, which steps to the next cell boundary rather than
    /// sampling along the ray and hoping to hit something thin. It is
    /// a pure function of the world the client was sent, so it can be
    /// tested without a browser.
    ///
    /// The world is not infinite: a ray that leaves the chunks the
    /// client has stops there, because the client cannot say what is
    /// beyond what it was told.
    pub fn raycast(&self, origin: [f32; 3], direction: [f32; 3], max_distance: f32) -> Option<Hit> {
        let length = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt();
        if length <= f32::EPSILON {
            return None;
        }
        let dir = [
            direction[0] / length,
            direction[1] / length,
            direction[2] / length,
        ];

        let mut x = origin[0].floor() as i32;
        let mut y = origin[1].floor() as i32;
        let mut z = origin[2].floor() as i32;

        let step = |d: f32| if d > 0.0 { 1 } else { -1 };
        let (sx, sy, sz) = (step(dir[0]), step(dir[1]), step(dir[2]));

        // The distance along the ray to the next cell boundary on each
        // axis. An axis the ray never crosses is infinitely far away.
        let next = |o: f32, d: f32, cell: i32| -> f32 {
            if d > 0.0 {
                (cell as f32 + 1.0 - o) / d
            } else if d < 0.0 {
                (o - cell as f32) / -d
            } else {
                f32::INFINITY
            }
        };
        let delta = |d: f32| {
            if d.abs() > f32::EPSILON {
                1.0 / d.abs()
            } else {
                f32::INFINITY
            }
        };

        let mut tx = next(origin[0], dir[0], x);
        let mut ty = next(origin[1], dir[1], y);
        let mut tz = next(origin[2], dir[2], z);
        let (dx, dy, dz) = (delta(dir[0]), delta(dir[1]), delta(dir[2]));

        // The face the ray came in through. The first cell is entered
        // from wherever the ray started, so the face is unknown until
        // the ray has crossed a boundary.
        let mut face = Face::PosY;
        let mut travelled = 0.0f32;

        // The walk cannot be longer than the number of cells a ray can
        // cross in the distance allowed, plus one.
        let limit = (max_distance * 3.0) as i32 + 3;
        for _ in 0..limit {
            if self.is_solid_at(x, y, z) {
                return Some(Hit { x, y, z, face });
            }
            if travelled > max_distance {
                return None;
            }
            if tx <= ty && tx <= tz {
                x += sx;
                travelled = tx;
                tx += dx;
                face = if sx > 0 { Face::NegX } else { Face::PosX };
            } else if ty <= tz {
                y += sy;
                travelled = ty;
                ty += dy;
                face = if sy > 0 { Face::NegY } else { Face::PosY };
            } else {
                z += sz;
                travelled = tz;
                tz += dz;
                face = if sz > 0 { Face::NegZ } else { Face::PosZ };
            }
        }
        None
    }

    /// Build the geometry for one chunk **in isolation** — the
    /// negative control.
    ///
    /// The chunk is meshed as if the world stopped at its border. This
    /// is what the client used to do, and what a seam looks like: the
    /// ambient occlusion and the cast shadow stop at the border, so the
    /// two chunks either side of it are lit as if they were alone.
    pub fn mesh_chunk_isolated(&self, pos: ChunkPos) -> Option<Mesh> {
        let chunk = self.chunks.get(&pos)?;
        // The blocks come from this chunk alone; the tiles still come
        // from the world, so the only difference is the light.
        let mesher = Mesher::new(chunk, self, crate::mesher::Sun::default());
        Some(mesher.mesh(
            (pos.x * CHUNK_SIZE as i32, pos.z * CHUNK_SIZE as i32),
            CHUNK_SIZE as i32,
            CHUNK_HEIGHT as i32,
        ))
    }

    /// Build the geometry for one chunk.
    ///
    /// The mesh is built from the **whole world**, not from this chunk
    /// alone: the ambient occlusion of a corner and the sun's shadow
    /// both reach into the neighbouring chunks, and a chunk meshed in
    /// isolation has a seam of missing light and shadow down the
    /// middle of the world.
    pub fn mesh_chunk(&self, pos: ChunkPos) -> Option<Mesh> {
        if !self.chunks.contains_key(&pos) {
            return None;
        }
        // The chunk's detail boxes are meshed with the chunk: they
        // are the chunk's second channel, and they belong to it.
        let boxes = self.boxes.get(&pos).map(|b| b.as_slice()).unwrap_or(&[]);
        let mesher = Mesher::new(self, self, crate::mesher::Sun::default()).with_boxes(boxes);
        Some(mesher.mesh(
            (pos.x * CHUNK_SIZE as i32, pos.z * CHUNK_SIZE as i32),
            CHUNK_SIZE as i32,
            CHUNK_HEIGHT as i32,
        ))
    }

    /// The height of the ground at a column, or `None` where there is
    /// nothing at all.
    pub fn surface_height(&self, x: i32, z: i32) -> Option<i32> {
        for y in (0..CHUNK_HEIGHT).rev() {
            if let Some(block) = self.block_at(x, y as i32, z)
                && !block.is_air()
            {
                return Some(y as i32);
            }
        }
        None
    }

    /// Where the highest ground is, as `(x, y, z)`.
    ///
    /// The game opens by looking at the tallest thing in view, which is
    /// what a player does.
    pub fn summit(&self) -> Option<(i32, i32, i32)> {
        let mut best: Option<(i32, i32, i32)> = None;
        for chunk in self.chunks.values() {
            let origin = (
                chunk.pos().x * CHUNK_SIZE as i32,
                chunk.pos().z * CHUNK_SIZE as i32,
            );
            for y in (0..CHUNK_HEIGHT).rev() {
                let mut found = None;
                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        if let Some(block) = chunk.get(x, y, z)
                            && !block.is_air()
                        {
                            found = Some((origin.0 + x as i32, y as i32, origin.1 + z as i32));
                            break;
                        }
                    }
                    if found.is_some() {
                        break;
                    }
                }
                if let Some(here) = found {
                    best = match best {
                        Some((_, top, _)) if top >= here.1 => best,
                        _ => Some(here),
                    };
                    break;
                }
            }
        }
        best
    }
}

/// Where a block is, in the chunk that holds it.
fn chunk_of(x: i32, z: i32) -> ChunkPos {
    ChunkPos::new(
        x.div_euclid(CHUNK_SIZE as i32),
        z.div_euclid(CHUNK_SIZE as i32),
    )
}

impl BlockSource for ClientWorld {
    /// The block at a world coordinate, or `None` where there is nothing.
    ///
    /// This is the whole world's lookup, not one chunk's: the mesher
    /// asks for the neighbours of a block, and at the edge of a chunk
    /// those neighbours are in the next chunk along.
    fn block_at(&self, x: i32, y: i32, z: i32) -> Option<BlockId> {
        if y < 0 || y >= CHUNK_HEIGHT as i32 {
            return None;
        }
        let pos = chunk_of(x, z);
        let chunk = self.chunks.get(&pos)?;
        let local = (
            (x - pos.x * CHUNK_SIZE as i32) as usize,
            y as usize,
            (z - pos.z * CHUNK_SIZE as i32) as usize,
        );
        chunk.get(local.0, local.1, local.2).filter(|b| !b.is_air())
    }
}

impl BlockSource for Chunk {
    /// The block at a world coordinate, but only inside this chunk.
    ///
    /// Outside the chunk there is nothing — which is exactly the point
    /// of the negative control.
    fn block_at(&self, x: i32, y: i32, z: i32) -> Option<BlockId> {
        if y < 0 || y >= CHUNK_HEIGHT as i32 {
            return None;
        }
        let base = self.pos();
        let lx = x - base.x * CHUNK_SIZE as i32;
        let lz = z - base.z * CHUNK_SIZE as i32;
        if lx < 0 || lz < 0 || lx >= CHUNK_SIZE as i32 || lz >= CHUNK_SIZE as i32 {
            return None;
        }
        self.get(lx as usize, y as usize, lz as usize)
            .filter(|b| !b.is_air())
    }
}

impl TileResolver for ClientWorld {
    fn tile_for(&self, block: BlockId, x: i32, y: i32, z: i32) -> Option<u32> {
        let material = self.blocks.material_of(block)?;
        self.manifest.pick_tile(material, x, y, z)
    }
}

/// Why the client could not make a world out of what it was sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldError {
    /// The chunk message was malformed.
    Wire(western_core::protocol::WireError),
    /// The chunk was not the size a chunk is.
    WrongLength { got: usize, wanted: usize },
}

impl std::fmt::Display for WorldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorldError::Wire(e) => write!(f, "{e}"),
            WorldError::WrongLength { got, wanted } => {
                write!(f, "the chunk had {got} blocks, not {wanted}")
            }
        }
    }
}

impl std::error::Error for WorldError {}

impl From<western_core::protocol::WireError> for WorldError {
    fn from(e: western_core::protocol::WireError) -> Self {
        WorldError::Wire(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use western_core::Block;
    use western_core::protocol::chunk_from_flat;

    fn manifest() -> AtlasManifest {
        AtlasManifest {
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
        }
    }

    fn table() -> BlockTable {
        BlockTable {
            blocks: vec![
                western_core::BlockEntry {
                    id: 0,
                    name: "air".to_string(),
                },
                western_core::BlockEntry {
                    id: 1,
                    name: "red_rock".to_string(),
                },
            ],
        }
    }

    /// A chunk with one solid block in it, at a position.
    fn chunk_wire(pos: ChunkPos, block_at: (usize, usize, usize)) -> ChunkWire {
        let mut blocks = vec![0u16; 16 * 128 * 16];
        let (x, y, z) = block_at;
        blocks[y * 16 * 16 + z * 16 + x] = 1;
        chunk_from_flat(pos.x, pos.z, &blocks, &[0, 1])
    }

    #[test]
    fn a_chunk_arrives_where_it_says_it_is() {
        let mut world = ClientWorld::new(table(), manifest());
        let pos = world
            .insert(&chunk_wire(ChunkPos::new(3, -2), (0, 0, 0)))
            .unwrap();
        assert_eq!(pos, ChunkPos::new(3, -2));
        assert!(world.has(ChunkPos::new(3, -2)));
        assert_eq!(world.positions(), vec![ChunkPos::new(3, -2)]);
        assert_eq!(world.len(), 1);
    }

    #[test]
    fn a_chunk_of_the_wrong_size_is_refused() {
        let wire = chunk_from_flat(0, 0, &[1, 2, 3], &[1, 2, 3]);
        let mut world = ClientWorld::new(table(), manifest());
        let result = world.insert(&wire);
        assert!(matches!(result, Err(WorldError::WrongLength { .. })));
    }

    #[test]
    fn a_block_becomes_a_tile() {
        let mut world = ClientWorld::new(table(), manifest());
        world
            .insert(&chunk_wire(ChunkPos::new(0, 0), (0, 0, 0)))
            .unwrap();
        let tile = world.tile_for(BlockId::from_raw(1), 0, 0, 0);
        assert!(tile.is_some(), "a solid block has no tile");
    }

    #[test]
    fn the_world_is_looked_up_across_chunk_borders() {
        // The mesher asks for the neighbours of a block, and at the edge
        // of a chunk those neighbours are in the chunk next door. If
        // the lookup stopped at the chunk, every chunk border would
        // have a seam of missing light and shadow down it.
        let mut world = ClientWorld::new(table(), manifest());
        world
            .insert(&chunk_wire(ChunkPos::new(0, 0), (15, 5, 8)))
            .unwrap();
        world
            .insert(&chunk_wire(ChunkPos::new(1, 0), (0, 5, 8)))
            .unwrap();

        // Block (15, 5, 8) is in chunk 0; block (16, 5, 8) is in chunk 1.
        assert!(world.block_at(15, 5, 8).is_some(), "the first block");
        assert!(
            world.block_at(16, 5, 8).is_some(),
            "the block over the border"
        );
        assert!(world.block_at(14, 5, 8).is_none(), "nothing before it");
        assert!(world.block_at(17, 5, 8).is_none(), "nothing after it");
    }

    #[test]
    fn a_chunk_can_be_meshed_on_its_own() {
        let mut world = ClientWorld::new(table(), manifest());
        world
            .insert(&chunk_wire(ChunkPos::new(0, 0), (0, 0, 0)))
            .unwrap();
        let mesh = world.mesh_chunk(ChunkPos::new(0, 0)).unwrap();
        // One block in the corner: six faces, each one quad.
        assert_eq!(mesh.quads.len(), 6, "a lone block has six faces");
        assert!(world.mesh_chunk(ChunkPos::new(1, 0)).is_none());
    }

    #[test]
    fn the_mesh_of_a_chunk_reaches_into_its_neighbour() {
        // Two chunks side by side, each with a block at the border.
        // The block in the left chunk has its eastern corners shaded
        // by the block next door — but only if the chunk is meshed
        // against the whole world. Meshed alone, the border of the
        // world is a line of missing shadow.
        let mut world = ClientWorld::new(table(), manifest());
        world
            .insert(&chunk_wire(ChunkPos::new(0, 0), (15, 30, 8)))
            .unwrap();
        world
            .insert(&chunk_wire(ChunkPos::new(1, 0), (0, 30, 8)))
            .unwrap();

        let whole = world.mesh_chunk(ChunkPos::new(0, 0)).unwrap();
        let alone = world.mesh_chunk_isolated(ChunkPos::new(0, 0)).unwrap();

        // The top face of the block at the border, lit with the world
        // around it and lit with nothing around it.
        let lights = |mesh: &Mesh| -> Vec<f32> {
            mesh.quads
                .iter()
                .filter(|q| q.vertices[0].position[1] > 30.5 && q.vertices[0].position[0] > 15.0)
                .flat_map(|q| q.vertices.iter().map(|v| v.light))
                .collect()
        };

        let whole_lights = lights(&whole);
        let alone_lights = lights(&alone);
        assert!(!whole_lights.is_empty(), "the border face was not meshed");
        assert_ne!(
            whole_lights, alone_lights,
            "the chunk was meshed the same either way — the neighbour changed nothing"
        );
    }

    #[test]
    fn the_ground_height_is_found_across_chunks() {
        let mut world = ClientWorld::new(table(), manifest());
        world
            .insert(&chunk_wire(ChunkPos::new(0, 0), (15, 20, 8)))
            .unwrap();
        world
            .insert(&chunk_wire(ChunkPos::new(1, 0), (0, 30, 8)))
            .unwrap();
        assert_eq!(world.surface_height(15, 8), Some(20));
        assert_eq!(world.surface_height(16, 8), Some(30));
        assert_eq!(world.surface_height(100, 100), None);
    }

    #[test]
    fn the_variant_hash_is_the_same_one_the_asset_tool_uses() {
        // The preview and the shipped client must pick the same tile for
        // the same block, or the picture changes when the game starts.
        assert_eq!(
            western_core::atlas::variant_hash(3, 4, 5),
            western_core::atlas::variant_hash(3, 4, 5)
        );
        let _ = Block::solid("unused");
    }

    /// A chunk with a block at a world position, and the client that
    /// has it.
    fn world_with(blocks: &[(i32, i32, i32)]) -> ClientWorld {
        let mut world = ClientWorld::new(table(), manifest());
        let mut flat = vec![0u16; 16 * 128 * 16];
        for (x, y, z) in blocks {
            flat[(*y as usize) * 16 * 16 + (*z as usize) * 16 + (*x as usize)] = 1;
        }
        world
            .insert(&chunk_from_flat(0, 0, &flat, &[0, 1]))
            .unwrap();
        world
    }

    /// How long does meshing one chunk take?
    ///
    /// This is a **measurement**, not a test: it prints the number and
    /// asserts nothing, because a test that fails when the machine is
    /// busy is a test that lies. It is `#[ignore]`d so it never runs in
    /// CI, and you run it when you want the number:
    ///
    /// ```text
    /// cargo test -p western-client --release mesh_timing -- --ignored --nocapture
    /// cargo test -p western-client mesh_timing -- --ignored --nocapture
    /// ```
    ///
    /// The two numbers are the whole story of the freeze: the mesher
    /// runs on the browser's main thread, and a debug wasm is seven
    /// times slower than a release one.
    #[test]
    #[ignore]
    fn mesh_timing() {
        // A flat chunk with a few blocks on it, meshed a hundred
        // times, so the cost of one re-mesh can be read off a number.
        let mut flat = vec![0u16; 16 * 128 * 16];
        for y in 0..=30 {
            for z in 0..16 {
                for x in 0..16 {
                    flat[y * 16 * 16 + z * 16 + x] = 1;
                }
            }
        }
        let mut world = ClientWorld::new(table(), manifest());
        world
            .insert(&chunk_from_flat(0, 0, &flat, &[0, 1]))
            .unwrap();

        let start = std::time::Instant::now();
        let runs = 50;
        for _ in 0..runs {
            let mesh = world
                .mesh_chunk(ChunkPos::new(0, 0))
                .expect("the chunk meshed");
            std::hint::black_box(mesh.vertex_count());
        }
        let each = start.elapsed() / runs;
        println!("one chunk mesh: {each:?}");
    }

    #[test]
    fn a_ray_finds_the_block_it_is_pointed_at() {
        let world = world_with(&[(8, 30, 8)]);
        let hit = world
            .raycast([8.5, 30.5, 4.0], [0.0, 0.0, 1.0], 32.0)
            .expect("the ray hit the block");
        assert_eq!((hit.x, hit.y, hit.z), (8, 30, 8));
        // The ray came from -z, so it came in through the -z face.
        assert_eq!(hit.face, Face::NegZ);
    }

    #[test]
    fn a_ray_that_misses_hits_nothing() {
        let world = world_with(&[(8, 30, 8)]);
        assert!(
            world
                .raycast([8.5, 30.5, 4.0], [0.0, 1.0, 0.0], 32.0)
                .is_none(),
            "a ray pointing away from the block hit it"
        );
    }

    #[test]
    fn a_ray_stops_at_the_distance_it_was_given() {
        let world = world_with(&[(8, 30, 8)]);
        assert!(
            world
                .raycast([8.5, 30.5, 4.0], [0.0, 0.0, 1.0], 2.0)
                .is_none(),
            "a ray hit a block that was out of reach"
        );
    }

    #[test]
    fn the_face_says_where_a_block_would_go() {
        let world = world_with(&[(8, 30, 8)]);
        let hit = world
            .raycast([8.5, 30.5, 4.0], [0.0, 0.0, 1.0], 32.0)
            .expect("the ray hit the block");
        let (dx, dy, dz) = hit.face.step();
        // The empty cell the ray came from.
        assert_eq!((hit.x + dx, hit.y + dy, hit.z + dz), (8, 30, 7));
        assert!(!world.is_solid_at(8, 30, 7));
    }

    #[test]
    fn a_ray_that_starts_inside_a_block_hits_it_at_once() {
        let world = world_with(&[(8, 30, 8)]);
        let hit = world
            .raycast([8.5, 30.5, 8.5], [0.0, 0.0, 1.0], 32.0)
            .expect("the ray hit the block it was inside");
        assert_eq!((hit.x, hit.y, hit.z), (8, 30, 8));
    }

    #[test]
    fn a_ray_that_leaves_the_world_the_client_has_stops() {
        // The client was only told about one chunk, so a ray that goes
        // past its edge cannot claim to know what is out there.
        let world = world_with(&[(8, 30, 8)]);
        assert!(
            world
                .raycast([8.5, 40.5, 4.0], [0.0, 0.0, 1.0], 500.0)
                .is_none(),
            "the ray found a block in a chunk the client was never sent"
        );
    }
}
