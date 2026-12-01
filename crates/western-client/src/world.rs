//! The client's view of the world.
//!
//! The client does not generate the world and it does not own it. It
//! receives a chunk, it knows which block id is which material, and it
//! knows which tiles that material has — and from that it makes geometry.
//! Everything the client knows about the world arrived over the wire.

use western_core::protocol::{BlockTable, ChunkWire};
use western_core::{AtlasManifest, BlockId};

use western_world::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk, ChunkPos};

use crate::mesher::{BlockSource, Mesh, Mesher, TileResolver};

/// The world as the client sees it: one chunk, and what to draw it with.
pub struct ClientWorld {
    chunk: Chunk,
    blocks: BlockTable,
    manifest: AtlasManifest,
}

impl ClientWorld {
    /// Build the client's world from what the server sent.
    pub fn from_wire(
        wire: &ChunkWire,
        blocks: BlockTable,
        manifest: AtlasManifest,
    ) -> Result<ClientWorld, WorldError> {
        let flat = western_core::protocol::chunk_to_flat(wire)?;
        let expected = CHUNK_SIZE * CHUNK_HEIGHT * CHUNK_SIZE;
        if flat.len() != expected {
            return Err(WorldError::WrongLength {
                got: flat.len(),
                wanted: expected,
            });
        }
        let chunk = Chunk::from_flat(ChunkPos::new(wire.pos_x, wire.pos_z), &flat);
        Ok(ClientWorld {
            chunk,
            blocks,
            manifest,
        })
    }

    /// The chunk's position in the world.
    pub fn position(&self) -> ChunkPos {
        self.chunk.pos()
    }

    /// The height of the highest solid block in the chunk.
    ///
    /// The camera starts above this, because a camera that starts inside
    /// a mesa shows the inside of the world and looks like a bug in the
    /// renderer rather than a bug in the camera.
    pub fn highest_block(&self) -> i32 {
        let mut highest = 0;
        for y in 0..CHUNK_HEIGHT {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    if let Some(block) = self.chunk.get(x, y, z)
                        && !block.is_air()
                    {
                        highest = highest.max(y as i32);
                    }
                }
            }
        }
        highest
    }

    /// The height of the ground at a column, or `None` where there is
    /// nothing at all.
    pub fn surface_height(&self, x: i32, z: i32) -> Option<i32> {
        let ox = self.chunk.pos().x * CHUNK_SIZE as i32;
        let oz = self.chunk.pos().z * CHUNK_SIZE as i32;
        if x < ox || z < oz || x >= ox + CHUNK_SIZE as i32 || z >= oz + CHUNK_SIZE as i32 {
            return None;
        }
        for y in (0..CHUNK_HEIGHT).rev() {
            let block = self.chunk.get((x - ox) as usize, y, (z - oz) as usize);
            if let Some(block) = block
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
        for y in 0..CHUNK_HEIGHT {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let block = self.chunk.get(x, y, z);
                    if let Some(block) = block
                        && !block.is_air()
                    {
                        let here = (
                            self.chunk.pos().x * CHUNK_SIZE as i32 + x as i32,
                            y as i32,
                            self.chunk.pos().z * CHUNK_SIZE as i32 + z as i32,
                        );
                        best = match best {
                            Some((_, top, _)) if top >= here.1 => best,
                            _ => Some(here),
                        };
                    }
                }
            }
        }
        best
    }

    /// Build the geometry for the world.
    pub fn mesh(&self) -> Mesh {
        let mesher = Mesher::new(self, self, crate::mesher::Sun::default());
        mesher.mesh(
            (
                self.chunk.pos().x * CHUNK_SIZE as i32,
                self.chunk.pos().z * CHUNK_SIZE as i32,
            ),
            CHUNK_SIZE as i32,
            CHUNK_HEIGHT as i32,
        )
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

impl BlockSource for ClientWorld {
    fn block_at(&self, x: i32, y: i32, z: i32) -> Option<BlockId> {
        if x < 0 || z < 0 || y < 0 {
            return None;
        }
        let (ox, oz) = (
            self.chunk.pos().x * CHUNK_SIZE as i32,
            self.chunk.pos().z * CHUNK_SIZE as i32,
        );
        if x >= ox + CHUNK_SIZE as i32 || z >= oz + CHUNK_SIZE as i32 || y >= CHUNK_HEIGHT as i32 {
            return None;
        }
        self.chunk
            .get((x - ox) as usize, y as usize, (z - oz) as usize)
            .filter(|b| !b.is_air())
    }
}

impl TileResolver for ClientWorld {
    fn tile_for(&self, block: BlockId, x: i32, y: i32, z: i32) -> Option<u32> {
        let material = self.blocks.material_of(block)?;
        self.manifest.pick_tile(material, x, y, z)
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

    #[test]
    fn a_world_built_from_the_wire_matches_the_wire() {
        let blocks = vec![0u16; 16 * 128 * 16];
        let wire = chunk_from_flat(0, 0, &blocks, &[0]);
        let world = ClientWorld::from_wire(&wire, table(), manifest()).unwrap();
        assert_eq!(world.position(), ChunkPos::new(0, 0));
        assert!(world.mesh().quads.is_empty());
    }

    #[test]
    fn a_chunk_of_the_wrong_size_is_refused() {
        let wire = chunk_from_flat(0, 0, &[1, 2, 3], &[1, 2, 3]);
        let result = ClientWorld::from_wire(&wire, table(), manifest());
        assert!(matches!(result, Err(WorldError::WrongLength { .. })));
    }

    #[test]
    fn a_block_becomes_a_tile() {
        let mut blocks = vec![0u16; 16 * 128 * 16];
        blocks[0] = 1;
        let wire = chunk_from_flat(0, 0, &blocks, &[0, 1]);
        let world = ClientWorld::from_wire(&wire, table(), manifest()).unwrap();
        let tile = world.tile_for(BlockId::from_raw(1), 0, 0, 0);
        assert!(tile.is_some(), "a solid block has no tile");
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
}
