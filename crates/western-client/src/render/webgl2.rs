//! The WebGL2 renderer.
//!
//! This is the client's first real backend. It is WebGL2 rather than
//! WebGPU for a measured reason: the headless browser this project uses
//! for verification has **no WebGPU adapter**, so a WebGPU client could
//! not be proved before handover, and WebGL2 runs everywhere — including
//! the Firefox that the game's player actually uses.
//!
//! The point of the `Renderer` trait is that this is a *type*, not a
//! rewrite: the WebGPU backend drops in beside this one, taking the same
//! mesh and the same camera.
//!
//! **One sun.** The lighting is baked into the mesh by the mesher — face
//! shading, ambient occlusion and cast shadows are all vertex attributes —
//! so the shader is a texture fetch and a multiply. There is no ambient
//! fill and no second light, because the art direction says there is not
//! one.

use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext, WebGlBuffer, WebGlProgram, WebGlTexture,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

use western_core::AtlasManifest;
use western_world::chunk::ChunkPos;

use crate::mesher::Mesh;
use crate::render::{FOG_END, FOG_START, RenderFrame, RendererError};

/// The sky. The palette's teal, `#6fa8a7` — a high desert sky, and the
/// colour the art direction's renders measured it at.
pub const SKY: [f32; 4] = [
    0x6f as f32 / 255.0,
    0xa8 as f32 / 255.0,
    0xa7 as f32 / 255.0,
    1.0,
];

/// The violet the shade pulls toward: the palette's `#4a3357`.
const VIOLET: [f32; 3] = [74.0 / 255.0, 51.0 / 255.0, 87.0 / 255.0];

/// The vertex layout: position, texture coordinate, light and shade.
const FLOATS_PER_VERTEX: usize = 7;
const STRIDE: i32 = (FLOATS_PER_VERTEX * 4) as i32;

const VERTEX_SHADER: &str = r#"#version 300 es
// The locations are declared, not left to the linker. A linker that
// hands out the locations in its own order will bind the position to
// the texture coordinate, and the picture will be wrong in a way that
// looks like a maths bug.
layout(location = 0) in vec3 a_position;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec2 a_light;
uniform mat4 u_view_projection;
// Where the camera is, so the distance from the eye can be measured.
uniform vec3 u_camera;
// The distance at which the haze starts, and the distance at which it
// has taken over.
uniform vec2 u_fog;
out vec2 v_uv;
out float v_light;
out float v_shade;
out float v_fog;
void main() {
    v_uv = a_uv;
    v_light = a_light.x;
    v_shade = a_light.y;
    v_fog = smoothstep(u_fog.x, u_fog.y, distance(a_position, u_camera));
    gl_Position = u_view_projection * vec4(a_position, 1.0);
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
in float v_light;
in float v_shade;
// How much of the sky colour this fragment has taken on.
in float v_fog;
uniform sampler2D u_atlas;
// The sky, which is also the colour the far country washes toward.
uniform vec3 u_sky;
// The palette's violet shadow, #4a3357.
uniform vec3 u_violet;
// A debug view, so that "the screen is black" can be narrowed down
// without rebuilding the client each time. 0 is the game.
uniform int u_debug;
out vec4 out_color;
void main() {
    vec4 texel = texture(u_atlas, v_uv);
    if (u_debug == 1) {
        // The texture on its own: is the atlas arriving?
        out_color = vec4(texel.rgb, 1.0);
    } else if (u_debug == 2) {
        // The light on its own: is the vertex attribute arriving?
        out_color = vec4(vec3(v_light), 1.0);
    } else if (u_debug == 3) {
        // The texture coordinates on their own.
        out_color = vec4(v_uv, 0.0, 1.0);
    } else if (u_debug == 4) {
        // The haze on its own: is the distance arriving?
        out_color = vec4(vec3(v_fog), 1.0);
    } else {
        // The sun is warm; the shade is violet. The mesher has already
        // decided how much light reaches each corner and whether the
        // sun reaches it — this is the palette's part of the job.
        vec3 sunlit = texel.rgb * v_light;
        vec3 in_shade = mix(texel.rgb, u_violet, 0.65) * v_light;
        vec3 colour = mix(sunlit, in_shade, v_shade);
        // Atmospheric perspective: the far country washes toward the
        // sky, so the distance reads as distance and not as a wall
        // with a picture on it.
        out_color = vec4(mix(colour, u_sky, v_fog), 1.0);
    }
}
"#;

/// One piece of geometry, on the GPU.
///
/// The world arrives a chunk at a time and the other players arrive as
/// bodies, so each piece gets its own vertex array, vertex buffer and
/// index buffer. A chunk that arrives is uploaded once and then left
/// alone until it is re-meshed, so the cost of a chunk arriving is the
/// cost of that one chunk.
struct Gpu {
    /// The revision of the geometry this buffer holds.
    revision: u64,
    vao: WebGlVertexArrayObject,
    vertex_buffer: WebGlBuffer,
    index_buffer: WebGlBuffer,
    /// How many indices to draw.
    indices: i32,
}

/// The WebGL2 renderer.
pub struct WebGl2Renderer {
    ctx: WebGl2RenderingContext,
    program: WebGlProgram,
    uniform_view_projection: WebGlUniformLocation,
    uniform_atlas: WebGlUniformLocation,
    uniform_debug: WebGlUniformLocation,
    uniform_violet: WebGlUniformLocation,
    uniform_sky: WebGlUniformLocation,
    uniform_camera: WebGlUniformLocation,
    uniform_fog: WebGlUniformLocation,
    texture: WebGlTexture,
    manifest: AtlasManifest,
    width: u32,
    height: u32,
    /// The chunks on the GPU, in the order they arrived.
    chunks: Vec<(ChunkPos, Gpu)>,
    /// The other players on the GPU.
    players: Vec<(u32, Gpu)>,
    /// Which view to draw. 0 is the game; the rest are diagnostics.
    debug: i32,
    /// Whether the haze is applied. This is the negative control: a
    /// switch that turns the fix off, so the fix can be proved.
    fog: bool,
}

impl WebGl2Renderer {
    /// Create a renderer on a canvas.
    pub fn new(
        canvas: &HtmlCanvasElement,
        manifest: AtlasManifest,
    ) -> Result<WebGl2Renderer, RendererError> {
        let ctx: WebGl2RenderingContext = canvas
            .get_context("webgl2")
            .map_err(|e| RendererError::NoSurface(format!("{e:?}")))?
            .map(|context| context.unchecked_into::<WebGl2RenderingContext>())
            .ok_or_else(|| {
                RendererError::NoSurface("the browser has no WebGL2 context".to_string())
            })?;

        let program = build_program(&ctx)?;
        let texture = ctx
            .create_texture()
            .ok_or_else(|| RendererError::Other("no texture".to_string()))?;

        let uniform_view_projection = ctx
            .get_uniform_location(&program, "u_view_projection")
            .ok_or_else(|| RendererError::Other("no u_view_projection".to_string()))?;
        let uniform_atlas = ctx
            .get_uniform_location(&program, "u_atlas")
            .ok_or_else(|| RendererError::Other("no u_atlas".to_string()))?;
        let uniform_debug = ctx
            .get_uniform_location(&program, "u_debug")
            .ok_or_else(|| RendererError::Other("no u_debug".to_string()))?;
        let uniform_violet = ctx
            .get_uniform_location(&program, "u_violet")
            .ok_or_else(|| RendererError::Other("no u_violet".to_string()))?;
        let uniform_sky = ctx
            .get_uniform_location(&program, "u_sky")
            .ok_or_else(|| RendererError::Other("no u_sky".to_string()))?;
        let uniform_camera = ctx
            .get_uniform_location(&program, "u_camera")
            .ok_or_else(|| RendererError::Other("no u_camera".to_string()))?;
        let uniform_fog = ctx
            .get_uniform_location(&program, "u_fog")
            .ok_or_else(|| RendererError::Other("no u_fog".to_string()))?;

        // Back faces are culled. A face's corners are wound
        // counter-clockwise seen from outside, so the default front
        // face is the right way round. Without this, the inside of the
        // world shows through wherever a chunk has no neighbour.
        ctx.enable(web_sys::WebGl2RenderingContext::CULL_FACE);
        ctx.cull_face(web_sys::WebGl2RenderingContext::BACK);

        // The depth test decides which face is in FRONT. Without it the
        // faces are painted in the order the mesher emitted them, and
        // the last one emitted wins — which is how you end up seeing
        // through the mesa from one side and not from another.
        ctx.enable(web_sys::WebGl2RenderingContext::DEPTH_TEST);
        ctx.depth_func(web_sys::WebGl2RenderingContext::LESS);
        ctx.depth_mask(true);

        // The atlas, sampled with a linear filter.
        ctx.bind_texture(web_sys::WebGl2RenderingContext::TEXTURE_2D, Some(&texture));
        ctx.tex_parameteri(
            web_sys::WebGl2RenderingContext::TEXTURE_2D,
            web_sys::WebGl2RenderingContext::TEXTURE_MIN_FILTER,
            web_sys::WebGl2RenderingContext::LINEAR as i32,
        );
        ctx.tex_parameteri(
            web_sys::WebGl2RenderingContext::TEXTURE_2D,
            web_sys::WebGl2RenderingContext::TEXTURE_MAG_FILTER,
            web_sys::WebGl2RenderingContext::LINEAR as i32,
        );
        // Clamping, not repeating: an atlas must never sample its
        // neighbour's tile.
        ctx.tex_parameteri(
            web_sys::WebGl2RenderingContext::TEXTURE_2D,
            web_sys::WebGl2RenderingContext::TEXTURE_WRAP_S,
            web_sys::WebGl2RenderingContext::CLAMP_TO_EDGE as i32,
        );
        ctx.tex_parameteri(
            web_sys::WebGl2RenderingContext::TEXTURE_2D,
            web_sys::WebGl2RenderingContext::TEXTURE_WRAP_T,
            web_sys::WebGl2RenderingContext::CLAMP_TO_EDGE as i32,
        );

        Ok(WebGl2Renderer {
            ctx,
            program,
            uniform_view_projection,
            uniform_atlas,
            uniform_debug,
            uniform_violet,
            uniform_sky,
            uniform_camera,
            uniform_fog,
            fog: true,
            texture,
            manifest,
            width: 1,
            height: 1,
            chunks: Vec::new(),
            players: Vec::new(),
            debug: 0,
        })
    }

    /// Upload the atlas texture.
    ///
    /// `rgba` is the image's pixels, top row first.
    pub fn upload_atlas(&self, rgba: &[u8], width: u32, height: u32) -> Result<(), RendererError> {
        let ctx = &self.ctx;
        ctx.bind_texture(
            web_sys::WebGl2RenderingContext::TEXTURE_2D,
            Some(&self.texture),
        );
        // No vertical flip on the upload: the manifest measures v from
        // the top of the image, and the texture coordinates do the same.
        ctx.pixel_storei(web_sys::WebGl2RenderingContext::UNPACK_FLIP_Y_WEBGL, 0);
        ctx.pixel_storei(
            web_sys::WebGl2RenderingContext::UNPACK_PREMULTIPLY_ALPHA_WEBGL,
            0,
        );
        ctx.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            web_sys::WebGl2RenderingContext::TEXTURE_2D,
            0,
            web_sys::WebGl2RenderingContext::RGBA8 as i32,
            width as i32,
            height as i32,
            0,
            web_sys::WebGl2RenderingContext::RGBA,
            web_sys::WebGl2RenderingContext::UNSIGNED_BYTE,
            Some(rgba),
        )
        .map_err(|e| RendererError::Other(format!("the atlas would not upload: {e:?}")))?;
        Ok(())
    }

    /// Draw a diagnostic view instead of the game.
    pub fn set_debug(&mut self, view: i32) {
        self.debug = view;
    }

    /// Turn the haze off. This is the negative control: a switch that
    /// turns the fix off, so the fix can be proved.
    pub fn set_fog(&mut self, on: bool) {
        self.fog = on;
    }

    /// Turn a mesh into vertices and upload them.
    ///
    /// Each piece gets its own vertex array, vertex buffer and index
    /// buffer. A chunk's geometry is uploaded once and then left alone
    /// until it is re-meshed, so the cost of a chunk arriving is the
    /// cost of that one chunk.
    fn upload_mesh(&self, revision: u64, mesh: &Mesh) -> Option<Gpu> {
        let ctx = &self.ctx;
        let vao = ctx.create_vertex_array()?;
        let vertex_buffer = ctx.create_buffer()?;
        let index_buffer = ctx.create_buffer()?;
        // The bytes are built by hand: WebGL2 only takes a byte array, and
        // a float array would need a cast crate for no gain.
        let mut data: Vec<u8> = Vec::with_capacity(mesh.quads.len() * 4 * FLOATS_PER_VERTEX * 4);

        for quad in &mesh.quads {
            let (u0, v0, du, dv) = self.manifest.tile_rect(quad.tile);
            for vertex in &quad.vertices {
                // The atlas is measured from the top — that is the
                // manifest's convention, and the mesher follows it. The
                // atlas is uploaded *without* a vertical flip, which
                // puts the image's top row at the texture's bottom, so
                // the manifest's v is used as it stands. Flipping here
                // as well would sample the other end of the atlas, where
                // there is nothing.
                let values = [
                    vertex.position[0],
                    vertex.position[1],
                    vertex.position[2],
                    u0 + vertex.uv[0] * du,
                    v0 + vertex.uv[1] * dv,
                    vertex.light,
                    vertex.shade,
                ];
                for value in values {
                    data.extend_from_slice(&value.to_ne_bytes());
                }
            }
        }

        // Each face is four corners, so the triangles are drawn from an
        // index buffer rather than by repeating the corners. Drawing six
        // vertices per face would run the vertex stream out of step with
        // the faces, and every second triangle would be stretched across
        // two faces.
        let mut indices: Vec<u8> = Vec::with_capacity(mesh.quads.len() * 12);
        for quad in 0..mesh.quads.len() {
            let base = (quad * 4) as u16;
            for index in [0u16, 1, 2, 0, 2, 3] {
                indices.extend_from_slice(&(base + index).to_le_bytes());
            }
        }

        ctx.bind_vertex_array(Some(&vao));
        ctx.bind_buffer(
            web_sys::WebGl2RenderingContext::ARRAY_BUFFER,
            Some(&vertex_buffer),
        );

        // The attributes, wired to the interleaved buffer.
        ctx.enable_vertex_attrib_array(0);
        ctx.vertex_attrib_pointer_with_i32(
            0,
            3,
            web_sys::WebGl2RenderingContext::FLOAT,
            false,
            STRIDE,
            0,
        );
        ctx.enable_vertex_attrib_array(1);
        ctx.vertex_attrib_pointer_with_i32(
            1,
            2,
            web_sys::WebGl2RenderingContext::FLOAT,
            false,
            STRIDE,
            12,
        );
        ctx.enable_vertex_attrib_array(2);
        ctx.vertex_attrib_pointer_with_i32(
            2,
            2,
            web_sys::WebGl2RenderingContext::FLOAT,
            false,
            STRIDE,
            20,
        );

        ctx.buffer_data_with_u8_array(
            web_sys::WebGl2RenderingContext::ARRAY_BUFFER,
            &data,
            web_sys::WebGl2RenderingContext::STATIC_DRAW,
        );
        ctx.bind_buffer(
            web_sys::WebGl2RenderingContext::ELEMENT_ARRAY_BUFFER,
            Some(&index_buffer),
        );
        ctx.buffer_data_with_u8_array(
            web_sys::WebGl2RenderingContext::ELEMENT_ARRAY_BUFFER,
            &indices,
            web_sys::WebGl2RenderingContext::STATIC_DRAW,
        );
        ctx.bind_vertex_array(None);

        Some(Gpu {
            revision,
            vao,
            vertex_buffer,
            index_buffer,
            indices: (mesh.quads.len() * 6) as i32,
        })
    }

    /// Forget a piece of geometry, and give the GPU its memory back.
    fn delete_gpu(&self, gpu: &Gpu) {
        let ctx = &self.ctx;
        ctx.delete_vertex_array(Some(&gpu.vao));
        ctx.delete_buffer(Some(&gpu.vertex_buffer));
        ctx.delete_buffer(Some(&gpu.index_buffer));
    }
}

impl crate::render::Renderer for WebGl2Renderer {
    fn draw(&mut self, frame: &RenderFrame<'_>) {
        // The chunks that have gone are given back to the GPU.
        let wanted: Vec<ChunkPos> = frame.chunks.iter().map(|chunk| chunk.pos).collect();
        let mut index = 0;
        while index < self.chunks.len() {
            if wanted.contains(&self.chunks[index].0) {
                index += 1;
                continue;
            }
            self.delete_gpu(&self.chunks[index].1);
            self.chunks.remove(index);
        }

        // A chunk that has arrived is uploaded; a chunk whose geometry
        // was rebuilt is uploaded again. The revision is what tells
        // the two apart: the number of quads does not.
        for chunk in frame.chunks {
            let existing = self.chunks.iter().position(|(pos, _)| *pos == chunk.pos);
            match existing {
                Some(index) if self.chunks[index].1.revision == chunk.revision => {}
                Some(index) => {
                    self.delete_gpu(&self.chunks[index].1);
                    self.chunks.remove(index);
                    if let Some(gpu) = self.upload_mesh(chunk.revision, &chunk.mesh) {
                        self.chunks.push((chunk.pos, gpu));
                    }
                }
                None => {
                    if let Some(gpu) = self.upload_mesh(chunk.revision, &chunk.mesh) {
                        self.chunks.push((chunk.pos, gpu));
                    }
                }
            }
        }

        // The other players, the same way. A player that has gone is
        // given back to the GPU.
        let wanted_players: Vec<u32> = frame.players.iter().map(|player| player.id).collect();
        let mut index = 0;
        while index < self.players.len() {
            if wanted_players.contains(&self.players[index].0) {
                index += 1;
                continue;
            }
            self.delete_gpu(&self.players[index].1);
            self.players.remove(index);
        }
        for player in frame.players {
            let existing = self.players.iter().position(|(id, _)| *id == player.id);
            match existing {
                Some(index) if self.players[index].1.revision == player.revision => {}
                Some(index) => {
                    self.delete_gpu(&self.players[index].1);
                    self.players.remove(index);
                    if let Some(gpu) = self.upload_mesh(player.revision, &player.mesh) {
                        self.players.push((player.id, gpu));
                    }
                }
                None => {
                    if let Some(gpu) = self.upload_mesh(player.revision, &player.mesh) {
                        self.players.push((player.id, gpu));
                    }
                }
            }
        }

        let ctx = &self.ctx;
        ctx.viewport(0, 0, self.width as i32, self.height as i32);
        ctx.clear_color(SKY[0], SKY[1], SKY[2], SKY[3]);
        // The depth buffer has to be cleared with the colour, or the
        // depth left over from the last frame rejects this frame's
        // faces and the world goes black or vanishes in patches.
        ctx.clear(
            web_sys::WebGl2RenderingContext::COLOR_BUFFER_BIT
                | web_sys::WebGl2RenderingContext::DEPTH_BUFFER_BIT,
        );

        ctx.use_program(Some(&self.program));
        ctx.active_texture(web_sys::WebGl2RenderingContext::TEXTURE0);
        ctx.bind_texture(
            web_sys::WebGl2RenderingContext::TEXTURE_2D,
            Some(&self.texture),
        );

        let matrix = frame
            .camera
            .view_projection(self.width as f32 / self.height.max(1) as f32);
        ctx.uniform_matrix4fv_with_f32_array(
            Some(&self.uniform_view_projection),
            false,
            &matrix.to_cols_array(),
        );
        ctx.uniform1i(Some(&self.uniform_atlas), 0);
        // The haze: the sky colour the far country washes toward, where
        // the camera is, and the two distances the ramp runs between.
        ctx.uniform3fv_with_f32_array(Some(&self.uniform_sky), &[SKY[0], SKY[1], SKY[2]]);
        ctx.uniform3fv_with_f32_array(
            Some(&self.uniform_camera),
            &[
                frame.camera.position.x,
                frame.camera.position.y,
                frame.camera.position.z,
            ],
        );
        if self.fog {
            ctx.uniform2fv_with_f32_array(Some(&self.uniform_fog), &[FOG_START, FOG_END]);
        } else {
            // Far enough away that nothing is ever hazed.
            ctx.uniform2fv_with_f32_array(Some(&self.uniform_fog), &[1e9, 2e9]);
        }
        ctx.uniform1i(Some(&self.uniform_debug), self.debug);
        ctx.uniform3f(Some(&self.uniform_violet), VIOLET[0], VIOLET[1], VIOLET[2]);

        // One draw call per piece. The depth test decides what is in
        // front, so the order does not matter — but it is the order the
        // pieces arrived in, so the same world always draws the same
        // way.
        for (_, gpu) in &self.chunks {
            ctx.bind_vertex_array(Some(&gpu.vao));
            ctx.draw_elements_with_i32(
                web_sys::WebGl2RenderingContext::TRIANGLES,
                gpu.indices,
                web_sys::WebGl2RenderingContext::UNSIGNED_SHORT,
                0,
            );
        }
        for (_, gpu) in &self.players {
            ctx.bind_vertex_array(Some(&gpu.vao));
            ctx.draw_elements_with_i32(
                web_sys::WebGl2RenderingContext::TRIANGLES,
                gpu.indices,
                web_sys::WebGl2RenderingContext::UNSIGNED_SHORT,
                0,
            );
        }
        ctx.bind_vertex_array(None);
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.width = width.max(1);
        self.height = height.max(1);
    }

    fn name(&self) -> &'static str {
        "webgl2"
    }
}

/// Compile and link the program, with the driver's own words if it fails.
fn build_program(ctx: &WebGl2RenderingContext) -> Result<WebGlProgram, RendererError> {
    let vertex = compile(
        ctx,
        web_sys::WebGl2RenderingContext::VERTEX_SHADER,
        VERTEX_SHADER,
    )?;
    let fragment = compile(
        ctx,
        web_sys::WebGl2RenderingContext::FRAGMENT_SHADER,
        FRAGMENT_SHADER,
    )?;

    let program = ctx
        .create_program()
        .ok_or_else(|| RendererError::Other("could not create the program".to_string()))?;
    ctx.attach_shader(&program, &vertex);
    ctx.attach_shader(&program, &fragment);
    ctx.link_program(&program);

    let linked = ctx.get_program_parameter(&program, web_sys::WebGl2RenderingContext::LINK_STATUS);
    if linked.as_bool() != Some(true) {
        let log = ctx.get_program_info_log(&program).unwrap_or_default();
        return Err(RendererError::Other(format!(
            "the program would not link: {log}"
        )));
    }
    Ok(program)
}

fn compile(
    ctx: &WebGl2RenderingContext,
    kind: u32,
    source: &str,
) -> Result<web_sys::WebGlShader, RendererError> {
    let shader = ctx
        .create_shader(kind)
        .ok_or_else(|| RendererError::Other("could not create the shader".to_string()))?;
    ctx.shader_source(&shader, source);
    ctx.compile_shader(&shader);

    let compiled =
        ctx.get_shader_parameter(&shader, web_sys::WebGl2RenderingContext::COMPILE_STATUS);
    if compiled.as_bool() != Some(true) {
        let log = ctx.get_shader_info_log(&shader).unwrap_or_default();
        return Err(RendererError::Other(format!(
            "the shader would not compile: {log}"
        )));
    }
    Ok(shader)
}
