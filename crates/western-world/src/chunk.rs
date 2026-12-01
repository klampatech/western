use serde::{Deserialize, Serialize};
use western_core::BlockId;

/// A chunk is this many blocks on a horizontal edge.
pub const CHUNK_SIZE: usize = 16;
/// A chunk is this many blocks tall.
pub const CHUNK_HEIGHT: usize = 128;

/// The horizontal position of a chunk in the world grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }
}

/// A column of blocks plus the metadata the server needs to serve it.
///
/// Storage is flat rather than nested: a `Vec` of `CHUNK_SIZE *
/// CHUNK_HEIGHT * CHUNK_SIZE` ids indexes in one step, which is what the
/// mesher and the lighting BFS both want.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    pos: ChunkPos,
    blocks: Vec<BlockId>,
}

impl Chunk {
    /// A chunk filled with a single block type.
    pub fn new(pos: ChunkPos, fill: BlockId) -> Self {
        Self {
            pos,
            blocks: vec![fill; CHUNK_SIZE * CHUNK_HEIGHT * CHUNK_SIZE],
        }
    }

    pub fn pos(&self) -> ChunkPos {
        self.pos
    }

    /// Build a chunk from flat block data.
    ///
    /// The flat order is the chunk's own storage order: y-major, then z,
    /// then x, so a vertical column is contiguous. It is the order the
    /// wire format uses too.
    pub fn from_flat(pos: ChunkPos, blocks: &[u16]) -> Chunk {
        let mut chunk = Chunk::new(pos, BlockId::from_raw(0));
        for (index, raw) in blocks.iter().enumerate() {
            let x = index % CHUNK_SIZE;
            let z = (index / CHUNK_SIZE) % CHUNK_SIZE;
            let y = index / (CHUNK_SIZE * CHUNK_SIZE);
            if y >= CHUNK_HEIGHT {
                break;
            }
            chunk.set(x, y, z, BlockId::from_raw(*raw));
        }
        chunk
    }

    /// The chunk's blocks in the flat storage order.
    pub fn to_flat(&self) -> Vec<u16> {
        self.blocks.iter().map(|b| b.raw()).collect()
    }

    /// Read a block. Returns `None` for out-of-range coordinates rather
    /// than panicking — chunk-edge reads are normal, not exceptional.
    pub fn get(&self, x: usize, y: usize, z: usize) -> Option<BlockId> {
        if x >= CHUNK_SIZE || y >= CHUNK_HEIGHT || z >= CHUNK_SIZE {
            return None;
        }
        Some(self.blocks[index(x, y, z)])
    }

    /// Write a block. Returns `false` for out-of-range coordinates.
    pub fn set(&mut self, x: usize, y: usize, z: usize, block: BlockId) -> bool {
        if x >= CHUNK_SIZE || y >= CHUNK_HEIGHT || z >= CHUNK_SIZE {
            return false;
        }
        self.blocks[index(x, y, z)] = block;
        true
    }

    /// The highest non-air block in a column, if any.
    pub fn height_at(&self, x: usize, z: usize) -> Option<usize> {
        if x >= CHUNK_SIZE || z >= CHUNK_SIZE {
            return None;
        }
        (0..CHUNK_HEIGHT)
            .rev()
            .find(|&y| self.blocks[index(x, y, z)] != BlockId::from_raw(0))
    }
}

/// Flat index into a chunk's block array. Y-major so that a vertical
/// column is contiguous — heightmaps and lighting both walk columns.
fn index(x: usize, y: usize, z: usize) -> usize {
    (y * CHUNK_SIZE + z) * CHUNK_SIZE + x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_chunk_is_uniform() {
        let chunk = Chunk::new(ChunkPos::new(3, -2), BlockId::from_raw(7));

        assert_eq!(chunk.pos(), ChunkPos::new(3, -2));
        assert_eq!(chunk.get(0, 0, 0), Some(BlockId::from_raw(7)));
        assert_eq!(chunk.get(15, 127, 15), Some(BlockId::from_raw(7)));
    }

    #[test]
    fn out_of_range_reads_and_writes_are_refused() {
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(1));

        assert_eq!(chunk.get(CHUNK_SIZE, 0, 0), None);
        assert_eq!(chunk.get(0, CHUNK_HEIGHT, 0), None);
        assert!(!chunk.set(0, 0, CHUNK_SIZE, BlockId::from_raw(2)));
    }

    #[test]
    fn edits_are_readable_back() {
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        assert!(chunk.set(4, 10, 9, BlockId::from_raw(42)));

        assert_eq!(chunk.get(4, 10, 9), Some(BlockId::from_raw(42)));
        assert_eq!(chunk.get(9, 10, 4), Some(BlockId::from_raw(0)));
    }

    #[test]
    fn heightmap_finds_the_top_block() {
        let mut chunk = Chunk::new(ChunkPos::new(0, 0), BlockId::from_raw(0));
        assert!(chunk.set(2, 64, 2, BlockId::from_raw(5)));

        assert_eq!(chunk.height_at(2, 2), Some(64));
        assert_eq!(chunk.height_at(0, 0), None);
    }
}
