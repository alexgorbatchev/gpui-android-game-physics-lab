//! Maps between the scene and the part of the screen it fills.

use bevy::math::{Quat, Vec2, Vec3};

use crate::{games::Sight, scene::FLAT_HALF_WIDTH, settings::Space, sim::Ray};

pub const FIELD_OF_VIEW: f32 = 0.85;

/// The eye that circles a 3D scene.
#[derive(Clone, Copy, Debug)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: 0.6,
            pitch: 0.42,
            distance: 24.0,
        }
    }
}

impl Orbit {
    pub fn turn(&mut self, by: Vec2) {
        self.yaw -= by.x * 0.008;
        self.pitch = (self.pitch + by.y * 0.006).clamp(0.05, 1.5);
    }
}

/// One frame's view of a scene, in points from the top left of its area.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub size: Vec2,
    kind: Kind,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Flat {
        /// Points a meter.
        scale: f32,
        /// The arena's height in meters.
        height: f32,
    },
    Solid {
        eye: Vec3,
        turn: Quat,
        /// How far the edges of the screen lie to the side, one meter ahead.
        reach: Vec2,
        /// How far it is from what it looks at.
        back: f32,
    },
}

impl Camera {
    /// `focus` is what the 3D eye looks at.
    pub fn new(
        space: Space,
        size: Vec2,
        height: f32,
        orbit: Orbit,
        focus: Vec3,
        zoom: f32,
    ) -> Self {
        let kind = match space {
            Space::Flat => Kind::Flat {
                scale: (size.x / (FLAT_HALF_WIDTH * 2.0)).min(size.y / height),
                height,
            },
            Space::Solid => {
                let turn = Quat::from_rotation_y(orbit.yaw) * Quat::from_rotation_x(-orbit.pitch);
                // A tall screen sees less to either side, so it stands further back.
                let aspect = size.x / size.y.max(1.0);
                let back = orbit.distance / zoom * (1.0 / aspect).clamp(0.8, 1.25);
                let eye = focus + turn * Vec3::Z * back;
                let reach = Vec2::new(aspect, 1.0) * (FIELD_OF_VIEW / 2.0).tan();
                Kind::Solid {
                    eye,
                    turn,
                    reach,
                    back,
                }
            }
        };
        Self { size, kind }
    }

    /// Moves and turns the eye so that what it looks at is in the middle of what is left of the screen, once
    /// `covered` is taken from its right and its bottom.
    pub fn beside(mut self, covered: Vec2) -> Self {
        if let Kind::Solid {
            eye,
            turn,
            reach,
            back,
        } = &mut self.kind
        {
            let off = covered / self.size.max(Vec2::ONE) * *reach * *back;
            *eye -= *turn * Vec3::Y * off.y;
            // It turns aside instead of moving there, or it might end up behind something.
            *turn = Quat::from_rotation_y(-(off.x / back.max(0.1)).atan()) * *turn;
        }
        self
    }

    /// The eye right in front of the plane z = 0, where it sees at least `half` to either side
    /// of the middle.
    pub fn front(size: Vec2, half: Vec2, zoom: f32) -> Self {
        let aspect = size.x / size.y.max(1.0);
        let reach = Vec2::new(aspect, 1.0) * (FIELD_OF_VIEW / 2.0).tan();
        let back = (half / reach).max_element() / zoom;
        Self {
            size,
            kind: Kind::Solid {
                eye: Vec3::Z * back,
                turn: Quat::IDENTITY,
                reach,
                back,
            },
        }
    }

    /// The eye of a game that moves it itself.
    pub fn free(size: Vec2, sight: Sight, zoom: f32) -> Self {
        let aspect = size.x / size.y.max(1.0);
        Self {
            size,
            kind: Kind::Solid {
                eye: sight.at,
                turn: sight.turn,
                reach: Vec2::new(aspect, 1.0) * (sight.field / 2.0).tan() / zoom,
                back: 0.0,
            },
        }
    }

    /// Where the 3D eye stands and faces, and how much it sees from top to bottom, in radians.
    pub fn eye(&self) -> Option<(Vec3, Quat, f32)> {
        match self.kind {
            Kind::Flat { .. } => None,
            Kind::Solid {
                eye, turn, reach, ..
            } => Some((eye, turn, reach.y.atan() * 2.0)),
        }
    }

    /// Which way on the screen to turn to see `at`, right and down. What is behind the eye is
    /// to a side of it, not over the top.
    pub fn bearing(&self, at: Vec3) -> Vec2 {
        let side = match self.kind {
            Kind::Flat { .. } => at.truncate(),
            Kind::Solid { eye, turn, .. } => {
                let to = turn.inverse() * (at - eye).normalize_or(Vec3::NEG_Z);
                let behind = to.z.max(0.0);
                Vec2::new(to.x + behind.copysign(to.x), to.y * (1.0 - behind))
            }
        };
        (side * Vec2::new(1.0, -1.0)).normalize_or(Vec2::X)
    }

    /// Points a meter in a flat scene.
    pub fn scale(&self) -> f32 {
        match self.kind {
            Kind::Flat { scale, .. } => scale,
            Kind::Solid { .. } => 1.0,
        }
    }

    /// How long `meters` look at `at`, in points.
    pub fn span(&self, at: Vec3, meters: f32) -> Option<f32> {
        match self.kind {
            Kind::Flat { scale, .. } => Some(meters * scale),
            Kind::Solid { turn, .. } => {
                let edge = self.project(at + turn * Vec3::X * meters)?;
                Some(edge.distance(self.project(at)?))
            }
        }
    }

    pub fn project(&self, at: Vec3) -> Option<Vec2> {
        match self.kind {
            Kind::Flat { scale, .. } => Some(Vec2::new(
                self.size.x / 2.0 + at.x * scale,
                self.size.y - at.y * scale,
            )),
            Kind::Solid {
                eye, turn, reach, ..
            } => {
                let at = turn.inverse() * (at - eye);
                (at.z < -0.1).then(|| {
                    let side = at.truncate() / -at.z / reach;
                    (side * Vec2::new(1.0, -1.0) + 1.0) / 2.0 * self.size
                })
            }
        }
    }

    pub fn ray(&self, point: Vec2) -> Ray {
        match self.kind {
            Kind::Flat { scale, height } => Ray {
                from: Vec3::new(
                    ((point.x - self.size.x / 2.0) / scale)
                        .clamp(-FLAT_HALF_WIDTH + 0.1, FLAT_HALF_WIDTH - 0.1),
                    ((self.size.y - point.y) / scale).clamp(0.2, height),
                    50.0,
                ),
                along: Vec3::NEG_Z,
            },
            Kind::Solid {
                eye, turn, reach, ..
            } => {
                let side = (point / self.size * 2.0 - 1.0) * Vec2::new(1.0, -1.0);
                let ahead = (side * reach).extend(-1.0);
                Ray {
                    from: eye,
                    along: (turn * ahead).normalize(),
                }
            }
        }
    }
}
