use std::rc::Rc;

use western_world::chunk::ChunkPos;

use crate::camera::Camera;
use crate::mesher::Mesh;

#[cfg(target_arch = "wasm32")]
pub mod webgl2;

/// Where the haze starts, in blocks.
///
/// A high desert has clear air: the near country is crisp, and only
/// the far country washes out. Twenty-five blocks is roughly the width
/// of the mesa you are standing in front of, which is the distance at
/// which the art direction's renders still show the rock's colour.
pub const FOG_START: f32 = 25.0;

/// Where the haze has taken over completely, in blocks.
pub const FOG_END: f32 = 110.0;

/// How much of the sky colour a fragment at this distance takes on.
///
/// The ramp is a smoothstep, because the eye reads a gradual change as
/// distance and an abrupt one as a wall. The shader computes the same
/// thing; this copy is here so the ramp can be tested without a
/// graphics card.
pub fn fog_factor(distance: f32) -> f32 {
    let t = ((distance - FOG_START) / (FOG_END - FOG_START)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One chunk's geometry, ready to draw.
#[derive(Debug)]
pub struct ChunkMesh {
    /// Where the chunk is in the world.
    pub pos: ChunkPos,
    /// Bumped every time the chunk's geometry is rebuilt.
    ///
    /// A renderer that watches only the number of quads cannot tell
    /// "the same geometry" from "different geometry with the same
    /// number of quads" — and the second one is exactly what a
    /// re-meshed chunk looks like, because re-meshing a chunk changes
    /// its corners' light without changing how many faces it has.
    pub revision: u64,
    /// The geometry itself.
    pub mesh: Rc<Mesh>,
}

/// One frame's worth of work for the renderer.
///
/// The frame carries the *scene*, not just the size of the surface. A
/// renderer that only learns the surface size cannot draw anything, and
/// the whole point of the trait is that the client never talks to a
/// graphics API — so the geometry and the camera have to reach the
/// renderer through here.
///
/// The geometry is **per chunk**, not one big mesh: the world arrives
/// a chunk at a time, and a renderer that had to take the whole world
/// as one buffer would have to rebuild that buffer every time a chunk
/// arrived.
#[derive(Debug)]
pub struct RenderFrame<'a> {
    pub width: u32,
    pub height: u32,
    /// The camera, for anything the renderer wants to know about it.
    pub camera: &'a Camera,
    /// The chunks to draw.
    pub chunks: &'a [ChunkMesh],
}

/// Why a renderer could not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RendererError {
    /// The graphics device could not be created.
    NoDevice(String),
    /// The surface could not be configured.
    NoSurface(String),
    /// Something else went wrong, with the driver's own words.
    Other(String),
}

impl std::fmt::Display for RendererError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RendererError::NoDevice(why) => write!(f, "no graphics device: {why}"),
            RendererError::NoSurface(why) => write!(f, "no surface: {why}"),
            RendererError::Other(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for RendererError {}

/// The renderer interface.
///
/// There is a trait here from day one even though only one backend
/// ships in v1. The trait is what stops "should we use WebGL2 or
/// WebGPU?" from becoming a rewrite — the question is answerable later
/// because the client never talks to a graphics API directly.
pub trait Renderer {
    /// Draw one frame.
    fn draw(&mut self, frame: &RenderFrame<'_>);

    /// Tell the renderer the surface changed size.
    fn resize(&mut self, width: u32, height: u32);

    /// A short name for logs and diagnostics.
    fn name(&self) -> &'static str;
}

/// A renderer that draws nothing. Used by the headless test harness.
#[derive(Debug, Default)]
pub struct NullRenderer {
    width: u32,
    height: u32,
    frames_drawn: u32,
}

impl NullRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn frames_drawn(&self) -> u32 {
        self.frames_drawn
    }
}

impl Renderer for NullRenderer {
    fn draw(&mut self, _frame: &RenderFrame<'_>) {
        self.frames_drawn += 1;
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    fn name(&self) -> &'static str {
        "null"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_null_renderer_counts_frames() {
        let mut renderer = NullRenderer::new();
        let camera = Camera::default();
        let chunks = vec![ChunkMesh {
            pos: ChunkPos::new(0, 0),
            revision: 0,
            mesh: Rc::new(Mesh::default()),
        }];
        renderer.draw(&RenderFrame {
            width: 1280,
            height: 720,
            camera: &camera,
            chunks: &chunks,
        });
        renderer.draw(&RenderFrame {
            width: 1280,
            height: 720,
            camera: &camera,
            chunks: &chunks,
        });

        assert_eq!(renderer.frames_drawn(), 2);
        assert_eq!(renderer.name(), "null");
    }

    #[test]
    fn a_second_backend_can_be_implemented() {
        // The point of the trait: a second renderer is a new type, not a
        // a rewrite of the client.
        struct CountingRenderer(u32);

        impl Renderer for CountingRenderer {
            fn draw(&mut self, _frame: &RenderFrame<'_>) {
                self.0 += 1;
            }
            fn resize(&mut self, _width: u32, _height: u32) {}
            fn name(&self) -> &'static str {
                "counting"
            }
        }

        let camera = Camera::default();
        let chunks: Vec<ChunkMesh> = Vec::new();
        let mut renderer = CountingRenderer(0);
        renderer.draw(&RenderFrame {
            width: 1,
            height: 1,
            camera: &camera,
            chunks: &chunks,
        });
        assert_eq!(renderer.0, 1);
    }
    #[test]
    fn the_haze_is_nothing_up_close() {
        assert_eq!(fog_factor(0.0), 0.0);
        assert_eq!(fog_factor(FOG_START), 0.0);
        assert!(fog_factor(FOG_START * 0.5) < 0.001);
    }

    #[test]
    fn the_haze_has_taken_over_far_away() {
        assert_eq!(fog_factor(FOG_END), 1.0);
        assert_eq!(fog_factor(FOG_END * 2.0), 1.0);
    }

    #[test]
    fn the_haze_never_goes_backwards() {
        let mut previous = -1.0;
        let mut distance = 0.0;
        while distance < FOG_END * 1.5 {
            let factor = fog_factor(distance);
            assert!(
                factor >= previous,
                "the haze went backwards at {distance}: {factor} after {previous}"
            );
            previous = factor;
            distance += 1.0;
        }
    }

    #[test]
    fn the_haze_is_half_way_at_the_middle_of_its_ramp() {
        let middle = (FOG_START + FOG_END) / 2.0;
        assert!(
            (fog_factor(middle) - 0.5).abs() < 0.01,
            "the ramp is not smooth: {} at the middle",
            fog_factor(middle)
        );
    }
}
