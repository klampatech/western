//! The wire format between the server and the client.
//!
//! The server owns the world and the client is a view, so the client never
//! generates anything — it receives chunks and draws them. That is the
//! server-authoritative split from `docs/SPEC.md` § 7, and it is the thing
//! that lets a second client join a world that already exists without
//! anything being rewritten.
//!
//! **The format is deliberately dull.** A palette and a run-length stream,
//! little endian, versioned by a magic number. It is boring on purpose:
//! the interesting failures in a voxel game are not in the wire format,
//! and a format that is easy to read in a hex dump is one that can be
//! debugged when it does misbehave.

use serde::{Deserialize, Serialize};

use crate::block::BlockId;

/// The magic number at the head of a chunk message.
pub const CHUNK_MAGIC: &[u8; 4] = b"WCH1";

/// A run of identical blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// How many blocks the run covers.
    pub length: u32,
    /// The index into the chunk's palette.
    pub index: u8,
}

/// A chunk as it travels over the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkWire {
    pub pos_x: i32,
    pub pos_z: i32,
    /// The block ids this chunk uses, in palette order.
    pub palette: Vec<u16>,
    /// The blocks, run-length encoded, in the chunk's flat order.
    pub runs: Vec<Run>,
}

impl ChunkWire {
    /// Encode the chunk.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + self.palette.len() * 2 + self.runs.len() * 5);
        out.extend_from_slice(CHUNK_MAGIC);
        out.extend_from_slice(&self.pos_x.to_le_bytes());
        out.extend_from_slice(&self.pos_z.to_le_bytes());
        out.extend_from_slice(&(self.palette.len() as u16).to_le_bytes());
        out.extend_from_slice(&(self.runs.len() as u32).to_le_bytes());
        for id in &self.palette {
            out.extend_from_slice(&id.to_le_bytes());
        }
        for run in &self.runs {
            out.extend_from_slice(&run.length.to_le_bytes());
            out.push(run.index);
        }
        out
    }

    /// Decode a chunk.
    pub fn decode(bytes: &[u8]) -> Result<ChunkWire, WireError> {
        let mut cursor = Cursor::new(bytes);
        let magic = cursor.take(4)?;
        if magic != CHUNK_MAGIC {
            return Err(WireError::BadMagic);
        }
        let pos_x = i32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
        let pos_z = i32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
        let palette_len = u16::from_le_bytes(cursor.take(2)?.try_into().unwrap()) as usize;
        let runs_len = u32::from_le_bytes(cursor.take(4)?.try_into().unwrap()) as usize;

        let mut palette = Vec::with_capacity(palette_len);
        for _ in 0..palette_len {
            palette.push(u16::from_le_bytes(cursor.take(2)?.try_into().unwrap()));
        }

        let mut runs = Vec::with_capacity(runs_len);
        for _ in 0..runs_len {
            let length = u32::from_le_bytes(cursor.take(4)?.try_into().unwrap());
            let index = cursor.take(1)?[0];
            runs.push(Run { length, index });
        }

        Ok(ChunkWire {
            pos_x,
            pos_z,
            palette,
            runs,
        })
    }
}

/// Why a message could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    /// The message ran out before the structure was complete.
    Truncated,
    /// The message was not a chunk at all.
    BadMagic,
    /// A palette index pointed outside the palette.
    BadPaletteIndex,
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WireError::Truncated => write!(f, "the message ended early"),
            WireError::BadMagic => write!(f, "the message is not a chunk"),
            WireError::BadPaletteIndex => write!(f, "a run pointed outside the palette"),
        }
    }
}

impl std::error::Error for WireError {}

/// A reader over a byte slice.
///
/// It is `pub(crate)` rather than private so that the player's messages
/// can be read with the same reader as the chunk's: two readers over
/// the same wire format is two places for a message to be misread.
pub(crate) struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    pub(crate) fn take(&mut self, count: usize) -> Result<&'a [u8], WireError> {
        if self.at + count > self.bytes.len() {
            return Err(WireError::Truncated);
        }
        let slice = &self.bytes[self.at..self.at + count];
        self.at += count;
        Ok(slice)
    }
}

/// The block table: which block id is which material.
///
/// The server sends this because the ids are the *server's* registry, and
/// the client has no business guessing them. The client joins a block id
/// to a material name and then asks the atlas manifest for the tiles.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct BlockTable {
    pub blocks: Vec<BlockEntry>,
}

/// One block id and the material it is made of.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct BlockEntry {
    pub id: u16,
    pub name: String,
}

impl BlockTable {
    /// The material a block id is made of.
    pub fn material_of(&self, id: BlockId) -> Option<&str> {
        self.blocks
            .iter()
            .find(|b| b.id == id.raw())
            .map(|b| b.name.as_str())
    }
}

/// Build a chunk message from flat block data.
///
/// `blocks` is the chunk in the flat order the chunk stores it: y-major,
/// then z, then x. `palette` is the block ids the chunk uses.
pub fn chunk_from_flat(pos_x: i32, pos_z: i32, blocks: &[u16], palette: &[u16]) -> ChunkWire {
    let mut runs: Vec<Run> = Vec::new();
    let mut current: Option<(u8, u32)> = None;

    for id in blocks {
        let index = palette
            .iter()
            .position(|p| p == id)
            .expect("every block is in the palette") as u8;
        match current {
            Some((last_index, last_length)) if last_index == index => {
                let last = runs.last_mut().expect("a run is open");
                last.length = last_length + 1;
                current = Some((index, last_length + 1));
            }
            _ => {
                runs.push(Run { length: 1, index });
                current = Some((index, 1));
            }
        }
    }

    ChunkWire {
        pos_x,
        pos_z,
        palette: palette.to_vec(),
        runs,
    }
}

/// Expand a chunk message back into flat block data.
pub fn chunk_to_flat(chunk: &ChunkWire) -> Result<Vec<u16>, WireError> {
    let mut out = Vec::new();
    for run in &chunk.runs {
        let id = *chunk
            .palette
            .get(run.index as usize)
            .ok_or(WireError::BadPaletteIndex)?;
        for _ in 0..run.length {
            out.push(id);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_round_trips() {
        let blocks: Vec<u16> = (0..64u16).map(|i| i % 3).collect();
        let chunk = chunk_from_flat(-2, 5, &blocks, &[0, 1, 2]);
        let bytes = chunk.encode();
        let back = ChunkWire::decode(&bytes).unwrap();
        assert_eq!(back, chunk);
    }

    #[test]
    fn the_blocks_survive_the_round_trip() {
        let blocks: Vec<u16> = (0..1000u16).map(|i| if i < 400 { 1 } else { 2 }).collect();
        let chunk = chunk_from_flat(0, 0, &blocks, &[0, 1, 2]);
        let back = chunk_to_flat(&ChunkWire::decode(&chunk.encode()).unwrap()).unwrap();
        assert_eq!(back, blocks);
    }

    #[test]
    fn a_run_length_stream_beats_the_raw_chunk() {
        // A chunk of one material should not cost 32 KB on the wire.
        let blocks = vec![7u16; 16 * 128 * 16];
        let chunk = chunk_from_flat(0, 0, &blocks, &[7]);
        let bytes = chunk.encode();
        assert!(
            bytes.len() < 64,
            "a uniform chunk cost {} bytes",
            bytes.len()
        );
    }

    #[test]
    fn a_truncated_message_is_refused_not_misread() {
        let chunk = chunk_from_flat(0, 0, &[1, 1, 2, 2], &[1, 2]);
        let bytes = chunk.encode();
        for cut in 1..bytes.len() {
            let result = ChunkWire::decode(&bytes[..cut]);
            assert!(
                result.is_err(),
                "a message cut to {cut} bytes was read as a valid chunk"
            );
        }
    }

    #[test]
    fn a_message_that_is_not_a_chunk_is_refused() {
        let bytes = b"NOPE and then some";
        assert_eq!(ChunkWire::decode(bytes), Err(WireError::BadMagic));
    }

    #[test]
    fn a_run_pointing_outside_the_palette_is_refused() {
        let mut chunk = chunk_from_flat(0, 0, &[1], &[1]);
        chunk.runs[0].index = 9;
        assert_eq!(chunk_to_flat(&chunk), Err(WireError::BadPaletteIndex));
    }

    #[test]
    fn the_block_table_maps_ids_to_materials() {
        let table = BlockTable {
            blocks: vec![
                BlockEntry {
                    id: 0,
                    name: "air".to_string(),
                },
                BlockEntry {
                    id: 3,
                    name: "red_rock".to_string(),
                },
            ],
        };
        assert_eq!(table.material_of(BlockId::from_raw(3)), Some("red_rock"));
        assert_eq!(table.material_of(BlockId::from_raw(2)), None);
    }
}
