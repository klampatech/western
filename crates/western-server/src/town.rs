//! The first town.
//!
//! This is the town that D31 asks for: **assembled by hand**, before
//! anything that varies it is written. The buildings are a list of
//! boxes, and the boxes are at **more than one scale** — a wall is
//! four blocks across, a window frame is a fifth of a block, a telegraph
//! wire is a sixteenth.
//!
//! Two things make that possible.
//!
//! First, a **blueprint** is boxes, not a voxel bitmap. A voxel bitmap
//! can only say "one block", and a town needs to say "one fifth of a
//! block". So a building is a list of [`Piece`]s, each with a size in
//! blocks, and the town is a list of buildings put in the world.
//!
//! Second, a chunk grows a **second channel**. The voxel payload is
//! untouched — it is still the world, and it is still generated — and
//! the boxes ride beside it. The mesher turns the boxes into extra
//! quads in the same mesh, so the renderer does not know or care.
//!
//! The town is hand-placed, and the ground it stands on is the ground
//! that is actually there: each building is set down on the surface
//! under its own middle, so the town sits on the country rather than
//! floating over it.

use std::collections::HashMap;

use western_core::atlas::AtlasManifest;
use western_core::{BlockId, DetailBox};
use western_world::chunk::{CHUNK_SIZE, ChunkPos};
use western_world::terrain::Rng;

use crate::world::World;

/// A piece of a building: a box, in the building's own frame.
///
/// The frame is the building's own middle, on the ground: x runs along
/// the front, z runs back from it, and y is up from the ground. A
/// piece is given by its middle and its size, but it is *authored* by
/// its two corners, because that is how a building is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    /// Where the middle of it is, in the building's own frame.
    pub at: [f32; 3],
    /// How big it is, in blocks.
    pub size: [f32; 3],
    /// The material it shows.
    pub material: &'static str,
    /// How far it is turned about the vertical, in degrees.
    ///
    /// Zero for nearly everything: the town is built square to the
    /// street. It is here because a turned piece is a piece the
    /// blueprint format can say, and the format should not grow a
    /// second time.
    pub yaw: f32,
    /// What the weather does to this piece, if it is one the weather
    /// gets at.
    ///
    /// `None` means the weather leaves it alone. A piece with a wear
    /// is stamped when the town is built: the same world gives the
    /// same weathering every time.
    pub wear: Option<Wear>,
}

/// What the weather does to a piece.
///
/// Rule 5 wants everything weathered, and no texture can give you a
/// missing plank or a patched roof. So the weathering is **geometry**:
/// a piece that is gone, or a piece with another material laid over
/// it.
#[derive(Clone, Copy, Debug)]
pub enum Wear {
    /// The piece is gone: it fell, or it was never there.
    Gone,
    /// The piece is still there, and this is laid over it.
    Patched(Patch),
}

/// A patch: a box laid over a piece, in the building's own frame.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    /// Where the middle of it is.
    pub at: [f32; 3],
    /// How big it is.
    pub size: [f32; 3],
    /// The material it shows.
    pub material: &'static str,
}

/// A piece, given by its two corners.
///
/// The corners are the low one and the high one, in the building's own
/// frame. This is how a building is drawn, so it is how a piece is
/// written.
fn between(low: [f32; 3], high: [f32; 3], material: &'static str) -> Piece {
    Piece {
        at: [
            (low[0] + high[0]) / 2.0,
            (low[1] + high[1]) / 2.0,
            (low[2] + high[2]) / 2.0,
        ],
        size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
        material,
        yaw: 0.0,
        wear: None,
    }
}

/// A patch, given by its two corners.
fn patch(low: [f32; 3], high: [f32; 3], material: &'static str) -> Patch {
    Patch {
        at: [
            (low[0] + high[0]) / 2.0,
            (low[1] + high[1]) / 2.0,
            (low[2] + high[2]) / 2.0,
        ],
        size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
        material,
    }
}

/// Mark a piece as one the weather gets at.
fn worn(piece: Piece, wear: Wear) -> Piece {
    Piece {
        wear: Some(wear),
        ..piece
    }
}

/// A building: a list of pieces, in the building's own frame.
#[derive(Clone, Copy, Debug)]
pub struct Building {
    /// What it is called.
    ///
    /// This is how the town says "the saloon" and how the handoff says
    /// what was built.
    pub name: &'static str,
    /// Its pieces.
    pub pieces: fn() -> Vec<Piece>,
}

/// A building put somewhere.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    /// Which building.
    pub building: &'static Building,
    /// Where its middle stands, in world coordinates. The y is filled
    /// in from the ground under it.
    pub at: [f32; 2],
    /// Which way its front faces, in degrees.
    ///
    /// The front is the front of the building's frame, which is its
    /// **negative z**. Ninety degrees turns it to face east.
    pub yaw: f32,
}

/// The saloon: a false front, a porch, and a sign.
fn saloon() -> Vec<Piece> {
    vec![
        // The deck it stands on.
        between([-3.5, 0.0, -3.6], [3.5, 0.25, 2.5], "weathered_plank"),
        // The walls: mud brick under the plaster.
        between([-3.5, 0.0, 2.3], [3.5, 4.0, 2.5], "adobe_plaster"),
        between([-3.5, 0.0, -2.5], [-3.3, 4.0, 2.5], "adobe_plaster"),
        between([3.3, 0.0, -2.5], [3.5, 4.0, 2.5], "adobe_plaster"),
        // The false front: board, standing proud of the wall.
        between([-3.6, 0.0, -2.7], [3.6, 4.2, -2.5], "bleached_board"),
        // The tin roof.
        between([-3.8, 4.0, -2.9], [3.8, 4.25, 2.7], "rusted_metal"),
        // The sign. It has been falling for a while.
        worn(
            between([-2.4, 2.9, -2.85], [2.4, 3.8, -2.72], "ochre_paint"),
            Wear::Gone,
        ),
        // The windows and the door, set into the false front.
        // A window, boarded over.
        worn(
            between([-2.6, 1.6, -2.78], [-1.3, 2.8, -2.72], "window_glass"),
            Wear::Patched(patch(
                [-2.5, 1.7, -2.81],
                [-1.4, 2.7, -2.75],
                "bleached_board",
            )),
        ),
        between([1.3, 1.6, -2.78], [2.6, 2.8, -2.72], "window_glass"),
        between([-0.6, 0.0, -2.79], [0.6, 2.2, -2.71], "charcoal_timber"),
        // The porch: a roof on two posts, and a step down to the street.
        // The roof is patched with a board.
        worn(
            between([-3.7, 2.9, -4.2], [3.7, 3.1, -2.6], "bleached_board"),
            Wear::Patched(patch(
                [-0.4, 3.1, -3.9],
                [1.6, 3.18, -2.9],
                "charcoal_timber",
            )),
        ),
        between([-3.5, 0.25, -4.1], [-3.28, 2.9, -3.88], "charcoal_timber"),
        between([3.28, 0.25, -4.1], [3.5, 2.9, -3.88], "charcoal_timber"),
        between([-1.2, 0.0, -4.4], [1.2, 0.2, -3.6], "cracked_stone"),
        // The chimney.
        between([1.8, 4.25, 1.4], [2.5, 6.0, 2.1], "adobe_brick"),
    ]
}

/// The stable: an open shed, with a hitching rail.
fn stable() -> Vec<Piece> {
    vec![
        between([-3.0, 0.0, -2.0], [3.0, 0.15, 2.0], "cracked_stone"),
        between([-3.0, 0.0, 1.8], [3.0, 3.0, 2.0], "weathered_plank"),
        between([-3.0, 0.0, -2.0], [-2.8, 3.0, 2.0], "weathered_plank"),
        between([2.8, 0.0, -2.0], [3.0, 3.0, 2.0], "weathered_plank"),
        // The roof is thatch, with a board over the worst of it.
        worn(
            between([-3.3, 3.0, -2.3], [3.3, 3.25, 2.3], "straw"),
            Wear::Patched(patch(
                [-0.6, 3.25, -1.4],
                [1.0, 3.32, 0.0],
                "weathered_plank",
            )),
        ),
        // Two posts and nothing else across the front.
        between([-2.9, 0.15, -1.95], [-2.68, 3.0, -1.73], "charcoal_timber"),
        between([2.68, 0.15, -1.95], [2.9, 3.0, -1.73], "charcoal_timber"),
        // The rail the horses are tied to, and a trough. The rail has
        // gone; the trough has not.
        worn(
            between([-3.0, 0.9, -2.8], [3.0, 1.05, -2.65], "charcoal_timber"),
            Wear::Gone,
        ),
        between([1.6, 0.15, -1.2], [2.6, 0.55, -0.4], "weathered_plank"),
    ]
}

/// The general store: two storeys, with a balcony.
fn general_store() -> Vec<Piece> {
    let mut pieces = vec![
        between([-4.0, 0.0, -3.0], [4.0, 7.0, -2.8], "adobe_plaster"),
        between([-4.0, 0.0, 2.8], [4.0, 7.0, 3.0], "adobe_plaster"),
        between([-4.0, 0.0, -3.0], [-3.8, 7.0, 3.0], "adobe_plaster"),
        between([3.8, 0.0, -3.0], [4.0, 7.0, 3.0], "adobe_plaster"),
        // The ground floor: a door and two windows.
        between([-0.8, 0.0, -3.05], [0.8, 2.4, -2.95], "charcoal_timber"),
        between([-3.0, 1.2, -3.05], [-1.4, 2.6, -2.95], "window_glass"),
        between([1.4, 1.2, -3.05], [3.0, 2.6, -2.95], "window_glass"),
        // The upper floor: three windows.
        between([-3.0, 4.2, -3.05], [-1.6, 5.4, -2.95], "window_glass"),
        between([-0.6, 4.2, -3.05], [0.6, 5.4, -2.95], "window_glass"),
        between([1.6, 4.2, -3.05], [3.0, 5.4, -2.95], "window_glass"),
        // The sign.
        worn(
            between([-2.6, 6.0, -3.12], [2.6, 6.9, -3.02], "ochre_paint"),
            Wear::Gone,
        ),
        // The balcony: a deck, a rail on balusters, and a roof.
        between([-4.1, 3.4, -4.2], [4.1, 3.6, -2.9], "weathered_plank"),
        between([-4.1, 4.4, -4.2], [4.1, 4.55, -4.05], "charcoal_timber"),
        between([-4.3, 5.8, -4.4], [4.3, 6.0, -2.8], "bleached_board"),
        // The roof and the chimney. The roof is patched.
        worn(
            between([-4.4, 7.0, -3.4], [4.4, 7.3, 3.4], "rusted_metal"),
            Wear::Patched(patch([-1.2, 7.3, 0.4], [1.0, 7.38, 2.0], "charcoal_timber")),
        ),
        between([-3.0, 7.3, 1.6], [-2.2, 9.0, 2.4], "adobe_brick"),
    ];
    // The balusters, at the spacing they would actually be at.
    for x in [-3.9, -1.4, 1.4, 3.9] {
        pieces.push(between(
            [x - 0.08, 3.6, -4.2],
            [x + 0.08, 4.4, -4.05],
            "charcoal_timber",
        ));
    }
    pieces
}

/// The sheriff's office: a barred window and a sign.
fn sheriff() -> Vec<Piece> {
    let mut pieces = vec![
        between([-3.0, 0.0, -2.5], [3.0, 4.5, -2.3], "adobe_plaster"),
        between([-3.0, 0.0, 2.3], [3.0, 4.5, 2.5], "adobe_plaster"),
        between([-3.0, 0.0, -2.5], [-2.8, 4.5, 2.5], "adobe_plaster"),
        between([2.8, 0.0, -2.5], [3.0, 4.5, 2.5], "adobe_plaster"),
        between([-0.7, 0.0, -2.55], [0.7, 2.3, -2.45], "charcoal_timber"),
        between([1.0, 1.4, -2.55], [2.4, 2.8, -2.45], "window_glass"),
        worn(
            between([-1.4, 3.0, -2.6], [1.4, 3.7, -2.5], "ochre_paint"),
            Wear::Gone,
        ),
        worn(
            between([-3.4, 4.5, -2.9], [3.4, 4.75, 2.9], "rusted_metal"),
            Wear::Patched(patch(
                [0.4, 4.75, -1.2],
                [1.8, 4.83, 0.2],
                "charcoal_timber",
            )),
        ),
    ];
    // The bars in the window.
    for x in [1.2, 1.7, 2.2] {
        pieces.push(between(
            [x - 0.04, 1.4, -2.58],
            [x + 0.04, 2.8, -2.53],
            "charcoal_timber",
        ));
    }
    pieces
}

/// The assay office: small, with crates stacked outside.
fn assay_office() -> Vec<Piece> {
    vec![
        between([-2.0, 0.0, -2.0], [2.0, 3.5, -1.8], "adobe_plaster"),
        between([-2.0, 0.0, 1.8], [2.0, 3.5, 2.0], "adobe_plaster"),
        between([-2.0, 0.0, -2.0], [-1.8, 3.5, 2.0], "adobe_plaster"),
        between([1.8, 0.0, -2.0], [2.0, 3.5, 2.0], "adobe_plaster"),
        between([-0.6, 0.0, -2.05], [0.6, 2.1, -1.95], "charcoal_timber"),
        between([-1.8, 1.2, -2.05], [-0.8, 2.2, -1.95], "window_glass"),
        between([-1.6, 2.8, -2.1], [1.6, 3.4, -2.0], "ochre_paint"),
        worn(
            between([-2.3, 3.5, -2.3], [2.3, 3.75, 2.3], "rusted_metal"),
            Wear::Patched(patch(
                [-0.8, 3.75, 0.2],
                [0.4, 3.82, 1.2],
                "charcoal_timber",
            )),
        ),
        // Crates, stacked by the door.
        between([2.2, 0.0, -1.6], [2.9, 0.7, -0.9], "weathered_plank"),
        worn(
            between([2.2, 0.7, -1.6], [2.9, 1.3, -0.9], "weathered_plank"),
            Wear::Gone,
        ),
        between([2.3, 0.0, -0.8], [3.0, 0.7, -0.1], "weathered_plank"),
    ]
}

/// The blacksmith: an open shed with a forge.
fn blacksmith() -> Vec<Piece> {
    vec![
        between([-2.5, 0.0, 1.8], [2.5, 3.2, 2.0], "adobe_brick"),
        between([-2.5, 0.0, -2.0], [-2.3, 3.2, 2.0], "adobe_brick"),
        between([2.3, 0.0, -2.0], [2.5, 3.2, 2.0], "adobe_brick"),
        worn(
            between([-2.8, 3.2, -2.3], [2.8, 3.45, 2.3], "rusted_metal"),
            Wear::Patched(patch(
                [-0.8, 3.45, -0.6],
                [0.6, 3.52, 0.6],
                "charcoal_timber",
            )),
        ),
        between([-2.4, 0.0, -1.95], [-2.18, 3.2, -1.73], "charcoal_timber"),
        between([2.18, 0.0, -1.95], [2.4, 3.2, -1.73], "charcoal_timber"),
        // The forge and its stack.
        between([-1.2, 0.0, 0.6], [0.2, 1.4, 1.8], "cracked_stone"),
        between([-1.0, 1.4, 0.9], [-0.2, 4.0, 1.7], "adobe_brick"),
        // The anvil, and a trough to cool things in.
        between([0.6, 0.85, -0.4], [1.2, 1.05, 0.0], "charcoal_timber"),
        worn(
            between([1.4, 0.0, -1.6], [2.2, 0.45, -0.9], "weathered_plank"),
            Wear::Gone,
        ),
    ]
}

/// The water tower: a tank on four legs, with a standpipe.
fn water_tower() -> Vec<Piece> {
    let mut pieces = vec![
        // The legs.
        between([-1.3, 0.0, -1.3], [-1.05, 6.0, -1.05], "charcoal_timber"),
        between([1.05, 0.0, -1.3], [1.3, 6.0, -1.05], "charcoal_timber"),
        between([-1.3, 0.0, 1.05], [-1.05, 6.0, 1.3], "charcoal_timber"),
        between([1.05, 0.0, 1.05], [1.3, 6.0, 1.3], "charcoal_timber"),
        // The braces, halfway up.
        between([-1.3, 2.9, -1.18], [1.3, 3.1, -0.98], "charcoal_timber"),
        between([-1.3, 2.9, 0.98], [1.3, 3.1, 1.18], "charcoal_timber"),
        between([-1.18, 2.9, -1.3], [-0.98, 3.1, 1.3], "charcoal_timber"),
        between([0.98, 2.9, -1.3], [1.18, 3.1, 1.3], "charcoal_timber"),
        // The tank, and its lid.
        between([-1.8, 6.0, -1.8], [1.8, 8.6, 1.8], "rusted_metal"),
        between([-1.9, 8.6, -1.9], [1.9, 8.85, 1.9], "rusted_metal"),
        // The standpipe, down to a trough.
        between([2.0, 0.6, -0.13], [2.26, 6.4, 0.13], "rusted_metal"),
        between([2.1, 0.0, -0.5], [3.1, 0.5, 0.5], "weathered_plank"),
    ];
    // The ladder up the side: two rails and some rungs.
    pieces.push(between(
        [-2.0, 0.0, -0.6],
        [-1.88, 6.6, -0.45],
        "charcoal_timber",
    ));
    pieces.push(between(
        [-2.0, 0.0, 0.45],
        [-1.88, 6.6, 0.6],
        "charcoal_timber",
    ));
    for y in [1.0, 2.2, 3.4, 4.6, 5.8] {
        pieces.push(between(
            [-1.98, y, -0.55],
            [-1.86, y + 0.1, 0.55],
            "charcoal_timber",
        ));
    }
    pieces
}

/// The well: a stone curb, a windlass, and a little roof.
fn well() -> Vec<Piece> {
    vec![
        between([-0.9, 0.0, -0.9], [0.9, 0.8, -0.7], "cracked_stone"),
        between([-0.9, 0.0, 0.7], [0.9, 0.8, 0.9], "cracked_stone"),
        between([-0.9, 0.0, -0.7], [-0.7, 0.8, 0.7], "cracked_stone"),
        between([0.7, 0.0, -0.7], [0.9, 0.8, 0.7], "cracked_stone"),
        between([-0.9, 0.95, -0.12], [0.9, 1.15, 0.12], "charcoal_timber"),
        between([-1.2, 2.0, -1.2], [1.2, 2.2, 1.2], "straw"),
        between([-1.0, 0.8, -0.15], [-0.85, 2.0, 0.0], "charcoal_timber"),
        between([0.85, 0.8, -0.15], [1.0, 2.0, 0.0], "charcoal_timber"),
    ]
}

/// The saloon.
pub const SALOON: Building = Building {
    name: "the saloon",
    pieces: saloon,
};
/// The stable.
pub const STABLE: Building = Building {
    name: "the stable",
    pieces: stable,
};
/// The general store.
pub const GENERAL_STORE: Building = Building {
    name: "the general store",
    pieces: general_store,
};
/// The sheriff's office.
pub const SHERIFF: Building = Building {
    name: "the sheriff's office",
    pieces: sheriff,
};
/// The assay office.
pub const ASSAY_OFFICE: Building = Building {
    name: "the assay office",
    pieces: assay_office,
};
/// The blacksmith.
pub const BLACKSMITH: Building = Building {
    name: "the blacksmith",
    pieces: blacksmith,
};
/// The water tower.
pub const WATER_TOWER: Building = Building {
    name: "the water tower",
    pieces: water_tower,
};
/// The well.
pub const WELL: Building = Building {
    name: "the well",
    pieces: well,
};

/// Where the town stands.
///
/// The street runs north to south down the middle of a flat bench
/// between two dry washes. The ground is flat across the whole town,
/// which is the only reason a hand-placed town works at all: the
/// buildings are set down by hand, and the ground under them has to
/// agree.
pub const TOWN_ORIGIN: [f32; 2] = [43.0, -12.0];

/// The town: the buildings, and where they stand.
///
/// The yaw of a placement is the direction its front faces. The front
/// is the front of the building's frame, which is its **negative z**,
/// so ninety degrees turns a building to face east.
pub fn placements() -> Vec<Placement> {
    vec![
        // The east side of the street, facing west **into the sun**.
        //
        // The sun is in the west, so a shopfront that faces west is lit
        // and a shopfront that faces east is in the shade. The main
        // street is on the east side for that reason: the general
        // store, the saloon and the stable are the ones with the signs
        // and the painted boards, and their faces are the ones you can
        // read.
        Placement {
            building: &GENERAL_STORE,
            at: [49.0, -21.0],
            yaw: -90.0,
        },
        Placement {
            building: &SALOON,
            at: [49.5, -13.0],
            yaw: -90.0,
        },
        Placement {
            building: &STABLE,
            at: [48.0, -6.0],
            yaw: -90.0,
        },
        // The west side, facing east, into the shade: the offices and
        // the forge, which do not need to be read.
        Placement {
            building: &BLACKSMITH,
            at: [36.0, -18.0],
            yaw: 90.0,
        },
        Placement {
            building: &ASSAY_OFFICE,
            at: [36.5, -11.0],
            yaw: 90.0,
        },
        Placement {
            building: &SHERIFF,
            at: [36.5, -5.0],
            yaw: 90.0,
        },
        // The water tower stands at the north end of the street, on the
        // west side, where it is the last thing on the skyline.
        Placement {
            building: &WATER_TOWER,
            at: [36.0, -24.5],
            yaw: 0.0,
        },
        // The well is at the south end, on the east kerb.
        Placement {
            building: &WELL,
            at: [46.5, -1.5],
            yaw: 0.0,
        },
    ]
}

/// The street: the dirt road, the telegraph line, the hitching posts.
///
/// These are the pieces of the town that are not buildings, so they are
/// written out rather than put in a building's frame.
fn furniture() -> Vec<Piece> {
    let mut pieces = vec![
        // The road itself: six wide, the length of the town, laid on
        // the ground so its surface stands a tenth of a block proud.
        between(
            [TOWN_ORIGIN[0] - 3.0, -0.2, -27.0],
            [TOWN_ORIGIN[0] + 3.0, 0.1, 1.0],
            "red_dirt",
        ),
    ];

    // The telegraph line: poles down the west kerb, with the wire
    // strung between them.
    //
    // The west kerb is where they go because the wire is a thin thing
    // and a thin thing reads best against the sky, and because the
    // line leads the eye north up the street.
    let pole_x = TOWN_ORIGIN[0] - 3.5;
    let poles = [-24.0, -16.0, -8.0, 0.0];
    for z in poles {
        pieces.push(between(
            [pole_x - 0.12, 0.0, z - 0.12],
            [pole_x + 0.12, 6.2, z + 0.12],
            "charcoal_timber",
        ));
        pieces.push(between(
            [pole_x - 0.9, 5.6, z - 0.08],
            [pole_x + 0.9, 5.75, z + 0.08],
            "charcoal_timber",
        ));
        // The insulators.
        pieces.push(between(
            [pole_x - 0.7, 5.75, z - 0.07],
            [pole_x - 0.55, 5.92, z + 0.07],
            "rusted_metal",
        ));
        pieces.push(between(
            [pole_x + 0.55, 5.75, z - 0.07],
            [pole_x + 0.7, 5.92, z + 0.07],
            "rusted_metal",
        ));
    }
    // The wires: a sixteenth of a block thick, strung pole to pole.
    for pair in poles.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        for offset in [-0.62, 0.62] {
            pieces.push(between(
                [pole_x + offset - 0.03, 5.52, from],
                [pole_x + offset + 0.03, 5.58, to],
                "rusted_metal",
            ));
        }
    }

    // The hitching posts: two posts and a rail, on the east kerb.
    for z in [-19.0, -11.0, -3.0] {
        for side in [1.0] {
            let x = TOWN_ORIGIN[0] + side * 3.4;
            for dx in [-0.7, 0.7] {
                pieces.push(between(
                    [x + dx - 0.09, 0.0, z - 0.09],
                    [x + dx + 0.09, 1.5, z + 0.09],
                    "charcoal_timber",
                ));
            }
            pieces.push(between(
                [x - 0.8, 1.25, z - 0.06],
                [x + 0.8, 1.4, z + 0.06],
                "charcoal_timber",
            ));
        }
    }

    pieces
}

/// The whole town, as boxes in the world.
///
/// The buildings are put down on the ground that is actually under
/// them: the y of each one comes from the surface at its own middle,
/// so the town sits on the country rather than floating over it.
pub fn build(world: &mut World, manifest: &AtlasManifest) -> Vec<DetailBox> {
    let id_of = |name: &str| -> BlockId {
        let index = manifest
            .materials
            .iter()
            .position(|m| m.name == name)
            .unwrap_or_else(|| panic!("the atlas has no material named {name}"));
        BlockId::from_raw((index + 1) as u16)
    };

    let mut boxes: Vec<DetailBox> = Vec::new();

    for placement in placements() {
        let (building, at, yaw) = (placement.building, placement.at, placement.yaw);
        let ground = world
            .surface_height(at[0].round() as i32, at[1].round() as i32)
            .unwrap_or(0.0);
        let (sin, cos) = yaw.to_radians().sin_cos();

        // The weather, for this building.
        //
        // It is stamped from the world's seed and the building's name,
        // so the same world gives the same weathering every time the
        // server starts — the town is not a different town each
        // morning.
        let mut rng = Rng::new(wear_seed(world.seed(), building.name));

        for piece in (building.pieces)() {
            // Does the weather get at this piece?
            let (keep, patch) = match piece.wear {
                None => (true, None),
                Some(Wear::Gone) => (rng.next_f32() >= WEAR_CHANCE, None),
                Some(Wear::Patched(patch)) => {
                    let worn = rng.next_f32() < WEAR_CHANCE;
                    (true, if worn { Some(patch) } else { None })
                }
            };
            if !keep {
                continue;
            }

            boxes.push(place(piece, at, ground, yaw, sin, cos, &id_of));

            if let Some(patch) = patch {
                boxes.push(place(
                    Piece {
                        at: patch.at,
                        size: patch.size,
                        material: patch.material,
                        yaw: 0.0,
                        wear: None,
                    },
                    at,
                    ground,
                    yaw,
                    sin,
                    cos,
                    &id_of,
                ));
            }
        }
    }

    // The street furniture is written in world coordinates already, so
    // it is only lifted onto the ground.
    let ground = world
        .surface_height(TOWN_ORIGIN[0].round() as i32, TOWN_ORIGIN[1].round() as i32)
        .unwrap_or(0.0);
    for piece in furniture() {
        boxes.push(DetailBox {
            centre: [piece.at[0], ground + piece.at[1], piece.at[2]],
            size: piece.size,
            yaw: piece.yaw,
            material: id_of(piece.material),
        });
    }

    boxes
}

/// How likely the weather is to get at a piece.
///
/// Half, so that a town has some buildings weathered and some not.
/// Every building draws from the same stream in the same order, so the
/// town is the same town every time.
const WEAR_CHANCE: f32 = 0.5;

/// The seed a building's wear is stamped with.
///
/// It is the world's seed and the building's name, so the same world
/// gives the same weathering every time.
fn wear_seed(world_seed: u32, name: &str) -> u32 {
    let mut hash: u32 = 2166136261;
    for byte in name.as_bytes() {
        hash ^= *byte as u32;
        hash = hash.wrapping_mul(16777619);
    }
    world_seed ^ hash
}

/// Put a piece into the world, in its building's place.
fn place(
    piece: Piece,
    at: [f32; 2],
    ground: f32,
    yaw: f32,
    sin: f32,
    cos: f32,
    id_of: &dyn Fn(&str) -> BlockId,
) -> DetailBox {
    // The piece's middle, turned into the building's place.
    let x = at[0] + piece.at[0] * cos - piece.at[2] * sin;
    let z = at[1] + piece.at[0] * sin + piece.at[2] * cos;
    DetailBox {
        centre: [x, ground + piece.at[1], z],
        size: piece.size,
        yaw: piece.yaw + yaw,
        material: id_of(piece.material),
    }
}

/// Put the town in the world.
///
/// The boxes are the chunk's second channel. A box goes in **every**
/// chunk it touches, not just the one its middle is in: a box the size
/// of a street crosses several chunks, and a box that belongs to one
/// chunk alone vanishes the moment that chunk goes out of range.
///
/// The copies are the same geometry in the same place, so the second
/// copy loses the depth test against the first and nothing is drawn
/// twice.
pub fn plant(world: &mut World, manifest: &AtlasManifest) {
    let boxes = build(world, manifest);
    let mut by_chunk: HashMap<ChunkPos, Vec<DetailBox>> = HashMap::new();
    for box_ in boxes {
        for pos in chunks_touched(&box_) {
            by_chunk.entry(pos).or_default().push(box_);
        }
    }
    for (pos, boxes) in by_chunk {
        world.set_boxes(pos, boxes);
    }
}

/// The chunks a box touches.
///
/// A turned box is bigger than its own size says, because a corner of
/// a turned box swings out past the middle, so the corners are the
/// thing to measure.
fn chunks_touched(box_: &DetailBox) -> Vec<ChunkPos> {
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for corner in box_.corners() {
        for axis in 0..3 {
            low[axis] = low[axis].min(corner[axis]);
            high[axis] = high[axis].max(corner[axis]);
        }
    }
    let x0 = (low[0].floor() as i32).div_euclid(CHUNK_SIZE as i32);
    let x1 = (high[0].floor() as i32).div_euclid(CHUNK_SIZE as i32);
    let z0 = (low[2].floor() as i32).div_euclid(CHUNK_SIZE as i32);
    let z1 = (high[2].floor() as i32).div_euclid(CHUNK_SIZE as i32);
    let mut out = Vec::new();
    for x in x0..=x1 {
        for z in z0..=z1 {
            out.push(ChunkPos::new(x, z));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake manifest with one material per name the town uses.
    fn manifest(names: &[&str]) -> AtlasManifest {
        AtlasManifest {
            atlas: "atlas.png".to_string(),
            tile_size: 32,
            grid: 16,
            variants: 4,
            materials: names
                .iter()
                .map(|name| western_core::atlas::MaterialEntry {
                    name: name.to_string(),
                    description: String::new(),
                    tiles: vec![0, 1, 2, 3],
                    transparent: false,
                    allows_green: false,
                })
                .collect(),
        }
    }

    #[test]
    fn every_material_the_town_uses_is_in_the_atlas() {
        let names = [
            "adobe_plaster",
            "adobe_brick",
            "weathered_plank",
            "bleached_board",
            "charcoal_timber",
            "ochre_paint",
            "rusted_metal",
            "straw",
            "cracked_stone",
            "window_glass",
            "red_dirt",
        ];
        let manifest = manifest(&names);
        assert_eq!(manifest.materials.len(), names.len());
        for placement in placements() {
            for piece in (placement.building.pieces)() {
                assert!(
                    names.contains(&piece.material),
                    "{} uses {}, which is not in the atlas",
                    placement.building.name,
                    piece.material
                );
            }
        }
        for piece in furniture() {
            assert!(
                names.contains(&piece.material),
                "the street furniture uses {}, which is not in the atlas",
                piece.material
            );
        }
    }

    #[test]
    fn the_wear_is_stamped_the_same_way_every_time() {
        // The same world and the same building give the same weather.
        let saloon = || {
            let mut rng = Rng::new(wear_seed(20_261_201, "the saloon"));
            (0..16).map(|_| rng.next_u64()).collect::<Vec<_>>()
        };
        assert_eq!(saloon(), saloon());

        // And a different building gets a different weather.
        let mut stable = Rng::new(wear_seed(20_261_201, "the stable"));
        let stable: Vec<u64> = (0..16).map(|_| stable.next_u64()).collect();
        assert_ne!(saloon(), stable);
    }

    #[test]
    fn a_box_that_crosses_a_chunk_boundary_is_in_both_chunks() {
        // A street is longer than a chunk, so the box for it crosses
        // one. If it belonged to one chunk alone it would vanish the
        // moment that chunk went out of range.
        let street = DetailBox {
            centre: [43.0, 22.95, -13.0],
            size: [6.0, 0.3, 28.0],
            yaw: 0.0,
            material: BlockId::from_raw(1),
        };
        let chunks = chunks_touched(&street);
        assert!(chunks.len() > 1, "the street is in one chunk: {chunks:?}");
        assert!(chunks.contains(&ChunkPos::new(2, -2)));
        assert!(chunks.contains(&ChunkPos::new(2, -1)));
    }

    #[test]
    fn the_town_is_boxes_at_more_than_one_scale() {
        let mut smallest = f32::MAX;
        let mut largest = 0.0f32;
        for placement in placements() {
            for piece in (placement.building.pieces)() {
                for size in piece.size {
                    smallest = smallest.min(size);
                    largest = largest.max(size);
                }
            }
        }
        assert!(smallest < 0.2, "the smallest piece is {smallest} blocks");
        assert!(largest > 3.0, "the largest piece is {largest} blocks");
    }
}
