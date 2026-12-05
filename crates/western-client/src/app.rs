//! The browser client: the wasm app that boots, fetches, meshes and draws.
//!
//! This is the first thing a human can run. It does five things and stops:
//!
//! 1. Fetches the world from the server — the atlas manifest, the block
//!    table, the chunk, the atlas pixels. **It never generates any of
//!    it.** The server owns the world; the client is a view.
//! 2. Meshes the chunk into geometry.
//! 3. Draws it with one sun.
//! 4. Lets the player walk around it.
//! 5. **Asks the server where the player is**, and corrects its own
//!    prediction toward the answer.
//!
//! The fifth is the important one. The client predicts the player so
//! that the controls feel instant, and the prediction is a guess: the
//! server owns the player, and a guess that is never checked is a
//! second source of truth. So the client tells the server what it wants
//! to do, and the server tells it where the player is; the client
//! rewinds to that answer and replays what the server has not seen.
//!
//! Everything here is browser-only. The parts that are not — the mesher,
//! the camera, the wire format, the reconciliation — are plain Rust and
//! are tested natively.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent};

use std::collections::BTreeSet;

use western_core::atlas::AtlasManifest;
use western_core::player::{
    BlockEdit, JoinReply, JoinRequest, PlayerInput, PlayerRoster, PlayerState, RemotePlayer,
    WorldRevisions,
};
use western_core::protocol::BlockTable;
use western_world::chunk::ChunkPos;

use crate::camera::{Camera, Input, look};
use crate::figure::player_mesh;
use crate::mesher::Sun;
use crate::player::LocalPlayer;
use crate::render::webgl2::WebGl2Renderer;
use crate::render::{ChunkMesh, PlayerMesh, RenderFrame, Renderer};
use crate::stream::STREAM_RADIUS;
use crate::stream::{ChunkPlan, Geometry, chunk_at};
use crate::world::ClientWorld;

/// How often the client tells the server what it wants to do, in
/// seconds.
///
/// The inputs are not dropped — they are queued and sent in a run — so
/// this is how often the client *speaks*, not how often the player
/// thinks.
const SEND_INTERVAL: f64 = 0.05;

/// How often the client asks who else is in the world, in seconds.
const ROSTER_INTERVAL: f64 = 0.1;

/// Start the client.
#[wasm_bindgen(start)]
pub fn start() {
    wasm_bindgen_futures::spawn_local(async {
        if let Err(why) = boot().await {
            log(&format!("western client: {why}"));
        }
    });
}

/// Write a line to the browser's console, and to the page if it has one.
fn log(message: &str) {
    web_sys::console::log_1(&JsValue::from_str(message));
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        if let Some(panel) = document.get_element_by_id("log") {
            if let Ok(line) = document.create_element("p") {
                line.set_inner_html(message);
                let _ = panel.append_child(&line);
            }
            // The log is a rolling window, not a transcript: a world
            // that streams logs a line per chunk, and a panel that
            // grows forever covers the thing it is describing.
            while panel.child_element_count() > 12 {
                if let Some(first) = panel.first_element_child() {
                    let _ = panel.remove_child(&first);
                } else {
                    break;
                }
            }
        }
    }
}

/// Write a line to the page's authority panel, if it has one.
fn panel(id: &str, text: &str) {
    if let Some(document) = web_sys::window().and_then(|w| w.document())
        && let Some(element) = document.get_element_by_id(id)
    {
        element.set_inner_html(text);
    }
}

/// The other players, and the geometry to draw them with.
///
/// The geometry is rebuilt when a player moves, and the revision says
/// so: a renderer that watches only the number of quads cannot tell
/// "the same player" from "the same player somewhere else".
#[derive(Default)]
struct Others {
    /// Where each player is, according to the server.
    roster: Vec<RemotePlayer>,
    /// The revision of each player's geometry, and the position it was
    /// built for.
    built: HashMap<u32, (u64, [f32; 3])>,
    /// The next revision number.
    revision: u64,
}

impl Others {
    /// The server says who else is here.
    fn set_roster(&mut self, roster: Vec<RemotePlayer>) {
        self.roster = roster;
    }

    /// The geometry to draw the other players with.
    fn meshes(&mut self, tile: u32) -> Vec<PlayerMesh> {
        let sun = Sun::default();
        let mut out = Vec::with_capacity(self.roster.len());
        for remote in self.roster.clone() {
            let stored = self.built.get(&remote.id).copied();
            let revision = match stored {
                Some((revision, position)) if position == remote.position => revision,
                _ => {
                    self.revision += 1;
                    self.revision
                }
            };
            self.built.insert(remote.id, (revision, remote.position));
            out.push(PlayerMesh {
                id: remote.id,
                revision,
                mesh: Rc::new(player_mesh(remote.position, tile, &sun)),
            });
        }
        out
    }
}

/// When the client last spoke to the server.
#[derive(Default)]
struct Net {
    /// When the inputs were last sent.
    sent_at: f64,
    /// When the roster was last asked for.
    roster_at: f64,
}

async fn boot() -> Result<(), String> {
    let window = web_sys::window().ok_or("there is no window")?;
    let document = window.document().ok_or("there is no document")?;
    let canvas: HtmlCanvasElement = document
        .get_element_by_id("canvas")
        .ok_or("there is no canvas")?
        .dyn_into::<HtmlCanvasElement>()
        .map_err(|_| "the canvas element is not a canvas")?;

    log("fetching the world…");

    let manifest: AtlasManifest = serde_json::from_slice(&fetch("/atlas.json").await?)
        .map_err(|e| format!("the manifest did not parse: {e}"))?;
    let blocks: BlockTable = serde_json::from_slice(&fetch("/world.json").await?)
        .map_err(|e| format!("the block table did not parse: {e}"))?;

    // The block the right button places. The block table is the
    // server's list, so the client can only ask for something the
    // server knows about.
    let place_block = blocks
        .blocks
        .iter()
        .find(|entry| entry.name == "adobe_plaster")
        .or_else(|| blocks.blocks.iter().find(|entry| entry.name == "red_rock"))
        .map(|entry| entry.id)
        .unwrap_or(1);

    let plan = ChunkPlan::new(STREAM_RADIUS);
    let world = Rc::new(RefCell::new(ClientWorld::new(blocks, manifest.clone())));
    let geometry = Rc::new(RefCell::new(Geometry::new(plan)));
    // The chunks to draw. Rebuilt when the geometry changes, so the
    // frame loop does not rebuild it sixty times a second.
    let drawn: Rc<RefCell<Vec<ChunkMesh>>> = Rc::new(RefCell::new(Vec::new()));

    // The first chunk is fetched before anything else, because the
    // camera opens above the ground it can see.
    let centre = ChunkPos::new(0, 0);
    let wire = fetch_chunk(centre).await?;
    {
        let mut w = world.borrow_mut();
        w.insert(&wire)
            .map_err(|e| format!("the world did not build: {e}"))?;
    }
    {
        let w = world.borrow();
        let mut g = geometry.borrow_mut();
        g.on_chunk(&w, centre);
    }
    *drawn.borrow_mut() = geometry.borrow().chunks();
    log("the first chunk is here");

    // What came out of the mesher, in numbers. A black screen is either
    // a dark texture or a dark light, and the difference is one line of
    // logging rather than an afternoon of guessing.
    {
        let chunks = drawn.borrow();
        let mut lights: Vec<f32> = chunks
            .iter()
            .flat_map(|chunk| chunk.mesh.quads.iter())
            .flat_map(|q| q.vertices.iter().map(|v| v.light))
            .collect();
        lights.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (low, high) = match (lights.first(), lights.last()) {
            (Some(a), Some(b)) => (*a, *b),
            _ => (0.0, 0.0),
        };
        let quads: usize = chunks.iter().map(|chunk| chunk.mesh.quads.len()).sum();
        log(&format!(
            "meshed {} quads over {} chunks, light {:.3}..{:.3}",
            quads,
            chunks.len(),
            low,
            high
        ));
    }

    // The atlas pixels: raw RGBA, so the browser does not have to decode
    // an image.
    let width = manifest.cell_size() * manifest.grid;
    let height = width;
    let rgba = fetch("/atlas.rgba").await?;
    if rgba.len() != (width * height * 4) as usize {
        return Err(format!(
            "the atlas was {} bytes, not {}",
            rgba.len(),
            width * height * 4
        ));
    }

    let mut renderer = WebGl2Renderer::new(&canvas, manifest.clone()).map_err(|e| e.to_string())?;

    // ?debug=1 shows the atlas, 2 the light, 3 the texture coordinates.
    // It is the difference between guessing and knowing.
    let debug = web_sys::window()
        .map(|w| w.location())
        .and_then(|l| l.search().ok())
        .and_then(|search| {
            search
                .trim_start_matches('?')
                .split('&')
                .find_map(|pair| pair.strip_prefix("debug="))
                .and_then(|value| value.parse::<i32>().ok())
        })
        .unwrap_or(0);
    renderer.set_debug(debug);
    if debug != 0 {
        log(&format!("debug view {debug}"));
    }
    // ?fog=0 turns the haze off. The negative control: the way to
    // prove the haze is doing something is to see the picture without
    // it.
    let fog = !web_sys::window()
        .map(|w| w.location())
        .and_then(|l| l.search().ok())
        .map(|search| search.contains("fog=0"))
        .unwrap_or(false);
    renderer.set_fog(fog);
    renderer
        .upload_atlas(&rgba, width, height)
        .map_err(|e| e.to_string())?;
    log("atlas uploaded");

    // The player opens on the country: standing on the ground at the
    // corner farthest from the tallest thing in view, looking at the
    // summit.
    //
    // A camera at ground level used to see a wall of rock, because the
    // camera could fly and the world was one chunk wide: there was no
    // "far enough" to stand back to. Now the camera is a person
    // standing on the ground, and a person on the ground in this
    // country sees the mesa across the flats — which is the view the
    // game is actually about.
    let (summit, corner, standing) = {
        let world = world.borrow();
        let summit = world.summit().unwrap_or((8, 24, 8));
        let corners = [(1, 1), (14, 1), (1, 14), (14, 14)];
        let corner = corners
            .iter()
            .max_by_key(|(x, z)| {
                let dx = (summit.0 - x).pow(2);
                let dz = (summit.2 - z).pow(2);
                dx + dz
            })
            .copied()
            .unwrap_or((1, 1));
        let standing = world.surface_height(corner.0, corner.1).unwrap_or(22);
        (summit, corner, standing)
    };
    let from = glam::Vec3::new(
        corner.0 as f32 + 0.5,
        standing as f32,
        corner.1 as f32 + 0.5,
    );

    // ?cam=x,y,z&look=x,y,z puts the camera somewhere, so a view can be
    // shared and a bug can be looked at from the same place twice.
    let camera = Rc::new(RefCell::new(match camera_from_url(from, summit) {
        Some(camera) => camera,
        None => Camera::looking_at(
            from,
            glam::Vec3::new(
                summit.0 as f32 + 0.5,
                // Six below the top, so the mesa fills the frame instead
                // of sitting small under a lot of empty sky.
                (summit.1 as f32).max(0.0) - 6.0,
                summit.2 as f32 + 0.5,
            ),
        ),
    }));
    // Log where the camera ACTUALLY is. The line used to print the
    // default even when the URL asked for somewhere else, which made
    // every shared link look like it had been ignored.
    {
        let camera = camera.borrow();
        log(&format!(
            "camera at {:?} looking at {:?}",
            camera.position,
            camera.forward()
        ));
    }

    // **The server owns the player.** The client asks to join, and the
    // server answers with a player and the authoritative place for it.
    // The client's prediction starts there — not where the client
    // thought it was going to start.
    //
    // The client asks for a *column*, not a position: the server decides
    // where in that column the player stands.
    let wanted = JoinRequest {
        x: camera.borrow().position.x,
        z: camera.borrow().position.z,
        // ?desync=3 makes the server *lie* about this player by three
        // blocks. It is the negative control: the way to prove the
        // client really follows the server is to see the server lie.
        desync: query_number(crate::diagnostics::DESYNC).unwrap_or(0.0),
    };
    let reply: JoinReply = join(&wanted).await?;
    log(&format!(
        "joined as client {} — the server puts the player at {:?}",
        reply.id, reply.position
    ));

    // The client's prediction starts exactly where the server says the
    // player is.
    let player = Rc::new(RefCell::new(LocalPlayer::at(reply.position)));
    // ?reconcile=0 turns the correction off. The other half of the
    // negative control: with it off, the client's own guess is the only
    // truth the player has.
    player.borrow_mut().set_reconcile(!query_is(
        crate::diagnostics::RECONCILE,
        crate::diagnostics::OFF,
    ));
    {
        let w = world.borrow();
        if let Some(chunk) = w.chunk(centre) {
            player.borrow_mut().on_chunk(centre, chunk);
        }
    }
    log("the player is on the ground");

    // The rest of the neighbourhood arrives in the background: the
    // world fills in while the player is already looking at it.
    for pos in plan.wanted(centre) {
        if pos == centre {
            continue;
        }
        spawn_fetch(
            world.clone(),
            geometry.clone(),
            drawn.clone(),
            player.clone(),
            pos,
        );
    }

    // The body the other players are drawn with.
    let tile = manifest
        .pick_tile("adobe_plaster", 0, 0, 0)
        .or_else(|| manifest.pick_tile("red_rock", 0, 0, 0))
        .unwrap_or(0);

    let input = Rc::new(RefCell::new(Input::default()));

    wire_input(
        &canvas,
        &input,
        &camera,
        &world,
        &geometry,
        &drawn,
        &player,
        reply.id,
        place_block,
    );

    let renderer = Rc::new(RefCell::new(renderer));
    resize(&canvas, &renderer);

    // The server's last answer, and who else is here.
    let authority: Rc<RefCell<Option<PlayerState>>> = Rc::new(RefCell::new(None));
    let others: Rc<RefCell<Others>> = Rc::new(RefCell::new(Others::default()));
    let net: Rc<RefCell<Net>> = Rc::new(RefCell::new(Net::default()));
    // The world's revision this client has seen. The client asks for
    // what is newer than this.
    let seen: Rc<RefCell<u64>> = Rc::new(RefCell::new(0));

    loop_frames(
        window.clone(),
        renderer,
        camera,
        input,
        world.clone(),
        geometry.clone(),
        drawn.clone(),
        player,
        plan,
        centre,
        canvas.clone(),
        reply.id,
        authority,
        others,
        net,
        tile,
        query_is(crate::diagnostics::OTHERS, crate::diagnostics::OFF),
        seen,
    );

    Ok(())
}

/// Read a camera override out of the URL, if there is one.
fn camera_from_url(fallback_from: glam::Vec3, fallback_look: (i32, i32, i32)) -> Option<Camera> {
    let search = web_sys::window()?.location().search().ok()?;
    let numbers = |key: &str| -> Option<[f32; 3]> {
        let value = search
            .trim_start_matches('?')
            .split('&')
            .find_map(|pair| pair.strip_prefix(key))?
            .trim_start_matches('=');
        let parts: Vec<f32> = value
            .split(',')
            .filter_map(|part| part.trim().parse::<f32>().ok())
            .collect();
        if parts.len() == 3 {
            Some([parts[0], parts[1], parts[2]])
        } else {
            None
        }
    };

    let from = numbers("cam=")?;
    let look = numbers("look=").unwrap_or([
        fallback_look.0 as f32,
        fallback_look.1 as f32,
        fallback_look.2 as f32,
    ]);
    let _ = fallback_from;
    Some(Camera::looking_at(
        glam::Vec3::from(from),
        glam::Vec3::from(look),
    ))
}

/// Read a number out of the URL's query string.
///
/// The key is given **without** its `=`, because the value is what
/// follows it: `?desync=3` is the key `desync` and the value `3`.
fn query_number(key: &str) -> Option<f32> {
    let search = web_sys::window()?.location().search().ok()?;
    crate::diagnostics::number_in(&search, key)
}

/// Is a key in the URL set to a value?
fn query_is(key: &str, value: &str) -> bool {
    let Some(search) = web_sys::window().and_then(|w| w.location().search().ok()) else {
        return false;
    };
    crate::diagnostics::is_in(&search, key, value)
}

/// Fetch one chunk from the server.
async fn fetch_chunk(pos: ChunkPos) -> Result<western_core::protocol::ChunkWire, String> {
    let path = format!("/chunk.bin?x={}&z={}", pos.x, pos.z);
    let bytes = fetch(&path).await?;
    western_core::protocol::ChunkWire::decode(&bytes)
        .map_err(|e| format!("the chunk at {}, {} did not decode: {e}", pos.x, pos.z))
}

/// Ask the server for a player.
async fn join(request: &JoinRequest) -> Result<JoinReply, String> {
    let body = serde_json::to_vec(request).map_err(|e| format!("the join request: {e}"))?;
    let bytes = post("/player/join", &body).await?;
    serde_json::from_slice(&bytes).map_err(|e| format!("the join reply did not parse: {e}"))
}

/// Tell the server what the player wants to do, and take its answer.
async fn post_inputs(id: u32, inputs: &[PlayerInput]) -> Result<PlayerState, String> {
    let body = western_core::player::encode_inputs(inputs);
    let path = format!("/player/input?id={id}");
    let bytes = post(&path, &body).await?;
    PlayerState::decode(&bytes).map_err(|e| format!("the server's answer did not decode: {e}"))
}

/// Ask the server who else is here.
async fn fetch_roster(id: u32) -> Result<PlayerRoster, String> {
    let path = format!("/player/roster?id={id}");
    let bytes = fetch(&path).await?;
    PlayerRoster::decode(&bytes).map_err(|e| format!("the roster did not decode: {e}"))
}

/// Fetch a chunk in the background and put it in the world.
///
/// The fetch is not awaited by the frame loop: the world fills in
/// while the player is already walking through it.
fn spawn_fetch(
    world: Rc<RefCell<ClientWorld>>,
    geometry: Rc<RefCell<Geometry>>,
    drawn: Rc<RefCell<Vec<ChunkMesh>>>,
    player: Rc<RefCell<LocalPlayer>>,
    pos: ChunkPos,
) {
    wasm_bindgen_futures::spawn_local(async move {
        match fetch_chunk(pos).await {
            Ok(wire) => {
                let arrived = {
                    let mut w = world.borrow_mut();
                    w.insert(&wire).is_ok()
                };
                if !arrived {
                    log(&format!("the chunk at {}, {} was not usable", pos.x, pos.z));
                    return;
                }
                {
                    let w = world.borrow();
                    let mut g = geometry.borrow_mut();
                    g.on_chunk(&w, pos);
                    // The chunk brought its ground with it.
                    if let Some(chunk) = w.chunk(pos) {
                        player.borrow_mut().on_chunk(pos, chunk);
                    }
                }
                *drawn.borrow_mut() = geometry.borrow().chunks();
                log(&format!(
                    "the chunk at {}, {} is here ({} chunks)",
                    pos.x,
                    pos.z,
                    world.borrow().len()
                ));
            }
            Err(why) => log(&format!(
                "the chunk at {}, {} did not arrive: {why}",
                pos.x, pos.z
            )),
        }
    });
}

/// Ask the server to change a block, and take the chunk it sends back.
///
/// The client does not change the block itself: it says what it wants
/// and the server — the only copy of the world — decides. The answer is
/// the chunk the server changed, so what the client draws is what the
/// server did.
async fn send_edit(id: u32, edit: &BlockEdit) -> Result<western_core::protocol::ChunkWire, String> {
    let path = format!(
        "/block/edit?id={id}&x={}&y={}&z={}&block={}",
        edit.x, edit.y, edit.z, edit.block
    );
    let bytes = post(&path, &[]).await?;
    western_core::protocol::ChunkWire::decode(&bytes)
        .map_err(|e| format!("the chunk the server changed did not decode: {e}"))
}

/// Ask what has changed in the world since a revision.
///
/// The usual answer is nothing, so this is cheap enough to ask on a
/// timer — and it is how a client learns about somebody else's edit
/// without the server having to push anything.
async fn fetch_revisions(since: u64) -> Result<WorldRevisions, String> {
    let bytes = fetch(&format!("/world/revisions?since={since}")).await?;
    serde_json::from_slice(&bytes).map_err(|e| format!("the revisions did not parse: {e}"))
}

/// Take a chunk the server sent and draw it.
///
/// An **edited** chunk is not the same as a chunk that arrived: its
/// neighbours' light changed with it, so they are meshed again too.
fn apply_chunk(
    world: &Rc<RefCell<ClientWorld>>,
    geometry: &Rc<RefCell<Geometry>>,
    drawn: &Rc<RefCell<Vec<ChunkMesh>>>,
    player: &Rc<RefCell<LocalPlayer>>,
    wire: &western_core::protocol::ChunkWire,
    edited: bool,
) -> bool {
    let pos = match world.borrow_mut().insert(wire) {
        Ok(pos) => pos,
        Err(why) => {
            log(&format!("the chunk the server sent was not usable: {why}"));
            return false;
        }
    };
    {
        let w = world.borrow();
        let mut g = geometry.borrow_mut();
        if edited {
            g.on_chunk_edited(&w, pos);
        } else {
            g.on_chunk(&w, pos);
        }
        // The ground is the collision, and the blocks it is built from
        // just changed: a chunk that was edited brings its **new**
        // ground with it, or the player walks through a block that is
        // standing right there.
        if let Some(chunk) = w.chunk(pos) {
            if edited {
                player.borrow_mut().on_chunk_edited(pos, chunk);
            } else {
                player.borrow_mut().on_chunk(pos, chunk);
            }
        }
    }
    *drawn.borrow_mut() = geometry.borrow().chunks();
    true
}

/// Fetch a URL and return its bytes.
async fn fetch(path: &str) -> Result<Vec<u8>, String> {
    let window = web_sys::window().ok_or("there is no window")?;
    let request = web_sys::Request::new_with_str_and_init(path, &{
        let init = web_sys::RequestInit::new();
        init.set_method("GET");
        init
    })
    .map_err(|e| format!("{path}: {e:?}"))?;

    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{path}: {e:?}"))?;
    let response: web_sys::Response = response
        .dyn_into()
        .map_err(|_| format!("{path}: the response was not a response"))?;
    if !response.ok() {
        return Err(format!("{path} -> {}", response.status()));
    }

    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|e| format!("{path}: {e:?}"))?,
    )
    .await
    .map_err(|e| format!("{path}: {e:?}"))?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// Post a body to a URL and return the bytes that come back.
async fn post(path: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    let window = web_sys::window().ok_or("there is no window")?;
    let payload = JsValue::from(js_sys::Uint8Array::new_from_slice(body));
    let request = web_sys::Request::new_with_str_and_init(path, &{
        let init = web_sys::RequestInit::new();
        init.set_method("POST");
        init.set_body(&payload);
        init
    })
    .map_err(|e| format!("{path}: {e:?}"))?;

    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| format!("{path}: {e:?}"))?;
    let response: web_sys::Response = response
        .dyn_into()
        .map_err(|_| format!("{path}: the response was not a response"))?;
    if !response.ok() {
        return Err(format!("{path} -> {}", response.status()));
    }

    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|e| format!("{path}: {e:?}"))?,
    )
    .await
    .map_err(|e| format!("{path}: {e:?}"))?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// Make the canvas match the window, in device pixels.
fn resize(canvas: &HtmlCanvasElement, renderer: &Rc<RefCell<WebGl2Renderer>>) {
    let ratio = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .unwrap_or(1.0);
    let width = (canvas.client_width() as f64 * ratio) as u32;
    let height = (canvas.client_height() as f64 * ratio) as u32;
    canvas.set_width(width.max(1));
    canvas.set_height(height.max(1));
    renderer.borrow_mut().resize(width.max(1), height.max(1));
}

/// Read the keyboard and the mouse into the input state.
///
/// The keyboard is read from the *window*, not from the canvas: a
/// canvas is not focusable, so a key pressed while the page is open
/// goes to the document and would never reach a canvas listener. That
/// is the difference between the controls working and appearing to work.
/// How far the player can reach, in blocks.
///
/// Far enough to build with, short enough that the player cannot edit
/// a mountain from across the valley.
const REACH: f32 = 6.0;

fn wire_input(
    canvas: &HtmlCanvasElement,
    input: &Rc<RefCell<Input>>,
    camera: &Rc<RefCell<Camera>>,
    world: &Rc<RefCell<ClientWorld>>,
    geometry: &Rc<RefCell<Geometry>>,
    drawn: &Rc<RefCell<Vec<ChunkMesh>>>,
    player: &Rc<RefCell<LocalPlayer>>,
    id: u32,
    place_block: u16,
) {
    let window = web_sys::window().expect("there is a window");
    // ?edit=0 turns the client's **edits** off: the clicks that break a
    // block and put one back.
    //
    // A capture clicks the canvas -- that is how the browser takes the
    // mouse -- and a click in this game is an edit, so a photograph of
    // the world was chewing holes in it. The world is the thing being
    // measured, so a measurement must not change it.
    let edits = !crate::diagnostics::is_in(
        &web_sys::window()
            .map(|w| w.location())
            .and_then(|l| l.search().ok())
            .unwrap_or_default(),
        crate::diagnostics::EDIT,
        crate::diagnostics::OFF,
    );

    let set_key = |input: &Rc<RefCell<Input>>, code: &str, down: bool| {
        let mut state = input.borrow_mut();
        let keys = &mut state.keys;
        match code {
            "KeyW" => keys.forward = down,
            "KeyS" => keys.back = down,
            "KeyA" => keys.left = down,
            "KeyD" => keys.right = down,
            // Space jumps and Shift sprints: the player has a body
            // now, so the keys that used to fly the camera up and down
            // have a job of their own.
            "Space" => keys.jump = down,
            "ShiftLeft" | "ShiftRight" => keys.sprint = down,
            _ => {}
        }
    };

    let on_key_down = {
        let input = input.clone();
        Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
            set_key(&input, &event.code(), true);
            // The page must not scroll while the player is walking.
            if matches!(
                event.code().as_str(),
                "KeyW" | "KeyA" | "KeyS" | "KeyD" | "Space"
            ) {
                event.prevent_default();
            }
        })
    };
    let on_key_up = {
        let input = input.clone();
        Closure::<dyn FnMut(KeyboardEvent)>::new(move |event: KeyboardEvent| {
            set_key(&input, &event.code(), false);
        })
    };
    window.set_onkeydown(Some(on_key_down.as_ref().unchecked_ref()));
    window.set_onkeyup(Some(on_key_up.as_ref().unchecked_ref()));
    // The closures must outlive the page, so they are deliberately leaked.
    on_key_down.forget();
    on_key_up.forget();

    let on_mouse = {
        let input = input.clone();
        Closure::<dyn FnMut(MouseEvent)>::new(move |event: MouseEvent| {
            let mut state = input.borrow_mut();
            state.mouse_dx += event.movement_x() as f32;
            state.mouse_dy += event.movement_y() as f32;
        })
    };
    // The mouse is read from the window too: with the pointer locked,
    // the movement events land on the canvas and bubble up, and without
    // the lock they land wherever the cursor is.
    window.set_onmousemove(Some(on_mouse.as_ref().unchecked_ref()));
    on_mouse.forget();

    // Clicking the canvas takes the mouse, so the camera can look
    // around. Once the mouse is ours, a click is an **edit**: the left
    // button breaks the block the player is looking at, the right
    // button puts one against the face it was looking at.
    //
    // The client does not change the world. It says what it wants and
    // the server — the only copy of the world — decides, so the block
    // that appears is the block the server made.
    let on_mouse_down = {
        let canvas = canvas.clone();
        let camera = camera.clone();
        let world = world.clone();
        let geometry = geometry.clone();
        let drawn = drawn.clone();
        let player = player.clone();
        Closure::<dyn FnMut(MouseEvent)>::new(move |event: MouseEvent| {
            if !edits {
                log("edits are off");
                return;
            }
            let locked = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.pointer_lock_element())
                .is_some();
            if !locked {
                let _ = canvas.request_pointer_lock();
                return;
            }

            let (origin, direction) = {
                let cam = camera.borrow();
                let forward = cam.forward();
                (
                    [cam.position.x, cam.position.y, cam.position.z],
                    [forward.x, forward.y, forward.z],
                )
            };
            let hit = world.borrow().raycast(origin, direction, REACH);
            let Some(hit) = hit else {
                log("there is nothing in reach");
                return;
            };

            // The right button puts a block against the face the ray
            // came in through: the empty cell it came from.
            let edit = if event.button() == 2 {
                let (dx, dy, dz) = hit.face.step();
                BlockEdit {
                    x: hit.x + dx,
                    y: hit.y + dy,
                    z: hit.z + dz,
                    block: place_block,
                }
            } else {
                BlockEdit {
                    x: hit.x,
                    y: hit.y,
                    z: hit.z,
                    block: 0,
                }
            };

            let world = world.clone();
            let geometry = geometry.clone();
            let drawn = drawn.clone();
            let player = player.clone();
            wasm_bindgen_futures::spawn_local(async move {
                match send_edit(id, &edit).await {
                    Ok(wire) => {
                        let applied = apply_chunk(&world, &geometry, &drawn, &player, &wire, true);
                        log(&format!(
                            "the server {} the block at {}, {}, {}",
                            if edit.block == 0 {
                                "broke"
                            } else if applied {
                                "placed"
                            } else {
                                "sent back"
                            },
                            edit.x,
                            edit.y,
                            edit.z
                        ));
                    }
                    Err(why) => log(&format!("the server would not make that edit: {why}")),
                }
            });
        })
    };
    canvas.set_onmousedown(Some(on_mouse_down.as_ref().unchecked_ref()));
    on_mouse_down.forget();

    // The right button is a place, not a menu.
    let on_context = {
        let canvas = canvas.clone();
        Closure::<dyn FnMut(MouseEvent)>::new(move |event: MouseEvent| {
            event.prevent_default();
            let _ = &canvas;
        })
    };
    canvas.set_oncontextmenu(Some(on_context.as_ref().unchecked_ref()));
    on_context.forget();
}

/// The frame loop.
#[allow(clippy::too_many_arguments)]
fn loop_frames(
    window: web_sys::Window,
    renderer: Rc<RefCell<WebGl2Renderer>>,
    camera: Rc<RefCell<Camera>>,
    input: Rc<RefCell<Input>>,
    world: Rc<RefCell<ClientWorld>>,
    geometry: Rc<RefCell<Geometry>>,
    drawn: Rc<RefCell<Vec<ChunkMesh>>>,
    player: Rc<RefCell<LocalPlayer>>,
    plan: ChunkPlan,
    mut centre: ChunkPos,
    canvas: HtmlCanvasElement,
    id: u32,
    authority: Rc<RefCell<Option<PlayerState>>>,
    others: Rc<RefCell<Others>>,
    net: Rc<RefCell<Net>>,
    tile: u32,
    hide_others: bool,
    seen: Rc<RefCell<u64>>,
) {
    let closure_cell: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let inner = closure_cell.clone();
    let frame_window = window.clone();

    let mut last_time = 0.0f64;
    // The frames since the last time the client asked what changed.
    let mut frames = 0u32;
    // How long a frame takes, smoothed. The mesher runs on the
    // browser's main thread, so this number is the one that says
    // whether the town is drawable at a walking pace -- and a number
    // on the screen is the only honest way to report it: a capture
    // cannot see stutter, and a recording of it has to be read back
    // as duplicated frames.
    let mut frame_ms = 16.7f32;

    let closure = Closure::<dyn FnMut(f64)>::new(move |time: f64| {
        let delta = if last_time == 0.0 {
            0.016f32
        } else {
            (((time - last_time) / 1000.0) as f32).clamp(0.0, 0.1)
        };
        last_time = time;
        frame_ms = frame_ms * 0.9 + delta * 1000.0 * 0.1;

        {
            let mut state = input.borrow_mut();
            let mut cam = camera.borrow_mut();
            look(&mut cam, &state);
            state.mouse_dx = 0.0;
            state.mouse_dy = 0.0;
        }

        // The player walks. The camera is the player's eyes, so the
        // camera cannot go where the player cannot — which is the
        // whole difference between flying and walking.
        {
            let state = input.borrow();
            let cam = camera.borrow();
            player.borrow_mut().update(&state, &cam, delta);
        }
        // The camera eases toward the corrected position.
        player.borrow_mut().ease(delta);

        // A chunk that was edited has neighbours whose light changed
        // with it. They are meshed **one per frame**, so the frame that
        // took the edit does not also pay for four more chunks of
        // re-meshing.
        {
            let meshed = {
                let w = world.borrow();
                geometry.borrow_mut().drain_pending(&w)
            };
            if meshed.is_some() {
                *drawn.borrow_mut() = geometry.borrow().chunks();
            }
        }
        {
            let eye = player.borrow().eye();
            let mut cam = camera.borrow_mut();
            cam.position = glam::Vec3::new(eye[0], eye[1], eye[2]);
        }

        // Where the player is, on the page. A survival game tells you
        // where you are, and it is also the only way to see from the
        // outside that the player is walking rather than flying.
        {
            let feet = player.borrow().position();
            if let Some(document) = web_sys::window().and_then(|w| w.document())
                && let Some(where_) = document.get_element_by_id("where")
            {
                let text = format!(
                    "standing at {:.0}, {:.0}, {:.0} \u{b7} {:.1} ms/frame ({:.0} fps)",
                    feet[0],
                    feet[1],
                    feet[2],
                    frame_ms,
                    1000.0 / frame_ms.max(0.1)
                );
                where_.set_inner_html(&text);
            }
        }

        // **Tell the server what the player wants, and take its
        // answer.** The inputs go in a run, and the answer comes back
        // as the server's authoritative state.
        {
            let now = time / 1000.0;
            let mut net = net.borrow_mut();
            if now - net.sent_at >= SEND_INTERVAL {
                net.sent_at = now;
                let inputs = player.borrow_mut().take_unsent();
                if !inputs.is_empty() {
                    let player = player.clone();
                    let authority = authority.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        match post_inputs(id, &inputs).await {
                            Ok(state) => {
                                let outcome = player.borrow_mut().reconcile(&state);
                                *authority.borrow_mut() = Some(state);
                                if outcome != crate::reconcile::Reconciliation::Agreed {
                                    log(&format!(
                                        "the server says {:.1}, {:.1}, {:.1} — {outcome:?}",
                                        state.position[0], state.position[1], state.position[2]
                                    ));
                                }
                            }
                            Err(why) => {
                                // The request did not reach the server.
                                // The inputs go back in the queue: the
                                // server has not seen them, and the
                                // player it owns is still waiting for
                                // them.
                                player.borrow_mut().unsend(&inputs);
                                log(&format!("the server did not answer: {why}"));
                            }
                        }
                    });
                }
            }
            if now - net.roster_at >= ROSTER_INTERVAL {
                net.roster_at = now;
                let others = others.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Ok(roster) = fetch_roster(id).await {
                        others.borrow_mut().set_roster(roster.players);
                    }
                });
            }
        }

        // The authority panel: the server's answer and the client's own
        // answer **for the same input**, side by side. Comparing the
        // server's answer with the client's answer for a *later* input
        // compares two different moments and looks like a disagreement
        // when there is none — the client is always a little ahead of
        // the server, and that is the prediction doing its job.
        {
            let predicted = player.borrow().position();
            let error = player.borrow().error();
            let outcome = player.borrow().last_reconciliation();
            let in_flight = player.borrow().in_flight();
            let produced = player.borrow().produced();
            let acknowledged = player.borrow().acknowledged();
            let server = authority.borrow().clone();
            let text = match server {
                Some(state) => {
                    // The client's own answer for the input the
                    // server's answer was computed from.
                    let mine = player.borrow().predicted_at(state.last_input);
                    let mine = match mine {
                        Some(at) => format!("{:.3}, {:.3}, {:.3}", at[0], at[1], at[2]),
                        None => "not yet".to_string(),
                    };
                    format!(
                        "server <b>{:.3}, {:.3}, {:.3}</b> at input {}<br>client <b>{mine}</b> at the same input<br>{:.3} apart — {}<br>produced {} · consumed {} · {} in flight<br>you are at {:.3}, {:.3}, {:.3}",
                        state.position[0],
                        state.position[1],
                        state.position[2],
                        state.last_input,
                        error,
                        match outcome {
                            crate::reconcile::Reconciliation::Agreed => "agreed",
                            crate::reconcile::Reconciliation::Eased { .. } => "eased",
                            crate::reconcile::Reconciliation::Snapped { .. } => "snapped",
                            crate::reconcile::Reconciliation::Ignored { .. } => "ignored",
                        },
                        produced,
                        acknowledged,
                        in_flight,
                        predicted[0],
                        predicted[1],
                        predicted[2],
                    )
                }
                None => "the server has not answered yet".to_string(),
            };
            panel("authority", &text);
        }

        // Watch the world for somebody else's edit.
        //
        // The client asks what has changed rather than being told, and
        // the usual answer is nothing — so this is cheap enough to ask
        // four times a second, and it means the server never has to
        // keep a list of who is watching what.
        frames += 1;
        if frames % 15 == 0 {
            let since = *seen.borrow();
            let world = world.clone();
            let geometry = geometry.clone();
            let drawn = drawn.clone();
            let seen = seen.clone();
            let player = player.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let Ok(revisions) = fetch_revisions(since).await else {
                    return;
                };
                *seen.borrow_mut() = revisions.revision;
                for changed in revisions.changed {
                    let pos = ChunkPos::new(changed.x, changed.z);
                    if !world.borrow().has(pos) {
                        continue;
                    }
                    match fetch_chunk(pos).await {
                        Ok(wire) => {
                            apply_chunk(&world, &geometry, &drawn, &player, &wire, true);
                            log(&format!(
                                "the world changed at {}, {} — revision {}",
                                changed.x, changed.z, changed.revision
                            ));
                        }
                        Err(why) => log(&format!("the changed chunk did not arrive: {why}")),
                    }
                }
            });
        }

        // The world follows the camera. When the camera crosses into
        // another chunk, the chunks around the new place are fetched
        // and the ones left far behind are dropped.
        {
            let cam = camera.borrow();
            let here = chunk_at(
                cam.position.x.floor() as i32,
                cam.position.z.floor() as i32,
                western_world::chunk::CHUNK_SIZE as i32,
            );
            if here != centre {
                centre = here;
                let have: BTreeSet<ChunkPos> = world.borrow().positions().into_iter().collect();
                for pos in plan.missing(centre, &have) {
                    spawn_fetch(
                        world.clone(),
                        geometry.clone(),
                        drawn.clone(),
                        player.clone(),
                        pos,
                    );
                }
                for pos in plan.droppable(centre, &have) {
                    world.borrow_mut().remove(pos);
                    geometry.borrow_mut().on_chunk_gone(pos);
                    player.borrow_mut().on_chunk_gone(pos);
                    log(&format!("dropped the chunk at {}, {}", pos.x, pos.z));
                }
                if !plan.droppable(centre, &have).is_empty() {
                    *drawn.borrow_mut() = geometry.borrow().chunks();
                }
            }
        }

        // The other players, as the server says they are.
        let player_meshes = if hide_others {
            Vec::new()
        } else {
            others.borrow_mut().meshes(tile)
        };

        {
            let mut r = renderer.borrow_mut();
            let cam = camera.borrow();
            let chunks = drawn.borrow();
            r.draw(&RenderFrame {
                width: canvas.width(),
                height: canvas.height(),
                camera: &cam,
                chunks: &chunks,
                players: &player_meshes,
            });
        }

        if let Some(closure) = inner.borrow().as_ref() {
            let _ = frame_window.request_animation_frame(closure.as_ref().unchecked_ref());
        }
    });

    *closure_cell.borrow_mut() = Some(closure);
    if let Some(closure) = closure_cell.borrow().as_ref() {
        let _ = window.request_animation_frame(closure.as_ref().unchecked_ref());
    }
}
