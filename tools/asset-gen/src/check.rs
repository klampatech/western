//! The rulebook, enforced.
//!
//! `docs/ART-DIRECTION.md` is five rules. A mood board cannot enforce
//! anything — a build failure can. Each rule that *can* be measured is
//! measured here, so the art direction survives the next person to open
//! the palette.
//!
//! - **Rule 1 — no saturated grass-green on untended ground.** Measured per
//!   material: the fraction of pixels that are saturated green must be zero
//!   for everything except the materials that are explicitly allowed to be
//!   green (water, living things).
//! - **Rule 2 — hand-painted textures, never pixel art.** Measured as
//!   "not flat": every material must carry real tonal variation, and must
//!   not be a small number of hard-edged colours.
//! - **Muted, not candy.** The art direction is a desert. A material whose
//!   mean saturation runs hot is wrong even if it passes the other rules.

use crate::atlas::Atlas;
use crate::materials::Material;

/// One measured rule.
pub struct Check {
    pub material: String,
    pub rule: String,
    pub passed: bool,
    pub detail: String,
}

/// A colour is "saturated green" if green clearly dominates red and blue
/// and the colour is not near-grey.
fn is_saturated_green(r: u8, g: u8, b: u8) -> bool {
    let (r, g, b) = (r as f32, g as f32, b as f32);
    let max = r.max(g).max(b);
    if max <= 0.0 {
        return false;
    }
    let min = r.min(g).min(b);
    let saturation = (max - min) / max;
    g > r * 1.05 && g > b * 1.05 && saturation > 0.25
}

/// The tiles belonging to a material, across all of its variants.
fn tiles_of<'a>(atlas: &'a Atlas, material: &Material) -> Vec<&'a crate::atlas::Tile> {
    atlas
        .tiles
        .iter()
        .filter(|t| t.material.name == material.name)
        .collect()
}

/// The fraction of a material's pixels that are saturated green.
///
/// Measured across **every variant**, not just the first. A rule that only
/// looks at one tile of a material is a rule that can be passed by accident.
pub fn green_fraction(atlas: &Atlas, material: &Material) -> f32 {
    let mut green = 0usize;
    let mut total = 0usize;
    for tile in tiles_of(atlas, material) {
        for y in tile.y..tile.y + crate::atlas::TILE_SIZE {
            for x in tile.x..tile.x + crate::atlas::TILE_SIZE {
                let offset = (y * atlas.width + x) * 4;
                let (r, g, b) = (
                    atlas.pixels[offset],
                    atlas.pixels[offset + 1],
                    atlas.pixels[offset + 2],
                );
                if is_saturated_green(r, g, b) {
                    green += 1;
                }
                total += 1;
            }
        }
    }
    green as f32 / total.max(1) as f32
}

/// The mean saturation of a material's pixels, in [0, 1].
pub fn mean_saturation(atlas: &Atlas, material: &Material) -> f32 {
    let mut total = 0.0;
    let mut count = 0usize;
    for tile in tiles_of(atlas, material) {
        for y in tile.y..tile.y + crate::atlas::TILE_SIZE {
            for x in tile.x..tile.x + crate::atlas::TILE_SIZE {
                let offset = (y * atlas.width + x) * 4;
                let (r, g, b) = (
                    atlas.pixels[offset] as f32,
                    atlas.pixels[offset + 1] as f32,
                    atlas.pixels[offset + 2] as f32,
                );
                let max = r.max(g).max(b);
                let min = r.min(g).min(b);
                if max > 0.0 {
                    total += (max - min) / max;
                }
                count += 1;
            }
        }
    }
    total / count.max(1) as f32
}

/// The coefficient of variation of a material's luminance — its standard
/// deviation divided by its mean.
///
/// **Relative, not absolute.** A dark material like burnt timber has a low
/// luminance in absolute terms, so its absolute spread is small even when
/// the texture has plenty of variation. What matters is the variation
/// *relative to the material's own brightness*, so that is what is
/// measured. A flat material scores near zero either way.
pub fn variation(atlas: &Atlas, material: &Material) -> f32 {
    let mut values = Vec::new();
    for tile in tiles_of(atlas, material) {
        for y in tile.y..tile.y + crate::atlas::TILE_SIZE {
            for x in tile.x..tile.x + crate::atlas::TILE_SIZE {
                let offset = (y * atlas.width + x) * 4;
                let (r, g, b) = (
                    atlas.pixels[offset] as f32,
                    atlas.pixels[offset + 1] as f32,
                    atlas.pixels[offset + 2] as f32,
                );
                values.push(0.2126 * r + 0.7152 * g + 0.0722 * b);
            }
        }
    }

    let mean = values.iter().sum::<f32>() / values.len().max(1) as f32;
    let variance =
        values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len().max(1) as f32;
    let spread = variance.sqrt();
    if mean.abs() < f32::EPSILON {
        0.0
    } else {
        spread / mean
    }
}

/// Run every measurable rule against every material.
pub fn run(atlas: &Atlas) -> Vec<Check> {
    let mut checks = Vec::new();

    for tile in &atlas.tiles {
        let material = tile.material;

        // Rule 1 — no saturated green on untended ground.
        let green = green_fraction(atlas, material);
        let passed = material.allows_green || green == 0.0;
        checks.push(Check {
            material: material.name.to_string(),
            rule: "no saturated grass-green on untended ground".to_string(),
            passed,
            detail: format!("{:.4}% saturated green", green * 100.0),
        });

        // Rule 2 — hand-painted, never pixel art. A flat tile is a failure.
        // Optical surfaces get a lower floor, not an exemption.
        let variation = variation(atlas, material);
        let floor = if material.may_be_flat { 0.015 } else { 0.040 };
        let passed = variation >= floor;
        checks.push(Check {
            material: material.name.to_string(),
            rule: "painted, not flat".to_string(),
            passed,
            detail: format!("variation {variation:.3} (floor {floor:.3})"),
        });

        // Muted, not candy.
        //
        // 0.65 is calibrated against the art direction's own measured hero
        // palette: the canyon red #b5502b is 0.76 saturated as a swatch, but
        // a painted tile averages well below that because the painter mixes
        // paler bands and shadowed seams into it. A mean above 0.65 means
        // the *whole tile* is running hot, which is the thing to catch.
        let saturation = mean_saturation(atlas, material);
        let passed = saturation <= 0.65;
        checks.push(Check {
            material: material.name.to_string(),
            rule: "muted, not candy".to_string(),
            passed,
            detail: format!("mean saturation {:.2}", saturation),
        });
    }

    checks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas::build;

    #[test]
    fn the_green_test_sees_green_when_there_is_green() {
        assert!(
            is_saturated_green(0x6e, 0x7d, 0x55),
            "sage green should count"
        );
        assert!(
            !is_saturated_green(0xb5, 0x50, 0x2b),
            "red rock is not green"
        );
        assert!(!is_saturated_green(0xea, 0xe3, 0xd2), "bone is not green");
    }

    #[test]
    fn no_untended_material_carries_saturated_green() {
        let atlas = build();
        for check in run(&atlas) {
            if check.rule.starts_with("no saturated") {
                assert!(
                    check.passed,
                    "{} has saturated green: {}",
                    check.material, check.detail
                );
            }
        }
    }

    #[test]
    fn every_material_has_real_tonal_variation() {
        let atlas = build();
        for check in run(&atlas) {
            if check.rule.starts_with("painted") {
                assert!(check.passed, "{} is flat: {}", check.material, check.detail);
            }
        }
    }

    #[test]
    fn nothing_is_saturated_like_candy() {
        let atlas = build();
        for check in run(&atlas) {
            if check.rule.starts_with("muted") {
                assert!(
                    check.passed,
                    "{} is too saturated: {}",
                    check.material, check.detail
                );
            }
        }
    }
}
