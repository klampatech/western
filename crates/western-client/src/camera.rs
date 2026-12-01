//! The camera and the input state behind it.
//!
//! The camera is plain maths with no browser in it, so it can be tested
//! natively: a look direction, a field of view, and the matrix that turns
//! the world into the screen.
//!
//! The input is kept as *state* — which keys are down, where the mouse
//! is — rather than as events. The browser turns events into that state,
//! and the camera reads the state once per frame. That split is what lets
//! the same camera code drive a headless test and a real player.

use glam::{Mat4, Vec3};

/// How far the camera can look, and how fast it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraSettings {
    /// The vertical field of view, in degrees.
    pub fov: f32,
    /// How fast the camera walks, in blocks per second.
    pub speed: f32,
    /// How fast the camera turns, in degrees per second.
    pub turn_speed: f32,
    /// The distance to the near plane.
    pub near: f32,
    /// The distance to the far plane.
    pub far: f32,
}

impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            fov: 70.0,
            speed: 12.0,
            turn_speed: 0.12,
            near: 0.1,
            far: 512.0,
        }
    }
}

/// Where the camera is and what it is looking at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub position: Vec3,
    /// Yaw, in radians. 0 looks along +Z.
    pub yaw: f32,
    /// Pitch, in radians. Positive looks up.
    pub pitch: f32,
    pub settings: CameraSettings,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: Vec3::new(8.0, 34.0, 8.0),
            yaw: 0.6,
            pitch: -0.15,
            settings: CameraSettings::default(),
        }
    }
}

impl Camera {
    /// A camera at `position`, looking at `target`.
    ///
    /// The opening shot of the game should be a player looking at the
    /// country, not a camera aimed at a hard-coded angle that has to be
    /// re-aimed every time the world changes.
    pub fn looking_at(position: Vec3, target: Vec3) -> Camera {
        let direction = (target - position).normalize_or_zero();
        let yaw = direction.x.atan2(direction.z);
        let pitch = direction.y.clamp(-1.0, 1.0).asin();
        Camera {
            position,
            yaw,
            pitch,
            ..Camera::default()
        }
    }

    /// The direction the camera looks.
    pub fn forward(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch)
    }

    /// The vector to the camera's right.
    pub fn right(&self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        Vec3::new(cos_yaw, 0.0, -sin_yaw)
    }

    /// The projection matrix for a viewport.
    pub fn projection(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(
            self.settings.fov.to_radians(),
            aspect.max(0.01),
            self.settings.near,
            self.settings.far,
        )
    }

    /// The view matrix.
    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.position, self.position + self.forward(), Vec3::Y)
    }

    /// The matrix that turns a world position into clip space.
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        self.projection(aspect) * self.view()
    }
}

/// Which keys are held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

/// The input state: keys, and how far the mouse has moved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub keys: Keys,
    /// Mouse movement since the last frame, in pixels.
    pub mouse_dx: f32,
    pub mouse_dy: f32,
}

impl Input {
    /// How much the camera should move this frame.
    pub fn movement(&self, camera: &Camera, delta_seconds: f32) -> Vec3 {
        let speed = camera.settings.speed * delta_seconds;
        let mut movement = Vec3::ZERO;
        if self.keys.forward {
            movement += camera.forward() * speed;
        }
        if self.keys.back {
            movement -= camera.forward() * speed;
        }
        if self.keys.right {
            movement += camera.right() * speed;
        }
        if self.keys.left {
            movement -= camera.right() * speed;
        }
        if self.keys.up {
            movement += Vec3::Y * speed;
        }
        if self.keys.down {
            movement -= Vec3::Y * speed;
        }
        movement
    }

    /// How much the camera should turn this frame, in radians.
    pub fn look(&self, camera: &Camera, delta_seconds: f32) -> (f32, f32) {
        let turn = camera.settings.turn_speed * delta_seconds;
        (-self.mouse_dx * turn, -self.mouse_dy * turn)
    }
}

/// Move the camera for one frame.
pub fn advance(camera: &mut Camera, input: &Input, delta_seconds: f32) {
    let (yaw, pitch) = input.look(camera, delta_seconds);
    camera.yaw += yaw;
    camera.pitch = (camera.pitch + pitch).clamp(-1.5, 1.5);
    camera.position += input.movement(camera, delta_seconds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_looks_where_it_points() {
        let camera = Camera {
            yaw: 0.0,
            pitch: 0.0,
            ..Camera::default()
        };
        let forward = camera.forward();
        assert!(
            (forward.z - 1.0).abs() < 0.001,
            "yaw 0 should look along +Z"
        );
        assert!(forward.y.abs() < 0.001);
    }

    #[test]
    fn the_right_vector_is_perpendicular_to_the_forward_one() {
        let camera = Camera::default();
        let dot = camera.forward().dot(camera.right());
        assert!(dot.abs() < 0.001, "right is not perpendicular to forward");
    }

    #[test]
    fn walking_forward_moves_along_the_view() {
        let camera = Camera::default();
        let input = Input {
            keys: Keys {
                forward: true,
                ..Keys::default()
            },
            ..Input::default()
        };
        let movement = input.movement(&camera, 1.0);
        assert!(
            (movement - camera.forward() * camera.settings.speed).length() < 0.001,
            "forward did not move along the view"
        );
    }

    #[test]
    fn the_mouse_turns_the_camera_the_other_way() {
        let mut camera = Camera::default();
        let before = camera.yaw;
        let input = Input {
            mouse_dx: 100.0,
            ..Input::default()
        };
        advance(&mut camera, &input, 1.0);
        assert!(
            camera.yaw < before,
            "moving the mouse right turned the camera left"
        );
    }

    #[test]
    fn the_pitch_is_clamped_so_the_camera_cannot_flip() {
        let mut camera = Camera::default();
        let input = Input {
            mouse_dy: -100_000.0,
            ..Input::default()
        };
        advance(&mut camera, &input, 1.0);
        assert!(camera.pitch <= 1.5 && camera.pitch >= -1.5);
    }

    #[test]
    fn a_camera_can_be_aimed_at_a_point() {
        let camera = Camera::looking_at(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 10.0));
        assert!(
            (camera.forward().z - 1.0).abs() < 0.001,
            "it should look along +Z"
        );
        assert!(camera.pitch.abs() < 0.001);

        let camera = Camera::looking_at(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0));
        assert!(
            (camera.forward().x - 1.0).abs() < 0.001,
            "it should look along +X"
        );
    }

    #[test]
    fn the_projection_is_a_matrix_not_a_panic() {
        let camera = Camera::default();
        let matrix = camera.view_projection(16.0 / 9.0);
        assert_eq!(matrix.to_cols_array().len(), 16);
    }
}
