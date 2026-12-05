//! The texture atlas manifest, and the maths that goes with it.
//!
//! The manifest is the contract between the asset pipeline and the game.
//! It lives in `western-core` rather than in the asset tool so that the
//! thing that *writes* it and the thing that *reads* it are the same
//! declaration. A manifest format that only exists on the writing side is
//! a format that drifts.
//!
//! The game never hardcodes a tile index. It asks the manifest which tiles
//! belong to a material, picks one by hashing the block's world position,
//! and reads the tile's rectangle out of the grid.

use serde::{Deserialize, Serialize};

/// One material's entry in the manifest.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct MaterialEntry {
    pub name: String,
    pub description: String,
    /// The tiles this material occupies, in variant order.
    pub tiles: Vec<u32>,
    pub transparent: bool,
    pub allows_green: bool,
}

/// The whole atlas, as the game sees it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct AtlasManifest {
    /// The atlas image's file name, next to the manifest.
    pub atlas: String,
    /// Pixels along one edge of a tile.
    pub tile_size: u32,
    /// Padding around every tile in the atlas, filled with the tile's
    /// own edge pixels. The client samples the atlas linearly, so a
    /// gutter is what keeps one tile from bleeding into the next.
    #[serde(default)]
    pub gutter: u32,
    /// Tiles along one edge of the atlas.
    pub grid: u32,
    /// Tiles per material.
    pub variants: u32,
    pub materials: Vec<MaterialEntry>,
}

impl AtlasManifest {
    /// The tiles belonging to a material.
    pub fn tiles_for(&self, name: &str) -> Option<&[u32]> {
        self.materials
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.tiles.as_slice())
    }

    /// The rectangle of a tile in the atlas, as `(u0, v0, du, dv)` in the
    /// 0..1 range, with v measured downward from the top of the image.
    pub fn tile_rect(&self, tile: u32) -> (f32, f32, f32, f32) {
        let grid = self.grid.max(1) as f32;
        let col = tile % self.grid;
        let row = tile / self.grid;
        let cell = 1.0 / grid;
        // The tile's own rectangle, inside its cell: the gutter is
        // deliberately left out, so the linear sampler at the tile's
        // edge reads the gutter — the tile's own colour — and not the
        // tile next door.
        let tile = cell * self.tile_size as f32 / self.cell_size() as f32;
        let inset = cell * self.gutter as f32 / self.cell_size() as f32;
        (
            col as f32 * cell + inset,
            row as f32 * cell + inset,
            tile,
            tile,
        )
    }

    /// A tile and its gutter, in pixels.
    pub fn cell_size(&self) -> u32 {
        self.tile_size + self.gutter * 2
    }

    /// The tile for a material at a world position.
    ///
    /// The variant is chosen by hashing the block's coordinates, so the
    /// same block always shows the same tile and neighbouring blocks of the
    /// same material usually do not. That is what stops a cliff face from
    /// being a wall of identical bricks.
    pub fn pick_tile(&self, material: &str, x: i32, y: i32, z: i32) -> Option<u32> {
        let tiles = self.tiles_for(material)?;
        if tiles.is_empty() {
            return None;
        }
        let index = variant_hash(x, y, z) as usize % tiles.len();
        Some(tiles[index])
    }
}

/// A cheap integer hash for choosing a material's variant.
///
/// Deterministic, and shared by the asset tool and the game so that the
/// preview and the shipped client pick the same tile for the same block.
pub fn variant_hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(0x27d4_eb2d)
        .wrapping_add((y as u32).wrapping_mul(0x1656_67b1))
        .wrapping_add((z as u32).wrapping_mul(0x9e37_79b1));
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> AtlasManifest {
        AtlasManifest {
            atlas: "atlas.png".to_string(),
            tile_size: 32,
            gutter: 0,
            grid: 4,
            variants: 2,
            materials: vec![MaterialEntry {
                name: "red_rock".to_string(),
                description: "the rock".to_string(),
                tiles: vec![0, 1],
                transparent: false,
                allows_green: false,
            }],
        }
    }

    #[test]
    fn a_material_is_found_by_name() {
        let manifest = manifest();
        assert_eq!(manifest.tiles_for("red_rock"), Some(&[0u32, 1][..]));
        assert_eq!(manifest.tiles_for("sand"), None);
    }

    #[test]
    fn a_tile_maps_to_its_rectangle() {
        let manifest = manifest();
        assert_eq!(manifest.tile_rect(0), (0.0, 0.0, 0.25, 0.25));
        assert_eq!(manifest.tile_rect(1), (0.25, 0.0, 0.25, 0.25));
        assert_eq!(manifest.tile_rect(4), (0.0, 0.25, 0.25, 0.25));
    }

    #[test]
    fn a_block_always_picks_the_same_tile() {
        let manifest = manifest();
        let first = manifest.pick_tile("red_rock", 7, 12, -3).unwrap();
        let second = manifest.pick_tile("red_rock", 7, 12, -3).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn neighbouring_blocks_usually_differ() {
        let manifest = manifest();
        let a = manifest.pick_tile("red_rock", 10, 20, 10).unwrap();
        let b = manifest.pick_tile("red_rock", 11, 20, 10).unwrap();
        let c = manifest.pick_tile("red_rock", 12, 20, 10).unwrap();
        assert!(
            a != b || b != c,
            "every neighbouring block picked the same tile"
        );
    }

    #[test]
    fn the_hash_spreads_across_the_tile_range() {
        // A weak hash would make every block in a row identical.
        let mut seen = std::collections::HashSet::new();
        for x in 0..64 {
            seen.insert(variant_hash(x, 5, 5));
        }
        assert!(seen.len() > 40, "the hash is not spreading: {}", seen.len());
    }

    #[test]
    fn the_manifest_round_trips_through_json() {
        let manifest = manifest();
        let text = serde_json::to_string(&manifest).unwrap();
        let back: AtlasManifest = serde_json::from_str(&text).unwrap();
        assert_eq!(back, manifest);
    }
}
