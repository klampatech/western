//! The body of another player.
//!
//! A box, and not a character. The character treatment is still an open
//! question (**D21**), and this milestone is about *who owns the
//! player*, not about what a player looks like. A box is honest about
//! that: it says "a player is here" and nothing more, and it can be
//! replaced by a real character without touching anything else — the
//! renderer draws a mesh, whatever made it.
//!
//! The box is the player's size — as wide as the player's capsule and
//! as tall as the player is — so that what the second client sees is
//! where the first client's player actually is.

use western_sim::player::{PLAYER_HEIGHT, PLAYER_RADIUS};

use crate::mesher::{Mesh, Quad, Sun, Vertex};

/// How wide a player is, corner to corner.
const WIDTH: f32 = PLAYER_RADIUS * 2.0;

/// One face of the box.
///
/// The corners are in unit-cube coordinates and are wound
/// counter-clockwise seen from outside, exactly like the mesher's
/// faces: a mesh wound the other way is culled away and the player
/// sees the inside of the other player.
struct Face {
    /// Which way the face looks.
    normal: [f32; 3],
    /// The four corners, in unit-cube coordinates.
    corners: [[f32; 3]; 4],
    /// Which axes the texture's u and v follow on this face.
    uv_axes: (usize, usize),
    /// How much of the sun this face gets.
    shade: f32,
}

/// The six faces of a box, in the mesher's order and shading.
const FACES: [Face; 6] = [
    // +Y — the top. The brightest face; the sun is up.
    Face {
        normal: [0.0, 1.0, 0.0],
        corners: [
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        uv_axes: (0, 2),
        shade: 0.85,
    },
    // -X — the west face.
    Face {
        normal: [-1.0, 0.0, 0.0],
        corners: [
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        ],
        uv_axes: (2, 1),
        shade: 0.69,
    },
    // +Z — the front face.
    Face {
        normal: [0.0, 0.0, 1.0],
        corners: [
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
        ],
        uv_axes: (0, 1),
        shade: 0.51,
    },
    // +X — the east face, away from the sun.
    Face {
        normal: [1.0, 0.0, 0.0],
        corners: [
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
        ],
        uv_axes: (2, 1),
        shade: 0.30,
    },
    // -Z — the back face.
    Face {
        normal: [0.0, 0.0, -1.0],
        corners: [
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
        ],
        uv_axes: (0, 1),
        shade: 0.30,
    },
    // -Y — the underside, which nobody sees and which is always dark.
    Face {
        normal: [0.0, -1.0, 0.0],
        corners: [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        uv_axes: (0, 2),
        shade: 0.22,
    },
];

/// The mesh of a player standing at a point.
///
/// The position is the player's **feet**, like everywhere else in the
/// project. The tile is the atlas tile the body is made of.
///
/// **The limit:** the box is lit by the sun's direction but it does not
/// cast or receive a cast shadow, so a player standing in a mesa's
/// shadow is lit as though the sun were on it. The shadow is the
/// mesher's job, and the mesher works on chunks; a figure is not a
/// chunk. It is stated here rather than left to be discovered.
pub fn player_mesh(feet: [f32; 3], tile: u32, sun: &Sun) -> Mesh {
    let mut mesh = Mesh::default();

    let low = [feet[0] - (WIDTH / 2.0), feet[1], feet[2] - (WIDTH / 2.0)];
    let high = [
        feet[0] + (WIDTH / 2.0),
        feet[1] + PLAYER_HEIGHT,
        feet[2] + (WIDTH / 2.0),
    ];
    let size = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];

    for face in FACES.iter() {
        // Is the face turned toward the sun at all? A face that is not
        // is lit by the sky, which on this palette reads violet.
        let toward_sun = face.normal[0] * sun.direction[0]
            + face.normal[1] * sun.direction[1]
            + face.normal[2] * sun.direction[2];
        let in_sun = toward_sun > 0.0;

        let mut vertices = [Vertex {
            position: [0.0; 3],
            uv: [0.0; 2],
            light: 0.0,
            shade: 0.0,
        }; 4];

        for (index, corner) in face.corners.iter().enumerate() {
            vertices[index] = Vertex {
                position: [
                    low[0] + corner[0] * size[0],
                    low[1] + corner[1] * size[1],
                    low[2] + corner[2] * size[2],
                ],
                uv: [corner[face.uv_axes.0], corner[face.uv_axes.1]],
                light: face.shade,
                shade: if in_sun { 0.0 } else { 1.0 },
            };
        }

        mesh.quads.push(Quad { vertices, tile });
    }

    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_is_a_box_of_six_faces() {
        let mesh = player_mesh([8.0, 20.0, 8.0], 8, &Sun::default());
        assert_eq!(mesh.quads.len(), 6, "a box has six faces");
        assert_eq!(mesh.vertex_count(), 24);
    }

    #[test]
    fn the_box_starts_at_the_feet_and_is_as_tall_as_the_player() {
        let mesh = player_mesh([8.0, 20.0, 8.0], 8, &Sun::default());
        let lowest = mesh
            .quads
            .iter()
            .flat_map(|quad| quad.vertices.iter())
            .map(|vertex| vertex.position[1])
            .fold(f32::INFINITY, f32::min);
        let highest = mesh
            .quads
            .iter()
            .flat_map(|quad| quad.vertices.iter())
            .map(|vertex| vertex.position[1])
            .fold(f32::NEG_INFINITY, f32::max);

        assert!(
            (lowest - 20.0).abs() < 0.001,
            "the box starts at {lowest} and the feet are at 20"
        );
        assert!(
            (highest - (20.0 + PLAYER_HEIGHT)).abs() < 0.001,
            "the box is {highest} and the player is {} tall",
            PLAYER_HEIGHT
        );
    }

    #[test]
    fn the_box_is_as_wide_as_the_player() {
        let mesh = player_mesh([8.0, 20.0, 8.0], 8, &Sun::default());
        let left = mesh
            .quads
            .iter()
            .flat_map(|quad| quad.vertices.iter())
            .map(|vertex| vertex.position[0])
            .fold(f32::INFINITY, f32::min);
        let right = mesh
            .quads
            .iter()
            .flat_map(|quad| quad.vertices.iter())
            .map(|vertex| vertex.position[0])
            .fold(f32::NEG_INFINITY, f32::max);

        assert!(
            (right - left - PLAYER_RADIUS * 2.0).abs() < 0.001,
            "the box is {} wide and the player is {} wide",
            right - left,
            PLAYER_RADIUS * 2.0
        );
    }

    #[test]
    fn the_face_toward_the_sun_is_lit_and_the_other_is_in_the_shade() {
        let sun = Sun::default();
        let mesh = player_mesh([8.0, 20.0, 8.0], 8, &sun);
        let lit = mesh
            .quads
            .iter()
            .filter(|quad| quad.vertices[0].shade == 0.0)
            .count();
        let shaded = mesh
            .quads
            .iter()
            .filter(|quad| quad.vertices[0].shade == 1.0)
            .count();
        assert_eq!(lit + shaded, 6);
        assert!(lit > 0, "something faces the sun");
        assert!(shaded > 0, "something faces away from it");
    }

    #[test]
    fn the_mesh_carries_the_tile_it_was_given() {
        let mesh = player_mesh([8.0, 20.0, 8.0], 44, &Sun::default());
        assert!(mesh.quads.iter().all(|quad| quad.tile == 44));
    }
}
