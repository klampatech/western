//! Assembling the texture atlas and its manifest.
//!
//! The atlas is the artefact the game loads. The manifest says which tile
//! is which material, so the game never hardcodes a tile index and the
//! atlas can be re-packed without touching game code.

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::materials::{self, MATERIALS, Material};

/// Pixels along one edge of a tile.
pub const TILE_SIZE: usize = 32;
/// Tiles along one edge of the atlas.
pub const GRID: usize = 8;

/// A built atlas: RGBA pixels, ready to write.
pub struct Atlas {
    pub width: usize,
    pub height: usize,
    /// RGBA, 8 bits per channel.
    pub pixels: Vec<u8>,
    /// The material in each tile, in tile order.
    pub tiles: Vec<Tile>,
}

/// Where one material sits in the atlas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub material: &'static Material,
    /// Tile index, counting left to right, top to bottom.
    pub index: usize,
    pub x: usize,
    pub y: usize,
}

/// The alpha of a transparent material. Opaque things are 255.
const TRANSPARENT_ALPHA: u8 = 150;

/// Paint every material into the atlas.
pub fn build() -> Atlas {
    let width = TILE_SIZE * GRID;
    let height = TILE_SIZE * GRID;
    let mut pixels = vec![0u8; width * height * 4];
    let mut tiles = Vec::with_capacity(MATERIALS.len());

    for (index, material) in MATERIALS.iter().enumerate() {
        let origin_x = (index % GRID) * TILE_SIZE;
        let origin_y = (index / GRID) * TILE_SIZE;

        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                // Sample at the pixel centre so the texture wraps exactly.
                let u = (x as f32 + 0.5) / TILE_SIZE as f32;
                let v = (y as f32 + 0.5) / TILE_SIZE as f32;
                let colour = materials::paint(material, u, v);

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

        tiles.push(Tile {
            material,
            index,
            x: origin_x,
            y: origin_y,
        });
    }

    Atlas {
        width,
        height,
        pixels,
        tiles,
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

/// The manifest: which tile is which material.
pub fn manifest(atlas: &Atlas) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"atlas\": \"atlas.png\",\n");
    out.push_str(&format!("  \"tile_size\": {TILE_SIZE},\n"));
    out.push_str(&format!("  \"grid\": {GRID},\n"));
    out.push_str("  \"materials\": [\n");

    for (i, tile) in atlas.tiles.iter().enumerate() {
        let m = tile.material;
        out.push_str("    {\n");
        out.push_str(&format!("      \"name\": \"{}\",\n", m.name));
        out.push_str(&format!("      \"description\": \"{}\",\n", m.description));
        out.push_str(&format!("      \"tile\": {},\n", tile.index));
        out.push_str(&format!("      \"x\": {},\n", tile.x));
        out.push_str(&format!("      \"y\": {},\n", tile.y));
        out.push_str(&format!("      \"transparent\": {},\n", m.transparent));
        out.push_str(&format!("      \"allows_green\": {}\n", m.allows_green));
        out.push_str(if i + 1 == atlas.tiles.len() {
            "    }\n"
        } else {
            "    },\n"
        });
    }

    out.push_str("  ]\n}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_atlas_is_a_grid_of_tiles() {
        let atlas = build();
        assert_eq!(atlas.width, TILE_SIZE * GRID);
        assert_eq!(atlas.height, TILE_SIZE * GRID);
        assert_eq!(atlas.pixels.len(), atlas.width * atlas.height * 4);
    }

    #[test]
    fn every_material_gets_a_tile() {
        let atlas = build();
        assert_eq!(atlas.tiles.len(), MATERIALS.len());
        for (i, tile) in atlas.tiles.iter().enumerate() {
            assert_eq!(tile.index, i);
            assert_eq!(tile.x, (i % GRID) * TILE_SIZE);
            assert_eq!(tile.y, (i / GRID) * TILE_SIZE);
        }
    }

    #[test]
    fn the_manifest_names_every_material() {
        let atlas = build();
        let manifest = manifest(&atlas);
        for m in MATERIALS {
            assert!(
                manifest.contains(&format!("\"name\": \"{}\"", m.name)),
                "{} missing from the manifest",
                m.name
            );
        }
    }

    #[test]
    fn the_manifest_is_valid_json() {
        let atlas = build();
        let parsed: serde_json::Value =
            serde_json::from_str(&manifest(&atlas)).expect("the manifest must be valid JSON");
        assert_eq!(
            parsed["materials"].as_array().map(|a| a.len()),
            Some(MATERIALS.len())
        );
    }

    #[test]
    fn the_atlas_is_not_blank() {
        let atlas = build();
        // If the painter silently failed, every pixel would be identical.
        let first = &atlas.pixels[..4];
        assert!(
            atlas.pixels.chunks(4).any(|p| p != first),
            "the whole atlas came out one colour"
        );
    }
}
