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
//!
//! **It owns the player too.** The routes under `/player/` are the
//! authority model of **D30**: a client joins, asks the server where it
//! is, tells the server what it wants to do, and is told where the
//! player actually is. The transport here is plain HTTP because the dev
//! server is plain HTTP — the *model* is what this milestone is about,
//! and the model does not change when the transport does.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use western_core::BlockId;
use western_core::atlas::AtlasManifest;
use western_core::player::{BlockEdit, JoinRequest, decode_inputs};
use western_core::protocol::{BlockEntry, BlockTable};
use western_sim::TickRate;

use western_world::chunk::ChunkPos;
use western_world::terrain::{TerrainMaterials, TerrainParams};

use crate::persist::EditLog;
use crate::player::{EditOutcome, ServerWorld};
use crate::world::World;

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
    /// Which build of the client to serve: `release` or `debug`.
    ///
    /// The release build is the default because the dev server is what
    /// a person *plays*: a debug wasm meshes a chunk seven times
    /// slower (measured: 62ms against 8ms), and the mesher runs on the
    /// browser's main thread, so a debug client feels like a slow one.
    pub profile: String,
    /// Whether the town is planted in the world.
    ///
    /// The town is planted by default. `false` leaves the country
    /// without it, which is the **control**: the same camera on the
    /// same ground, with the town taken away.
    pub town: bool,
    /// Where the world's edits are kept.
    ///
    /// `None` means the world is **not** persisted: the edits live in
    /// the server's memory and are gone when it stops, which is the
    /// behaviour this project had before D35. A path means the edits are
    /// written down as they are made, so the world is the same world
    /// the next time the server starts.
    pub world_path: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            addr: "0.0.0.0:8080".to_string(),
            manifest_path: PathBuf::from("assets/textures/atlas.json"),
            atlas_path: PathBuf::from("assets/textures/atlas.png"),
            wasm_path: PathBuf::from(
                "target/wasm32-unknown-unknown/release/western_client_bg.wasm",
            ),
            glue_path: PathBuf::from("target/wasm32-unknown-unknown/release/western_client.js"),
            index_path: PathBuf::from("assets/web/index.html"),
            chunk: (0, 0),
            profile: "release".to_string(),
            // The town is planted by default. `--no-town` takes it away.
            town: true,
            // The world is persisted by default: a server that forgets
            // every hole the moment it stops is not the same world for
            // everybody. `--no-world` turns it off.
            world_path: Some(PathBuf::from(".world/edits.wed")),
        }
    }
}

impl Options {
    /// Point the client paths at a build profile.
    ///
    /// The profile is the directory the build lands in, so this is the
    /// whole of the difference between a fast client and a slow one.
    pub fn set_profile(&mut self, profile: &str) {
        self.profile = profile.to_string();
        let dir = PathBuf::from("target/wasm32-unknown-unknown").join(profile);
        self.wasm_path = dir.join("western_client_bg.wasm");
        self.glue_path = dir.join("western_client.js");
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

/// Serve until the process is stopped.
pub fn serve(options: Options) -> Result<(), Box<dyn Error + Send + Sync>> {
    let (assets, world) = build_assets(&options)?;
    // What the world file holds, said out loud. A server that quietly
    // forgets a hole is worse than a server that says it forgot.
    let world_file = match world.log().path() {
        Some(path) => format!("{} — {} edits", path.display(), world.log().len()),
        None => "not persisted — the edits live in memory only".to_string(),
    };
    let torn = world.log().torn();
    let server_world = Arc::new(ServerWorld::new(world, TickRate::DEFAULT));

    // The tick: the server's own clock. The players are simulated here,
    // not in the request handler, because a player that only moves when
    // somebody asks about it is a player that stutters.
    let running = Arc::new(AtomicBool::new(true));
    let ticker = {
        let world = server_world.clone();
        let running = running.clone();
        thread::spawn(move || {
            let step = Duration::from_secs_f64(1.0 / 60.0);
            while running.load(Ordering::Relaxed) {
                let start = Instant::now();
                world.tick();
                // The tick is a fixed step, so the clock does not drift
                // with the work: a slow tick costs time, not accuracy.
                let elapsed = start.elapsed();
                if let Some(rest) = step.checked_sub(elapsed) {
                    thread::sleep(rest);
                }
            }
        })
    };

    println!(
        "western server: serving {} on http://{}/ — chunk {:?}",
        options.wasm_path.display(),
        options.addr,
        options.chunk
    );
    println!("western server: the world's edits are in {world_file}");
    if torn > 0 {
        eprintln!(
            "western server: {torn} bytes at the end of the world file were a write that did \
             not finish, and were skipped"
        );
    }

    let server = tiny_http::Server::http(&options.addr)?;
    for mut request in server.incoming_requests() {
        let (data, content_type, status) = handle(&mut request, &server_world, &assets, &options);

        let mut response = tiny_http::Response::from_data(data).with_status_code(status);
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

    running.store(false, Ordering::Relaxed);
    let _ = ticker.join();
    Ok(())
}

/// Answer one request.
///
/// The body is read only for the routes that take one, and it is read
/// through the request's own reader so that the request can still be
/// answered afterwards.
fn handle(
    request: &mut tiny_http::Request,
    server: &ServerWorld,
    assets: &Assets,
    options: &Options,
) -> (Vec<u8>, &'static str, u16) {
    let url = request.url().to_string();
    let mut parts = url.splitn(2, '?');
    let path = parts.next().unwrap_or("/").to_string();
    let query = parts.next().unwrap_or("");

    let body = if path.starts_with("/player/") || path.starts_with("/block/") {
        let mut body = Vec::new();
        let _ = request.as_reader().read_to_end(&mut body);
        body
    } else {
        Vec::new()
    };

    // The CLIENT's own files are re-read on every request. They
    // change every time the client is rebuilt, and a dev server
    // that serves the build it read at startup lets you sit and
    // debug a bug you already fixed — which is a whole wasted
    // afternoon, because everything looks plausible.
    //
    // The world is not re-read: the terrain does not change while
    // the server runs, and generating it is the expensive part.
    match path.as_str() {
        "/" | "/index.html" => (
            read_fresh(&options.index_path, &assets.index),
            "text/html; charset=utf-8",
            200,
        ),
        "/western_client.js" => (
            read_fresh(&options.glue_path, &assets.glue),
            "text/javascript; charset=utf-8",
            200,
        ),
        "/western_client_bg.wasm" => (
            read_fresh(&options.wasm_path, &assets.wasm),
            "application/wasm",
            200,
        ),
        "/atlas.json" => (assets.manifest_json.clone(), "application/json", 200),
        "/atlas.rgba" => (assets.atlas_rgba.clone(), "application/octet-stream", 200),
        "/world.json" => (assets.world_json.clone(), "application/json", 200),
        // The world is generated on demand: the client asks for
        // the chunks around where it is, so the server has to be
        // able to produce any chunk in the grid.
        "/chunk.bin" => (
            server.chunk_bytes(chunk_position(query, options.chunk)),
            "application/octet-stream",
            200,
        ),

        // The player's own routes. The client asks to join, says what
        // it wants to do, and is told where the player is.
        "/player/join" => {
            let wanted: JoinRequest = match serde_json::from_slice(&body) {
                Ok(wanted) => wanted,
                Err(why) => {
                    return (
                        format!("{{\"error\":\"{why}\"}}").into_bytes(),
                        "application/json",
                        400,
                    );
                }
            };
            match server.join(&wanted) {
                Some(reply) => (
                    serde_json::to_vec(&reply).unwrap_or_default(),
                    "application/json",
                    200,
                ),
                None => (
                    b"{\"error\":\"there is no ground there\"}".to_vec(),
                    "application/json",
                    400,
                ),
            }
        }
        "/player/input" => {
            let Some(id) = query_id(query) else {
                return (b"no client id".to_vec(), "text/plain; charset=utf-8", 400);
            };
            let inputs = match decode_inputs(&body) {
                Ok(inputs) => inputs,
                Err(why) => {
                    return (
                        format!("{why}").into_bytes(),
                        "text/plain; charset=utf-8",
                        400,
                    );
                }
            };
            for input in inputs {
                server.input(id, input);
            }
            match server.state(id) {
                Some(state) => (state.encode(), "application/octet-stream", 200),
                None => (b"no such player".to_vec(), "text/plain; charset=utf-8", 400),
            }
        }
        // A block edit. The client says what it wants; the server
        // decides. The answer is the chunk the server changed, so the
        // client draws what the server did rather than what it hoped
        // for.
        "/block/edit" => {
            let Some(id) = query_id(query) else {
                return (b"no client id".to_vec(), "text/plain; charset=utf-8", 400);
            };
            let Some(edit) = query_edit(query) else {
                return (
                    b"the edit needs x, y, z and a block".to_vec(),
                    "text/plain; charset=utf-8",
                    400,
                );
            };
            match server.edit(id, &edit) {
                EditOutcome::Saved(chunk) => (chunk, "application/octet-stream", 200),
                EditOutcome::Refused => (
                    b"the server would not make that edit\n".to_vec(),
                    "text/plain; charset=utf-8",
                    400,
                ),
                // The server's problem, not the client's: the edit was
                // not made, and the client is told so rather than being
                // left to believe in a hole that is not there.
                EditOutcome::NotSaved(why) => (
                    format!("the edit was not saved: {why}\n").into_bytes(),
                    "text/plain; charset=utf-8",
                    500,
                ),
            }
        }
        // What has changed in the world. The usual answer is nothing,
        // so a client can ask on a timer without cost.
        "/world/revisions" => {
            let since = query_number(query, "since").unwrap_or(0.0) as u64;
            (
                serde_json::to_vec(&server.revisions(since)).unwrap_or_default(),
                "application/json",
                200,
            )
        }
        "/player/roster" => {
            let Some(id) = query_id(query) else {
                return (b"no client id".to_vec(), "text/plain; charset=utf-8", 400);
            };
            (server.roster(id).encode(), "application/octet-stream", 200)
        }

        _ => (b"not found\n".to_vec(), "text/plain", 404),
    }
}

/// Read a number out of a query string.
fn query_number(query: &str, key: &str) -> Option<f32> {
    query
        .split('&')
        .filter_map(|pair| pair.strip_prefix(key))
        .filter_map(|rest| rest.strip_prefix('='))
        .find_map(|value| value.trim().parse::<f32>().ok())
}

/// The block edit a client asked for, if it asked for one properly.
fn query_edit(query: &str) -> Option<BlockEdit> {
    Some(BlockEdit {
        x: query_number(query, "x")? as i32,
        y: query_number(query, "y")? as i32,
        z: query_number(query, "z")? as i32,
        block: query_number(query, "block")? as u16,
    })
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
    let world = world_for(options, &manifest)?;
    Ok((assets, world))
}

/// The world the server serves: the country, and the edits on top of it.
///
/// The edits are kept in a file, so the world is the same world the
/// next time the server starts. Without a file the edits live in
/// memory only, and the country is regenerated from nothing — which is
/// what the world did before D35.
fn world_for(
    options: &Options,
    manifest: &AtlasManifest,
) -> Result<World, Box<dyn Error + Send + Sync>> {
    let params = TerrainParams::default();
    let log = match &options.world_path {
        Some(path) => EditLog::open(path.clone(), params.seed)?,
        None => EditLog::memory(params.seed),
    };
    let mut world = World::with_log(terrain_materials(manifest), params, log);
    // The town is put down at the start, and it is put down by hand:
    // the buildings are the ones in the town module, set on the ground
    // that is actually there.
    if options.town {
        crate::town::plant(&mut world, manifest);
    }
    Ok(world)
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

/// The value of a key in a query string.
///
/// `/chunk.bin?x=3&z=-2` is the chunk at (3, -2); `/player/input?id=4`
/// is the input for the client numbered 4.
fn query_value<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(key))
        .and_then(|pair| pair.strip_prefix('='))
}

/// Read a chunk position out of a query string.
///
/// A request with no position is the chunk the server was started with.
fn chunk_position(query: &str, fallback: (i32, i32)) -> ChunkPos {
    let value = |key: &str| query_value(query, key).and_then(|raw| raw.trim().parse::<i32>().ok());
    ChunkPos::new(
        value("x").unwrap_or(fallback.0),
        value("z").unwrap_or(fallback.1),
    )
}

/// Read a client id out of a query string.
fn query_id(query: &str) -> Option<u32> {
    query_value(query, "id").and_then(|raw| raw.trim().parse::<u32>().ok())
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
            wasm_path: root.join("target/wasm32-unknown-unknown/release/western_client_bg.wasm"),
            glue_path: root.join("target/wasm32-unknown-unknown/release/western_client.js"),
            // A test does not get a world of its own: the world file
            // lives in the repository, and a test run must not leave one
            // behind. The world under test is the country, not the file.
            world_path: None,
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
        let bytes = world.wire(ChunkPos::new(0, 0));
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
            let bytes = world.wire(pos);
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
    fn the_query_string_asks_for_a_client() {
        assert_eq!(query_id("id=4"), Some(4));
        assert_eq!(query_id("x=1&id=9"), Some(9));
        assert_eq!(query_id(""), None);
        assert_eq!(query_id("id=nope"), None);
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
            let left = world.wire(ChunkPos::new(0, 0));
            let right = world.wire(ChunkPos::new(1, 0));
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

    #[test]
    fn the_server_answers_a_join_with_a_player_and_a_position() {
        // The route, end to end, without a browser: the client's first
        // move is to ask the server where it is.
        let options = repo_options();
        let (_assets, world) = build_assets(&options).expect("the assets build");
        let server = ServerWorld::new(world, TickRate::DEFAULT);

        let wanted = JoinRequest {
            x: 8.0,
            z: 8.0,
            desync: 0.0,
        };
        let reply = server.join(&wanted).expect("the player joins");
        assert_eq!(reply.id, 1);
        assert!(reply.position[1] > 1.0);
    }
}
