//! Assembling the texture atlas and its manifest.
//!
//! The atlas is the artefact the game loads. The manifest says which tile
//! is which material, so the game never hardcodes a tile index and the
//! atlas can be re-packed without touching game code.
//!
//! **Variants.** Every material gets several tiles. One tile per material
//! would mean every block of the same type shows the identical texture, and
//! a cliff face becomes a wall of identical bricks. The game picks a
//! variant by hashing the block's world position, which breaks the
//! repetition without needing a different material.

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::materials::{self, MATERIALS, Material};

/// Pixels along one edge of a tile.
pub const TILE_SIZE: usize = 32;
/// Tiles along one edge of the atlas.
pub const GRID: usize = 16;
/// Padding around every tile, filled with the tile's own edge pixels.
///
/// The client samples the atlas **linearly**, so a tile that butts
/// against its neighbour takes a half-pixel of that neighbour at
/// every edge — the seam between two textures smears, and it swims as
/// the camera moves, which is what Kyle saw as textures flashing
/// along the buildings. A gutter of the tile's own colour ends the
/// smear: the sample at the edge reads the tile's own edge instead of
/// the neighbour's.
pub const GUTTER: usize = 2;
/// A tile and its gutter.
pub const CELL: usize = TILE_SIZE + GUTTER * 2;
/// Tiles per material.
pub const VARIANTS: usize = 4;

/// A built atlas: RGBA pixels, ready to write.
pub struct Atlas {
    pub width: usize,
    pub height: usize,
    /// RGBA, 8 bits per channel.
    pub pixels: Vec<u8>,
    /// Every tile in the atlas, in tile order.
    pub tiles: Vec<Tile>,
}

/// One tile: a material, one variant of it, and where it sits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub material: &'static Material,
    /// Which variant of the material this is.
    pub variant: usize,
    /// Tile index, counting left to right, top to bottom.
    pub index: usize,
    /// Pixel origin of the tile in the atlas.
    pub x: usize,
    pub y: usize,
}

/// The alpha of a transparent material. Opaque things are 255.
const TRANSPARENT_ALPHA: u8 = 150;

/// The seed for one variant of one material.
///
/// Derived from both, so changing the material list does not reshuffle
/// every other material's variants, and changing a variant does not
/// disturb the others.
pub fn variant_seed(material_index: usize, variant: usize) -> u32 {
    (material_index as u32)
        .wrapping_mul(7_919)
        .wrapping_add((variant as u32).wrapping_mul(104_729))
        .wrapping_add(0x5EED)
}

/// Paint every material, in every variant, into the atlas.
pub fn build() -> Atlas {
    let width = CELL * GRID;
    let height = CELL * GRID;
    let mut pixels = vec![0u8; width * height * 4];
    let mut tiles = Vec::with_capacity(MATERIALS.len() * VARIANTS);

    for (material_index, material) in MATERIALS.iter().enumerate() {
        for variant in 0..VARIANTS {
            let index = material_index * VARIANTS + variant;
            let origin_x = (index % GRID) * CELL + GUTTER;
            let origin_y = (index / GRID) * CELL + GUTTER;
            let seed = variant_seed(material_index, variant);

            for y in 0..TILE_SIZE {
                for x in 0..TILE_SIZE {
                    // Sample at the pixel centre so the texture wraps exactly.
                    let u = (x as f32 + 0.5) / TILE_SIZE as f32;
                    let v = (y as f32 + 0.5) / TILE_SIZE as f32;
                    let colour = materials::paint(material, u, v, seed);

                    let offset = ((origin_y + y) * width + (origin_x + x)) * 4;
                    pixels[offset] = to_u8(colour[0]);
                    pixels[offset + 1] = to_u8(colour[1]);
                    pixels[offset + 2] = to_u8(colour[2]);
                    pixels[offset + 3] = if material.transparent {
                        TRANSPARENT_ALPHA
                    } else {
                        255
                    };
                }
            }

            bleed(&mut pixels, width, origin_x, origin_y);

            tiles.push(Tile {
                material,
                variant,
                index,
                x: origin_x,
                y: origin_y,
            });
        }
    }

    Atlas {
        width,
        height,
        pixels,
        tiles,
    }
}

/// Spread the tile's own edge pixels into its gutter.
///
/// A gutter of the tile's own colour is what stops the linear sampler
/// at the tile's edge from reading the tile next door.
fn bleed(pixels: &mut [u8], width: usize, origin_x: usize, origin_y: usize) {
    fn at(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
        let offset = (y * width + x) * 4;
        [
            pixels[offset],
            pixels[offset + 1],
            pixels[offset + 2],
            pixels[offset + 3],
        ]
    }
    fn put(pixels: &mut [u8], width: usize, x: usize, y: usize, colour: [u8; 4]) {
        let offset = (y * width + x) * 4;
        pixels[offset..offset + 4].copy_from_slice(&colour);
    }

    for step in 1..=GUTTER {
        // The top and bottom edges.
        for x in origin_x..origin_x + TILE_SIZE {
            let top = at(pixels, width, x, origin_y);
            let bottom = at(pixels, width, x, origin_y + TILE_SIZE - 1);
            put(pixels, width, x, origin_y - step, top);
            put(pixels, width, x, origin_y + TILE_SIZE - 1 + step, bottom);
        }
        // The left and right edges.
        for y in origin_y..origin_y + TILE_SIZE {
            let left = at(pixels, width, origin_x, y);
            let right = at(pixels, width, origin_x + TILE_SIZE - 1, y);
            put(pixels, width, origin_x - step, y, left);
            put(pixels, width, origin_x + TILE_SIZE - 1 + step, y, right);
        }
    }
}

fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Write the atlas as a PNG.
pub fn write_png(atlas: &Atlas, path: &Path) -> Result<(), Box<dyn Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(path)?;
    let writer = BufWriter::new(file);

    let mut encoder = png::Encoder::new(writer, atlas.width as u32, atlas.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(&atlas.pixels)?;
    png_writer.finish()?;
    Ok(())
}

/// The manifest: which tiles are which material.
pub fn manifest(atlas: &Atlas) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"atlas\": \"atlas.png\",\n");
    out.push_str(&format!("  \"tile_size\": {TILE_SIZE},\n"));
    out.push_str(&format!("  \"gutter\": {GUTTER},\n"));
    out.push_str(&format!("  \"grid\": {GRID},\n"));
    out.push_str(&format!("  \"variants\": {VARIANTS},\n"));
    out.push_str("  \"materials\": [\n");

    for (i, material) in MATERIALS.iter().enumerate() {
        let tiles: Vec<usize> = atlas
            .tiles
            .iter()
            .filter(|t| t.material.name == material.name)
            .map(|t| t.index)
            .collect();

        out.push_str("    {\n");
        out.push_str(&format!("      \"name\": \"{}\",\n", material.name));
        out.push_str(&format!(
            "      \"description\": \"{}\",\n",
            material.description
        ));
        out.push_str(&format!("      \"tiles\": [{}],\n", join(&tiles)));
        out.push_str(&format!(
            "      \"transparent\": {},\n",
            material.transparent
        ));
        out.push_str(&format!(
            "      \"allows_green\": {}\n",
            material.allows_green
        ));
        out.push_str(if i + 1 == MATERIALS.len() {
            "    }\n"
        } else {
            "    },\n"
        });
    }

    out.push_str("  ]\n}\n");
    out
}

fn join(values: &[usize]) -> String {
    values
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether two tiles of the atlas carry identical pixels.
pub fn tiles_identical(atlas: &Atlas, a: &Tile, b: &Tile) -> bool {
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let pa = ((a.y + y) * atlas.width + (a.x + x)) * 4;
            let pb = ((b.y + y) * atlas.width + (b.x + x)) * 4;
            if atlas.pixels[pa..pa + 4] != atlas.pixels[pb..pb + 4] {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_atlas_is_a_grid_of_tiles() {
        let atlas = build();
        assert_eq!(atlas.width, CELL * GRID);
        assert_eq!(atlas.height, CELL * GRID);
        assert_eq!(atlas.pixels.len(), atlas.width * atlas.height * 4);
    }

    #[test]
    fn every_tile_has_a_gutter_of_its_own_colour() {
        // The client samples the atlas linearly, so a tile that butts
        // against its neighbour takes a half-pixel of that neighbour
        // at every edge. The gutter is what ends the smear, and it
        // only works if it is the tile's own colour.
        let atlas = build();
        let pixel = |x: usize, y: usize| {
            let offset = (y * atlas.width + x) * 4;
            [
                atlas.pixels[offset],
                atlas.pixels[offset + 1],
                atlas.pixels[offset + 2],
                atlas.pixels[offset + 3],
            ]
        };

        for tile in &atlas.tiles {
            for step in 1..=GUTTER {
                // The top and bottom edges.
                for x in tile.x..tile.x + TILE_SIZE {
                    assert_eq!(
                        pixel(x, tile.y - step),
                        pixel(x, tile.y),
                        "tile {} has the wrong gutter above it",
                        tile.index
                    );
                    assert_eq!(
                        pixel(x, tile.y + TILE_SIZE - 1 + step),
                        pixel(x, tile.y + TILE_SIZE - 1),
                        "tile {} has the wrong gutter below it",
                        tile.index
                    );
                }
                // The left and right edges.
                for y in tile.y..tile.y + TILE_SIZE {
                    assert_eq!(
                        pixel(tile.x - step, y),
                        pixel(tile.x, y),
                        "tile {} has the wrong gutter to its left",
                        tile.index
                    );
                    assert_eq!(
                        pixel(tile.x + TILE_SIZE - 1 + step, y),
                        pixel(tile.x + TILE_SIZE - 1, y),
                        "tile {} has the wrong gutter to its right",
                        tile.index
                    );
                }
            }
        }
    }

    #[test]
    fn every_material_gets_every_variant() {
        let atlas = build();
        assert_eq!(atlas.tiles.len(), MATERIALS.len() * VARIANTS);
        for material in MATERIALS {
            let count = atlas
                .tiles
                .iter()
                .filter(|t| t.material.name == material.name)
                .count();
            assert_eq!(
                count, VARIANTS,
                "{} has the wrong variant count",
                material.name
            );
        }
    }

    #[test]
    fn variants_of_one_material_are_not_identical() {
        let atlas = build();
        // The whole point of variants: two tiles of the same material must
        // not be the same picture, or a cliff is a wall of bricks.
        for material in MATERIALS {
            let tiles: Vec<&Tile> = atlas
                .tiles
                .iter()
                .filter(|t| t.material.name == material.name)
                .collect();
            for i in 0..tiles.len() {
                for j in (i + 1)..tiles.len() {
                    assert!(
                        !tiles_identical(&atlas, tiles[i], tiles[j]),
                        "{} variants {} and {} are identical",
                        material.name,
                        i,
                        j
                    );
                }
            }
        }
    }

    #[test]
    fn the_manifest_names_every_material_with_its_tiles() {
        let atlas = build();
        let parsed: serde_json::Value =
            serde_json::from_str(&manifest(&atlas)).expect("the manifest must be valid JSON");
        let entries = parsed["materials"].as_array().expect("an array");
        assert_eq!(entries.len(), MATERIALS.len());
        for (entry, material) in entries.iter().zip(MATERIALS) {
            assert_eq!(entry["name"], material.name);
            assert_eq!(
                entry["tiles"].as_array().map(|a| a.len()),
                Some(VARIANTS),
                "{} should list {VARIANTS} tiles",
                material.name
            );
        }
    }

    #[test]
    fn the_atlas_is_not_blank() {
        let atlas = build();
        let first = &atlas.pixels[..4];
        assert!(
            atlas.pixels.chunks(4).any(|p| p != first),
            "the whole atlas came out one colour"
        );
    }
}
