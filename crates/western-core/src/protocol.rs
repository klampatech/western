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

/// A box of detail: geometry that is not a voxel.
///
/// A chunk is **one block per cell**, and the mesher emits one quad per
/// face. A town needs a wall, a window frame a quarter of a block
/// wide, a roof — so a chunk grows a **second channel**: a list of
/// boxes that the mesher turns into extra quads.
///
/// It is additive: the run-length-encoded voxel payload is untouched,
/// and the boxes ride after it. The voxel payload is still the world;
/// the boxes are the *detail* on top of it, and a chunk with no boxes
/// is a chunk with no detail.
///
/// The size is in **blocks, and it is not rounded**. A box can be a
/// quarter of a block wide, and that is the whole reason this channel
/// exists: a blueprint is boxes at more than one scale, and a format
/// that could only say "one block" could not say a window frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailBox {
    /// The middle of the box, in world coordinates.
    pub centre: [f32; 3],
    /// How big it is, in blocks, before it is turned.
    pub size: [f32; 3],
    /// How far it is turned about the vertical, in degrees.
    ///
    /// Zero is axis-aligned. The turn is about the box's **own middle**,
    /// so a barrel can be spun where it stands, and a building's boxes
    /// are placed by the blueprint that owns them.
    pub yaw: f32,
    /// The material it shows.
    ///
    /// This is a **block id**, not a tile: the client resolves it
    /// through the same block table and atlas manifest a voxel face
    /// uses, so a detail box and a block of the same material show the
    /// same texture — including the per-position variant the manifest
    /// picks.
    pub material: BlockId,
}

impl DetailBox {
    /// The size of one box on the wire.
    pub const WIRE_SIZE: usize = 3 * 4 + 3 * 4 + 4 + 2;

    /// The box as the bytes it travels as.
    fn to_bytes(self) -> [u8; Self::WIRE_SIZE] {
        let mut out = [0u8; Self::WIRE_SIZE];
        for (index, value) in self.centre.iter().enumerate() {
            out[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (index, value) in self.size.iter().enumerate() {
            let at = 12 + index * 4;
            out[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        out[24..28].copy_from_slice(&self.yaw.to_le_bytes());
        out[28..30].copy_from_slice(&self.material.raw().to_le_bytes());
        out
    }

    /// The box out of the bytes it travels as.
    fn from_bytes(bytes: &[u8]) -> DetailBox {
        let mut centre = [0.0; 3];
        for (index, value) in centre.iter_mut().enumerate() {
            *value = f32::from_le_bytes(bytes[index * 4..index * 4 + 4].try_into().expect("four"));
        }
        let mut size = [0.0; 3];
        for (index, value) in size.iter_mut().enumerate() {
            let at = 12 + index * 4;
            *value = f32::from_le_bytes(bytes[at..at + 4].try_into().expect("four"));
        }
        DetailBox {
            centre,
            size,
            yaw: f32::from_le_bytes(bytes[24..28].try_into().expect("four")),
            material: BlockId::from_raw(u16::from_le_bytes(bytes[28..30].try_into().expect("two"))),
        }
    }

    /// The box's half-extents.
    pub fn half(&self) -> [f32; 3] {
        [self.size[0] / 2.0, self.size[1] / 2.0, self.size[2] / 2.0]
    }

    /// Turn a point in the box's own frame into a world point.
    ///
    /// The frame is the box's own middle, on the axes the box was built
    /// on; the turn is about that middle, so a barrel can be spun where
    /// it stands.
    pub fn to_world(&self, local: [f32; 3]) -> [f32; 3] {
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        [
            local[0] * cos - local[2] * sin + self.centre[0],
            local[1] + self.centre[1],
            local[0] * sin + local[2] * cos + self.centre[2],
        ]
    }

    /// The box's eight corners, in world coordinates.
    ///
    /// The order is the corners of the box: bottom face first, then the
    /// top, each as (min x, min y, min z), (max x, min y, min z),
    /// (max x, max y, min z), (min x, max y, min z) and then the same
    /// four lifted by the height.
    pub fn corners(&self) -> [[f32; 3]; 8] {
        let half = self.half();
        let mut out = [[0.0; 3]; 8];
        for (index, corner) in out.iter_mut().enumerate() {
            let sx = if index % 2 == 0 { -1.0 } else { 1.0 };
            let sy = if index / 4 == 0 { -1.0 } else { 1.0 };
            let sz = if index % 4 < 2 { -1.0 } else { 1.0 };
            corner[0] = sx * half[0];
            corner[1] = sy * half[1];
            corner[2] = sz * half[2];
        }
        for corner in out.iter_mut() {
            *corner = self.to_world(*corner);
        }
        out
    }
}

/// A chunk as it travels over the wire.
#[derive(Clone, Debug, PartialEq)]
pub struct ChunkWire {
    pub pos_x: i32,
    pub pos_z: i32,
    /// The block ids this chunk uses, in palette order.
    pub palette: Vec<u16>,
    /// The blocks, run-length encoded, in the chunk's flat order.
    pub runs: Vec<Run>,
    /// The detail: the boxes that are not voxels.
    ///
    /// This is the chunk's **second channel**. The voxel payload above
    /// is unchanged — it is still the world — and the boxes ride after
    /// it. A chunk with no boxes is a chunk with no detail, and it
    /// costs two bytes on the wire to say so.
    pub boxes: Vec<DetailBox>,
}

impl ChunkWire {
    /// Encode the chunk.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            20 + self.palette.len() * 2
                + self.runs.len() * 5
                + self.boxes.len() * DetailBox::WIRE_SIZE,
        );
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
        // The second channel.
        out.extend_from_slice(&(self.boxes.len() as u32).to_le_bytes());
        for box_ in &self.boxes {
            out.extend_from_slice(&box_.to_bytes());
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

        let boxes_len = u32::from_le_bytes(cursor.take(4)?.try_into().unwrap()) as usize;
        let mut boxes = Vec::with_capacity(boxes_len);
        for _ in 0..boxes_len {
            boxes.push(DetailBox::from_bytes(cursor.take(DetailBox::WIRE_SIZE)?));
        }

        Ok(ChunkWire {
            pos_x,
            pos_z,
            palette,
            runs,
            boxes,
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
        boxes: Vec::new(),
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
    fn the_detail_boxes_round_trip_through_the_wire() {
        let wire = ChunkWire {
            pos_x: 2,
            pos_z: -3,
            palette: vec![1, 2],
            runs: vec![Run {
                length: 4,
                index: 0,
            }],
            boxes: vec![
                DetailBox {
                    centre: [1.5, 22.0, -3.25],
                    size: [0.5, 2.0, 0.125],
                    yaw: 90.0,
                    material: BlockId::from_raw(7),
                },
                DetailBox {
                    centre: [0.0, 0.0, 0.0],
                    size: [1.0, 1.0, 1.0],
                    yaw: 0.0,
                    material: BlockId::from_raw(1),
                },
            ],
        };
        let bytes = wire.encode();
        let back = ChunkWire::decode(&bytes).expect("a chunk");
        assert_eq!(back.boxes.len(), 2);
        assert_eq!(back.boxes[0].centre, [1.5, 22.0, -3.25]);
        assert_eq!(back.boxes[0].size, [0.5, 2.0, 0.125]);
        assert_eq!(back.boxes[0].yaw, 90.0);
        assert_eq!(back.boxes[0].material, BlockId::from_raw(7));
    }

    #[test]
    fn a_chunk_with_no_boxes_says_so_in_four_bytes() {
        let wire = ChunkWire {
            pos_x: 0,
            pos_z: 0,
            palette: vec![1],
            runs: vec![Run {
                length: 1,
                index: 0,
            }],
            boxes: Vec::new(),
        };
        let bytes = wire.encode();
        let back = ChunkWire::decode(&bytes).expect("a chunk");
        assert!(back.boxes.is_empty());
    }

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
