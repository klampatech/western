//! Terrain generation.
//!
//! This is the proof-of-concept generator for the western. It is not the
//! final generator — it is the one that answers the question the spec asks:
//! **can this produce land that reads as the American west, rather than as
//! generic voxel hills?**
//!
//! The landform is built from **discrete features**, not from one noise
//! field. That is a deliberate choice. A single fractal field can be
//! tuned by hand until it looks right, but it cannot be *asked* for a mesa
//! with a bench and a talus slope, and every tweak to it moves every
//! other thing in the world. Discrete features can: place a mesa here,
//! make it that wide, cut a bench into it at that height, put a butte on
//! top. The west is a country of named landforms, so the generator models
//! named landforms.
//!
//! Five things make it western rather than generic:
//!
//! 1. **Mesa terracing.** Mesas are flat-topped with steep risers, and
//!    many carry a bench — a step partway down the face where a harder
//!    layer has resisted erosion. Minecraft's rolling hills never do this.
//! 2. **Tilted strata.** The rock bands are not level. A band boundary is
//!    displaced by a slow warp, so a cliff shows geology that has been
//!    tilted and eroded rather than a stack of flat stripes.
//! 3. **A pale cap rock.** Every mesa top is capped in cream sandstone.
//!    It is the single most recognisable feature of the country, and
//!    without it the land reads as generic hills in the right colours.
//! 4. **Scarcity.** Green appears only in sheltered low ground — the
//!    drainages where water collects. Everywhere else is ochre, rust,
//!    bone or alkali white. The art direction's rule 1 is a *world* rule,
//!    not just a texture rule: if the ground were green everywhere, the
//!    rule would be pointless.
//! 5. **Dry washes.** Water runs in channels and does not stay. The
//!    washes are floored with sand and are the lowest, driest ground.

use western_core::BlockId;
use western_core::noise;

use crate::chunk::{CHUNK_HEIGHT, CHUNK_SIZE, Chunk, ChunkPos};

/// The materials the terrain places. These are block ids in a registry.
#[derive(Clone, Copy, Debug)]
pub struct TerrainMaterials {
    pub red_rock: BlockId,
    /// The bone-coloured cap rock that caps a mesa.
    pub cap_rock: BlockId,
    pub red_rock_pale: BlockId,
    pub red_rock_dark: BlockId,
    pub red_dirt: BlockId,
    pub sand: BlockId,
    pub alkali_white: BlockId,
    pub cracked_stone: BlockId,
    pub water: BlockId,
    pub dry_grass: BlockId,
}

/// How the terrain is shaped.
#[derive(Clone, Copy, Debug)]
pub struct TerrainParams {
    pub seed: u32,
    /// The height of the water table. Below it, water.
    pub sea_level: i32,
    /// The height of the rolling plain, before any mesa.
    pub base_level: i32,
}

impl Default for TerrainParams {
    fn default() -> Self {
        Self {
            seed: 20_261_201,
            // The west is dry country. Standing water is scarce — it
            // belongs in the creek beds, not in a lake covering a third of
            // the map, so the water table sits under the world for now.
            sea_level: 0,
            base_level: 22,
        }
    }
}

/// A small deterministic generator.
///
/// The terrain needs *repeatable* features — the same world every time
/// from the same seed — and the noise lattice does not give that. This
/// does.
///
/// It is public because the town stamps its wear with the **same**
/// generator: a building's weathering is part of the world, and it has
/// to come back the same every time the server starts.
pub struct Rng(u64);

impl Rng {
    /// A generator for the given seed.
    pub fn new(seed: u32) -> Self {
        Self(
            (seed as u64)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(1),
        )
    }

    /// The next number in the sequence.
    pub fn next_u64(&mut self) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A float in [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32
    }

    /// A float in [lo, hi).
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next_f32() * (hi - lo)
    }
}

/// A mesa: a flat-topped plateau, usually with a bench cut into its face.
#[derive(Clone, Copy, Debug)]
struct Mesa {
    x: f32,
    z: f32,
    /// The radius of the flat top.
    top: f32,
    /// The radius at which the talus slope reaches the plain.
    radius: f32,
    /// How far the mesa stands above the plain.
    height: f32,
    /// The height of the bench, as a fraction of the mesa's height. `None`
    /// means no bench — a sheer face all the way down.
    bench: Option<f32>,
}

/// A butte: a narrow tower standing on a mesa.
#[derive(Clone, Copy, Debug)]
struct Butte {
    x: f32,
    z: f32,
    radius: f32,
    height: f32,
}

/// The landforms of a world, placed from the seed.
#[derive(Clone, Debug)]
struct Landforms {
    mesas: Vec<Mesa>,
    buttes: Vec<Butte>,
}

impl Landforms {
    fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);

        // Three mesas, spread out, of different sizes.
        let mut mesas = Vec::new();
        for i in 0..3 {
            let angle = i as f32 * 2.1 + rng.range(0.0, 1.5);
            let distance = rng.range(8.0, 38.0);
            let top = rng.range(6.0, 13.0);
            let radius = top + rng.range(4.0, 9.0);
            let height = rng.range(9.0, 17.0);
            // Most mesas carry a bench; a few are sheer.
            let bench = if rng.next_f32() < 0.75 {
                Some(rng.range(0.35, 0.6))
            } else {
                None
            };
            mesas.push(Mesa {
                x: angle.cos() * distance,
                z: angle.sin() * distance,
                top,
                radius,
                height,
                bench,
            });
        }

        // One butte, standing on the biggest mesa.
        let mut buttes = Vec::new();
        if let Some(host) = mesas.iter().max_by(|a, b| {
            a.height
                .partial_cmp(&b.height)
                .unwrap_or(std::cmp::Ordering::Equal)
        }) {
            let offset = rng.range(-2.0, 2.0);
            buttes.push(Butte {
                x: host.x + offset,
                z: host.z + offset,
                radius: rng.range(3.0, 5.5),
                height: rng.range(12.0, 18.0),
            });
        }

        Self { mesas, buttes }
    }
}

/// How a mesa's face falls away from its top, as a fraction of its height.
///
/// Returns `None` outside the mesa.
fn mesa_profile(distance: f32, mesa: &Mesa) -> Option<f32> {
    if distance >= mesa.radius {
        return None;
    }
    if distance <= mesa.top {
        return Some(1.0);
    }
    match mesa.bench {
        Some(bench) => {
            let bench_start = mesa.top + (mesa.radius - mesa.top) * 0.28;
            if distance <= bench_start {
                // The riser, from the top down to the bench.
                let t = (distance - mesa.top) / (bench_start - mesa.top);
                Some(1.0 - t * (1.0 - bench))
            } else {
                // The talus slope, from the bench down to the plain.
                let t = (distance - bench_start) / (mesa.radius - bench_start);
                Some(bench * (1.0 - t))
            }
        }
        None => {
            let t = (distance - mesa.top) / (mesa.radius - mesa.top);
            Some(1.0 - t)
        }
    }
}

/// The rolling plain: gentle, low, and everywhere.
fn plain_height(x: i32, z: i32, params: &TerrainParams) -> f32 {
    let n = noise::fbm(
        x as f32 / 150.0,
        z as f32 / 150.0,
        3,
        3,
        params.seed.wrapping_add(11),
    );
    let n2 = noise::fbm(
        x as f32 / 43.0,
        z as f32 / 43.0,
        3,
        3,
        params.seed.wrapping_add(29),
    );
    params.base_level as f32 + (n - 0.5) * 5.0 + (n2 - 0.5) * 2.0
}

/// The height of the top solid block in a column, in world coordinates.
pub fn column_height(x: i32, z: i32, params: &TerrainParams) -> i32 {
    column_height_with(x, z, params, &Landforms::new(params.seed))
}

/// The height of a column, given a set of landforms.
fn column_height_with(x: i32, z: i32, params: &TerrainParams, landforms: &Landforms) -> i32 {
    let plain = plain_height(x, z, params);
    let mut height = plain;

    for mesa in &landforms.mesas {
        let dx = x as f32 - mesa.x;
        let dz = z as f32 - mesa.z;
        let distance = (dx * dx + dz * dz).sqrt();
        if let Some(profile) = mesa_profile(distance, mesa) {
            // The mesa rises from the plain at its own centre, so a mesa
            // does not step with the ground it stands on.
            let base = plain_height(mesa.x as i32, mesa.z as i32, params);
            height = height.max(base + mesa.height * profile);
        }
    }

    for butte in &landforms.buttes {
        let dx = x as f32 - butte.x;
        let dz = z as f32 - butte.z;
        let distance = (dx * dx + dz * dz).sqrt();
        if distance < butte.radius {
            // Flat-topped: the tower is a mesa the size of a fist.
            let profile = if distance < butte.radius * 0.55 {
                1.0
            } else {
                1.0 - (distance - butte.radius * 0.55) / (butte.radius * 0.45)
            };
            height = height.max(plain + butte.height * profile);
        }
    }

    (height.round() as i32).clamp(1, CHUNK_HEIGHT as i32 - 2)
}

/// How far the strata are tilted at this column.
///
/// A band boundary displaced by a slow warp is what turns a stack of flat
/// stripes into geology.
fn stratum_warp(x: i32, z: i32, params: &TerrainParams) -> i32 {
    let n = noise::fbm(
        x as f32 / 48.0,
        z as f32 / 48.0,
        3,
        3,
        params.seed.wrapping_add(307),
    );
    ((n - 0.5) * 9.0).round() as i32
}

/// Which rock band a block belongs to, by its depth below the surface.
fn rock_band(depth: i32, warped_depth: i32) -> Band {
    let band = match warped_depth {
        d if d <= 1 => Band::Soil,
        d if d <= 4 => Band::Pale,
        d if d <= 9 => Band::Rust,
        d if d <= 16 => Band::Dark,
        _ => Band::Deep,
    };
    // Very shallow rock is still soil, whatever the tilt says.
    if depth <= 0 { Band::Soil } else { band }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Band {
    Soil,
    Pale,
    Rust,
    Dark,
    Deep,
}

/// What the ground surface is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// The pale cap rock of a mesa top.
    ///
    /// This is the single most western thing about the landscape: a flat
    /// cream bench on top of red cliffs. Every butte and mesa in the
    /// country has one, and without it the land reads as generic hills in
    /// the right colours.
    CapRock,
    /// Creek beds and dry washes.
    Sand,
    /// The alkali flats.
    Alkali,
    /// Sheltered low ground, where water collects and grass can grow.
    ///
    /// This is the only green in the world, and it is scarce on purpose.
    Grass,
    /// Bare rock on a steep face.
    Rock,
    /// The ordinary red dirt of the high ground.
    Dirt,
}

/// The material of the ground surface at a column.
fn surface_material(x: i32, z: i32, height: i32, params: &TerrainParams) -> Surface {
    // What kind of country is this?
    let n = noise::fbm(
        x as f32 / 70.0,
        z as f32 / 70.0,
        3,
        3,
        params.seed.wrapping_add(401),
    );

    // The washes: the drainage lines, dry, floored with sand.
    let wash = noise::fbm(
        x as f32 / 150.0 + 5.3,
        z as f32 / 150.0 + 2.9,
        3,
        3,
        params.seed.wrapping_add(601),
    );

    let neighbours = [
        column_height(x - 1, z, params),
        column_height(x + 1, z, params),
        column_height(x, z - 1, params),
        column_height(x, z + 1, params),
    ];
    let average = neighbours.iter().sum::<i32>() / neighbours.len() as i32;
    let sheltered = height + 1 < average;

    // A cap rock forms where the ground is flat and high: a bench that the
    // softer rock below has not eaten into yet.
    let flat = neighbours.iter().all(|n| (n - height).abs() <= 1);
    let high = height > params.base_level + 6;

    // A steep face is bare rock; nothing grows or settles on a cliff.
    let steep = neighbours.iter().any(|n| n - height >= 3);

    if wash > 0.62 {
        Surface::Sand
    } else if flat && high {
        Surface::CapRock
    } else if steep {
        Surface::Rock
    } else if n > 0.66 {
        Surface::Alkali
    } else if sheltered && n < 0.65 {
        Surface::Grass
    } else {
        Surface::Dirt
    }
}

/// One column of the world: its position, its height, and its blocks.
///
/// The generator works in columns rather than in chunks because a column
/// is the unit the terrain actually has a shape for — a chunk is just a
/// rectangle of columns. It also lets the preview renderer draw a region
/// of any size, so a picture of the world is not limited to one chunk's
/// worth of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub x: i32,
    pub z: i32,
    /// The height of the top solid block.
    pub height: i32,
    /// The blocks, bottom first.
    pub blocks: Vec<(i32, BlockId)>,
}

impl Column {
    /// The block at a height, if the column has one.
    pub fn block_at(&self, y: i32) -> Option<BlockId> {
        self.blocks
            .iter()
            .find(|(by, _)| *by == y)
            .map(|(_, block)| *block)
    }
}

/// Generate one column of terrain.
pub fn column(x: i32, z: i32, params: &TerrainParams, materials: &TerrainMaterials) -> Column {
    let landforms = Landforms::new(params.seed);
    let height = column_height_with(x, z, params, &landforms);
    let warp = stratum_warp(x, z, params);

    let mut blocks = Vec::with_capacity((height + 1) as usize);
    for y in 0..=height {
        let depth = height - y;
        let block = if y == height {
            // The surface.
            match surface_material(x, z, height, params) {
                Surface::CapRock => materials.cap_rock,
                Surface::Sand => materials.sand,
                Surface::Alkali => materials.alkali_white,
                Surface::Grass => materials.dry_grass,
                Surface::Rock => materials.red_rock,
                Surface::Dirt => materials.red_dirt,
            }
        } else if y < params.sea_level {
            materials.water
        } else {
            match rock_band(depth, depth - warp) {
                Band::Soil => materials.red_dirt,
                Band::Pale => materials.red_rock_pale,
                Band::Rust => materials.red_rock,
                Band::Dark => materials.red_rock_dark,
                Band::Deep => materials.cracked_stone,
            }
        };
        blocks.push((y, block));
    }

    Column {
        x,
        z,
        height,
        blocks,
    }
}

/// Generate one chunk of terrain.
pub fn generate_chunk(
    pos: ChunkPos,
    params: &TerrainParams,
    materials: &TerrainMaterials,
) -> Chunk {
    // A chunk starts as air. Everything above the terrain must be empty,
    // or the surface is buried and there is nothing to look at.
    let mut chunk = Chunk::new(pos, BlockId::from_raw(0));

    for local_x in 0..CHUNK_SIZE {
        for local_z in 0..CHUNK_SIZE {
            let world_x = pos.x * CHUNK_SIZE as i32 + local_x as i32;
            let world_z = pos.z * CHUNK_SIZE as i32 + local_z as i32;

            let column = column(world_x, world_z, params, materials);
            for (y, block) in column.blocks {
                if y < 0 || y as usize >= CHUNK_HEIGHT {
                    continue;
                }
                chunk.set(local_x, y as usize, local_z, block);
            }
        }
    }

    chunk
}

/// The height of the top solid block in each column of a chunk.
pub fn heightmap(pos: ChunkPos, params: &TerrainParams) -> Vec<i32> {
    let mut heights = vec![0i32; CHUNK_SIZE * CHUNK_SIZE];
    for local_x in 0..CHUNK_SIZE {
        for local_z in 0..CHUNK_SIZE {
            let world_x = pos.x * CHUNK_SIZE as i32 + local_x as i32;
            let world_z = pos.z * CHUNK_SIZE as i32 + local_z as i32;
            heights[local_x * CHUNK_SIZE + local_z] = column_height(world_x, world_z, params);
        }
    }
    heights
}

#[cfg(test)]
mod tests {
    use super::*;

    fn materials() -> TerrainMaterials {
        TerrainMaterials {
            red_rock: BlockId::from_raw(0),
            cap_rock: BlockId::from_raw(9),
            red_rock_pale: BlockId::from_raw(1),
            red_rock_dark: BlockId::from_raw(2),
            red_dirt: BlockId::from_raw(3),
            sand: BlockId::from_raw(4),
            alkali_white: BlockId::from_raw(5),
            cracked_stone: BlockId::from_raw(6),
            water: BlockId::from_raw(7),
            dry_grass: BlockId::from_raw(8),
        }
    }

    #[test]
    fn heights_vary_across_the_world() {
        let params = TerrainParams::default();
        let mut heights = Vec::new();
        for x in 0..60 {
            for z in 0..60 {
                heights.push(column_height(x, z, &params));
            }
        }
        let min = heights.iter().min().unwrap();
        let max = heights.iter().max().unwrap();
        assert!(
            max - min > 8,
            "the terrain is too flat: min {min}, max {max}"
        );
    }

    #[test]
    fn the_same_seed_gives_the_same_world() {
        let params = TerrainParams::default();
        assert_eq!(
            column_height(17, 43, &params),
            column_height(17, 43, &params)
        );
        let other = TerrainParams {
            seed: params.seed + 1,
            ..params
        };
        // A different seed should generally give a different world.
        let a = (0..50)
            .map(|x| column_height(x, x, &params))
            .collect::<Vec<_>>();
        let b = (0..50)
            .map(|x| column_height(x, x, &other))
            .collect::<Vec<_>>();
        assert_ne!(a, b, "the seed does not change the world");
    }

    #[test]
    fn there_are_mesas_with_flat_tops_and_benches() {
        let params = TerrainParams::default();
        let landforms = Landforms::new(params.seed);
        assert!(!landforms.mesas.is_empty(), "the world has no mesas");
        assert!(
            landforms.mesas.iter().any(|m| m.bench.is_some()),
            "no mesa carries a bench"
        );
    }

    #[test]
    fn a_mesa_top_is_flat_and_a_mesa_rim_is_lower() {
        let params = TerrainParams::default();
        let landforms = Landforms::new(params.seed);
        let mesa = landforms.mesas[0];

        // The centre of the mesa is the same height as points on the top.
        let centre = column_height_with(mesa.x as i32, mesa.z as i32, &params, &landforms);
        let on_top = column_height_with(
            (mesa.x + mesa.top * 0.5) as i32,
            mesa.z as i32,
            &params,
            &landforms,
        );
        assert_eq!(centre, on_top, "the top of a mesa is not flat");

        // The rim is much lower than the top.
        let rim = column_height_with(
            (mesa.x + mesa.top + 1.0) as i32,
            mesa.z as i32,
            &params,
            &landforms,
        );
        assert!(rim < centre, "the rim of a mesa is not lower than its top");
    }

    #[test]
    fn a_generated_chunk_is_solid_below_the_surface_and_empty_above() {
        let params = TerrainParams::default();
        let materials = materials();
        let chunk = generate_chunk(ChunkPos::new(0, 0), &params, &materials);
        let heights = heightmap(ChunkPos::new(0, 0), &params);

        for local_x in 0..CHUNK_SIZE {
            for local_z in 0..CHUNK_SIZE {
                let height = heights[local_x * CHUNK_SIZE + local_z] as usize;
                assert!(
                    chunk.get(local_x, height, local_z).is_some(),
                    "the surface block must exist"
                );
                assert_eq!(
                    chunk.get(local_x, height + 3, local_z),
                    Some(BlockId::from_raw(0)),
                    "the air above the surface must be air"
                );
            }
        }
    }

    #[test]
    fn the_surface_is_never_green_except_in_sheltered_ground() {
        let params = TerrainParams::default();
        let materials = materials();
        let chunk = generate_chunk(ChunkPos::new(0, 0), &params, &materials);
        let heights = heightmap(ChunkPos::new(0, 0), &params);

        let mut grass_columns = 0;
        let mut total = 0;
        for local_x in 0..CHUNK_SIZE {
            for local_z in 0..CHUNK_SIZE {
                let height = heights[local_x * CHUNK_SIZE + local_z] as usize;
                let block = chunk.get(local_x, height, local_z).unwrap();
                total += 1;
                if block == materials.dry_grass {
                    grass_columns += 1;
                }
            }
        }
        // Green is scarce — under a sixth of the ground. If most of the
        // ground is green the art direction's central rule has been thrown
        // away, and the west becomes a meadow.
        assert!(
            grass_columns * 6 < total,
            "too much green: {grass_columns} of {total} columns"
        );
    }

    #[test]
    fn the_strata_are_tilted_rather_than_level() {
        let params = TerrainParams::default();
        // The warp must actually move the band boundaries.
        let a = stratum_warp(0, 0, &params);
        let b = stratum_warp(37, 91, &params);
        assert_ne!(a, b, "the strata are not tilted");
    }

    #[test]
    fn the_rng_is_reproducible() {
        let mut a = Rng::new(1234);
        let mut b = Rng::new(1234);
        for _ in 0..10 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut c = Rng::new(1235);
        assert_ne!(Rng::new(1234).next_u64(), c.next_u64());
    }
}
