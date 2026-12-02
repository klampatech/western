//! The world the server generates and owns.
//!
//! The client asks for chunks and the server makes them. That is the
//! server-authoritative split from `docs/SPEC.md` § 7, and it is the
//! reason a second client joins a world that already exists without
//! anything being rewritten.
//!
//! The chunks are **remembered**. Generating a chunk is not free, and
//! the client asks for the same chunks again every time it walks back
//! over them, so the generated chunks are kept — and now the server
//! needs them for a second reason: the ground under a player is
//! physics, and the physics has to be built from the same blocks the
//! client was sent.

use std::collections::HashMap;

use western_core::protocol::chunk_from_flat;
use western_world::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk, ChunkPos};
use western_world::terrain::{self, TerrainMaterials, TerrainParams};

/// The world, generated on demand and remembered.
pub struct World {
    materials: TerrainMaterials,
    params: TerrainParams,
    cache: HashMap<ChunkPos, Chunk>,
    /// The revision of each chunk: the world revision at which it was
    /// last edited.
    ///
    /// This is how a client learns what changed without polling every
    /// chunk: it remembers the revision it has seen and asks what is
    /// newer. The server does not have to push, and the client does not
    /// have to fetch what did not change.
    revisions: HashMap<ChunkPos, u64>,
    /// The world's revision: bumped on every edit.
    revision: u64,
}

impl World {
    /// A world that makes country with the given materials and rules.
    pub fn new(materials: TerrainMaterials, params: TerrainParams) -> World {
        World {
            materials,
            params,
            cache: HashMap::new(),
            revisions: HashMap::new(),
            revision: 0,
        }
    }

    /// The chunk at a position, generated if it is not already there.
    pub fn chunk(&mut self, pos: ChunkPos) -> &Chunk {
        if !self.cache.contains_key(&pos) {
            let chunk = terrain::generate_chunk(pos, &self.params, &self.materials);
            self.cache.insert(pos, chunk);
        }
        self.cache
            .get(&pos)
            .expect("the chunk was generated a moment ago")
    }

    /// The chunk at a position, for when it is about to be changed.
    fn chunk_mut(&mut self, pos: ChunkPos) -> &mut Chunk {
        if !self.cache.contains_key(&pos) {
            let chunk = terrain::generate_chunk(pos, &self.params, &self.materials);
            self.cache.insert(pos, chunk);
        }
        self.cache
            .get_mut(&pos)
            .expect("the chunk was generated a moment ago")
    }

    /// Set a block, and report the chunk it was in and that chunk's new
    /// revision.
    ///
    /// The world is the **server's** copy: a client says what it wants
    /// and the server decides, so this is the only place a block
    /// changes. `None` means the position is not in the world.
    pub fn set_block(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        block: western_core::BlockId,
    ) -> Option<(ChunkPos, u64)> {
        if y < 0 || y >= CHUNK_HEIGHT as i32 {
            return None;
        }
        let pos = ChunkPos::new(
            x.div_euclid(CHUNK_SIZE as i32),
            z.div_euclid(CHUNK_SIZE as i32),
        );
        let local_x = x.rem_euclid(CHUNK_SIZE as i32) as usize;
        let local_z = z.rem_euclid(CHUNK_SIZE as i32) as usize;

        {
            let chunk = self.chunk_mut(pos);
            if !chunk.set(local_x, y as usize, local_z, block) {
                return None;
            }
        }

        self.revision += 1;
        let revision = self.revision;
        self.revisions.insert(pos, revision);
        Some((pos, revision))
    }

    /// The block at a world position, if it is in the world.
    pub fn block_at(&mut self, x: i32, y: i32, z: i32) -> Option<western_core::BlockId> {
        if y < 0 || y >= CHUNK_HEIGHT as i32 {
            return None;
        }
        let pos = ChunkPos::new(
            x.div_euclid(CHUNK_SIZE as i32),
            z.div_euclid(CHUNK_SIZE as i32),
        );
        let chunk = self.chunk_mut(pos);
        chunk.get(
            x.rem_euclid(CHUNK_SIZE as i32) as usize,
            y as usize,
            z.rem_euclid(CHUNK_SIZE as i32) as usize,
        )
    }

    /// The world's revision: how many times it has been edited.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The chunks that have changed since the revision the client saw.
    ///
    /// The list is the answer to "what is new?", and it is empty when
    /// nothing has happened — which is the usual case.
    pub fn changed_since(&self, since: u64) -> Vec<(ChunkPos, u64)> {
        let mut changed: Vec<(ChunkPos, u64)> = self
            .revisions
            .iter()
            .filter(|(_, revision)| **revision > since)
            .map(|(pos, revision)| (*pos, *revision))
            .collect();
        changed.sort_by_key(|(pos, _)| (pos.x, pos.z));
        changed
    }

    /// The encoded chunk at a position, as it travels to a client.
    pub fn wire(&mut self, pos: ChunkPos) -> Vec<u8> {
        let chunk = self.chunk(pos);
        let flat = chunk.to_flat();

        let mut palette: Vec<u16> = Vec::new();
        for id in &flat {
            if !palette.contains(id) {
                palette.push(*id);
            }
        }
        chunk_from_flat(pos.x, pos.z, &flat, &palette).encode()
    }

    /// The height of the ground at a world column.
    ///
    /// This is the **surface**: the top of the highest solid block, so
    /// a block at y=21 gives a surface of 22. It is the same number
    /// the client's own world reports, because it is the same ground.
    pub fn surface_height(&mut self, x: i32, z: i32) -> Option<f32> {
        let pos = ChunkPos::new(
            x.div_euclid(CHUNK_SIZE as i32),
            z.div_euclid(CHUNK_SIZE as i32),
        );
        let chunk = self.chunk(pos);
        let local_x = x.rem_euclid(CHUNK_SIZE as i32) as usize;
        let local_z = z.rem_euclid(CHUNK_SIZE as i32) as usize;
        chunk.height_at(local_x, local_z).map(|h| (h + 1) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use western_core::atlas::{AtlasManifest, MaterialEntry};

    /// The materials the terrain is made of, without needing the atlas
    /// on disk: the names are what the generator asks for, and the ids
    /// only have to be distinct.
    fn materials() -> TerrainMaterials {
        let _ = AtlasManifest {
            atlas: "atlas.png".to_string(),
            tile_size: 32,
            grid: 4,
            variants: 2,
            materials: vec![MaterialEntry {
                name: "red_rock".to_string(),
                description: String::new(),
                tiles: vec![0, 1],
                transparent: false,
                allows_green: false,
            }],
        };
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

    fn world() -> World {
        World::new(materials(), TerrainParams::default())
    }

    #[test]
    fn a_chunk_is_generated_once_and_remembered() {
        let mut world = world();
        let first = world.chunk(ChunkPos::new(0, 0)).clone();
        let second = world.chunk(ChunkPos::new(0, 0)).clone();
        assert_eq!(first, second, "the same chunk is the same chunk");
    }

    #[test]
    fn the_wire_form_decodes_back_into_the_chunk() {
        let mut world = world();
        let bytes = world.wire(ChunkPos::new(0, 0));
        let wire = western_core::protocol::ChunkWire::decode(&bytes).unwrap();
        let flat = western_core::protocol::chunk_to_flat(&wire).unwrap();
        assert_eq!(flat.len(), CHUNK_SIZE * 128 * CHUNK_SIZE);
        assert_eq!(wire.pos_x, 0);
        assert_eq!(wire.pos_z, 0);
    }

    #[test]
    fn the_surface_is_the_top_of_the_ground() {
        let mut world = world();
        let height = world.surface_height(8, 8).expect("there is ground at 8, 8");
        // The generator makes country, so the surface is somewhere in
        // the middle of the world rather than at a fixed number.
        assert!(
            (1.0..120.0).contains(&height),
            "the surface at 8, 8 is {height}"
        );
    }

    #[test]
    fn the_surface_is_the_same_everywhere_it_is_asked_for() {
        let mut world = world();
        let first = world.surface_height(8, 8);
        let second = world.surface_height(8, 8);
        assert_eq!(first, second);
    }

    #[test]
    fn the_surface_at_a_chunk_border_is_the_neighbouring_chunk_s_height() {
        let mut world = world();
        // The generator works in world coordinates, so the ground at
        // x=16 belongs to the chunk at x=1 and the ground at x=15
        // belongs to the chunk at x=0. The heights must meet.
        let left = world.surface_height(15, 8).unwrap();
        let right = world.surface_height(16, 8).unwrap();
        assert!(
            (left - right).abs() <= 2.0,
            "the ground jumps from {left} to {right} across the border"
        );
    }
}
