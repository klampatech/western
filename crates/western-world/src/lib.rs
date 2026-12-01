//! World generation and storage: chunks, heightmaps, lighting, biomes.
//!
//! Chunk generation and lighting live on the *server*. The client never
//! generates a chunk — it receives them. That is the server-authoritative
//! split from `docs/SPEC.md` § 7, and it is what lets a second client
//! join and see the same world without a second source of truth.

pub mod chunk;

pub use chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk, ChunkPos};
