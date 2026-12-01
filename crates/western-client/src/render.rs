/// One frame's worth of work for the renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderFrame {
    pub width: u32,
    pub height: u32,
    /// How many draw calls the mesher produced for this frame.
    pub draw_calls: u32,
}

/// The renderer interface.
///
/// There is a trait here from day one even though only one backend
/// ships in v1. The trait is what stops "should we use WebGL2 or
/// WebGPU?" from becoming a rewrite — the question is answerable later
/// because the client never talks to a graphics API directly.
pub trait Renderer {
    /// Draw one frame.
    fn draw(&mut self, frame: &RenderFrame);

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
    fn draw(&mut self, _frame: &RenderFrame) {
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
        renderer.draw(&RenderFrame {
            width: 1280,
            height: 720,
            draw_calls: 12,
        });
        renderer.draw(&RenderFrame::default());

        assert_eq!(renderer.frames_drawn(), 2);
        assert_eq!(renderer.name(), "null");
    }

    #[test]
    fn a_second_backend_can_be_implemented() {
        // The point of the trait: a second renderer is a new type, not a
        // a rewrite of the client.
        struct CountingRenderer(u32);

        impl Renderer for CountingRenderer {
            fn draw(&mut self, _frame: &RenderFrame) {
                self.0 += 1;
            }
            fn resize(&mut self, _width: u32, _height: u32) {}
            fn name(&self) -> &'static str {
                "counting"
            }
        }

        let mut renderer = CountingRenderer(0);
        renderer.draw(&RenderFrame::default());
        assert_eq!(renderer.0, 1);
    }
}
