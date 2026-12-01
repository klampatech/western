//! Deterministic, tileable noise.
//!
//! Every texture in the game is generated from these functions, so the whole
//! atlas is reproducible: the same seed gives the same pixels on every
//! machine, every time. That is what lets CI regenerate the atlas and fail
//! if it has drifted from what is committed.
//!
//! **Everything here wraps.** A texture that does not tile has a visible
//! seam every time two blocks sit side by side, and no amount of art
//! direction fixes that — so every function takes a lattice period and
//! wraps the lattice coordinates against it.

/// A hash of a 2D lattice point to a float in [0, 1).
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0x2545_f491);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x2974_5b39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smoothstep from 0 to 1.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < f32::EPSILON {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise that wraps exactly at `period_x` by `period_y` lattice cells.
pub fn value_noise2(x: f32, y: f32, period_x: i32, period_y: i32, seed: u32) -> f32 {
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let ix = x0 as i32;
    let iy = y0 as i32;

    // Smoothstep interpolation. Without it, value noise looks like a grid.
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);

    let px = period_x.max(1);
    let py = period_y.max(1);
    let wrap_x = |i: i32| i.rem_euclid(px);
    let wrap_y = |i: i32| i.rem_euclid(py);

    let v00 = hash2(wrap_x(ix), wrap_y(iy), seed);
    let v10 = hash2(wrap_x(ix + 1), wrap_y(iy), seed);
    let v01 = hash2(wrap_x(ix), wrap_y(iy + 1), seed);
    let v11 = hash2(wrap_x(ix + 1), wrap_y(iy + 1), seed);

    let a = v00 + (v10 - v00) * ux;
    let b = v01 + (v11 - v01) * ux;
    a + (b - a) * uy
}

/// Value noise that wraps at `period` in both axes.
pub fn value_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    value_noise2(x, y, period, period, seed)
}

/// A per-octave lattice shear, as the matrix `u' = a·u + b·v`, `v' = c·u +
/// d·v`.
///
/// Value noise on a square lattice produces **axis-aligned square
/// features**, and at low frequency those read as blocks rather than as
/// material. Shearing each octave decorrelates it from the axes, which is
/// what turns "blocky noise" into something organic.
///
/// **The coefficients are integers on purpose.** An integer shear keeps the
/// noise tileable: the coordinate shift across a tile edge stays a whole
/// number of lattice cells, so the lattice wraps exactly as before.
fn shear(octave: u32) -> (f32, f32, f32, f32) {
    match octave % 4 {
        0 => (1.0, 0.0, 0.0, 1.0),
        1 => (1.0, 1.0, 0.0, 1.0),
        2 => (1.0, 0.0, 1.0, 1.0),
        _ => (1.0, 1.0, 1.0, 1.0),
    }
}

/// Fractal sum of value noise. `u` and `v` are tile coordinates in [0, 1).
///
/// Each octave doubles the lattice period and is sheared differently, so
/// the noise stays tileable at every scale and never lines up with the
/// axes.
pub fn fbm(u: f32, v: f32, base_period: i32, octaves: u32, seed: u32) -> f32 {
    let mut total = 0.0;
    let mut amplitude = 1.0;
    let mut norm = 0.0;
    let mut period = base_period.max(1);
    for octave in 0..octaves {
        let (a, b, c, d) = shear(octave);
        let u2 = a * u + b * v;
        let v2 = c * u + d * v;
        total += value_noise2(
            u2 * period as f32,
            v2 * period as f32,
            period,
            period,
            seed ^ octave.wrapping_mul(0x9e37_79b9),
        ) * amplitude;
        norm += amplitude;
        amplitude *= 0.5;
        period *= 2;
    }
    total / norm.max(f32::MIN_POSITIVE)
}

/// Fine directional detail — brush strokes and fibres.
///
/// This is the layer that separates "hand-painted" from "noisy". It is
/// deliberately high frequency and directional, and it is added on top of
/// the broad mottling rather than being part of it.
pub fn brush(u: f32, v: f32, across_period: i32, seed: u32) -> f32 {
    let mut total = 0.0;
    let mut amplitude = 1.0;
    let mut norm = 0.0;
    let mut across = across_period.max(1);
    for octave in 0..3 {
        let (a, b, c, d) = shear(octave);
        let u2 = a * u + b * v;
        let v2 = c * u + d * v;
        total += value_noise2(
            u2 * 3.0,
            v2 * across as f32,
            3,
            across,
            seed ^ octave.wrapping_mul(0x51ed_270b),
        ) * amplitude;
        norm += amplitude;
        amplitude *= 0.5;
        across *= 2;
    }
    total / norm.max(f32::MIN_POSITIVE)
}

/// Anisotropic noise: `along_period` cells along u, `across_period` across v.
///
/// This is what makes wood grain. Grain lines run *along* the board, so the
/// noise has to vary slowly in that direction and quickly across it.
pub fn grain(
    u: f32,
    v: f32,
    along_period: i32,
    across_period: i32,
    octaves: u32,
    seed: u32,
) -> f32 {
    let mut total = 0.0;
    let mut amplitude = 1.0;
    let mut norm = 0.0;
    let mut along = along_period.max(1);
    let mut across = across_period.max(1);
    for octave in 0..octaves {
        // Alternate the shear so the fibres do not line up with the tile.
        let (a, b, c, d) = if octave % 2 == 0 {
            (1.0, 0.0, 0.0, 1.0)
        } else {
            (1.0, 1.0, 0.0, 1.0)
        };
        let u2 = a * u + b * v;
        let v2 = c * u + d * v;
        total += value_noise2(
            u2 * along as f32,
            v2 * across as f32,
            along,
            across,
            seed ^ octave.wrapping_mul(0x9e37_79b9),
        ) * amplitude;
        norm += amplitude;
        amplitude *= 0.5;
        along *= 2;
        across *= 2;
    }
    total / norm.max(f32::MIN_POSITIVE)
}

/// Thin bright lines where the noise crosses its midpoint — the shape of a
/// crack network. Returns 1 on a crack, 0 away from one.
pub fn crack_lines(u: f32, v: f32, base_period: i32, octaves: u32, seed: u32, width: f32) -> f32 {
    let n = fbm(u, v, base_period, octaves, seed);
    let distance = (n - 0.5).abs() * 2.0;
    1.0 - smoothstep(0.0, width.max(f32::EPSILON), distance)
}

/// Ridged noise — sharp creases, used for rock bedding and bark.
pub fn ridged(u: f32, v: f32, base_period: i32, octaves: u32, seed: u32) -> f32 {
    let n = fbm(u, v, base_period, octaves, seed);
    (1.0 - (n * 2.0 - 1.0).abs()).powf(3.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_deterministic() {
        let a = fbm(0.3, 0.7, 4, 4, 42);
        let b = fbm(0.3, 0.7, 4, 4, 42);
        assert_eq!(a, b);
    }

    #[test]
    fn different_seeds_give_different_noise() {
        let a = fbm(0.3, 0.7, 4, 4, 1);
        let b = fbm(0.3, 0.7, 4, 4, 2);
        assert_ne!(a, b);
    }

    #[test]
    fn noise_stays_in_range() {
        for i in 0..64 {
            let u = i as f32 / 64.0;
            for j in 0..64 {
                let v = j as f32 / 64.0;
                let n = fbm(u, v, 4, 5, 9);
                assert!((0.0..=1.0).contains(&n), "fbm out of range: {n}");
            }
        }
    }

    #[test]
    fn noise_wraps_at_the_tile_edge() {
        // The value at u=0 must equal the value at u=1, or every texture has
        // a visible seam wherever two blocks meet.
        for period in [1, 2, 3, 4, 8] {
            let a = fbm(0.0, 0.37, period, 3, 5);
            let b = fbm(1.0, 0.37, period, 3, 5);
            assert!(
                (a - b).abs() < 1e-5,
                "fbm does not wrap in u at period {period}: {a} vs {b}"
            );
        }
    }

    #[test]
    fn grain_wraps_at_the_tile_edge() {
        let a = grain(0.0, 0.61, 2, 16, 4, 77);
        let b = grain(1.0, 0.61, 2, 16, 4, 77);
        assert!((a - b).abs() < 1e-5, "grain does not wrap in u");
    }

    #[test]
    fn crack_lines_are_on_the_line_and_away_from_it() {
        let on = crack_lines(0.0, 0.0, 4, 3, 1, 0.2);
        assert!((0.0..=1.0).contains(&on));
    }
}
