//! The browser client: the wasm app that boots, fetches, meshes and draws.
//!
//! This is the first thing a human can run. It does four things and stops:
//!
//! 1. Fetches the world from the server — the atlas manifest, the block
//!    table, the chunk, the atlas pixels. **It never generates any of
//!    it.** The server owns the world; the client is a view.
//! 2. Meshes the chunk into geometry.
//! 3. Draws it with one sun.
//! 4. Lets the player walk around it.
//!
//! Everything here is browser-only. The parts that are not — the mesher,
//! the camera, the wire format — are plain Rust and are tested natively.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent};

use std::collections::BTreeSet;

use western_core::atlas::AtlasManifest;
use western_core::protocol::BlockTable;
use western_world::chunk::ChunkPos;

use crate::camera::{Camera, Input, look};
use crate::player::LocalPlayer;
use crate::render::webgl2::WebGl2Renderer;
use crate::render::{ChunkMesh, RenderFrame, Renderer};
use crate::stream::STREAM_RADIUS;
use crate::stream::{ChunkPlan, Geometry, chunk_at};
use crate::world::ClientWorld;

/// How many chunks around the camera the client keeps.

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

    // The player is put on the ground of the first chunk, so there is
    // something to stand on from the very first frame.
    let player = Rc::new(RefCell::new(LocalPlayer::new([8.0, 24.0, 8.0])));
    log("the player is on the ground");
    {
        let w = world.borrow();
        if let Some(chunk) = w.chunk(centre) {
            player.borrow_mut().on_chunk(centre, chunk);
        }
    }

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
    let width = manifest.tile_size * manifest.grid;
    let height = width;
    let rgba = fetch("/atlas.rgba").await?;
    if rgba.len() != (width * height * 4) as usize {
        return Err(format!(
            "the atlas was {} bytes, not {}",
            rgba.len(),
            width * height * 4
        ));
    }

    let mut renderer = WebGl2Renderer::new(&canvas, manifest).map_err(|e| e.to_string())?;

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
    // The player stands on the ground under the camera, so the game
    // opens in the country rather than in the air.
    let spawn = {
        let cam = camera.borrow();
        let x = cam.position.x as i32;
        let z = cam.position.z as i32;
        let ground = world.borrow().surface_height(x, z).unwrap_or(22);
        [cam.position.x, (ground + 1) as f32, cam.position.z]
    };
    let player = Rc::new(RefCell::new(LocalPlayer::new(spawn)));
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

    let input = Rc::new(RefCell::new(Input::default()));
    wire_input(&canvas, &input);

    let renderer = Rc::new(RefCell::new(renderer));
    resize(&canvas, &renderer);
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
    );

    Ok(())
}

/// Read the camera's position and target out of the URL, if they are
/// there.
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

/// Fetch one chunk from the server.
async fn fetch_chunk(pos: ChunkPos) -> Result<western_core::protocol::ChunkWire, String> {
    let path = format!("/chunk.bin?x={}&z={}", pos.x, pos.z);
    let bytes = fetch(&path).await?;
    western_core::protocol::ChunkWire::decode(&bytes)
        .map_err(|e| format!("the chunk at {}, {} did not decode: {e}", pos.x, pos.z))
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
fn wire_input(canvas: &HtmlCanvasElement, input: &Rc<RefCell<Input>>) {
    let window = web_sys::window().expect("there is a window");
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

    // Clicking the canvas takes the mouse, so the camera can look around.
    let on_click = {
        let canvas = canvas.clone();
        Closure::<dyn FnMut(MouseEvent)>::new(move |_event: MouseEvent| {
            let _ = canvas.request_pointer_lock();
        })
    };
    canvas.set_onclick(Some(on_click.as_ref().unchecked_ref()));
    on_click.forget();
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
) {
    let closure_cell: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let inner = closure_cell.clone();
    let frame_window = window.clone();

    let mut last_time = 0.0f64;

    let closure = Closure::<dyn FnMut(f64)>::new(move |time: f64| {
        let delta = if last_time == 0.0 {
            0.016f32
        } else {
            (((time - last_time) / 1000.0) as f32).clamp(0.0, 0.1)
        };
        last_time = time;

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
                let text = format!("standing at {:.0}, {:.0}, {:.0}", feet[0], feet[1], feet[2]);
                where_.set_inner_html(&text);
            }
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

        {
            let mut r = renderer.borrow_mut();
            let cam = camera.borrow();
            let chunks = drawn.borrow();
            r.draw(&RenderFrame {
                width: canvas.width(),
                height: canvas.height(),
                camera: &cam,
                chunks: &chunks,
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
