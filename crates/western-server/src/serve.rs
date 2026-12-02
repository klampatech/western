//! The dev server.
//!
//! It serves the client, the atlas and the chunk over HTTP, and it is the
//! first *server-authoritative* thing in the project: the client fetches
//! the world from here and never generates any of it.
//!
//! It is a dev server, not the production server. Its job is to make the
//! client runnable in a browser, and it is deliberately simple: a handful
//! of routes, no sessions, no websockets. The one thing it gets right is
//! the world — it generates the real terrain with the real generator and
//! encodes it with the real wire format, so what the client draws is what
//! the game would draw.

use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};

use western_core::BlockId;
use western_core::atlas::AtlasManifest;
use western_core::protocol::{BlockEntry, BlockTable, chunk_from_flat};

use western_world::chunk::ChunkPos;
use western_world::terrain::{self, TerrainMaterials, TerrainParams};

/// Where the server finds everything.
pub struct Options {
    /// The address to listen on.
    pub addr: String,
    /// The atlas manifest.
    pub manifest_path: PathBuf,
    /// The atlas image.
    pub atlas_path: PathBuf,
    /// The compiled client — the wasm-bindgen output, not the raw module.
    pub wasm_path: PathBuf,
    /// The JavaScript glue that loads the client.
    pub glue_path: PathBuf,
    /// The HTML shell.
    pub index_path: PathBuf,
    /// The chunk to serve.
    pub chunk: (i32, i32),
}

impl Default for Options {
    fn default() -> Self {
        Self {
            addr: "0.0.0.0:8080".to_string(),
            manifest_path: PathBuf::from("assets/textures/atlas.json"),
            atlas_path: PathBuf::from("assets/textures/atlas.png"),
            wasm_path: PathBuf::from("target/wasm32-unknown-unknown/debug/western_client_bg.wasm"),
            glue_path: PathBuf::from("target/wasm32-unknown-unknown/debug/western_client.js"),
            index_path: PathBuf::from("assets/web/index.html"),
            chunk: (0, 0),
        }
    }
}

/// Everything the server has ready to answer with.
struct Assets {
    index: Vec<u8>,
    glue: Vec<u8>,
    wasm: Vec<u8>,
    manifest_json: Vec<u8>,
    atlas_rgba: Vec<u8>,
    world_json: Vec<u8>,
}

/// The world, generated on demand and remembered.
///
/// The client asks for the chunks around where it is, so the server
/// has to be able to produce any chunk, not just the one it started
/// with. Generating a chunk is not free, and the client asks for the
/// same chunks again every time it walks back over them, so the
/// generated chunks are kept.
struct World {
    materials: TerrainMaterials,
    params: TerrainParams,
    cache: HashMap<ChunkPos, Vec<u8>>,
}

impl World {
    fn new(materials: TerrainMaterials, params: TerrainParams) -> World {
        World {
            materials,
            params,
            cache: HashMap::new(),
        }
    }

    /// The encoded chunk at a position.
    fn chunk(&mut self, pos: ChunkPos) -> Vec<u8> {
        if let Some(bytes) = self.cache.get(&pos) {
            return bytes.clone();
        }
        let chunk = terrain::generate_chunk(pos, &self.params, &self.materials);
        let flat = chunk.to_flat();

        let mut palette: Vec<u16> = Vec::new();
        for id in &flat {
            if !palette.contains(id) {
                palette.push(*id);
            }
        }
        let wire = chunk_from_flat(pos.x, pos.z, &flat, &palette);
        let bytes = wire.encode();
        self.cache.insert(pos, bytes.clone());
        bytes
    }
}

/// Serve until the process is stopped.
pub fn serve(options: Options) -> Result<(), Box<dyn Error + Send + Sync>> {
    let (assets, world) = build_assets(&options)?;

    println!(
        "western server: serving {} on http://{}/ — chunk {:?}",
        options.wasm_path.display(),
        options.addr,
        options.chunk
    );

    let server = tiny_http::Server::http(&options.addr)?;
    let mut world = world;
    for request in server.incoming_requests() {
        let url = request.url().to_string();
        let mut parts = url.splitn(2, '?');
        let path = parts.next().unwrap_or("/").to_string();
        let query = parts.next().unwrap_or("");

        // The CLIENT's own files are re-read on every request. They
        // change every time the client is rebuilt, and a dev server
        // that serves the build it read at startup lets you sit and
        // debug a bug you already fixed — which is a whole wasted
        // afternoon, because everything looks plausible.
        //
        // The world is not re-read: the terrain does not change while
        // the server runs, and generating it is the expensive part.
        let (data, content_type) = match path.as_str() {
            "/" | "/index.html" => (
                read_fresh(&options.index_path, &assets.index),
                "text/html; charset=utf-8",
            ),
            "/western_client.js" => (
                read_fresh(&options.glue_path, &assets.glue),
                "text/javascript; charset=utf-8",
            ),
            "/western_client_bg.wasm" => (
                read_fresh(&options.wasm_path, &assets.wasm),
                "application/wasm",
            ),
            "/atlas.json" => (assets.manifest_json.clone(), "application/json"),
            "/atlas.rgba" => (assets.atlas_rgba.clone(), "application/octet-stream"),
            "/world.json" => (assets.world_json.clone(), "application/json"),
            // The world is generated on demand: the client asks for
            // the chunks around where it is, so the server has to be
            // able to produce any chunk in the grid.
            "/chunk.bin" => (
                world.chunk(chunk_position(query, options.chunk)),
                "application/octet-stream",
            ),
            _ => (b"not found\n".to_vec(), "text/plain"),
        };

        let mut response = tiny_http::Response::from_data(data);
        if let Ok(header) =
            tiny_http::Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes())
        {
            response.add_header(header);
        }
        // A dev server that caches the client is a dev server that shows
        // you yesterday's build and lets you debug a bug you already
        // fixed.
        if let Ok(header) =
            tiny_http::Header::from_bytes(&b"Cache-Control"[..], &b"no-store, must-revalidate"[..])
        {
            response.add_header(header);
        }
        let _ = request.respond(response);
    }
    Ok(())
}

/// Read a file fresh, falling back to the copy read at startup.
///
/// The fallback matters: a client that was built and then deleted
/// should still serve the last good build rather than 500.
fn read_fresh(path: &Path, fallback: &[u8]) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|_| fallback.to_vec())
}

/// Read everything the server needs, and the world it serves.
fn build_assets(options: &Options) -> Result<(Assets, World), Box<dyn Error + Send + Sync>> {
    let manifest_bytes = std::fs::read(&options.manifest_path)?;
    let manifest: AtlasManifest = serde_json::from_slice(&manifest_bytes)?;

    let atlas_png = std::fs::read(&options.atlas_path)?;
    let atlas_rgba = decode_png(&atlas_png)?;

    // The block table: air, then one block per material, in the manifest's
    // order. The manifest is the list of materials, so the server and the
    // client cannot disagree about what exists.
    let mut entries = vec![BlockEntry {
        id: 0,
        name: "air".to_string(),
    }];
    for (index, material) in manifest.materials.iter().enumerate() {
        entries.push(BlockEntry {
            id: (index + 1) as u16,
            name: material.name.clone(),
        });
    }
    let table = BlockTable { blocks: entries };
    let world_json = serde_json::to_vec(&table)?;

    let assets = Assets {
        index: std::fs::read(&options.index_path)?,
        glue: std::fs::read(&options.glue_path)?,
        wasm: std::fs::read(&options.wasm_path)?,
        manifest_json: manifest_bytes,
        atlas_rgba,
        world_json,
    };
    let world = World::new(terrain_materials(&manifest), TerrainParams::default());
    Ok((assets, world))
}

/// The materials the terrain is made of, looked up in the manifest.
fn terrain_materials(manifest: &AtlasManifest) -> TerrainMaterials {
    let id_of = |name: &str| {
        let index = manifest
            .materials
            .iter()
            .position(|m| m.name == name)
            .unwrap_or_else(|| panic!("the atlas has no material named {name}"));
        BlockId::from_raw((index + 1) as u16)
    };
    TerrainMaterials {
        red_rock: id_of("red_rock"),
        cap_rock: id_of("cap_rock"),
        red_rock_pale: id_of("red_rock_pale"),
        red_rock_dark: id_of("red_rock_dark"),
        red_dirt: id_of("red_dirt"),
        sand: id_of("sand"),
        alkali_white: id_of("alkali_white"),
        cracked_stone: id_of("cracked_stone"),
        water: id_of("water"),
        dry_grass: id_of("dry_grass"),
    }
}

/// Read a chunk position out of a query string.
///
/// `/chunk.bin?x=3&z=-2` is the chunk at (3, -2); a request with no
/// position is the chunk the server was started with.
fn chunk_position(query: &str, fallback: (i32, i32)) -> ChunkPos {
    let value = |key: &str| {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(key))
            .and_then(|pair| pair.strip_prefix('='))
            .and_then(|raw| raw.trim().parse::<i32>().ok())
    };
    ChunkPos::new(
        value("x").unwrap_or(fallback.0),
        value("z").unwrap_or(fallback.1),
    )
}

/// Decode a PNG into raw RGBA bytes.
fn decode_png(bytes: &[u8]) -> Result<Vec<u8>, Box<dyn Error + Send + Sync>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![0u8; reader.output_buffer_size().unwrap_or(0)];
    let info = reader.next_frame(&mut buffer)?;
    buffer.truncate(info.buffer_size());

    let expected = (info.width as usize) * (info.height as usize) * 4;
    if buffer.len() != expected {
        return Err(format!(
            "the atlas decoded to {} bytes, not {expected} — it must be RGBA",
            buffer.len()
        )
        .into());
    }
    Ok(buffer)
}

/// The default path to the HTML shell, if it exists.
pub fn default_index_path() -> PathBuf {
    Path::new("assets/web/index.html").to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The repository root, so the tests find the same files the server
    /// does when it is run from the root.
    fn repo_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("the workspace root")
            .to_path_buf()
    }

    /// Options pointing at the real repository.
    fn repo_options() -> Options {
        let root = repo_root();
        Options {
            manifest_path: root.join("assets/textures/atlas.json"),
            atlas_path: root.join("assets/textures/atlas.png"),
            index_path: root.join("assets/web/index.html"),
            wasm_path: root.join("target/wasm32-unknown-unknown/debug/western_client_bg.wasm"),
            glue_path: root.join("target/wasm32-unknown-unknown/debug/western_client.js"),
            ..Options::default()
        }
    }

    #[test]
    fn the_server_assets_can_be_built() {
        // The server's whole job is to have the world's bytes ready. If
        // this fails, the client has nothing to draw.
        let options = repo_options();
        let (assets, mut world) = build_assets(&options).expect("the assets build");

        assert!(!assets.index.is_empty(), "no HTML shell");
        assert!(!assets.glue.is_empty(), "no client glue");
        assert!(!assets.wasm.is_empty(), "no client wasm");
        assert!(!assets.atlas_rgba.is_empty(), "no atlas pixels");

        // The chunk must decode back into exactly one chunk's worth.
        let bytes = world.chunk(ChunkPos::new(0, 0));
        let wire = western_core::protocol::ChunkWire::decode(&bytes).unwrap();
        let flat = western_core::protocol::chunk_to_flat(&wire).unwrap();
        assert_eq!(flat.len(), 16 * 128 * 16);
    }

    #[test]
    fn a_rebuilt_client_is_served_without_restarting_the_server() {
        // The trap this closes: the server used to read the client at
        // startup, so a rebuilt client was not served until the server
        // was restarted — and the browser showed the previous build
        // while the page looked perfectly plausible.
        let dir = std::env::temp_dir().join(format!("western-fresh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("client.js");

        std::fs::write(&file, b"the first build").unwrap();
        assert_eq!(read_fresh(&file, b"the fallback"), b"the first build");

        // The client is rebuilt.
        std::fs::write(&file, b"the second build").unwrap();
        assert_eq!(read_fresh(&file, b"the fallback"), b"the second build");

        // The build is cleaned away: the server still serves the last
        // good copy rather than failing.
        std::fs::remove_file(&file).unwrap();
        assert_eq!(read_fresh(&file, b"the fallback"), b"the fallback");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_chunk_can_be_asked_for_by_position() {
        let options = repo_options();
        let (_assets, mut world) = build_assets(&options).expect("the assets build");

        for pos in [
            ChunkPos::new(0, 0),
            ChunkPos::new(3, -2),
            ChunkPos::new(-7, 11),
        ] {
            let bytes = world.chunk(pos);
            let wire = western_core::protocol::ChunkWire::decode(&bytes).unwrap();
            assert_eq!(wire.pos_x, pos.x, "the chunk knows where it is");
            assert_eq!(wire.pos_z, pos.z, "the chunk knows where it is");
        }
    }

    #[test]
    fn the_query_string_asks_for_a_chunk() {
        assert_eq!(chunk_position("x=3&z=-2", (0, 0)), ChunkPos::new(3, -2));
        assert_eq!(chunk_position("z=5", (0, 0)), ChunkPos::new(0, 5));
        // No position at all is the chunk the server started with.
        assert_eq!(chunk_position("", (7, 8)), ChunkPos::new(7, 8));
    }

    #[test]
    fn the_world_is_continuous_across_chunk_borders() {
        // The client streams chunks next to each other, so the ground
        // at the edge of one chunk has to meet the ground at the edge
        // of the next. If the generator treated each chunk as its own
        // island, the streamed world would have cliffs down every
        // border.
        let options = repo_options();
        let (_assets, mut world) = build_assets(&options).expect("the assets build");

        let height_of = |bytes: &[u8], x: usize, z: usize| -> i32 {
            let wire = western_core::protocol::ChunkWire::decode(bytes).unwrap();
            let flat = western_core::protocol::chunk_to_flat(&wire).unwrap();
            for y in (0..128).rev() {
                if flat[y * 16 * 16 + z * 16 + x] != 0 {
                    return y as i32;
                }
            }
            0
        };

        for z in [0usize, 5, 11] {
            let left = world.chunk(ChunkPos::new(0, 0));
            let right = world.chunk(ChunkPos::new(1, 0));
            let a = height_of(&left, 15, z);
            let b = height_of(&right, 0, z);
            assert!(
                (a - b).abs() <= 2,
                "the ground jumps from {a} to {b} across the border at z={z}"
            );
        }
    }

    #[test]
    fn the_block_table_names_every_material() {
        let options = repo_options();
        let (assets, _world) = build_assets(&options).expect("the assets build");
        let table: BlockTable = serde_json::from_slice(&assets.world_json).unwrap();
        assert!(table.material_of(BlockId::from_raw(0)).is_some(), "air");
        assert!(
            table.material_of(BlockId::from_raw(1)).is_some(),
            "a material"
        );
    }
}
