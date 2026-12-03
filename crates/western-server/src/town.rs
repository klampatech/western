//! The first town.
//!
//! This is the town that D31 asks for: **assembled by hand**, before
//! anything that varies it is written. The buildings are a list of
//! boxes, and the boxes are at **more than one scale** — a wall is
//! four blocks across, a window frame is a fifth of a block, a
//! telegraph wire is a sixteenth.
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
//!
//! # The second pass
//!
//! The first pass put up walls and a roof and called it a town. It was
//! right about the **street** and wrong about the **buildings**: a
//! western main street is not a row of boxes beside a strip of dirt,
//! it is a row of false fronts over a **boardwalk**, with a parapet
//! over each shopfront and a painted sign across it. So the second
//! pass, guided by the concept art in `concept-art/concepts/`:
//!
//! - **The street has boardwalks.** A plank walkway runs down both
//!   sides, raised off the dirt, on posts, with a rail and steps down
//!   to the street. This is the single biggest thing the first pass
//!   was missing, and it is what makes a street a street.
//! - **Every building has a parapet.** A false front is a flat wall
//!   carried above the roof line, and it is capped with a cornice.
//! - **Every shopfront has a sign band** across it, and a painted
//!   board is the one thing on a false front that is meant to be read.
//! - **Openings are framed.** A hole in a wall is a hole; a hole with
//!   a frame and a sill around it is a window.
//! - **The lamps are on posts**, because a street with no lamps is a
//!   street with no night.
//! - **The buildings are hollow**, so the saloon has a bar in it and
//!   you can see in through the glass.
//!
//! And two buildings that any western town is read by: a **church**
//! with a steeple, and a **windmill**.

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

/// A flat panel with holes in it.
///
/// The panel is given by its two corners in x and y, and its depth in
/// z. The holes are `[x0, y0, x1, y1]`, in the same plane.
///
/// This is how a facade with a door and windows in it is written: the
/// panel is split into the strips between the holes, and the strips
/// above and below each hole. The result is a wall with the openings
/// **actually open**, which is what a hole in a wall is.
fn panel_with_holes(
    low: [f32; 2],
    high: [f32; 2],
    z0: f32,
    z1: f32,
    material: &'static str,
    holes: &[[f32; 4]],
) -> Vec<Piece> {
    let mut pieces = Vec::new();

    // The x-edges of every hole, so the panel is cut into strips.
    let mut edges = vec![low[0], high[0]];
    for hole in holes {
        edges.push(hole[0]);
        edges.push(hole[2]);
    }
    edges.sort_by(|a, b| a.partial_cmp(b).unwrap());
    edges.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

    for pair in edges.windows(2) {
        let (x0, x1) = (pair[0], pair[1]);
        if x1 - x0 < 1e-4 {
            continue;
        }
        let middle = (x0 + x1) / 2.0;

        // The holes that cross this strip, low to high.
        let mut cuts: Vec<(f32, f32)> = holes
            .iter()
            .filter(|hole| hole[0] < middle && hole[2] > middle)
            .map(|hole| (hole[1], hole[3]))
            .collect();
        cuts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

        let mut y = low[1];
        for (hole_low, hole_high) in cuts {
            if hole_low > y {
                pieces.push(between([x0, y, z0], [x1, hole_low, z1], material));
            }
            y = y.max(hole_high);
        }
        if high[1] > y {
            pieces.push(between([x0, y, z0], [x1, high[1], z1], material));
        }
    }

    pieces
}

/// A window: the glass, and a frame around it.
///
/// The frame stands proud of the wall, so an opening reads as a window
/// and not as a hole. The glass is set back into the opening, so it
/// does not fight with the wall's own face for the same depth.
fn window(x0: f32, y0: f32, x1: f32, y1: f32, z0: f32, z1: f32, frame: &'static str) -> Vec<Piece> {
    vec![
        // The glass, set back into the opening.
        between([x0, y0, z0 + 0.03], [x1, y1, z1 - 0.03], "window_glass"),
        // The frame: two jambs, a head and a sill.
        between(
            [x0 - 0.14, y0 - 0.14, z0 - 0.08],
            [x0, y1 + 0.14, z0],
            frame,
        ),
        between(
            [x1, y0 - 0.14, z0 - 0.08],
            [x1 + 0.14, y1 + 0.14, z0],
            frame,
        ),
        between(
            [x0 - 0.14, y1, z0 - 0.08],
            [x1 + 0.14, y1 + 0.14, z0],
            frame,
        ),
        between(
            [x0 - 0.14, y0 - 0.14, z0 - 0.08],
            [x1 + 0.14, y0, z0],
            frame,
        ),
    ]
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

// --- the buildings ---

/// The general store: two storeys, a sign band, and a parapet.
fn general_store() -> Vec<Piece> {
    let mut pieces = vec![
        // The floor.
        between([-3.8, 0.0, -2.8], [3.8, 0.15, 2.8], "weathered_plank"),
        // The side walls and the back.
        between([-4.0, 0.0, -3.0], [-3.8, 6.8, 3.0], "adobe_plaster"),
        between([3.8, 0.0, -3.0], [4.0, 6.8, 3.0], "adobe_plaster"),
        between([-4.0, 0.0, 2.8], [4.0, 6.8, 3.0], "adobe_plaster"),
    ];

    // The false front: a plank facade with the openings cut out of it.
    let ground_windows = [[-3.2, 1.1, -1.7, 2.7], [1.7, 1.1, 3.2, 2.7]];
    let upper_windows = [
        [-3.1, 4.4, -1.9, 5.8],
        [-0.6, 4.4, 0.6, 5.8],
        [1.9, 4.4, 3.1, 5.8],
    ];
    let door = [-0.7, 0.3, 0.7, 2.7];
    let mut holes = vec![door];
    holes.extend_from_slice(&ground_windows);
    holes.extend_from_slice(&upper_windows);
    pieces.extend(panel_with_holes(
        [-4.0, 0.0],
        [4.0, 6.8],
        -3.0,
        -2.8,
        "bleached_board",
        &holes,
    ));

    // The frames around the openings.
    for hole in ground_windows.iter().chain(upper_windows.iter()) {
        pieces.extend(window(
            hole[0],
            hole[1],
            hole[2],
            hole[3],
            -3.0,
            -2.8,
            "charcoal_timber",
        ));
    }

    // The door itself: a plank door, set back in the opening.
    pieces.push(between(
        [-0.65, 0.3, -2.92],
        [0.65, 2.65, -2.84],
        "charcoal_timber",
    ));

    // The sign band across the shopfront, and the parapet above it.
    pieces.push(worn(
        between([-1.4, 3.65, -3.06], [1.4, 4.15, -3.0], "ochre_paint"),
        Wear::Gone,
    ));
    pieces.push(between(
        [-4.25, 6.8, -3.2],
        [4.25, 7.05, -2.7],
        "bleached_board",
    ));
    // The stepped crest on top of the parapet.
    pieces.push(between(
        [-3.4, 7.05, -3.1],
        [3.4, 7.25, -2.8],
        "bleached_board",
    ));
    pieces.push(between(
        [-2.2, 7.25, -3.0],
        [2.2, 7.42, -2.9],
        "bleached_board",
    ));

    // The roof behind the parapet, and the chimney.
    pieces.push(worn(
        between([-4.2, 6.8, -2.8], [4.2, 7.05, 3.2], "rusted_metal"),
        Wear::Patched(patch(
            [-1.2, 7.05, 0.4],
            [1.0, 7.13, 2.0],
            "charcoal_timber",
        )),
    ));
    pieces.push(between([-2.6, 7.05, 1.4], [-1.8, 8.6, 2.2], "adobe_brick"));

    pieces
}

/// The saloon: a false front, and a room with a bar in it.
///
/// The room is hollow, because a building that is a solid box has no
/// inside: the walls are panels, the floor is a floor, and the middle
/// is empty. The glass in the front is set back into the opening, so
/// you can see the bar through the window.
fn saloon() -> Vec<Piece> {
    let mut pieces = vec![
        // The floor and the walls.
        between([-3.8, 0.0, -2.8], [3.8, 0.15, 2.8], "weathered_plank"),
        between([-4.0, 0.0, -3.0], [-3.8, 5.2, 3.0], "adobe_plaster"),
        between([3.8, 0.0, -3.0], [4.0, 5.2, 3.0], "adobe_plaster"),
        between([-4.0, 0.0, 2.8], [4.0, 5.2, 3.0], "adobe_plaster"),
    ];

    // The false front, with a door and two windows cut out of it.
    let windows = [[-3.3, 1.4, -1.6, 3.0], [1.6, 1.4, 3.3, 3.0]];
    let door = [-0.7, 0.3, 0.7, 2.7];
    let mut holes = vec![door];
    holes.extend_from_slice(&windows);
    pieces.extend(panel_with_holes(
        [-4.0, 0.0],
        [4.0, 5.2],
        -3.0,
        -2.8,
        "bleached_board",
        &holes,
    ));
    for hole in windows.iter() {
        pieces.extend(window(
            hole[0],
            hole[1],
            hole[2],
            hole[3],
            -3.0,
            -2.8,
            "charcoal_timber",
        ));
    }

    // The sign band and the parapet.
    pieces.push(worn(
        between([-1.3, 3.6, -3.06], [1.3, 4.1, -3.0], "ochre_paint"),
        Wear::Gone,
    ));
    pieces.push(between(
        [-4.25, 4.9, -3.2],
        [4.25, 5.15, -2.7],
        "bleached_board",
    ));
    pieces.push(between(
        [-3.2, 5.15, -3.1],
        [3.2, 5.32, -2.8],
        "bleached_board",
    ));
    pieces.push(worn(
        between([-4.1, 5.2, -2.8], [4.1, 5.45, 3.1], "rusted_metal"),
        Wear::Patched(patch(
            [-0.4, 5.45, -1.4],
            [1.6, 5.53, -0.4],
            "charcoal_timber",
        )),
    ));
    pieces.push(between([2.0, 5.45, 1.4], [2.7, 7.2, 2.1], "adobe_brick"));

    // --- the inside ---
    //
    // The bar, down the right of the room, with its top and its brass
    // rail.
    pieces.push(between(
        [1.6, 0.15, -2.6],
        [2.6, 1.1, 0.6],
        "charcoal_timber",
    ));
    pieces.push(between(
        [1.5, 1.1, -2.7],
        [2.7, 1.22, 0.7],
        "bleached_board",
    ));
    pieces.push(between(
        [1.55, 0.35, -2.6],
        [1.65, 0.95, 0.6],
        "rusted_metal",
    ));
    // The back bar: shelves of bottles against the back wall.
    pieces.push(between(
        [-2.6, 1.3, 2.2],
        [2.6, 1.42, 2.7],
        "weathered_plank",
    ));
    pieces.push(between(
        [-2.6, 2.3, 2.2],
        [2.6, 2.42, 2.7],
        "weathered_plank",
    ));
    for (i, x) in [-2.2f32, -1.5, -0.8, -0.1, 0.6, 1.3, 2.0]
        .iter()
        .enumerate()
    {
        let shelf = 1.42 + (i % 2) as f32 * 0.9;
        pieces.push(between(
            [*x, shelf, 2.3],
            [*x + 0.22, shelf + 0.34, 2.6],
            "ochre_paint",
        ));
    }
    // Two tables and their stools.
    for (x, z) in [(-2.2, -1.4), (-2.0, 0.6)] {
        pieces.push(between(
            [x, 0.9, z],
            [x + 1.2, 1.02, z + 1.2],
            "bleached_board",
        ));
        pieces.push(between(
            [x + 0.5, 0.15, z + 0.5],
            [x + 0.7, 0.9, z + 0.7],
            "charcoal_timber",
        ));
        for (dx, dz) in [(-0.5, 0.5), (1.3, 0.5), (0.5, -0.5), (0.5, 1.3)] {
            pieces.push(between(
                [x + dx, 0.15, z + dz],
                [x + dx + 0.3, 0.5, z + dz + 0.3],
                "weathered_plank",
            ));
        }
    }
    // The stove, and its pipe elbowing up to the roof.
    pieces.push(between([3.0, 0.15, 1.4], [3.6, 1.3, 2.0], "rusted_metal"));
    pieces.push(between([3.2, 1.3, 1.6], [3.4, 4.6, 1.8], "rusted_metal"));
    // The lamp on its cord.
    pieces.push(between(
        [-0.08, 3.6, -0.08],
        [0.08, 4.4, 0.08],
        "charcoal_timber",
    ));
    pieces.push(between(
        [-0.22, 3.35, -0.22],
        [0.22, 3.6, 0.22],
        "ochre_paint",
    ));

    pieces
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

/// The sheriff's office: a barred window and a sign.
fn sheriff() -> Vec<Piece> {
    let mut pieces = vec![
        between([-2.5, 0.0, -2.0], [2.5, 0.15, 2.0], "cracked_stone"),
        between([-2.5, 0.0, -2.0], [-2.3, 3.4, 2.0], "adobe_plaster"),
        between([2.3, 0.0, -2.0], [2.5, 3.4, 2.0], "adobe_plaster"),
        between([-2.5, 0.0, 1.8], [2.5, 3.4, 2.0], "adobe_plaster"),
    ];
    // The facade, with a door and a window in it.
    let door = [-0.6, 0.3, 0.6, 2.4];
    let window_hole = [0.9, 1.2, 2.1, 2.5];
    pieces.extend(panel_with_holes(
        [-2.5, 0.0],
        [2.5, 3.4],
        -2.0,
        -1.8,
        "bleached_board",
        &[door, window_hole],
    ));
    pieces.extend(window(
        window_hole[0],
        window_hole[1],
        window_hole[2],
        window_hole[3],
        -2.0,
        -1.8,
        "charcoal_timber",
    ));
    // The bars: this is a jail, and a jail has bars.
    for x in [1.0, 1.3, 1.6, 1.9] {
        pieces.push(between(
            [x, 1.2, -2.02],
            [x + 0.06, 2.5, -1.94],
            "rusted_metal",
        ));
    }
    pieces.push(between(
        [-0.55, 0.3, -1.92],
        [0.55, 2.35, -1.84],
        "charcoal_timber",
    ));
    pieces.push(worn(
        between([-0.9, 2.7, -2.06], [0.9, 3.2, -2.0], "ochre_paint"),
        Wear::Gone,
    ));
    pieces.push(between(
        [-2.75, 3.4, -2.2],
        [2.75, 3.65, -1.7],
        "bleached_board",
    ));
    pieces.push(worn(
        between([-2.6, 3.4, -1.8], [2.6, 3.65, 2.1], "rusted_metal"),
        Wear::Patched(patch(
            [-0.8, 3.65, 0.2],
            [0.6, 3.73, 1.2],
            "charcoal_timber",
        )),
    ));
    pieces
}

/// The assay office: a sign and a counter window.
fn assay_office() -> Vec<Piece> {
    let mut pieces = vec![
        between([-2.5, 0.0, -2.0], [2.5, 0.15, 2.0], "cracked_stone"),
        between([-2.5, 0.0, -2.0], [-2.3, 3.6, 2.0], "adobe_plaster"),
        between([2.3, 0.0, -2.0], [2.5, 3.6, 2.0], "adobe_plaster"),
        between([-2.5, 0.0, 1.8], [2.5, 3.6, 2.0], "adobe_plaster"),
    ];
    let door = [-1.7, 0.3, -0.6, 2.4];
    let window_hole = [0.4, 1.1, 2.0, 2.5];
    pieces.extend(panel_with_holes(
        [-2.5, 0.0],
        [2.5, 3.6],
        -2.0,
        -1.8,
        "bleached_board",
        &[door, window_hole],
    ));
    pieces.extend(window(
        window_hole[0],
        window_hole[1],
        window_hole[2],
        window_hole[3],
        -2.0,
        -1.8,
        "charcoal_timber",
    ));
    // The counter in the window.
    pieces.push(between(
        [0.4, 0.9, -2.05],
        [2.0, 1.05, -1.75],
        "bleached_board",
    ));
    pieces.push(between(
        [-1.65, 0.3, -1.92],
        [-0.65, 2.35, -1.84],
        "charcoal_timber",
    ));
    pieces.push(worn(
        between([-1.0, 2.85, -2.06], [1.0, 3.35, -2.0], "ochre_paint"),
        Wear::Gone,
    ));
    pieces.push(between(
        [-2.75, 3.6, -2.2],
        [2.75, 3.85, -1.7],
        "bleached_board",
    ));
    pieces.push(worn(
        between([-2.6, 3.6, -1.8], [2.6, 3.85, 2.1], "rusted_metal"),
        Wear::Patched(patch(
            [-1.0, 3.85, 0.6],
            [0.4, 3.93, 1.6],
            "charcoal_timber",
        )),
    ));
    pieces
}

/// The blacksmith: an open forge bay and a chimney.
fn blacksmith() -> Vec<Piece> {
    let mut pieces = vec![
        between([-3.0, 0.0, -2.5], [3.0, 0.15, 2.5], "cracked_stone"),
        between([-3.0, 0.0, -2.5], [-2.8, 3.8, 2.5], "adobe_plaster"),
        between([2.8, 0.0, -2.5], [3.0, 3.8, 2.5], "adobe_plaster"),
        between([-3.0, 0.0, 2.3], [3.0, 3.8, 2.5], "adobe_plaster"),
    ];
    // The front is open: the forge bay has no wall across it.
    let door = [-2.2, 0.3, 0.4, 3.0];
    pieces.extend(panel_with_holes(
        [-3.0, 0.0],
        [3.0, 3.8],
        -2.5,
        -2.3,
        "bleached_board",
        &[door],
    ));
    // The forge, and the chimney over it.
    pieces.push(between(
        [-2.0, 0.15, -1.9],
        [-1.0, 1.0, -0.9],
        "adobe_brick",
    ));
    pieces.push(between(
        [-2.1, 1.0, -2.0],
        [-0.9, 1.15, -0.8],
        "rusted_metal",
    ));
    pieces.push(between(
        [-1.7, 1.15, -1.6],
        [-1.3, 5.2, -1.2],
        "adobe_brick",
    ));
    // The anvil on its stump.
    pieces.push(between(
        [0.8, 0.15, -1.6],
        [1.2, 0.8, -1.2],
        "charcoal_timber",
    ));
    pieces.push(between([0.7, 0.8, -1.7], [1.4, 1.05, -1.1], "rusted_metal"));
    // The horseshoes on the wall.
    for z in [-0.4, 0.0, 0.4] {
        pieces.push(between([1.5, 2.0, z], [1.6, 2.4, z + 0.2], "rusted_metal"));
    }
    // The sign: a horseshoe on a board.
    pieces.push(worn(
        between([1.1, 2.9, -2.62], [2.2, 3.5, -2.5], "ochre_paint"),
        Wear::Gone,
    ));
    pieces.push(between(
        [-3.25, 3.8, -2.7],
        [3.25, 4.05, -2.2],
        "bleached_board",
    ));
    pieces.push(worn(
        between([-3.1, 3.8, -2.3], [3.1, 4.05, 2.7], "rusted_metal"),
        Wear::Patched(patch(
            [0.4, 4.05, -0.4],
            [1.8, 4.13, 0.6],
            "charcoal_timber",
        )),
    ));
    pieces
}

/// The church: a gable, a steeple, and a cross.
///
/// A roof that slopes is made of steps, because a box can only be
/// turned about the vertical — so the gable is stepped, which is also
/// how the country itself is stepped.
fn church() -> Vec<Piece> {
    let mut pieces = vec![
        // The walls.
        between([-3.0, 0.0, -4.0], [-2.8, 4.6, 4.0], "adobe_plaster"),
        between([2.8, 0.0, -4.0], [3.0, 4.6, 4.0], "adobe_plaster"),
        between([-3.0, 0.0, 3.8], [3.0, 4.6, 4.0], "adobe_plaster"),
        // The floor.
        between([-2.8, 0.0, -3.8], [2.8, 0.15, 3.8], "weathered_plank"),
    ];
    // The front, with a door and two tall windows.
    let door = [-0.7, 0.3, 0.7, 2.7];
    let windows = [[-2.2, 1.6, -1.2, 3.4], [1.2, 1.6, 2.2, 3.4]];
    let mut holes = vec![door];
    holes.extend_from_slice(&windows);
    pieces.extend(panel_with_holes(
        [-3.0, 0.0],
        [3.0, 4.6],
        -4.0,
        -3.8,
        "bleached_board",
        &holes,
    ));
    for hole in windows.iter() {
        pieces.extend(window(
            hole[0],
            hole[1],
            hole[2],
            hole[3],
            -4.0,
            -3.8,
            "charcoal_timber",
        ));
    }
    // The gable, stepped: four steps, each narrower and a little
    // higher than the last.
    //
    // The last step used to be a zero-width box, which drew nothing,
    // so the gable ended in a flat ridge and the steeple stood on it
    // like a flag on a post. The top step is now exactly as wide as
    // the steeple, and the steeple stands on it.
    const GABLE: [(f32, f32); 4] = [(3.0, 4.6), (2.37, 5.05), (1.74, 5.5), (1.1, 5.95)];
    for (half, base) in GABLE {
        pieces.push(between(
            [-half, base, -4.0],
            [half, base + 0.45, 4.0],
            "bleached_board",
        ));
    }
    // The steeple, and the cross on top of it.
    pieces.push(between(
        [-1.1, 6.4, -4.6],
        [1.1, 8.0, -3.0],
        "bleached_board",
    ));
    pieces.push(between(
        [-1.3, 8.0, -4.7],
        [1.3, 8.3, -2.9],
        "bleached_board",
    ));
    pieces.push(between(
        [-0.7, 8.3, -4.3],
        [0.7, 9.4, -3.3],
        "bleached_board",
    ));
    pieces.push(between(
        [-0.1, 9.4, -3.9],
        [0.1, 10.5, -3.7],
        "charcoal_timber",
    ));
    pieces.push(between(
        [-0.5, 10.1, -3.9],
        [0.5, 10.2, -3.7],
        "charcoal_timber",
    ));
    // A bell in the belfry.
    pieces.push(between(
        [-0.45, 7.2, -4.35],
        [0.45, 7.9, -3.55],
        "rusted_metal",
    ));
    pieces
}

/// The windmill: a braced tower and a wheel.
///
/// The wheel is on the **east** face of the frame, which is the face
/// the street is on, and it is a wheel of sixteen radial sails with a
/// rim round their tips. The old one had its wheel in the plane of
/// the street, where every player who walked down it saw the wheel
/// edge-on — a wheel you see edge-on is a wheel that is not there.
fn windmill() -> Vec<Piece> {
    let mut pieces = vec![
        // The four legs, leaning in as they rise.
        between([-1.6, 0.0, -1.6], [-1.2, 9.0, -1.2], "charcoal_timber"),
        between([1.2, 0.0, -1.6], [1.6, 9.0, -1.2], "charcoal_timber"),
        between([-1.6, 0.0, 1.2], [-1.2, 9.0, 1.6], "charcoal_timber"),
        between([1.2, 0.0, 1.2], [1.6, 9.0, 1.6], "charcoal_timber"),
    ];
    // The bracing: a band of crossed boards every two blocks.
    for y in [1.9, 3.9, 5.9, 7.9] {
        let t = (9.0 - y) / 9.0;
        let half = 1.6 - 0.4 * t;
        pieces.push(between(
            [-half, y, -half],
            [-half + 0.18, y + 0.18, half],
            "weathered_plank",
        ));
        pieces.push(between(
            [half - 0.18, y, -half],
            [half, y + 0.18, half],
            "weathered_plank",
        ));
        pieces.push(between(
            [-half, y, -half],
            [half, y + 0.18, -half + 0.18],
            "weathered_plank",
        ));
        pieces.push(between(
            [-half, y, half - 0.18],
            [half, y + 0.18, half],
            "weathered_plank",
        ));
    }
    // The wheel, on the **south** face of the frame.
    //
    // Its plane is north-south, so a player standing anywhere on the
    // street to the south of it sees the wheel face-on — and, because
    // the sun is in the west and a little to the south, a
    // south-facing wheel is **lit**. A wheel facing away from the sun
    // is a wheel that is always a dark shape.
    //
    // A box can only be turned about the vertical, so a blade cannot
    // be rotated into place: it is a short **staircase** of boards
    // stepping out along the radius. At any distance a player will
    // see it from, that reads as a blade.
    const SPOKES: usize = 16;
    const RADIUS: f32 = 2.4;
    let hub = [0.0, 9.7, 1.6];
    // The hub itself, and the shaft that carries it.
    pieces.push(between(
        [hub[0] - 0.35, hub[1] - 0.35, hub[2] - 0.35],
        [hub[0] + 0.35, hub[1] + 0.35, hub[2] + 0.35],
        "charcoal_timber",
    ));
    pieces.push(between(
        [-0.18, hub[1] - 0.18, -1.0],
        [0.18, hub[1] + 0.18, hub[2] - 0.2],
        "charcoal_timber",
    ));
    // The blades: sixteen sails, each a board running out from the
    // hub, and the rim that joins their tips.
    for spoke in 0..SPOKES {
        let angle = spoke as f32 * std::f32::consts::TAU / SPOKES as f32;
        pieces.extend(blade(&hub, angle, 0.5, RADIUS, 0.3, "straw"));
    }
    for block in 0..16 {
        let angle = block as f32 * std::f32::consts::TAU / 16.0;
        let (sin, cos) = angle.sin_cos();
        let (x, y) = (cos * RADIUS, sin * RADIUS);
        pieces.push(between(
            [hub[0] + x - 0.24, hub[1] + y - 0.24, hub[2] - 0.07],
            [hub[0] + x + 0.24, hub[1] + y + 0.24, hub[2] + 0.07],
            "charcoal_timber",
        ));
    }
    // The tail vane, behind the wheel: the thing that turns the mill
    // into the west wind.
    pieces.push(between(
        [-0.16, hub[1] - 0.2, hub[2] + 0.2],
        [0.16, hub[1] + 1.6, hub[2] + 2.3],
        "charcoal_timber",
    ));
    pieces.push(between(
        [-0.9, hub[1] + 0.3, hub[2] + 2.1],
        [0.9, hub[1] + 1.9, hub[2] + 2.3],
        "weathered_plank",
    ));
    // The gallery: a platform at the top of the frame, and its rail.
    pieces.push(between(
        [-1.3, 9.0, -1.3],
        [1.3, 9.2, 1.3],
        "weathered_plank",
    ));
    for (x, z) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
        pieces.push(between(
            [x - 0.1, 9.2, z - 0.1],
            [x + 0.1, 10.1, z + 0.1],
            "charcoal_timber",
        ));
    }
    pieces.push(between(
        [-1.3, 10.0, -1.3],
        [1.3, 10.15, -1.15],
        "weathered_plank",
    ));
    pieces.push(between(
        [-1.3, 10.0, 1.15],
        [1.3, 10.15, 1.3],
        "weathered_plank",
    ));
    // The ladder up the leg.
    for y in (0..20).map(|i| i as f32 * 0.5) {
        pieces.push(between(
            [-0.4, y, -1.5],
            [0.4, y + 0.08, -1.34],
            "weathered_plank",
        ));
    }
    pieces
}

/// One blade of the windmill's wheel.
///
/// The wheel's plane is north-south, and a box can only be turned
/// about the vertical, so a blade cannot be rotated into place: it is
/// a short **staircase** of boards stepping out along the radius.
fn blade(
    hub: &[f32; 3],
    angle: f32,
    from: f32,
    to: f32,
    width: f32,
    material: &'static str,
) -> Vec<Piece> {
    let (sin, cos) = angle.sin_cos();
    let steps = 5;
    let mut out = Vec::new();
    for step in 0..steps {
        let r0 = from + (to - from) * step as f32 / steps as f32;
        let r1 = from + (to - from) * (step + 1) as f32 / steps as f32;
        let mid = (r0 + r1) / 2.0;
        let (x, y) = (cos * mid, sin * mid);
        // Each step is the board that covers the blade at this
        // radius: it runs along whichever way the blade leans, and is
        // as wide as the blade across.
        let half_len = (r1 - r0) / 2.0 + 0.03;
        let (x0, x1, y0, y1) = if cos.abs() > sin.abs() {
            (x - half_len, x + half_len, y - width / 2.0, y + width / 2.0)
        } else {
            (x - width / 2.0, x + width / 2.0, y - half_len, y + half_len)
        };
        out.push(between(
            [hub[0] + x0, hub[1] + y0, hub[2] - 0.05],
            [hub[0] + x1, hub[1] + y1, hub[2] + 0.05],
            material,
        ));
    }
    out
}

/// The water tower: a braced frame and a tank.
///
/// It is the last thing on the skyline, so it is tall and it is open
/// — a frame with a tank on it, not a tower with a tank on it.
fn water_tower() -> Vec<Piece> {
    let mut pieces = vec![
        // The four legs.
        between([-1.4, 0.0, -1.4], [-1.1, 7.0, -1.1], "charcoal_timber"),
        between([1.1, 0.0, -1.4], [1.4, 7.0, -1.1], "charcoal_timber"),
        between([-1.4, 0.0, 1.1], [-1.1, 7.0, 1.4], "charcoal_timber"),
        between([1.1, 0.0, 1.1], [1.4, 7.0, 1.4], "charcoal_timber"),
    ];
    // The bracing: crossed boards, twice around.
    for y in [1.6, 3.4, 5.2] {
        let t = y / 7.0;
        let half = 1.4 - 0.3 * t;
        pieces.push(between(
            [-half, y, -half],
            [-half + 0.16, y + 0.16, half],
            "weathered_plank",
        ));
        pieces.push(between(
            [half - 0.16, y, -half],
            [half, y + 0.16, half],
            "weathered_plank",
        ));
        pieces.push(between(
            [-half, y, -half],
            [half, y + 0.16, -half + 0.16],
            "weathered_plank",
        ));
        pieces.push(between(
            [-half, y, half - 0.16],
            [half, y + 0.16, half],
            "weathered_plank",
        ));
    }
    // The tank.
    pieces.push(between(
        [-1.2, 7.0, -1.2],
        [1.2, 9.2, 1.2],
        "weathered_plank",
    ));
    // The bands round the tank.
    pieces.push(between([-1.3, 7.4, -1.3], [1.3, 7.6, 1.3], "rusted_metal"));
    pieces.push(between([-1.3, 8.6, -1.3], [1.3, 8.8, 1.3], "rusted_metal"));
    // The roof of the tank, stepped.
    pieces.push(between([-1.4, 9.2, -1.4], [1.4, 9.45, 1.4], "rusted_metal"));
    pieces.push(between(
        [-0.9, 9.45, -0.9],
        [0.9, 9.65, 0.9],
        "rusted_metal",
    ));
    pieces.push(between([-0.4, 9.65, -0.4], [0.4, 9.8, 0.4], "rusted_metal"));
    // The finial, and the spout that carried the water down.
    pieces.push(between(
        [-0.08, 9.8, -0.08],
        [0.08, 10.6, 0.08],
        "charcoal_timber",
    ));
    pieces.push(between(
        [-0.5, 10.4, -0.09],
        [0.5, 10.5, 0.09],
        "charcoal_timber",
    ));
    pieces.push(between(
        [1.2, 7.4, -0.12],
        [2.0, 7.55, 0.12],
        "rusted_metal",
    ));
    pieces.push(between(
        [1.9, 6.4, -0.12],
        [2.1, 7.55, 0.12],
        "rusted_metal",
    ));
    pieces
}

/// The well: a curb, a frame, and a bucket.
fn well() -> Vec<Piece> {
    vec![
        between([-0.8, 0.0, -0.8], [0.8, 0.7, 0.8], "cracked_stone"),
        between([-0.9, 0.7, -0.9], [0.9, 0.9, 0.9], "cracked_stone"),
        between([-0.7, 0.9, -0.1], [-0.5, 2.6, 0.1], "charcoal_timber"),
        between([0.5, 0.9, -0.1], [0.7, 2.6, 0.1], "charcoal_timber"),
        between([-0.8, 2.4, -0.2], [0.8, 2.6, 0.2], "charcoal_timber"),
        between([-0.2, 2.3, -0.06], [0.2, 2.5, 0.06], "charcoal_timber"),
        between([-0.16, 1.6, -0.16], [0.16, 1.95, 0.16], "weathered_plank"),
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
/// The church.
pub const CHURCH: Building = Building {
    name: "the church",
    pieces: church,
};
/// The windmill.
pub const WINDMILL: Building = Building {
    name: "the windmill",
    pieces: windmill,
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
            at: [49.0, -12.0],
            yaw: -90.0,
        },
        Placement {
            building: &STABLE,
            at: [48.5, -3.0],
            yaw: -90.0,
        },
        // The west side, facing east, into the shade: the offices and
        // the forge, which do not need to be read.
        Placement {
            building: &BLACKSMITH,
            at: [34.4, -17.0],
            yaw: 90.0,
        },
        Placement {
            building: &ASSAY_OFFICE,
            at: [34.4, -10.0],
            yaw: 90.0,
        },
        Placement {
            building: &SHERIFF,
            at: [34.4, -3.0],
            yaw: 90.0,
        },
        // The church at the north end of the west side, with its
        // steeple over the street.
        Placement {
            building: &CHURCH,
            at: [34.4, -24.0],
            yaw: 90.0,
        },
        // The windmill, at the **north-west** end, out on the open
        // ground with the water tower.
        //
        // It used to stand behind the west row of buildings, where a
        // player on the street could not see it at all: the roofline
        // cut across it. A landmark that is hidden behind the town is
        // not a landmark.
        Placement {
            building: &WINDMILL,
            at: [25.0, -31.0],
            yaw: 0.0,
        },
        // The water tower stands at the north end, on the west side,
        // where it is the last thing on the skyline.
        Placement {
            building: &WATER_TOWER,
            at: [32.0, -29.0],
            yaw: 0.0,
        },
        // The well is at the south end, on the east kerb.
        Placement {
            building: &WELL,
            at: [44.8, 1.6],
            yaw: 0.0,
        },
    ]
}

/// The street: the road, the boardwalks, the poles, the lamps, the props.
///
/// These are the pieces of the town that are not buildings, so they
/// are written out rather than put in a building's frame.
fn furniture() -> Vec<Piece> {
    let mut pieces = vec![
        // The road itself: three and a half wide, the length of the
        // town, laid on the ground so its surface stands a tenth of a
        // block proud. It is **sand**, not dirt: a western main street
        // is pale dust between red ground, and a red road in a red
        // country reads as one thing.
        between(
            [TOWN_ORIGIN[0] - 2.5, -0.2, -27.0],
            [TOWN_ORIGIN[0] + 1.0, 0.1, 6.0],
            "sand",
        ),
        // And it thins out past the south end, so the town is arrived
        // at rather than bounded. A street that stops dead at a wall
        // of gable ends is a street that ends.
        between(
            [TOWN_ORIGIN[0] - 1.7, -0.2, 6.0],
            [TOWN_ORIGIN[0] + 0.2, 0.1, 10.5],
            "sand",
        ),
        // The town's sign, across the road at the south end: two posts
        // and a board over them, so a player walking up the street
        // reads the town before they are in it.
        between(
            [TOWN_ORIGIN[0] - 2.7, 0.0, 3.3],
            [TOWN_ORIGIN[0] - 2.5, 2.6, 3.5],
            "charcoal_timber",
        ),
        between(
            [TOWN_ORIGIN[0] + 0.9, 0.0, 3.3],
            [TOWN_ORIGIN[0] + 1.1, 2.6, 3.5],
            "charcoal_timber",
        ),
        between(
            [TOWN_ORIGIN[0] - 2.9, 2.1, 3.2],
            [TOWN_ORIGIN[0] + 1.3, 2.9, 3.5],
            "ochre_paint",
        ),
    ];

    // The boardwalks: a plank walkway down each side, raised off the
    // dirt, on posts, with a rail and steps down to the street, and a
    // porch roof leaning over it from the shopfronts.
    //
    // This is the thing the first pass was missing. A western street
    // is not a row of buildings beside a strip of dirt; it is a row of
    // false fronts over a **boardwalk**.
    //
    // Each walk is given by the edge of the road and the edge of the
    // shopfronts, and by which way it runs, so every piece is written
    // the right way round.
    for (road, building, side) in [
        (TOWN_ORIGIN[0] + 1.0, TOWN_ORIGIN[0] + 3.0, 1.0f32),
        (TOWN_ORIGIN[0] - 2.5, TOWN_ORIGIN[0] - 5.6, -1.0f32),
    ] {
        let (deck_low, deck_high) = (road.min(building), road.max(building));
        // The deck.
        pieces.push(between(
            [deck_low, 0.0, -27.0],
            [deck_high, 0.3, 1.0],
            "weathered_plank",
        ));

        // The posts, every two blocks, and the rail between them.
        let rail_low = (road + side * 0.16).min(road + side * 0.38);
        let rail_high = (road + side * 0.16).max(road + side * 0.38);
        let mut z = -26.5;
        while z < 1.0 {
            pieces.push(between(
                [rail_low, 0.3, z - 0.11],
                [rail_high, 1.25, z + 0.11],
                "charcoal_timber",
            ));
            z += 2.0;
        }
        pieces.push(between(
            [rail_low, 1.05, -26.5],
            [rail_high, 1.18, 0.5],
            "charcoal_timber",
        ));

        // The steps down to the street, every eight blocks.
        let (step_low, step_high) = if side > 0.0 {
            (road - 0.7, road + 0.16)
        } else {
            (road - 0.16, road + 0.7)
        };
        for step_z in [-24.0, -16.0, -8.0, 0.0] {
            pieces.push(between(
                [step_low, 0.0, step_z - 0.5],
                [step_high, 0.15, step_z + 0.5],
                "cracked_stone",
            ));
            pieces.push(between(
                [step_low, 0.15, step_z - 0.5],
                [step_high, 0.3, step_z + 0.5],
                "cracked_stone",
            ));
        }

        // The porch roof: boards leaning from the shopfront out over
        // the walk, stepped down because a box can only be turned about
        // the vertical and a slope has to be built out of steps.
        let mut x = building;
        for step in 0..4 {
            let next = x - side * 0.45;
            let y = 3.55 - step as f32 * 0.22;
            pieces.push(between(
                [next.min(x), y, -27.0],
                [next.max(x), y + 0.16, 1.0],
                "bleached_board",
            ));
            x = next;
        }
    }

    // The telegraph line: poles down the west kerb, with the wire
    // strung between them.
    //
    // The west kerb is where they go because the wire is a thin thing
    // and a thin thing reads best against the sky, and because the
    // line leads the eye north up the street.
    let pole_x = TOWN_ORIGIN[0] - 2.8;
    let poles = [-24.0, -16.0, -8.0, 0.0];
    for z in poles {
        pieces.push(between(
            [pole_x - 0.12, 0.0, z - 0.12],
            [pole_x + 0.12, 6.2, z + 0.12],
            "charcoal_timber",
        ));
        // Two crossarms, and the insulators on them.
        for arm in [5.6, 6.1] {
            pieces.push(between(
                [pole_x - 0.9, arm, z - 0.08],
                [pole_x + 0.9, arm + 0.15, z + 0.08],
                "charcoal_timber",
            ));
            pieces.push(between(
                [pole_x - 0.7, arm + 0.15, z - 0.07],
                [pole_x - 0.55, arm + 0.32, z + 0.07],
                "rusted_metal",
            ));
            pieces.push(between(
                [pole_x + 0.55, arm + 0.15, z - 0.07],
                [pole_x + 0.7, arm + 0.32, z + 0.07],
                "rusted_metal",
            ));
        }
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
            pieces.push(between(
                [pole_x + offset - 0.03, 6.02, from],
                [pole_x + offset + 0.03, 6.08, to],
                "rusted_metal",
            ));
        }
    }

    // The hitching rails: two posts and a rail, on the east kerb.
    for z in [-19.0, -11.0, -3.0] {
        let x = TOWN_ORIGIN[0] + 1.4;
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

    // The lamps: on the kerb, every six blocks, tall enough to clear
    // the porch roofs. A street with no lamps is a street with no
    // night.
    for z in [-23.0, -17.0, -11.0, -5.0, 1.0] {
        let x = TOWN_ORIGIN[0] + 0.7;
        pieces.push(between(
            [x - 0.06, 0.0, z - 0.06],
            [x + 0.06, 3.5, z + 0.06],
            "charcoal_timber",
        ));
        pieces.push(between(
            [x - 0.2, 3.5, z - 0.2],
            [x + 0.2, 3.8, z + 0.2],
            "rusted_metal",
        ));
        pieces.push(between(
            [x - 0.15, 3.25, z - 0.15],
            [x + 0.15, 3.5, z + 0.15],
            "ochre_paint",
        ));
        pieces.push(between(
            [x - 0.26, 3.8, z - 0.26],
            [x + 0.26, 3.92, z + 0.26],
            "rusted_metal",
        ));
    }

    // The props: the barrels and crates and firewood that a town
    // accumulates on its boardwalk.
    for (x, z) in [(45.0, -19.0), (45.3, -18.4), (45.6, -18.9)] {
        pieces.push(between(
            [x, 0.3, z],
            [x + 0.62, 1.1, z + 0.62],
            "weathered_plank",
        ));
    }
    pieces.push(between(
        [44.6, 0.3, -15.0],
        [45.5, 0.85, -14.1],
        "weathered_plank",
    ));
    pieces.push(between(
        [45.4, 0.3, -15.2],
        [46.2, 1.1, -14.4],
        "weathered_plank",
    ));
    // The woodpile against the store.
    for row in 0..3 {
        for log in 0..4 {
            pieces.push(between(
                [45.6 + log as f32 * 0.3, 0.3 + row as f32 * 0.28, -24.6],
                [45.85 + log as f32 * 0.3, 0.52 + row as f32 * 0.28, -23.9],
                "charcoal_timber",
            ));
        }
    }
    // A trough, and a barrel of water beside it.
    pieces.push(between(
        [44.3, 0.3, -9.0],
        [45.2, 0.7, -8.4],
        "weathered_plank",
    ));
    pieces.push(between(
        [44.5, 0.3, -8.6],
        [45.0, 1.05, -8.1],
        "weathered_plank",
    ));
    // The fence round the far end of the street.
    for z in [-27.0, -26.0, -25.0, -24.0] {
        pieces.push(between(
            [39.6, 0.0, z - 0.08],
            [39.8, 1.4, z + 0.08],
            "charcoal_timber",
        ));
    }
    pieces.push(between(
        [39.6, 1.0, -27.0],
        [39.8, 1.15, -24.0],
        "charcoal_timber",
    ));

    // The litter of the street: stones and offcuts of board that have
    // been trodden into the dirt.
    for (x, z, size) in [
        (41.2, -22.0, 0.22),
        (42.9, -17.4, 0.18),
        (41.6, -9.2, 0.26),
        (43.2, -6.0, 0.2),
        (41.0, -3.4, 0.24),
        (42.4, -14.6, 0.16),
        (43.4, -25.2, 0.22),
        (41.4, -0.6, 0.18),
    ] {
        pieces.push(between(
            [x, 0.1, z],
            [x + size, 0.1 + size * 0.6, z + size],
            "cracked_stone",
        ));
    }
    for (x, z) in [(41.8, -19.6), (43.6, -11.2), (41.1, -5.6)] {
        pieces.push(between(
            [x, 0.1, z],
            [x + 0.7, 0.16, z + 0.24],
            "weathered_plank",
        ));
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
            gutter: 0,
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
            "sand",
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

    /// A hole in a panel is a hole: nothing that comes back may cover
    /// the middle of it.
    #[test]
    fn a_hole_in_a_panel_is_a_hole() {
        let pieces = panel_with_holes(
            [0.0, 0.0],
            [10.0, 6.0],
            0.0,
            0.2,
            "bleached_board",
            &[[4.0, 2.0, 6.0, 4.0]],
        );
        assert!(!pieces.is_empty());
        for piece in &pieces {
            let covers = piece.at[0] - piece.size[0] / 2.0 <= 5.0
                && piece.at[0] + piece.size[0] / 2.0 >= 5.0
                && piece.at[1] - piece.size[1] / 2.0 <= 3.0
                && piece.at[1] + piece.size[1] / 2.0 >= 3.0;
            assert!(!covers, "a piece covers the hole: {piece:?}");
        }
    }

    /// The pieces of a panel do not overlap each other: an overlap
    /// shows as a seam in the wall.
    #[test]
    fn the_pieces_of_a_panel_do_not_overlap() {
        let holes = [[1.0, 1.0, 2.0, 2.0], [5.0, 3.0, 7.0, 5.0]];
        let pieces = panel_with_holes([0.0, 0.0], [10.0, 8.0], 0.0, 0.2, "bleached_board", &holes);
        for (i, a) in pieces.iter().enumerate() {
            for b in pieces.iter().skip(i + 1) {
                let overlap_x = (a.at[0] - a.size[0] / 2.0) < (b.at[0] + b.size[0] / 2.0)
                    && (b.at[0] - b.size[0] / 2.0) < (a.at[0] + a.size[0] / 2.0);
                let overlap_y = (a.at[1] - a.size[1] / 2.0) < (b.at[1] + b.size[1] / 2.0)
                    && (b.at[1] - b.size[1] / 2.0) < (a.at[1] + a.size[1] / 2.0);
                assert!(!(overlap_x && overlap_y), "two pieces overlap: {a:?} {b:?}");
            }
        }
    }

    /// Every building with a false front has a parapet over it, and
    /// every shopfront has a sign band across it: that is what makes
    /// a building read as a western shopfront rather than as a shed.
    #[test]
    fn every_shopfront_has_a_sign_band_and_a_parapet() {
        // The four buildings that are shopfronts, by name.
        const SHOPFRONTS: [&str; 4] = [
            "the general store",
            "the saloon",
            "the sheriff's office",
            "the assay office",
        ];
        for placement in placements() {
            let pieces = (placement.building.pieces)();
            // A parapet: a long, thin board band across the top.
            let has_parapet = pieces
                .iter()
                .any(|p| p.material == "bleached_board" && p.size[0] > 5.0 && p.size[1] < 0.6);
            // A false front: a tall board wall, so the building has a
            // facade a parapet could sit on.
            let has_facade = pieces
                .iter()
                .any(|p| p.material == "bleached_board" && p.size[1] > 2.0 && p.size[2] < 0.5);
            if has_facade {
                assert!(
                    has_parapet,
                    "{} has a false front and no parapet over it",
                    placement.building.name
                );
            }
            if SHOPFRONTS.contains(&placement.building.name) {
                let has_sign = pieces
                    .iter()
                    .any(|p| p.material == "ochre_paint" && p.size[0] > 1.5);
                assert!(
                    has_sign,
                    "{} is a shopfront and has no sign band across it",
                    placement.building.name
                );
            }
        }
    }
}
