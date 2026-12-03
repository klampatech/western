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
use western_core::{BlockId, DetailBox};
use western_world::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk, ChunkPos};
use western_world::terrain::{self, TerrainMaterials, TerrainParams};

use crate::persist::{EditLog, StoreError, StoredEdit};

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
    /// The edits, kept on disk.
    ///
    /// The world is generated, so the edits are the only part of it
    /// that has to be *remembered*: the ground comes back from the
    /// generator, and the holes the players made do not.
    log: EditLog,
    /// The detail boxes, by the chunk they belong to.
    ///
    /// A chunk is one block per cell, and the mesher emits one quad
    /// per face. A town needs a wall, a window frame a quarter of a
    /// block wide, a roof — so a chunk grows a **second channel**:
    /// boxes that are not voxels, and that the mesher turns into extra
    /// quads.
    ///
    /// Unlike the edits, the boxes are **not** remembered on disk. They
    /// are put back by whatever put them there, which for now is the
    /// town.
    boxes: HashMap<ChunkPos, Vec<DetailBox>>,
}

impl World {
    /// A world that makes country with the given materials and rules,
    /// and keeps its edits in memory only.
    pub fn new(materials: TerrainMaterials, params: TerrainParams) -> World {
        World::with_log(materials, params, EditLog::memory(params.seed))
    }

    /// A world that makes country with the given materials and rules,
    /// and keeps its edits in the given log.
    ///
    /// The edits that are already in the log are **the world's**: the
    /// revision continues where the last run left off, so an edit made
    /// before a restart is not mistaken for a new one, and a client
    /// that remembers a revision from before the restart is not
    /// confused.
    pub fn with_log(materials: TerrainMaterials, params: TerrainParams, log: EditLog) -> World {
        let mut world = World {
            materials,
            params,
            cache: HashMap::new(),
            revisions: HashMap::new(),
            revision: log.max_revision(),
            log,
            boxes: HashMap::new(),
        };
        // The revision of an edited chunk is the revision of its last
        // edit. The log is in the order the edits were made, so the last
        // one wins.
        let revisions: Vec<(ChunkPos, u64)> = world
            .log
            .edits()
            .iter()
            .map(|edit| (edit.chunk(), edit.revision))
            .collect();
        for (pos, revision) in revisions {
            world.revisions.insert(pos, revision);
        }
        world
    }

    /// Where the world's edits are kept, and what they are.
    pub fn log(&self) -> &EditLog {
        &self.log
    }

    /// The chunk at a position, generated if it is not already there.
    ///
    /// The generator asks **"has this chunk been edited?"** before it
    /// generates: the edits that are already on disk are put back on top
    /// of the fresh ground, so the hole a player dug yesterday is still
    /// a hole today.
    pub fn chunk(&mut self, pos: ChunkPos) -> &Chunk {
        self.chunk_mut(pos)
    }

    /// The chunk at a position, for when it is about to be changed.
    ///
    /// The same question is asked here as in `chunk`: a chunk that is
    /// about to be changed must start from the ground the players know,
    /// edits and all — otherwise a break would land on a block that was
    /// not there.
    fn chunk_mut(&mut self, pos: ChunkPos) -> &mut Chunk {
        if !self.cache.contains_key(&pos) {
            let mut chunk = terrain::generate_chunk(pos, &self.params, &self.materials);
            let edits: Vec<StoredEdit> =
                self.log.edits_in_chunk(pos).into_iter().copied().collect();
            for edit in &edits {
                apply_edit(&mut chunk, edit);
            }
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
    ///
    /// The edit is **written down before it is reported as done**. If it
    /// cannot be written down the block is put back and the error is
    /// returned: a hole the server cannot remember is not a hole.
    pub fn set_block(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        block: western_core::BlockId,
    ) -> Result<Option<(ChunkPos, u64)>, StoreError> {
        if y < 0 || y >= CHUNK_HEIGHT as i32 {
            return Ok(None);
        }
        let pos = ChunkPos::new(
            x.div_euclid(CHUNK_SIZE as i32),
            z.div_euclid(CHUNK_SIZE as i32),
        );
        let local_x = x.rem_euclid(CHUNK_SIZE as i32) as usize;
        let local_z = z.rem_euclid(CHUNK_SIZE as i32) as usize;

        let old = {
            let chunk = self.chunk_mut(pos);
            let Some(old) = chunk.get(local_x, y as usize, local_z) else {
                return Ok(None);
            };
            if !chunk.set(local_x, y as usize, local_z, block) {
                return Ok(None);
            }
            old
        };

        let revision = self.revision + 1;
        // Write it down first. If this fails, the block goes back, so
        // the world in memory and the world on disk are the same world.
        if let Err(why) = self.log.append(StoredEdit {
            x,
            y,
            z,
            block: block.raw(),
            revision,
        }) {
            let chunk = self.chunk_mut(pos);
            chunk.set(local_x, y as usize, local_z, old);
            return Err(why);
        }

        self.revision = revision;
        self.revisions.insert(pos, revision);
        Ok(Some((pos, revision)))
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
        let mut wire = chunk_from_flat(pos.x, pos.z, &flat, &palette);
        wire.boxes = self.boxes.get(&pos).cloned().unwrap_or_default();
        wire.encode()
    }

    /// Put the detail boxes of a chunk in place.
    ///
    /// This is the second channel being filled: the boxes that are not
    /// voxels, and that ride with the chunk out to the client.
    pub fn set_boxes(&mut self, pos: ChunkPos, boxes: Vec<DetailBox>) {
        if boxes.is_empty() {
            self.boxes.remove(&pos);
        } else {
            self.boxes.insert(pos, boxes);
        }
    }

    /// The detail boxes of a chunk.
    pub fn boxes(&self, pos: ChunkPos) -> &[DetailBox] {
        self.boxes.get(&pos).map(|b| b.as_slice()).unwrap_or(&[])
    }

    /// The world's seed.
    ///
    /// The town stamps its wear with it, so the town is the same town
    /// every time the server starts.
    pub fn seed(&self) -> u32 {
        self.params.seed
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

/// Put one stored edit back on top of a freshly generated chunk.
///
/// An edit that is out of the world's height is ignored rather than
/// panicking on it: the file on disk is not code, and a file that has
/// been edited by hand should not be able to take the server down.
fn apply_edit(chunk: &mut Chunk, edit: &StoredEdit) {
    if edit.y < 0 || edit.y >= CHUNK_HEIGHT as i32 {
        return;
    }
    let x = edit.x.rem_euclid(CHUNK_SIZE as i32) as usize;
    let z = edit.z.rem_euclid(CHUNK_SIZE as i32) as usize;
    chunk.set(x, edit.y as usize, z, BlockId::from_raw(edit.block));
}

#[cfg(test)]
mod tests {
    use super::*;
    use western_core::atlas::{AtlasManifest, MaterialEntry};

    /// A directory of its own, so the tests do not fight over a path.
    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("western-world-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the scratch directory");
        dir
    }

    /// The materials the terrain is made of, without needing the atlas
    /// on disk: the names are what the generator asks for, and the ids
    /// only have to be distinct.
    fn materials() -> TerrainMaterials {
        let _ = AtlasManifest {
            atlas: "atlas.png".to_string(),
            tile_size: 32,
            gutter: 0,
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

    /// The world the first run of the server makes: the same country,
    /// with its edits kept in the file at `path`.
    fn world_at(path: &std::path::Path) -> World {
        let params = TerrainParams::default();
        let log = EditLog::open(path.to_path_buf(), params.seed).expect("the log opens");
        World::with_log(materials(), params, log)
    }

    /// The top solid block of a column, and its y.
    fn top_solid(world: &mut World, x: i32, z: i32) -> (i32, BlockId) {
        let surface = world.surface_height(x, z).expect("there is ground");
        let y = surface as i32 - 1;
        let block = world.block_at(x, y, z).expect("the block is in the world");
        assert!(!block.is_air(), "the top of the column is solid");
        (y, block)
    }

    #[test]
    fn the_hole_is_still_there_after_the_server_restarts() {
        let dir = scratch("the-hole");
        let path = dir.join("world.wed");

        // The first run of the server: a player breaks a block.
        let (y, solid) = {
            let mut world = world_at(&path);
            let (y, solid) = top_solid(&mut world, 5, 7);
            world
                .set_block(5, y, 7, BlockId::from_raw(0))
                .expect("the edit is written down")
                .expect("the edit is made");
            (y, solid)
        };

        // The second run: the server is started again, from the file.
        let mut again = world_at(&path);
        let block = again.block_at(5, y, 7).expect("the block is in the world");
        assert!(
            block.is_air(),
            "the hole a player dug is still a hole after the server restarts"
        );
        assert_ne!(block, solid, "the ground was solid before the edit");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_world_with_no_file_has_the_hole_filled_in() {
        // The negative control: the same break, with nothing to remember
        // it, and the generator puts the ground back.
        let mut first = world();
        let (y, _) = top_solid(&mut first, 5, 7);
        first
            .set_block(5, y, 7, BlockId::from_raw(0))
            .expect("the edit is made")
            .expect("the edit is made");

        let mut restarted = world();
        let block = restarted
            .block_at(5, y, 7)
            .expect("the block is in the world");
        assert!(
            !block.is_air(),
            "without a file the ground comes back, which is the whole problem"
        );
    }

    #[test]
    fn a_chunk_that_was_never_edited_is_the_same_country() {
        let dir = scratch("untouched");
        let path = dir.join("world.wed");

        let mut first = world_at(&path);
        let (y, _) = top_solid(&mut first, 5, 7);
        first
            .set_block(5, y, 7, BlockId::from_raw(0))
            .expect("the edit is written down")
            .expect("the edit is made");
        // A chunk nowhere near the edit.
        let untouched = first.wire(ChunkPos::new(9, -4));

        let mut second = world_at(&path);
        assert_eq!(
            second.wire(ChunkPos::new(9, -4)),
            untouched,
            "the country that was not edited is the same country"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_edit_that_cannot_be_written_down_is_not_an_edit() {
        let mut world = World::with_log(
            materials(),
            TerrainParams::default(),
            EditLog::unwritable(std::path::PathBuf::from("/nowhere/at/all/world.wed")),
        );
        let (y, solid) = top_solid(&mut world, 5, 7);

        let why = world
            .set_block(5, y, 7, BlockId::from_raw(0))
            .expect_err("the edit cannot be written down");
        assert!(
            why.to_string().contains("world file"),
            "the error says what went wrong: {why}"
        );

        let block = world.block_at(5, y, 7).expect("the block is in the world");
        assert_eq!(block, solid, "the block was put back");
        assert_eq!(world.revision(), 0, "and the world did not move on");
    }

    #[test]
    fn the_revision_continues_where_the_last_run_left_off() {
        let dir = scratch("revision");
        let path = dir.join("world.wed");

        {
            let mut world = world_at(&path);
            let (y, _) = top_solid(&mut world, 5, 7);
            world
                .set_block(5, y, 7, BlockId::from_raw(0))
                .expect("written")
                .expect("made");
            assert_eq!(world.revision(), 1, "the first edit is revision one");
        }

        let mut again = world_at(&path);
        assert_eq!(again.revision(), 1, "the world picks up where it left off");
        let changed = again.changed_since(0);
        assert_eq!(changed.len(), 1, "the client is told what changed");
        assert_eq!(changed[0].0, ChunkPos::new(0, 0), "the edited chunk");

        let (y, _) = top_solid(&mut again, 9, 11);
        let (_, revision) = again
            .set_block(9, y, 11, BlockId::from_raw(0))
            .expect("written")
            .expect("made");
        assert_eq!(revision, 2, "the next edit is revision two");

        let _ = std::fs::remove_dir_all(&dir);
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
