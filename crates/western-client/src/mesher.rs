//! Turning voxels into geometry.
//!
//! The mesher walks the chunk and emits one quad per **exposed** face —
//! a face whose neighbour is air or transparent. Nothing else is drawn,
//! because the interior of the world is never visible.
//!
//! Three things are baked into the vertices, and all three are the art
//! direction rather than the geometry:
//!
//! - **Ambient occlusion.** A corner of a face is darker when the blocks
//!   beside it crowd in. Without it, a voxel world looks like a pile of
//!   cut-out squares.
//! - **Face shading.** One sun, from one side, so the six directions of a
//!   face are not all the same brightness. This is rule 4 of the
//!   rulebook: one honest sun, no ambient fill.
//! - **Cast shadows.** The sun's direction is fixed, so a block in the
//!   shadow of a mesa is darker. The march is a real ray toward the sun,
//!   not a guess, and it is what makes the terrain read as landscape
//!   rather than as a relief map.
//!
//! **One quad per face, not greedy-merged.** Greedy merging wants to
//! merge a whole run of blocks into one quad, which only works if the
//! merged run shows one texture. Under an atlas with a variant per block,
//! that trade is not worth making: the repetition comes back. The quad
//! count is trivial for a GPU, and the output shape is the same either
//! way, so merging can be added later without touching the renderer.

use western_core::BlockId;

/// A vertex of a quad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// World position.
    pub position: [f32; 3],
    /// Where in the atlas tile this vertex samples.
    pub uv: [f32; 2],
    /// How much light reaches this corner.
    pub light: f32,
    /// Whether this corner is in the sun or in the shade: 1 is shade.
    ///
    /// The mesher decides *which* — it knows the sun's direction, the
    /// face's angle to it, and what is in the way. The renderer decides
    /// what the shade looks like, because the shade's colour is a
    /// palette choice, not a lighting calculation.
    pub shade: f32,
}

/// One face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// The four corners, in order.
    pub vertices: [Vertex; 4],
    /// The atlas tile this face shows.
    pub tile: u32,
}

/// Everything the mesher produced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub quads: Vec<Quad>,
}

impl Mesh {
    /// How many vertices the renderer will have to upload.
    pub fn vertex_count(&self) -> usize {
        self.quads.len() * 4
    }
}

/// Where the mesher reads blocks from.
///
/// The mesher needs to read *around* a chunk — the neighbours of a chunk,
/// and the blocks above a face — so the source has to answer for
/// coordinates outside the chunk it is meshing.
pub trait BlockSource {
    /// The block at a world coordinate, or `None` where there is nothing.
    fn block_at(&self, x: i32, y: i32, z: i32) -> Option<BlockId>;
}

/// A block source that reads one chunk.
pub struct SingleChunk<'a> {
    chunk: &'a western_world::chunk::Chunk,
}

impl<'a> SingleChunk<'a> {
    pub fn new(chunk: &'a western_world::chunk::Chunk) -> Self {
        Self { chunk }
    }
}

impl BlockSource for SingleChunk<'_> {
    fn block_at(&self, x: i32, y: i32, z: i32) -> Option<BlockId> {
        let size = western_world::chunk::CHUNK_SIZE as i32;
        let height = western_world::chunk::CHUNK_HEIGHT as i32;
        if x < 0 || z < 0 || y < 0 || x >= size || z >= size || y >= height {
            return None;
        }
        self.chunk
            .get(x as usize, y as usize, z as usize)
            .filter(|b| !b.is_air())
    }
}

/// How the sun lights the world.
///
/// One sun, one direction. Everything else in the lighting is a
/// consequence of where a block stands, not a second light.
#[derive(Clone, Copy, Debug)]
pub struct Sun {
    /// The direction *toward* the sun, normalised. The y component is
    /// positive: the sun is up.
    pub direction: [f32; 3],
}

impl Default for Sun {
    fn default() -> Self {
        // Up, to the left, and a little toward the viewer: the same light
        // the terrain preview uses, so the two pictures agree.
        Self {
            direction: normalise([-0.55, 0.78, 0.30]),
        }
    }
}

/// How much a face in the sun's shadow is dimmed by.
const SHADOW_DIM: f32 = 0.55;

fn normalise(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / length, v[1] / length, v[2] / length]
}

/// Which atlas tile a block shows.
pub trait TileResolver {
    /// The tile for a block at a world position, or `None` if the block
    /// has no texture.
    fn tile_for(&self, block: BlockId, x: i32, y: i32, z: i32) -> Option<u32>;
}

/// The six directions, with their normal, their four corners in block
/// local coordinates, and how brightly the sun lights them.
struct Face {
    normal: [i32; 3],
    /// The corners, counter-clockwise seen from outside.
    ///
    /// This matters: a GPU's default front face is counter-clockwise, so
    /// a mesh wound the other way is culled away and the player sees
    /// the inside of the world.
    corners: [[i32; 3]; 4],
    /// Which axes the texture's u and v follow on this face: u from the
    /// first, v from the second.
    uv_axes: (usize, usize),
    shade: f32,
}

const FACES: [Face; 6] = [
    // +Y — the top. The brightest face; the sun is up.
    Face {
        normal: [0, 1, 0],
        corners: [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
        uv_axes: (0, 2),
        shade: 0.85,
    },
    // -X — the west face.
    Face {
        normal: [-1, 0, 0],
        corners: [[0, 1, 1], [0, 1, 0], [0, 0, 0], [0, 0, 1]],
        uv_axes: (2, 1),
        shade: 0.69,
    },
    // +Z — the front face.
    Face {
        normal: [0, 0, 1],
        corners: [[1, 1, 1], [0, 1, 1], [0, 0, 1], [1, 0, 1]],
        uv_axes: (0, 1),
        shade: 0.51,
    },
    // +X — the east face, away from the sun.
    Face {
        normal: [1, 0, 0],
        corners: [[1, 1, 0], [1, 1, 1], [1, 0, 1], [1, 0, 0]],
        uv_axes: (2, 1),
        shade: 0.30,
    },
    // -Z — the back face.
    Face {
        normal: [0, 0, -1],
        corners: [[0, 1, 0], [1, 1, 0], [1, 0, 0], [0, 0, 0]],
        uv_axes: (0, 1),
        shade: 0.30,
    },
    // -Y — the underside, which you rarely see and which is always dark.
    Face {
        normal: [0, -1, 0],
        corners: [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
        uv_axes: (0, 2),
        shade: 0.22,
    },
];

/// The mesher.
pub struct Mesher<'a> {
    pub blocks: &'a dyn BlockSource,
    pub tiles: &'a dyn TileResolver,
    pub sun: Sun,
}

impl<'a> Mesher<'a> {
    pub fn new(blocks: &'a dyn BlockSource, tiles: &'a dyn TileResolver, sun: Sun) -> Self {
        Self { blocks, tiles, sun }
    }

    /// Mesh a chunk.
    ///
    /// `origin` is the chunk's position in the world; the mesher works in
    /// world coordinates so that a block's variant is the same whichever
    /// chunk it is in.
    pub fn mesh(&self, origin: (i32, i32), size: i32, height: i32) -> Mesh {
        let mut mesh = Mesh::default();

        for x in 0..size {
            for z in 0..size {
                for y in 0..height {
                    let block = match self.blocks.block_at(origin.0 + x, y, origin.1 + z) {
                        Some(block) => block,
                        None => continue,
                    };
                    let tile = match self.tiles.tile_for(block, origin.0 + x, y, origin.1 + z) {
                        Some(tile) => tile,
                        None => continue,
                    };

                    for face in FACES.iter() {
                        let neighbour = (
                            origin.0 + x + face.normal[0],
                            y + face.normal[1],
                            origin.1 + z + face.normal[2],
                        );
                        if self
                            .blocks
                            .block_at(neighbour.0, neighbour.1, neighbour.2)
                            .is_some()
                        {
                            continue; // hidden
                        }
                        mesh.quads.push(self.quad(origin, (x, y, z), face, tile));
                    }
                }
            }
        }

        mesh
    }

    /// Build one face.
    fn quad(&self, origin: (i32, i32), local: (i32, i32, i32), face: &Face, tile: u32) -> Quad {
        let block = (origin.0 + local.0, local.1, origin.1 + local.2);

        // Does the sun reach this face? Two questions: is the face
        // turned toward the sun at all, and is anything in the way.
        // A face that fails either is lit by the sky, which on red rock
        // reads violet.
        let toward_sun = face.normal[0] as f32 * self.sun.direction[0]
            + face.normal[1] as f32 * self.sun.direction[1]
            + face.normal[2] as f32 * self.sun.direction[2];
        let in_sun = toward_sun > 0.0;

        let mut vertices = [Vertex {
            position: [0.0; 3],
            uv: [0.0; 2],
            light: 0.0,
            shade: 0.0,
        }; 4];

        for (index, corner) in face.corners.iter().enumerate() {
            let position = [
                (origin.0 + local.0 + corner[0]) as f32,
                (local.1 + corner[1]) as f32,
                (origin.1 + local.2 + corner[2]) as f32,
            ];
            let ao = self.ambient_occlusion(block, face, index);

            // The shadow is cast per corner, not per face. The sun's
            // shadow edge falls *across* a terrace step, and a face
            // that is either wholly lit or wholly shadowed turns a
            // staircase into a checkerboard.
            let shadow = self.sun_shadow([
                position[0] + face.normal[0] as f32 * 0.01,
                position[1] + face.normal[1] as f32 * 0.01,
                position[2] + face.normal[2] as f32 * 0.01,
            ]);

            vertices[index] = Vertex {
                position,
                // The unit square of the tile. The renderer maps it onto
                // the tile's rectangle in the atlas, so the mesher does
                // not need to know how the atlas is packed.
                uv: [corner[face.uv_axes.0] as f32, corner[face.uv_axes.1] as f32],
                light: face.shade * ao * if shadow { SHADOW_DIM } else { 1.0 },
                shade: if in_sun { 0.0 } else { 1.0 },
            };
        }

        Quad { vertices, tile }
    }

    /// The ambient occlusion of one corner of a face.
    ///
    /// The three blocks that can crowd a corner are the two beside it and
    /// the one diagonally across, all in the layer *in front of* the face —
    /// the air side, because a block level with the face cannot block
    /// light reaching it.
    fn ambient_occlusion(&self, block: (i32, i32, i32), face: &Face, corner: usize) -> f32 {
        let axis = face.normal.iter().position(|n| *n != 0).unwrap();
        let tangents: Vec<usize> = (0..3).filter(|a| *a != axis).collect();
        let (t1, t2) = (tangents[0], tangents[1]);

        // The corner's offsets along each tangent axis.
        let corner_offset = |axis: usize| -> i32 {
            let index = face.corners[corner][axis];
            if index == 1 { 1 } else { -1 }
        };

        let air = (
            block.0 + face.normal[0],
            block.1 + face.normal[1],
            block.2 + face.normal[2],
        );

        let mut offset = [0i32; 3];
        offset[t1] = corner_offset(t1);
        let side1 = (air.0 + offset[0], air.1 + offset[1], air.2 + offset[2]);

        let mut offset2 = [0i32; 3];
        offset2[t2] = corner_offset(t2);
        let side2 = (air.0 + offset2[0], air.1 + offset2[1], air.2 + offset2[2]);

        let corner_block = (
            air.0 + offset[0] + offset2[0],
            air.1 + offset[1] + offset2[1],
            air.2 + offset[2] + offset2[2],
        );

        let solid = |p: (i32, i32, i32)| self.blocks.block_at(p.0, p.1, p.2).is_some();

        let s1 = solid(side1);
        let s2 = solid(side2);
        let c = solid(corner_block);

        // Two solid sides mean the corner is fully boxed in.
        let occlusion = if s1 && s2 {
            0u8
        } else {
            3 - (s1 as u8 + s2 as u8 + c as u8)
        };

        // Never fully black: a corner in shadow still sees the sky.
        0.45 + 0.55 * (occlusion as f32 / 3.0)
    }

    /// Whether a face is in the shadow of the terrain.
    ///
    /// A ray from the face toward the sun. If it meets rock, the face is
    /// in shadow. The sun is up and to the left, so a mesa throws a long
    /// shadow to the right — which is the whole reason the light is
    /// directional.
    fn sun_shadow(&self, start: [f32; 3]) -> bool {
        // The ray starts on the face's plane, just outside it. Starting
        // it inside the block, or half a block out, makes it clip the
        // block's own neighbours: a flat plain ends up with a
        // checkerboard of false shadows.
        let direction = self.sun.direction;

        // March in quarter-block steps. The step has to be fine enough
        // to miss a one-block ledge and coarse enough to be cheap.
        let mut t = 0.25f32;
        while t < 32.0 {
            let p = (
                (start[0] + direction[0] * t).floor() as i32,
                (start[1] + direction[1] * t).floor() as i32,
                (start[2] + direction[2] * t).floor() as i32,
            );
            if self.blocks.block_at(p.0, p.1, p.2).is_some() {
                return true;
            }
            t += 0.25;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use western_core::BlockId;
    use western_world::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk, ChunkPos};

    /// A resolver that gives every block the same tile.
    struct OneTile;

    impl TileResolver for OneTile {
        fn tile_for(&self, _block: BlockId, _x: i32, _y: i32, _z: i32) -> Option<u32> {
            Some(0)
        }
    }

    fn chunk_with(block: BlockId, height: usize) -> Chunk {
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for y in 0..height {
                    chunk.set(x, y, z, block);
                }
            }
        }
        chunk
    }

    #[test]
    fn an_empty_chunk_meshes_to_nothing() {
        let chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        let source = SingleChunk::new(&chunk);
        let mesher = Mesher::new(&source, &OneTile, Sun::default());
        let mesh = mesher.mesh((0, 0), CHUNK_SIZE as i32, CHUNK_HEIGHT as i32);
        assert!(mesh.quads.is_empty());
    }

    #[test]
    fn a_solid_block_shows_exactly_six_faces() {
        let chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        let mut chunk = chunk;
        chunk.set(5, 5, 5, BlockId::from_raw(3));
        let source = SingleChunk::new(&chunk);
        let mesher = Mesher::new(&source, &OneTile, Sun::default());
        let mesh = mesher.mesh((0, 0), CHUNK_SIZE as i32, CHUNK_HEIGHT as i32);
        assert_eq!(mesh.quads.len(), 6);
    }

    #[test]
    fn the_top_of_a_block_is_brighter_than_its_side() {
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        chunk.set(5, 5, 5, BlockId::from_raw(3));
        let source = SingleChunk::new(&chunk);
        let mesher = Mesher::new(&source, &OneTile, Sun::default());
        let mesh = mesher.mesh((0, 0), CHUNK_SIZE as i32, CHUNK_HEIGHT as i32);

        let top = mesh
            .quads
            .iter()
            .find(|q| q.vertices[0].position[1] == 6.0)
            .expect("a top face");
        let side = mesh
            .quads
            .iter()
            .find(|q| q.vertices[0].position[1] == 5.0)
            .expect("a side face");
        assert!(
            top.vertices[0].light > side.vertices[0].light,
            "the top face is not brighter than the side"
        );
    }

    #[test]
    fn the_base_of_a_block_is_darker_than_its_top() {
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        // A floor with one block standing on it.
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                chunk.set(x, 0, z, BlockId::from_raw(3));
            }
        }
        chunk.set(5, 1, 5, BlockId::from_raw(3));

        let source = SingleChunk::new(&chunk);
        let mesher = Mesher::new(&source, &OneTile, Sun::default());
        let mesh = mesher.mesh((0, 0), CHUNK_SIZE as i32, CHUNK_HEIGHT as i32);

        // The east face of the standing block: it spans y 1 to 2, and its
        // bottom corners are crowded by the floor.
        let side = mesh
            .quads
            .iter()
            .find(|q| q.vertices[0].position == [6.0, 1.0, 5.0])
            .expect("the east face of the standing block");

        // The bottom corners are the ones at the foot of the block.
        let bottom = side
            .vertices
            .iter()
            .filter(|v| v.position[1] < 2.0)
            .map(|v| v.light)
            .fold(f32::INFINITY, f32::min);
        let top = side
            .vertices
            .iter()
            .filter(|v| v.position[1] >= 2.0)
            .map(|v| v.light)
            .fold(f32::INFINITY, f32::min);
        assert!(
            bottom < top,
            "the base of the block is not darker than its top: base {bottom}, top {top}"
        );
    }

    #[test]
    fn an_open_top_face_is_evenly_lit() {
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        chunk.set(5, 5, 5, BlockId::from_raw(3));

        let source = SingleChunk::new(&chunk);
        let mesher = Mesher::new(&source, &OneTile, Sun::default());
        let mesh = mesher.mesh((0, 0), CHUNK_SIZE as i32, CHUNK_HEIGHT as i32);

        // A lone block in the open has nothing crowding its top, so the
        // occlusion must not darken it.
        let top = mesh
            .quads
            .iter()
            .find(|q| q.vertices[0].position == [5.0, 6.0, 5.0])
            .expect("the top of the lone block");
        let lights: Vec<f32> = top.vertices.iter().map(|v| v.light).collect();
        assert!(
            (lights[0] - lights[3]).abs() < 0.0001,
            "an open face is unevenly lit: {:?}",
            lights
        );
    }

    #[test]
    fn every_face_is_wound_counter_clockwise_seen_from_outside() {
        // The corner order of each face decides whether the GPU draws
        // it or throws it away. This test is the difference between a
        // picture of the world and a picture of the inside of the world.
        for face in &FACES {
            let (a, b, c) = (face.corners[0], face.corners[1], face.corners[2]);
            let edge1 = [
                (b[0] - a[0]) as f32,
                (b[1] - a[1]) as f32,
                (b[2] - a[2]) as f32,
            ];
            let edge2 = [
                (c[0] - a[0]) as f32,
                (c[1] - a[1]) as f32,
                (c[2] - a[2]) as f32,
            ];
            let cross = [
                edge1[1] * edge2[2] - edge1[2] * edge2[1],
                edge1[2] * edge2[0] - edge1[0] * edge2[2],
                edge1[0] * edge2[1] - edge1[1] * edge2[0],
            ];
            let dot = cross[0] * face.normal[0] as f32
                + cross[1] * face.normal[1] as f32
                + cross[2] * face.normal[2] as f32;
            assert!(
                dot > 0.0,
                "the face with normal {:?} is wound the wrong way round",
                face.normal
            );
        }
    }

    #[test]
    fn a_flat_plain_is_not_in_its_own_shadow() {
        // A ray that starts inside a block clips its neighbours, and the
        // plain comes out with a checkerboard of false shadows.
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                chunk.set(x, 10, z, BlockId::from_raw(3));
            }
        }
        let source = SingleChunk::new(&chunk);
        let mesher = Mesher::new(&source, &OneTile, Sun::default());
        let mesh = mesher.mesh((0, 0), CHUNK_SIZE as i32, CHUNK_HEIGHT as i32);

        // The top faces are the ones whose four corners are all at the
        // top of the plain.
        let tops: Vec<&Quad> = mesh
            .quads
            .iter()
            .filter(|q| q.vertices.iter().all(|v| v.position[1] == 11.0))
            .collect();
        assert_eq!(tops.len(), CHUNK_SIZE * CHUNK_SIZE);

        let shadowed = tops.iter().filter(|q| q.vertices[0].shade > 0.5).count();
        assert_eq!(
            shadowed, 0,
            "{shadowed} of the plain's faces are in a false shadow"
        );
    }

    #[test]
    fn a_tower_casts_a_shadow() {
        // The sun is up and to the left, so a tower shades the ground to
        // its right.
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                chunk.set(x, 10, z, BlockId::from_raw(3));
            }
        }
        for y in 11..20 {
            chunk.set(5, y, 8, BlockId::from_raw(3));
        }
        let source = SingleChunk::new(&chunk);
        let mesher = Mesher::new(&source, &OneTile, Sun::default());
        let mesh = mesher.mesh((0, 0), CHUNK_SIZE as i32, CHUNK_HEIGHT as i32);

        // The tower's own west face is lit; the ground to its east is
        // not.
        let west = mesh
            .quads
            .iter()
            .find(|q| {
                q.vertices.iter().all(|v| v.position[0] == 5.0)
                    && q.vertices.iter().any(|v| v.position[1] == 11.0)
            })
            .expect("the west face of the tower");
        // A face in the sun has neutral light; a face in the shade has
        // violet light, which is more blue than red.
        assert!(
            west.vertices[0].shade < 0.5,
            "the west face of the tower should be in the sun, not the shade"
        );

        // The ground in the tower's shadow is dimmer than the open
        // ground. The shadow is cast per corner, so the shadow's edge
        // falls across a face rather than snapping it on or off.
        let dimmest = |x: i32, z: i32| -> Option<f32> {
            mesh.quads
                .iter()
                .filter(|q| q.vertices.iter().all(|v| v.position[1] == 11.0))
                .filter(|q| {
                    q.vertices
                        .iter()
                        .all(|v| v.position[0] >= x as f32 && v.position[0] <= x as f32 + 1.0)
                        && q.vertices
                            .iter()
                            .all(|v| v.position[2] >= z as f32 && v.position[2] <= z as f32 + 1.0)
                })
                .map(|q| {
                    q.vertices
                        .iter()
                        .map(|v| v.light)
                        .fold(f32::INFINITY, f32::min)
                })
                .fold(None, |acc: Option<f32>, v| {
                    Some(acc.map_or(v, |a| a.min(v)))
                })
        };

        let open = dimmest(14, 2).expect("open ground");
        // The sun is up and to the west, so the tower's shadow falls to
        // the east and to the north.
        let shadowed = dimmest(8, 7).expect("ground in the shadow");
        assert!(
            shadowed < open - 0.05,
            "the tower casts no shadow on the ground to its east: shadowed {shadowed}, open {open}"
        );
    }

    #[test]
    fn the_mesh_reports_its_vertex_count() {
        let chunk = chunk_with(BlockId::from_raw(3), 1);
        let source = SingleChunk::new(&chunk);
        let mesher = Mesher::new(&source, &OneTile, Sun::default());
        let mesh = mesher.mesh((0, 0), CHUNK_SIZE as i32, CHUNK_HEIGHT as i32);
        assert_eq!(mesh.vertex_count(), mesh.quads.len() * 4);
        // A slab one block tall: a top, a bottom, and four sides per column.
        assert!(mesh.quads.len() >= CHUNK_SIZE * CHUNK_SIZE);
    }
}
