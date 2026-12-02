//! The edits, kept on disk.
//!
//! The world is *generated* on demand: the server makes a chunk when a
//! client asks for it, from the terrain generator. That is what makes a
//! second client join a world that already exists without anything
//! being rewritten — but it also means an edit that lives only in the
//! server's memory is gone when the server stops, and gone again for
//! any chunk the server has not made yet.
//!
//! This is the file that says *"this hole was made here"*. It is the
//! difference between a world that is the same world for everybody and a
//! world that resets every time the server restarts.
//!
//! **Why an edit log and not the edited chunks.** The generator is
//! deterministic, so a chunk could be saved whole and handed back
//! instead of generated. But the art direction is still moving: the
//! terrain generator *will* change, and a saved chunk would then be a
//! chunk out of a world that no longer exists — a hole in the new
//! terrain with the old shape sitting inside it. An edit log is a
//! **delta against the generator**, so it stays true when the generator
//! moves, and it is a few dozen bytes instead of a third of a
//! megabyte.
//!
//! **The format.** A four-byte magic, the world's seed, and then one
//! fixed-size record per edit, appended as the edits are made. The
//! record is fixed size so that a torn write at the end of the file —
//! the server was killed mid-write — can be spotted and skipped rather
//! than guessed at.

use std::collections::HashMap;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use western_world::chunk::{CHUNK_SIZE, ChunkPos};

/// The magic at the head of the file: "western edit log", version 1.
const MAGIC: &[u8; 4] = b"WED1";

/// The size of the header: the magic and the world's seed.
const HEADER: usize = 8;

/// The size of one record: x, y and z as `i32`, the block as a `u16`,
/// and the revision as a `u64`.
const RECORD: usize = 4 + 4 + 4 + 2 + 8;

/// One edit, as it is kept on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredEdit {
    /// The block's x.
    pub x: i32,
    /// The block's y.
    pub y: i32,
    /// The block's z.
    pub z: i32,
    /// The block to put there. Zero is air, which is how a block is
    /// broken.
    pub block: u16,
    /// The world's revision when the edit was made.
    pub revision: u64,
}

impl StoredEdit {
    /// The chunk this edit is in.
    pub fn chunk(&self) -> ChunkPos {
        ChunkPos::new(
            self.x.div_euclid(CHUNK_SIZE as i32),
            self.z.div_euclid(CHUNK_SIZE as i32),
        )
    }

    /// The edit as the bytes it is kept as.
    fn to_bytes(self) -> [u8; RECORD] {
        let mut out = [0u8; RECORD];
        out[0..4].copy_from_slice(&self.x.to_le_bytes());
        out[4..8].copy_from_slice(&self.y.to_le_bytes());
        out[8..12].copy_from_slice(&self.z.to_le_bytes());
        out[12..14].copy_from_slice(&self.block.to_le_bytes());
        out[14..22].copy_from_slice(&self.revision.to_le_bytes());
        out
    }

    /// The edit out of the bytes it is kept as.
    fn from_bytes(bytes: &[u8]) -> StoredEdit {
        StoredEdit {
            x: i32::from_le_bytes(bytes[0..4].try_into().expect("four bytes")),
            y: i32::from_le_bytes(bytes[4..8].try_into().expect("four bytes")),
            z: i32::from_le_bytes(bytes[8..12].try_into().expect("four bytes")),
            block: u16::from_le_bytes(bytes[12..14].try_into().expect("two bytes")),
            revision: u64::from_le_bytes(bytes[14..22].try_into().expect("eight bytes")),
        }
    }
}

/// Something went wrong with the world file.
#[derive(Debug)]
pub enum StoreError {
    /// The file could not be read or written.
    Io { path: PathBuf, why: io::Error },
    /// The file is not a world file.
    NotAWorldFile { path: PathBuf },
    /// The file belongs to a world with a different seed.
    DifferentWorld {
        path: PathBuf,
        file_seed: u32,
        world_seed: u32,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io { path, why } => {
                write!(
                    f,
                    "the world file {} could not be used: {why}",
                    path.display()
                )
            }
            StoreError::NotAWorldFile { path } => write!(
                f,
                "{} is not a world file — move it aside rather than let it be overwritten",
                path.display()
            ),
            StoreError::DifferentWorld {
                path,
                file_seed,
                world_seed,
            } => write!(
                f,
                "{} belongs to the world with seed {file_seed}, not the world with seed \
                 {world_seed} — move it aside rather than let the two worlds be mixed",
                path.display()
            ),
        }
    }
}

impl std::error::Error for StoreError {}

/// The edits, kept on disk.
///
/// The log is append-only: an edit is written down as it is made, and
/// it is never rewritten. A log that is read back is the same log.
pub struct EditLog {
    /// Where the log is kept. `None` for a log that is not kept.
    path: Option<PathBuf>,
    /// The open file, when the log is kept on disk.
    file: Option<File>,
    /// Every edit, in the order it was made.
    edits: Vec<StoredEdit>,
    /// Which edits belong to which chunk, so that generating a chunk can
    /// find its edits without walking the whole log.
    by_chunk: HashMap<ChunkPos, Vec<usize>>,
    /// The seed of the world these edits belong to.
    seed: u32,
    /// How many bytes of a torn record were found at the end of the file
    /// and skipped.
    torn: usize,
}

impl fmt::Debug for EditLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EditLog")
            .field("path", &self.path)
            .field("edits", &self.edits.len())
            .field("seed", &self.seed)
            .field("torn", &self.torn)
            .finish()
    }
}

impl EditLog {
    /// A log that keeps nothing.
    ///
    /// This is the world that is not persisted: the edits live in the
    /// server's memory and are gone when it stops.
    pub fn memory(seed: u32) -> EditLog {
        EditLog {
            path: None,
            file: None,
            edits: Vec::new(),
            by_chunk: HashMap::new(),
            seed,
            torn: 0,
        }
    }

    /// Open the log at a path, reading whatever is already there.
    ///
    /// A file that is not a world file, or that belongs to a world with
    /// a different seed, is **refused**: quietly overwriting somebody's
    /// file would be worse than not starting.
    pub fn open(path: PathBuf, seed: u32) -> Result<EditLog, StoreError> {
        let mut log = EditLog::memory(seed);
        log.path = Some(path.clone());

        let mut headered = false;
        if path.exists() {
            let bytes = std::fs::read(&path).map_err(|why| StoreError::Io {
                path: path.clone(),
                why,
            })?;
            if bytes.is_empty() {
                // A file that was made but never written: it is ours,
                // and the header goes in below.
            } else if bytes.len() < HEADER || &bytes[0..4] != MAGIC {
                return Err(StoreError::NotAWorldFile { path });
            } else {
                headered = true;
                let file_seed = u32::from_le_bytes(bytes[4..8].try_into().expect("four bytes"));
                if file_seed != seed {
                    return Err(StoreError::DifferentWorld {
                        path,
                        file_seed,
                        world_seed: seed,
                    });
                }
                let mut offset = HEADER;
                while offset + RECORD <= bytes.len() {
                    log.push(StoredEdit::from_bytes(&bytes[offset..offset + RECORD]));
                    offset += RECORD;
                }
                // A torn record at the end: the server was stopped while
                // it was writing. The rest of the file is good, so it is
                // kept, and the torn tail is reported rather than
                // guessed at.
                log.torn = bytes.len() - offset;
            }
        }

        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|why| StoreError::Io {
                path: parent.to_path_buf(),
                why,
            })?;
        }

        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&path)
            .map_err(|why| StoreError::Io {
                path: path.clone(),
                why,
            })?;
        if !headered {
            file.write_all(MAGIC)
                .and_then(|()| file.write_all(&seed.to_le_bytes()))
                .and_then(|()| file.sync_data())
                .map_err(|why| StoreError::Io {
                    path: path.clone(),
                    why,
                })?;
        }
        log.file = Some(file);
        Ok(log)
    }

    /// Add an edit and write it down.
    ///
    /// The write is flushed to the disk before this returns: an edit
    /// that is only in the operating system's memory is an edit that can
    /// be lost, and the server's word has to survive the server.
    pub fn append(&mut self, edit: StoredEdit) -> Result<(), StoreError> {
        if let Some(path) = self.path.clone() {
            let bytes = edit.to_bytes();
            let file = self.file.as_mut().ok_or_else(|| StoreError::Io {
                path: path.clone(),
                why: io::Error::other("the world file is not open"),
            })?;
            file.write_all(&bytes)
                .and_then(|()| file.sync_data())
                .map_err(|why| StoreError::Io { path, why })?;
        }
        self.push(edit);
        Ok(())
    }

    /// Record an edit in memory.
    fn push(&mut self, edit: StoredEdit) {
        let index = self.edits.len();
        self.by_chunk.entry(edit.chunk()).or_default().push(index);
        self.edits.push(edit);
    }

    /// The edits that belong to a chunk, in the order they were made.
    pub fn edits_in_chunk(&self, pos: ChunkPos) -> Vec<&StoredEdit> {
        match self.by_chunk.get(&pos) {
            Some(indexes) => indexes.iter().map(|i| &self.edits[*i]).collect(),
            None => Vec::new(),
        }
    }

    /// Every edit in the log.
    pub fn edits(&self) -> &[StoredEdit] {
        &self.edits
    }

    /// The highest revision in the log.
    pub fn max_revision(&self) -> u64 {
        self.edits
            .iter()
            .map(|edit| edit.revision)
            .max()
            .unwrap_or(0)
    }

    /// How many edits the log holds.
    pub fn len(&self) -> usize {
        self.edits.len()
    }

    /// Whether the log holds no edits.
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }

    /// Where the log is kept, if it is kept anywhere.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The seed of the world these edits belong to.
    pub fn seed(&self) -> u32 {
        self.seed
    }

    /// How many bytes of a torn record were found at the end of the file
    /// and skipped.
    pub fn torn(&self) -> usize {
        self.torn
    }

    /// A log that cannot be written to.
    ///
    /// It exists so the failure path can be proved: an edit that cannot
    /// be written down must not be reported as an edit, and the world
    /// must be left as it was.
    #[cfg(test)]
    pub fn unwritable(path: PathBuf) -> EditLog {
        let mut log = EditLog::memory(0);
        log.path = Some(path);
        log
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of its own, so the tests do not fight over a path.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("western-persist-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the scratch directory");
        dir
    }

    #[test]
    fn an_edit_is_still_there_when_the_log_is_opened_again() {
        let dir = scratch("round-trip");
        let path = dir.join("world.wed");

        let mut log = EditLog::open(path.clone(), 42).expect("the log opens");
        log.append(StoredEdit {
            x: 3,
            y: 44,
            z: -7,
            block: 0,
            revision: 1,
        })
        .expect("the edit is written down");

        let read = EditLog::open(path, 42).expect("the log opens again");
        assert_eq!(read.len(), 1, "the edit survived");
        assert_eq!(read.edits()[0].x, 3);
        assert_eq!(read.edits()[0].z, -7);
        assert_eq!(read.edits()[0].block, 0, "a broken block is air");
        assert_eq!(read.max_revision(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_edits_of_a_chunk_are_the_edits_of_that_chunk() {
        let dir = scratch("by-chunk");
        let path = dir.join("world.wed");

        let mut log = EditLog::open(path.clone(), 42).expect("the log opens");
        // 16 blocks on a chunk edge, so x=3 is in chunk 0 and x=20 is in
        // chunk 1.
        log.append(StoredEdit {
            x: 3,
            y: 10,
            z: 1,
            block: 0,
            revision: 1,
        })
        .expect("written");
        log.append(StoredEdit {
            x: 20,
            y: 10,
            z: 1,
            block: 4,
            revision: 2,
        })
        .expect("written");

        let in_zero = log.edits_in_chunk(ChunkPos::new(0, 0));
        assert_eq!(in_zero.len(), 1, "one edit is in the first chunk");
        assert_eq!(in_zero[0].x, 3);

        let in_one = log.edits_in_chunk(ChunkPos::new(1, 0));
        assert_eq!(in_one.len(), 1, "one edit is in the second chunk");
        assert_eq!(in_one[0].x, 20);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_torn_record_at_the_end_is_skipped_and_the_rest_is_kept() {
        let dir = scratch("torn");
        let path = dir.join("world.wed");

        let mut log = EditLog::open(path.clone(), 42).expect("the log opens");
        log.append(StoredEdit {
            x: 1,
            y: 2,
            z: 3,
            block: 0,
            revision: 1,
        })
        .expect("written");
        log.append(StoredEdit {
            x: 4,
            y: 5,
            z: 6,
            block: 0,
            revision: 2,
        })
        .expect("written");

        // The server was killed halfway through writing the last record.
        let mut bytes = std::fs::read(&path).expect("the file is there");
        bytes.truncate(bytes.len() - 7);
        std::fs::write(&path, &bytes).expect("the file is truncated");

        let read = EditLog::open(path, 42).expect("the log opens");
        assert_eq!(read.len(), 1, "the whole record is kept");
        assert_eq!(read.edits()[0].x, 1);
        // The header is eight bytes and a record is twenty-two, so
        // cutting seven bytes off the end leaves fifteen of the second
        // record: the tail that did not finish.
        assert_eq!(read.torn(), 15, "the torn tail is reported");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_not_a_world_file_is_refused_rather_than_overwritten() {
        let dir = scratch("not-a-world-file");
        let path = dir.join("world.wed");
        std::fs::write(&path, b"this is somebody else's file").expect("the file is there");

        let why = EditLog::open(path.clone(), 42).expect_err("the file is refused");
        assert!(
            matches!(why, StoreError::NotAWorldFile { .. }),
            "the refusal says what is wrong: {why}"
        );
        assert_eq!(
            std::fs::read(&path).expect("the file is still there"),
            b"this is somebody else's file",
            "the file was not written to"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_world_file_from_another_world_is_refused() {
        let dir = scratch("another-world");
        let path = dir.join("world.wed");

        let mut log = EditLog::open(path.clone(), 42).expect("the log opens");
        log.append(StoredEdit {
            x: 1,
            y: 2,
            z: 3,
            block: 0,
            revision: 1,
        })
        .expect("written");

        let why = EditLog::open(path.clone(), 99).expect_err("the other world is refused");
        assert!(
            matches!(
                why,
                StoreError::DifferentWorld {
                    file_seed: 42,
                    world_seed: 99,
                    ..
                }
            ),
            "the refusal says which worlds: {why}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_log_that_is_not_kept_still_works_in_memory() {
        let mut log = EditLog::memory(42);
        log.append(StoredEdit {
            x: 1,
            y: 2,
            z: 3,
            block: 0,
            revision: 1,
        })
        .expect("written");
        assert_eq!(log.len(), 1, "the edit is in memory");
        assert!(log.path().is_none(), "and it is not on disk");
    }
}
