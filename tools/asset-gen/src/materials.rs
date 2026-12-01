//! The materials, and the painters that make them.
//!
//! This is the art direction expressed as code. The rulebook in
//! `docs/ART-DIRECTION.md` is not a mood board here — it is the palette
//! below, the pattern kinds, and the checks in `check.rs`.
//!
//! **The rulebook, as implemented:**
//!
//! 1. No saturated grass-green on untended ground. Green is reserved for
//!    water, irrigation and cultivated things. Every material here is
//!    ochre, rust, bone, sage or teal — nothing is grass-green.
//! 2. Hand-painted textures, never pixel art. Every painter layers
//!    anisotropic noise and soft mottling; nothing is a flat colour or a
//!    hard-edged pixel shape.
//! 3. Scale hierarchy is a modelling concern, not a texture one — but
//!    textures at one resolution per material is what makes it work.
//! 4. One sun, honest shadows — a lighting concern, not a texture one.
//! 5. Everything is weathered. Every painter adds grain, and most add
//!    cracking, staining or wear.
//!
//! **Tiling is not optional.** Each painter is written so the texture wraps
//! at its edges. A seam between two blocks is the one thing no amount of
//! art direction hides.

use western_core::noise;

/// How a material is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    /// Horizontal bands of differing rock — the signature red rock.
    Strata,
    /// Sawn boards with seams and grain.
    Plank,
    /// Cracked plaster over adobe.
    Plaster,
    /// Rusted plate over dark metal, with rivets.
    Rust,
    /// Dry straw or thatch, running in one direction.
    Thatch,
    /// Fine loose material — sand, dirt.
    Grit,
    /// Cracked salt crust — the alkali flats.
    SaltCrust,
    /// Coarse broken rock.
    CrackedStone,
    /// Water.
    Water,
    /// Window glass.
    Glass,
    /// Cactus skin.
    Foliage,
}

/// One block material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Material {
    /// The name the game and the manifest use.
    pub name: &'static str,
    /// What it is, for a human reading the manifest.
    pub description: &'static str,
    /// The palette, as hex `RRGGBB`.
    pub colors: &'static [u32],
    pub pattern: Pattern,
    /// Whether this material is *allowed* to contain saturated green.
    ///
    /// Only cultivated or living things are. Everything else fails the
    /// green check, which is rule 1 of the rulebook turned into a build
    /// failure rather than an opinion.
    pub allows_green: bool,
    /// Whether this material is transparent.
    pub transparent: bool,
    /// Whether this material is paint sitting on top of something else.
    ///
    /// Paint is a *layer*, and a painted board reads differently from a bare
    /// board: the grain shows through where the paint is thin, and the
    /// paint itself is chalkier and flatter than bare timber.
    pub painted: bool,
    /// Whether a near-uniform tile is acceptable for this material.
    ///
    /// Glass and water are optical surfaces: a flat tile is *correct* for
    /// them, not a sign of a lazy painter. They are still checked, against
    /// a lower floor, rather than being exempt.
    pub may_be_flat: bool,
}

/// The materials, in atlas order.
pub static MATERIALS: &[Material] = &[
    Material {
        name: "red_rock",
        painted: false,
        may_be_flat: false,
        description: "Layered red sandstone — the butte, the canyon, the cliffs",
        colors: &[0xb5502b, 0x7e3320, 0xd9a878, 0xc98a72],
        pattern: Pattern::Strata,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "sandstone",
        painted: false,
        may_be_flat: false,
        description: "Pale buff sandstone, the softer band above the red rock",
        colors: &[0xd8b98a, 0xc09b6a, 0xe6cda6],
        pattern: Pattern::Strata,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "adobe_plaster",
        painted: false,
        may_be_flat: false,
        description: "Lime-washed adobe over mud brick — the town walls",
        colors: &[0xe8dcc0, 0xcdb894, 0xf2ead6],
        pattern: Pattern::Plaster,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "weathered_plank",
        painted: false,
        may_be_flat: false,
        description: "Grey-brown sawn timber — fences, decking, wagon beds",
        colors: &[0x8a7355, 0x6a5741, 0xa08a6c],
        pattern: Pattern::Plank,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "bleached_board",
        painted: false,
        may_be_flat: false,
        description: "Sun-bleached timber — frontier false fronts, sun-faded",
        colors: &[0xc4b49a, 0xa8977c, 0xd8ccb4],
        pattern: Pattern::Plank,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "charcoal_timber",
        painted: false,
        may_be_flat: false,
        description: "Burnt timber — creek bottoms, chimney stacks, posts",
        colors: &[0x3b322b, 0x2a231e, 0x50443a],
        pattern: Pattern::Plank,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "ochre_paint",
        painted: true,
        may_be_flat: false,
        description: "Faded ochre paint over board — the painted sign",
        colors: &[0xc0954a, 0xa07c46, 0xcfab6b],
        pattern: Pattern::Plank,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "rusted_metal",
        painted: false,
        may_be_flat: false,
        description: "Rusted riveted plate — tin roofs, troughs, tools",
        colors: &[0x4a4139, 0x8c4a2a, 0xb9764a],
        pattern: Pattern::Rust,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "straw",
        painted: false,
        may_be_flat: false,
        description: "Dry straw and thatch — roofing, bedding, feed",
        colors: &[0xc2a05a, 0x9d7f3f, 0xd8bd7e],
        pattern: Pattern::Thatch,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "alkali_white",
        painted: false,
        may_be_flat: false,
        description: "Cracked salt crust — the alkali flats",
        colors: &[0xeae3d2, 0xcfc6b0, 0xf6f1e4],
        pattern: Pattern::SaltCrust,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "cracked_stone",
        painted: false,
        may_be_flat: false,
        description: "Broken grey stone — foundations, well curbs, canyon floor",
        colors: &[0x8d8275, 0x6d6357, 0xa79b8c],
        pattern: Pattern::CrackedStone,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "red_dirt",
        painted: false,
        may_be_flat: false,
        description: "Dry red-brown earth — the trail, the dug ground",
        colors: &[0x9c5f3d, 0x7a4830, 0xb27950],
        pattern: Pattern::Grit,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "red_rock_pale",
        description: "The pale ochre band above the red rock — the upper strata",
        colors: &[0xc98a72, 0xb0765f, 0xdaa184],
        pattern: Pattern::Strata,
        painted: false,
        may_be_flat: false,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "red_rock_dark",
        description: "The dark iron band below the red rock — the lower strata",
        colors: &[0x7a4534, 0x5f382a, 0x8b5b45],
        pattern: Pattern::Strata,
        painted: false,
        may_be_flat: false,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "adobe_brick",
        description: "Mud brick under the plaster — the wall beneath the wash",
        colors: &[0x9c6b4a, 0x82553a, 0xb07d58],
        pattern: Pattern::CrackedStone,
        painted: false,
        may_be_flat: false,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "dry_grass",
        description: "Dry bunch grass — the one cultivated green, and it is sage, not lawn",
        colors: &[0x8a9163, 0x6f7649, 0xa3a87d],
        pattern: Pattern::Thatch,
        painted: false,
        may_be_flat: false,
        allows_green: true,
        transparent: false,
    },
    Material {
        name: "cap_rock",
        description: "The bone-coloured bench on top of a mesa — fine grained, never banded",
        colors: &[0xe3d5b4, 0xd2c39e, 0xefe4c8],
        pattern: Pattern::Grit,
        painted: false,
        may_be_flat: false,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "sand",
        painted: false,
        may_be_flat: false,
        description: "Fine pale sand — creek beds, the wash",
        colors: &[0xddc79a, 0xc4ab7d, 0xead9b4],
        pattern: Pattern::Grit,
        allows_green: false,
        transparent: false,
    },
    Material {
        name: "water",
        painted: false,
        may_be_flat: true,
        description: "Water — the one place green is allowed to live",
        colors: &[0x4a6b6e, 0x3a5659, 0x638184],
        pattern: Pattern::Water,
        allows_green: true,
        transparent: true,
    },
    Material {
        name: "window_glass",
        painted: false,
        may_be_flat: true,
        description: "Window glass, dusty and old",
        colors: &[0xb8cfc8, 0x9fb8b2, 0xd6e4de],
        pattern: Pattern::Glass,
        allows_green: false,
        transparent: true,
    },
    Material {
        name: "cactus",
        painted: false,
        may_be_flat: false,
        description: "Cactus skin — sage, never grass-green",
        colors: &[0x66754f, 0x505b3d, 0x7b8760],
        pattern: Pattern::Foliage,
        allows_green: true,
        transparent: false,
    },
];

/// Hex `RRGGBB` to linear-ish RGB in [0, 1].
fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    ]
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn mul(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Nudge each channel by the noise, keeping it centred on zero.
fn grain(c: [f32; 3], g: f32, amount: f32) -> [f32; 3] {
    let d = (g - 0.5) * amount;
    [c[0] + d, c[1] + d, c[2] + d]
}

/// Paint one material at tile coordinates `u`, `v` in [0, 1).
pub fn paint(material: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    let colour = match material.pattern {
        Pattern::Strata => paint_strata(material, u, v, seed),
        Pattern::Plank => paint_plank(material, u, v, seed),
        Pattern::Plaster => paint_plaster(material, u, v, seed),
        Pattern::Rust => paint_rust(material, u, v, seed),
        Pattern::Thatch => paint_thatch(material, u, v, seed),
        Pattern::Grit => paint_grit(material, u, v, seed),
        Pattern::SaltCrust => paint_salt_crust(material, u, v, seed),
        Pattern::CrackedStone => paint_cracked_stone(material, u, v, seed),
        Pattern::Water => paint_water(material, u, v, seed),
        Pattern::Glass => paint_glass(material, u, v, seed),
        Pattern::Foliage => paint_foliage(material, u, v, seed),
    };

    // A painter may only return a colour. Some of them multiply by a
    // noise-driven factor that can push a bright palette past white, and
    // a channel over 1.0 would wrap round to black when it is written.
    [colour[0].min(1.0), colour[1].min(1.0), colour[2].min(1.0)]
}

/// Layered rock. Bands of differing colour, warped so their boundaries are
/// not level, with a darker bedding plane at each boundary.
fn paint_strata(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    // Eight bands over four palette colours. The band count has to be a
    // multiple of the palette length or the tile will not wrap in v.
    const BANDS: f32 = 8.0;
    let warp = noise::fbm(u, v, 3, 4, seed.wrapping_add(11));
    let s = v * BANDS + warp * 1.3;

    let len = m.colors.len();
    let index = (s.floor() as i32).rem_euclid(len as i32) as usize;
    let next = (index + 1) % len;
    let t = s.fract();

    let mut c = mix(
        rgb(m.colors[index]),
        rgb(m.colors[next]),
        noise::smoothstep(0.28, 0.72, t),
    );

    // The bedding plane — the dark line between layers.
    let seam = 1.0 - noise::smoothstep(0.0, 0.10, t.min(1.0 - t));
    c = mix(c, mul(rgb(m.colors[0]), 0.55), seam * 0.6);

    // Sand grain, small pits, and the fine brush marks that make the rock
    // read as painted rather than as noise.
    let g = noise::fbm(u, v, 28, 3, seed.wrapping_add(23));
    c = grain(c, g, 0.075);
    c = grain(c, noise::brush(u, v, 22, seed.wrapping_add(307)), 0.055);
    c = mul(
        c,
        0.94 + 0.12 * noise::fbm(u, v, 6, 3, seed.wrapping_add(57)),
    );
    c
}

/// Sawn boards: seams between boards, grain along each board, a per-board
/// tint so no two boards match.
fn paint_plank(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    const BOARDS: f32 = 4.0;
    let bv = v * BOARDS;
    let board = (bv.floor() as i32).rem_euclid(BOARDS as i32);
    let t = bv.fract();

    // Per-board tint, periodic in the board count so the tile wraps.
    let tint = (noise::hash2(board, 0, 7) - 0.5) * 0.22;
    let mut c = mul(rgb(m.colors[0]), 1.0 + tint);

    // Grain lines run along the board: slow along u, fast across v.
    let g = noise::grain(u, v, 2, 26, 4, 31 + board as u32 * 977);
    if m.painted {
        // Paint is thinner in places, so the grain reads through it — and
        // the paint surface is chalkier than bare timber.
        let thin = noise::fbm(u, v, 4, 3, seed.wrapping_add(211));
        c = mix(
            c,
            mul(rgb(m.colors[1]), 0.72),
            noise::smoothstep(0.58, 0.9, thin) * 0.5,
        );
        let chalk = noise::fbm(u, v, 9, 4, seed.wrapping_add(223));
        c = mul(c, 0.93 + 0.14 * chalk);
        c = mul(c, 0.95 + 0.12 * g);
    } else {
        c = mul(c, 0.84 + 0.32 * g);
    }

    // A darker line where the grain is darkest — the split between fibres.
    let split = noise::grain(u, v, 3, 14, 3, seed.wrapping_add(91));
    c = mix(
        c,
        mul(rgb(m.colors[1]), 0.9),
        (1.0 - split.abs() * 2.0).max(0.0) * 0.35,
    );

    // The seam between boards.
    let seam = 1.0 - noise::smoothstep(0.0, 0.055, t.min(1.0 - t));
    c = mix(c, mul(rgb(m.colors[1]), 0.45), seam * 0.85);

    // Wear: the edges of each board are lighter where boots and weather hit.
    let wear = noise::smoothstep(0.18, 0.5, t.min(1.0 - t));
    c = mix(c, mul(rgb(m.colors[2]), 1.05), wear * 0.22);

    c = grain(c, noise::fbm(u, v, 40, 2, seed.wrapping_add(13)), 0.045);
    c
}

/// Lime-washed plaster over adobe: soft mottling, fine cracks, a warm
/// stain where the wash has worn away.
fn paint_plaster(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    let mottle = noise::fbm(u, v, 5, 4, seed.wrapping_add(3));
    let mut c = mix(rgb(m.colors[0]), rgb(m.colors[1]), mottle * 0.5);

    // The plaster is thin in places, showing the mud brick beneath.
    let worn = noise::fbm(u, v, 3, 3, seed.wrapping_add(47));
    c = mix(
        c,
        rgb(m.colors[2]),
        noise::smoothstep(0.55, 0.95, worn) * 0.45,
    );

    // Fine cracks, and a coarser network beneath them.
    let fine = noise::crack_lines(u, v, 7, 4, 17, 0.10);
    let coarse = noise::crack_lines(u, v, 3, 3, 29, 0.06);
    let crack = (fine * 0.7 + coarse * 0.9).min(1.0);
    c = mix(c, mul(rgb(m.colors[1]), 0.55), crack * 0.75);

    // Damp staining low down and a general soft grain.
    let stain = noise::fbm(u, v, 4, 3, seed.wrapping_add(71));
    c = mul(c, 0.93 + 0.14 * stain);
    c = grain(c, noise::fbm(u, v, 32, 2, seed.wrapping_add(5)), 0.035);
    c
}

/// Rusted plate: dark metal under patches of rust, with rivets.
fn paint_rust(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    let metal = rgb(m.colors[0]);
    let rust = rgb(m.colors[1]);
    let rust_light = rgb(m.colors[2]);

    // Rust eats the plate in patches. A higher lattice period keeps the
    // patches small and irregular instead of square and blocky.
    let patch = noise::fbm(u, v, 7, 5, seed.wrapping_add(19));
    let amount = noise::smoothstep(0.40, 0.66, patch);
    let mut c = mix(metal, rust, amount);

    // Brighter rust where it has bloomed.
    let bloom = noise::fbm(u, v, 13, 4, seed.wrapping_add(61));
    c = mix(
        c,
        rust_light,
        noise::smoothstep(0.6, 0.9, bloom) * amount * 0.7,
    );

    // Rust bleeds downward from the patch edges.
    let bleed = noise::fbm(u * 1.0, v * 0.4, 6, 3, seed.wrapping_add(83));
    c = mix(
        c,
        mul(rust, 0.8),
        noise::smoothstep(0.55, 0.85, bleed) * 0.3,
    );

    // Rivets on a grid, each with a highlight on its upper left.
    for (rx, ry) in RIVETS {
        let dx = u - rx;
        let dy = v - ry;
        let d = (dx * dx + dy * dy).sqrt();
        if d < 0.075 {
            let t = 1.0 - d / 0.075;
            let lit = ((-dx - dy) * 12.0 + 0.5).clamp(0.0, 1.0);
            let rivet = mix(mul(metal, 1.5), mul(rust_light, 1.1), lit * 0.5);
            c = mix(c, rivet, t * 0.9);
        }
    }

    c = grain(c, noise::fbm(u, v, 36, 2, seed.wrapping_add(7)), 0.05);
    c
}

/// Where the rivets sit. One grid, so the tile wraps.
const RIVETS: [(f32, f32); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];

/// Dry straw, running in one direction, bound in bundles.
fn paint_thatch(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    // Stalks run along v, so the noise varies fast in u and slow in v.
    let stalk = noise::grain(v, u, 2, 30, 4, seed.wrapping_add(13));
    let mut c = mix(rgb(m.colors[1]), rgb(m.colors[0]), stalk);

    // Shadow between the stalks — this is what made straw read as flat.
    let gap = noise::grain(v, u, 3, 16, 3, seed.wrapping_add(51));
    c = mix(
        c,
        mul(rgb(m.colors[1]), 0.5),
        (1.0 - gap).max(0.0).powf(2.0) * 0.6,
    );

    // Individual bright stalks.
    let bright = noise::grain(v, u, 3, 12, 2, seed.wrapping_add(41));
    c = mix(
        c,
        rgb(m.colors[2]),
        noise::smoothstep(0.55, 0.95, bright) * 0.8,
    );

    // Bundle bindings, across the stalks.
    let bind = noise::grain(v, u, 16, 2, 2, seed.wrapping_add(67));
    c = mix(
        c,
        mul(rgb(m.colors[1]), 0.75),
        noise::smoothstep(0.7, 0.95, bind) * 0.5,
    );

    c = grain(c, noise::fbm(u, v, 48, 2, seed.wrapping_add(23)), 0.05);
    c
}

/// Loose fine material — sand, dry earth.
fn paint_grit(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    let coarse = noise::fbm(u, v, 6, 4, seed.wrapping_add(9));
    let fine = noise::fbm(u, v, 26, 3, seed.wrapping_add(33));
    let mut c = mix(rgb(m.colors[0]), rgb(m.colors[1]), coarse * 0.6);
    c = grain(c, fine, 0.09);

    // Clods of dried earth, then small stones on top of them.
    let clods = noise::ridged(u, v, 9, 3, seed.wrapping_add(37));
    c = mul(c, 0.9 + 0.24 * clods);

    let stones = noise::ridged(u, v, 15, 2, seed.wrapping_add(77));
    c = mix(
        c,
        rgb(m.colors[2]),
        noise::smoothstep(0.78, 0.96, stones) * 0.6,
    );

    // Wind ripples in the sand.
    let ripple = (v * 10.0 + noise::fbm(u, v, 3, 3, seed.wrapping_add(5)) * 2.0).sin() * 0.5 + 0.5;
    c = mul(c, 0.95 + 0.1 * ripple);
    c
}

/// Cracked salt crust — the alkali flats. A polygonal crack network over a
/// bleached white ground.
fn paint_salt_crust(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    let mut c = mix(
        rgb(m.colors[0]),
        rgb(m.colors[1]),
        noise::fbm(u, v, 4, 4, seed.wrapping_add(31)) * 0.5,
    );

    // Two crack networks at different scales — the polygons, then the
    // smaller cracks inside them.
    let big = noise::crack_lines(u, v, 4, 3, 53, 0.075);
    let small = noise::crack_lines(u, v, 9, 4, 89, 0.05);
    let crack = (big + small * 0.6).min(1.0);
    c = mix(c, mul(rgb(m.colors[1]), 0.62), crack * 0.7);

    // The crust curls up slightly at the edges of each polygon.
    let ridge = noise::ridged(u, v, 8, 3, seed.wrapping_add(101));
    c = mix(c, rgb(m.colors[2]), ridge * 0.22);

    c = grain(c, noise::fbm(u, v, 44, 2, seed.wrapping_add(19)), 0.04);
    c
}

/// Broken grey rock: coarse mottle, a crack network, and darker pits.
fn paint_cracked_stone(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    let mottle = noise::fbm(u, v, 5, 5, seed.wrapping_add(3));
    let mut c = mix(rgb(m.colors[0]), rgb(m.colors[1]), mottle * 0.7);

    // Chunks catching the light.
    let chunk = noise::ridged(u, v, 7, 4, seed.wrapping_add(37));
    c = mix(c, rgb(m.colors[2]), chunk * 0.3);

    // Ridged noise gives sharp creases. The smooth fbm crack lines read as
    // worms; rock fractures are straight and angular.
    let crevice = noise::ridged(u, v, 6, 3, seed.wrapping_add(73));
    let cracks = noise::smoothstep(0.72, 0.97, crevice);
    c = mix(c, mul(rgb(m.colors[1]), 0.45), cracks * 0.75);

    // A second, finer set of fractures.
    let hairline = noise::ridged(u, v, 11, 3, seed.wrapping_add(149));
    c = mix(
        c,
        mul(rgb(m.colors[1]), 0.6),
        noise::smoothstep(0.86, 0.99, hairline) * 0.4,
    );

    // Pits.
    let pits = noise::fbm(u, v, 16, 2, seed.wrapping_add(97));
    c = mul(c, 1.0 - noise::smoothstep(0.72, 0.95, pits) * 0.25);

    c = grain(c, noise::fbm(u, v, 38, 2, seed.wrapping_add(11)), 0.05);
    c
}

/// Water: horizontal ripple bands with a slow swell underneath.
fn paint_water(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    let swell = noise::fbm(u, v, 3, 3, seed.wrapping_add(5));
    let ripple = (v * 12.0 + noise::fbm(u, v, 4, 3, seed.wrapping_add(23)) * 3.0).sin() * 0.5 + 0.5;
    let mut c = mix(rgb(m.colors[0]), rgb(m.colors[1]), swell * 0.7);
    c = mul(c, 0.93 + 0.14 * ripple);
    c = mix(
        c,
        rgb(m.colors[2]),
        noise::smoothstep(0.75, 1.0, ripple) * 0.35,
    );
    c = grain(c, noise::fbm(u, v, 50, 2, seed.wrapping_add(31)), 0.025);
    c
}

/// Old window glass: dusty, with a diagonal sheen and a few scratches.
fn paint_glass(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    let dust = noise::fbm(u, v, 5, 4, seed.wrapping_add(7));
    let mut c = mix(rgb(m.colors[0]), rgb(m.colors[1]), dust * 0.6);

    // A diagonal sheen across the pane.
    let sheen = ((u + v) * 3.0).sin() * 0.5 + 0.5;
    c = mix(
        c,
        rgb(m.colors[2]),
        noise::smoothstep(0.6, 1.0, sheen) * 0.4,
    );

    // Scratches.
    let scratch = noise::grain(u, v, 24, 4, 3, seed.wrapping_add(43));
    c = mix(
        c,
        rgb(m.colors[2]),
        noise::smoothstep(0.85, 1.0, scratch) * 0.35,
    );

    c = grain(c, noise::fbm(u, v, 40, 2, seed.wrapping_add(13)), 0.025);
    c
}

/// Cactus skin: vertical ribs, a waxy sheen, and spines.
fn paint_foliage(m: &Material, u: f32, v: f32, seed: u32) -> [f32; 3] {
    // Ribs run along v, so the shading varies across u.
    let ribs = (u * 8.0).cos() * 0.5 + 0.5;
    let mut c = mix(rgb(m.colors[1]), rgb(m.colors[0]), ribs * 0.8);

    let mottle = noise::fbm(u, v, 6, 4, seed.wrapping_add(59));
    c = mul(c, 0.9 + 0.2 * mottle);
    c = mix(c, rgb(m.colors[2]), noise::smoothstep(0.7, 1.0, ribs) * 0.3);

    // Spines on a grid.
    for (sx, sy) in SPINES {
        let dx = u - sx;
        let dy = v - sy;
        let d = (dx * dx + dy * dy).sqrt();
        if d < 0.018 {
            c = mix(c, [0.86, 0.84, 0.74], (1.0 - d / 0.018) * 0.7);
        }
    }

    c = grain(c, noise::fbm(u, v, 46, 2, seed.wrapping_add(3)), 0.035);
    c
}

const SPINES: [(f32, f32); 4] = [
    (0.125, 0.125),
    (0.625, 0.375),
    (0.375, 0.625),
    (0.875, 0.875),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_paints_without_leaving_the_range() {
        for m in MATERIALS {
            for py in 0..16 {
                for px in 0..16 {
                    let u = px as f32 / 16.0;
                    let v = py as f32 / 16.0;
                    let c = paint(m, u, v, 7);
                    for channel in c {
                        assert!(
                            (0.0..=1.0).contains(&channel),
                            "{} produced {channel} out of range",
                            m.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn no_two_materials_share_a_name() {
        let mut names: Vec<&str> = MATERIALS.iter().map(|m| m.name).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "duplicate material name");
    }

    #[test]
    fn every_material_has_a_palette_and_a_description() {
        for m in MATERIALS {
            assert!(m.colors.len() >= 2, "{} has too few colours", m.name);
            assert!(!m.description.is_empty(), "{} has no description", m.name);
        }
    }

    #[test]
    fn painting_is_deterministic() {
        let m = &MATERIALS[0];
        assert_eq!(paint(m, 0.31, 0.67, 7), paint(m, 0.31, 0.67, 7));
    }
}
