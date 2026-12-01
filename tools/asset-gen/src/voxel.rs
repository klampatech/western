//! A tiny software voxel rasteriser.
//!
//! This exists so a chunk of terrain can be **looked at** without a game,
//! a GPU, or a browser. It is the same rule the rest of the project runs
//! on: if nobody can see the thing, nobody can tell whether it is right.
//!
//! It is an isometric orthographic projection — the classic 2:1 voxel
//! diamond — with three textured faces per block, one directional sun and
//! cast shadows. The sun matters: the art direction's rule 4 is *one
//! honest sun, long shadows, no ambient fill*, and a render with no shadow
//! at all does not demonstrate that rule, it just avoids breaking it.
//!
//! It is a *preview*, not the game's renderer. The game's renderer is behind
//! a trait (`western_client::render::Renderer`) and will use the GPU. This
//! one exists to answer questions in a terminal.

use western_world::terrain::Column;

/// Half the width of a block on screen, in pixels.
const HALF_W: f32 = 16.0;
/// Half the height of a block's top face on screen, in pixels.
const HALF_H: f32 = 8.0;
/// The vertical extent of one block's edge on screen, in pixels.
const BLOCK_H: f32 = 16.0;

/// The brightness of each face under the single sun.
///
/// The sun comes from the front-left and high, so the lower-left faces are
/// lit, the lower-right faces are in shade, and shadows fall to the
/// lower-right. Three numbers standing in for a light rig.
const TOP_SHADE: f32 = 1.0;
const Z_SHADE: f32 = 0.88;
const X_SHADE: f32 = 0.45;

/// How much darker a shadowed top face is.
const SHADOW_SHADE: f32 = 0.70;

/// The sun's slope: how much height a shadow loses per block of distance.
///
/// A low sun makes long shadows, which is what the west looks like in the
/// late afternoon. A high sun makes short ones.
const SUN_SLOPE: f32 = 0.62;

/// How far a shadow reaches, in blocks.
const SHADOW_REACH: usize = 14;

/// Where a world point lands on screen.
fn project(x: f32, y: f32, z: f32) -> (f32, f32) {
    ((x - z) * HALF_W, (x + z) * HALF_H - y * BLOCK_H)
}

/// A tile of texture, and where it lives in the atlas.
#[derive(Clone, Copy, Debug)]
pub struct TileRef {
    /// Pixel origin in the atlas.
    pub x: usize,
    pub y: usize,
    pub size: usize,
}

/// Every tile of every material, grouped by material.
///
/// The game picks a variant by hashing the block's world position, so a
/// cliff is not a wall of identical bricks and a field of sage is not one
/// repeating stamp. The preview rasteriser does the same thing, so what
/// you see here is what the game will draw.
pub struct TileSet {
    /// `variants[material_index]` holds that material's variant tiles.
    pub variants: Vec<Vec<TileRef>>,
}

impl TileSet {
    /// The tile for a block at a world position.
    pub fn pick(&self, material: usize, x: i32, y: i32, z: i32) -> TileRef {
        let list = &self.variants[material];
        let index = hash3(x, y, z) as usize % list.len();
        list[index]
    }
}

/// A cheap integer hash. Deterministic, and the same one the game uses.
pub fn hash3(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(0x27d4_eb2d)
        .wrapping_add((y as u32).wrapping_mul(0x1656_67b1))
        .wrapping_add((z as u32).wrapping_mul(0x9e37_79b1));
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h
}

/// A source of tile pixels.
pub struct AtlasSource<'a> {
    pub pixels: &'a [u8],
    pub width: usize,
}

impl<'a> AtlasSource<'a> {
    /// The colour of a texel in a tile, as floats in [0, 1].
    ///
    /// The render minifies the texture — a 32-pixel tile is shown on a
    /// 16-pixel face — so a single texel read would alias into speckle.
    /// Averaging the four texels that land on one pixel is a crude box
    /// filter, and it is the difference between "rock" and "sandpaper".
    fn texel(&self, tile: &TileRef, u: f32, v: f32) -> [f32; 3] {
        let size = tile.size as f32;
        let fu = u.rem_euclid(1.0) * size;
        let fv = v.rem_euclid(1.0) * size;

        let mut total = [0.0f32; 3];
        let mut count = 0.0f32;
        for dy in 0..2 {
            for dx in 0..2 {
                let tx = ((fu.floor() as usize) + dx) % tile.size;
                let ty = ((fv.floor() as usize) + dy) % tile.size;
                let offset = ((tile.y + ty) * self.width + (tile.x + tx)) * 4;
                total[0] += self.pixels[offset] as f32 / 255.0;
                total[1] += self.pixels[offset + 1] as f32 / 255.0;
                total[2] += self.pixels[offset + 2] as f32 / 255.0;
                count += 1.0;
            }
        }
        [total[0] / count, total[1] / count, total[2] / count]
    }
}

/// A blank canvas.
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        // A flat background that reads as "not part of the picture".
        let mut pixels = vec![0u8; width * height * 4];
        for chunk in pixels.chunks_exact_mut(4) {
            chunk.copy_from_slice(&[0x16, 0x15, 0x19, 0xff]);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    fn put(&mut self, x: i32, y: i32, colour: [f32; 3]) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let offset = (y as usize * self.width + x as usize) * 4;
        self.pixels[offset] = (colour[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        self.pixels[offset + 1] = (colour[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        self.pixels[offset + 2] = (colour[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        self.pixels[offset + 3] = 0xff;
    }

    /// Draw a textured parallelogram, given its four corners in screen space
    /// and the tile coordinates they map to.
    fn face(
        &mut self,
        atlas: &AtlasSource<'_>,
        tile: &TileRef,
        corners: [(f32, f32); 4],
        uv: [(f32, f32); 4],
        shade: f32,
    ) {
        // The bounding box of the quad.
        let min_x = corners
            .iter()
            .map(|c| c.0)
            .fold(f32::INFINITY, f32::min)
            .floor() as i32;
        let max_x = corners
            .iter()
            .map(|c| c.0)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil() as i32;
        let min_y = corners
            .iter()
            .map(|c| c.1)
            .fold(f32::INFINITY, f32::min)
            .floor() as i32;
        let max_y = corners
            .iter()
            .map(|c| c.1)
            .fold(f32::NEG_INFINITY, f32::max)
            .ceil() as i32;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let point = (px as f32 + 0.5, py as f32 + 0.5);

                // The quad is the parallelogram A + u(B-A) + v(D-A).
                let (a, b, d) = (corners[0], corners[1], corners[3]);
                let ab = (b.0 - a.0, b.1 - a.1);
                let ad = (d.0 - a.0, d.1 - a.1);
                let det = ab.0 * ad.1 - ab.1 * ad.0;
                if det.abs() < f32::EPSILON {
                    continue;
                }
                let dx = point.0 - a.0;
                let dy = point.1 - a.1;
                let u = (dx * ad.1 - dy * ad.0) / det;
                let v = (ab.0 * dy - ab.1 * dx) / det;

                if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                    continue;
                }

                // Interpolate the tile coordinates the same way.
                let tu = uv[0].0 + u * (uv[1].0 - uv[0].0) + v * (uv[3].0 - uv[0].0);
                let tv = uv[0].1 + u * (uv[1].1 - uv[0].1) + v * (uv[3].1 - uv[0].1);

                let colour = atlas.texel(tile, tu, tv);
                self.put(
                    px,
                    py,
                    [colour[0] * shade, colour[1] * shade, colour[2] * shade],
                );
            }
        }
    }
}

/// The height of a column at a grid position.
fn height_at(columns: &[Column], grid_w: usize, gx: i32, gz: i32) -> Option<i32> {
    if gx < 0 || gz < 0 || gx >= grid_w as i32 {
        return None;
    }
    let index = gz as usize * grid_w + gx as usize;
    columns.get(index).map(|c| c.height)
}

/// Whether a column is in the shadow of something taller behind it.
///
/// The sun travels toward +x, so a column is shadowed by a taller column
/// at smaller x, far enough away that the column is still tall enough to
/// cast over it.
fn in_shadow(columns: &[Column], grid_w: usize, gx: i32, gz: i32, height: i32) -> bool {
    for step in 1..=SHADOW_REACH as i32 {
        let caster = height_at(columns, grid_w, gx - step, gz);
        match caster {
            Some(caster_height) => {
                if caster_height >= height + (step as f32 * SUN_SLOPE) as i32 {
                    return true;
                }
            }
            None => break,
        }
    }
    false
}

/// Render a field of columns isometrically.
///
/// `columns` is a rectangular grid, `grid_w` columns across. `floor_y` is
/// the lowest block that gets drawn: below it, the world is cut away, so
/// the picture is landscape rather than a slab of the earth's crust.
pub fn render_field(
    columns: &[Column],
    grid_w: usize,
    grid_h: usize,
    tiles: &TileSet,
    atlas: &AtlasSource<'_>,
    floor_y: i32,
) -> Canvas {
    // Work out the screen bounds so the canvas fits the field exactly.
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for column in columns {
        let h = column.height as f32;
        for corner in [
            project(column.x as f32, h + 1.0, column.z as f32),
            project(column.x as f32 + 1.0, h + 1.0, column.z as f32),
            project(column.x as f32, floor_y as f32, column.z as f32),
        ] {
            min_x = min_x.min(corner.0);
            max_x = max_x.max(corner.0);
            min_y = min_y.min(corner.1);
            max_y = max_y.max(corner.1);
        }
    }

    let margin = 8.0;
    let width = ((max_x - min_x) + margin * 2.0).ceil() as usize;
    let height = ((max_y - min_y) + margin * 2.0).ceil() as usize;
    let mut canvas = Canvas::new(width, height);

    // Shift so the field is centred in the canvas.
    let shift_x = margin - min_x;
    let shift_y = margin - min_y;

    // The height of the neighbouring column, or the floor if the neighbour
    // is outside the field.
    let neighbour_height =
        |gx: i32, gz: i32| -> i32 { height_at(columns, grid_w, gx, gz).unwrap_or(floor_y - 1) };

    // Draw order: nearest last. In this projection, a column is nearer the
    // viewer the larger (x + z) is.
    for depth in 0..(grid_w + grid_h) as i32 - 1 {
        for gx in 0..grid_w as i32 {
            let gz = depth - gx;
            if gz < 0 || gz >= grid_h as i32 {
                continue;
            }
            let column = &columns[gz as usize * grid_w + gx as usize];
            let x = column.x as f32;
            let z = column.z as f32;
            let h = column.height;

            let top_tile = match column.block_at(h) {
                Some(block) => tiles.pick(block.raw() as usize, column.x, h, column.z),
                None => continue,
            };

            // The top face, in shadow or in the sun.
            let top_shade = if in_shadow(columns, grid_w, gx, gz, h) {
                TOP_SHADE * SHADOW_SHADE
            } else {
                TOP_SHADE
            };
            let a = project(x, h as f32 + 1.0, z);
            let b = project(x + 1.0, h as f32 + 1.0, z);
            let d = project(x, h as f32 + 1.0, z + 1.0);
            let c = project(x + 1.0, h as f32 + 1.0, z + 1.0);
            canvas.face(
                atlas,
                &top_tile,
                [
                    (a.0 + shift_x, a.1 + shift_y),
                    (b.0 + shift_x, b.1 + shift_y),
                    (c.0 + shift_x, c.1 + shift_y),
                    (d.0 + shift_x, d.1 + shift_y),
                ],
                [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
                top_shade,
            );

            // The +x face, visible above the neighbouring column.
            let x_neighbour = neighbour_height(gx + 1, gz);
            for y in (x_neighbour + 1).max(floor_y)..=h {
                let block = match column.block_at(y) {
                    Some(block) => tiles.pick(block.raw() as usize, column.x, y, column.z),
                    None => continue,
                };
                let yf = y as f32;
                let a = project(x + 1.0, yf + 1.0, z);
                let b = project(x + 1.0, yf + 1.0, z + 1.0);
                let d = project(x + 1.0, yf, z);
                let c = project(x + 1.0, yf, z + 1.0);
                canvas.face(
                    atlas,
                    &block,
                    [
                        (a.0 + shift_x, a.1 + shift_y),
                        (b.0 + shift_x, b.1 + shift_y),
                        (c.0 + shift_x, c.1 + shift_y),
                        (d.0 + shift_x, d.1 + shift_y),
                    ],
                    [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
                    X_SHADE,
                );
            }

            // The +z face.
            let z_neighbour = neighbour_height(gx, gz + 1);
            for y in (z_neighbour + 1).max(floor_y)..=h {
                let block = match column.block_at(y) {
                    Some(block) => tiles.pick(block.raw() as usize, column.x, y, column.z),
                    None => continue,
                };
                let yf = y as f32;
                let a = project(x, yf + 1.0, z + 1.0);
                let b = project(x + 1.0, yf + 1.0, z + 1.0);
                let d = project(x, yf, z + 1.0);
                let c = project(x + 1.0, yf, z + 1.0);
                canvas.face(
                    atlas,
                    &block,
                    [
                        (a.0 + shift_x, a.1 + shift_y),
                        (b.0 + shift_x, b.1 + shift_y),
                        (c.0 + shift_x, c.1 + shift_y),
                        (d.0 + shift_x, d.1 + shift_y),
                    ],
                    [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
                    Z_SHADE,
                );
            }
        }
    }

    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use western_core::BlockId;

    #[test]
    fn the_projection_puts_a_block_where_it_should() {
        // A unit step in +x goes right and down; +z goes left and down;
        // +y goes straight up.
        let (x0, y0) = project(0.0, 0.0, 0.0);
        let (x1, y1) = project(1.0, 0.0, 0.0);
        assert!(x1 > x0 && y1 > y0);
        let (z1, z2) = project(0.0, 0.0, 1.0);
        assert!(z1 < x0 && z2 > y0);
        let (y1, y2) = project(0.0, 1.0, 0.0);
        assert!((y1 - x0).abs() < f32::EPSILON && y2 < y0);
    }

    #[test]
    fn a_blank_canvas_is_the_background_colour() {
        let canvas = Canvas::new(4, 4);
        assert_eq!(canvas.pixels[0], 0x16);
        assert_eq!(canvas.pixels[3], 0xff);
    }

    #[test]
    fn a_tall_column_shadows_the_one_beside_it() {
        // Two columns side by side: the tall one on the left casts over
        // the short one on the right, because the sun travels toward +x.
        let columns = vec![
            Column {
                x: 0,
                z: 0,
                height: 40,
                blocks: vec![(0, BlockId::from_raw(1)), (40, BlockId::from_raw(1))],
            },
            Column {
                x: 1,
                z: 0,
                height: 20,
                blocks: vec![(0, BlockId::from_raw(1)), (20, BlockId::from_raw(1))],
            },
        ];
        assert!(in_shadow(&columns, 2, 1, 0, 20));
        assert!(!in_shadow(&columns, 2, 0, 0, 40));
    }
}
