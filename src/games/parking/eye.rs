//! Where the player looks from: over the yard, straight down, back over the trailer's roof, or
//! back along its side. The map stays the way it is, however the truck turns, because a truck
//! that backs up is hard enough to follow without the ground turning as well.

use bevy::math::{Mat3, Quat, Vec2, Vec3, vec3};

use super::{
    super::Sight,
    cab::{ABOVE, BELOW},
};
use crate::scene::semi::{BUMPER, CAB_BACK, HALF_WIDTH, STEER_Z, TAIL};

/// How much the eye sees from top to bottom, in radians. Little, so that things look alike
/// all over the yard.
const FIELD: f32 = 0.6;
/// How far it stands above the ground at first, in radians.
const PITCH: f32 = 1.02;
/// The least and greatest distance it chooses by itself, in meters.
const RANGE: (f32, f32) = (34.0, 130.0);
/// How fast it catches up, a second.
const CHASE: f32 = 1.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Yard,
    Above,
    Tail,
    Side,
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            Self::Yard => "Yard",
            Self::Above => "Above",
            Self::Tail => "Tail",
            Self::Side => "Side",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Yard => Self::Above,
            Self::Above => Self::Tail,
            Self::Tail => Self::Side,
            Self::Side => Self::Yard,
        }
    }
}

pub struct Eye {
    pub view: View,
    yaw: f32,
    pitch: f32,
    /// How many times nearer than it would by itself the player wants it.
    zoom: f32,
    /// What it looks at, and from how far. `None` until the first step.
    now: Option<(Vec3, f32)>,
    /// Which side of the trailer it looks along: 1 for the driver's.
    side: f32,
}

/// The two parts of the truck, each by where it is and how it is turned.
pub type Truck = [(Vec3, Quat); 2];

impl Eye {
    pub fn new(yaw: f32) -> Self {
        Self {
            view: View::Yard,
            yaw,
            pitch: PITCH,
            zoom: 1.0,
            now: None,
            side: 1.0,
        }
    }

    pub fn turn(&mut self, by: Vec2) {
        self.yaw -= by.x * 0.007;
        self.pitch = (self.pitch + by.y * 0.005).clamp(0.2, 1.5);
    }

    pub fn near(&mut self, by: f32) {
        self.zoom = (self.zoom * by.exp()).clamp(0.5, 3.0);
    }

    fn facing(&self) -> Quat {
        let pitch = match self.view {
            View::Above => 1.56,
            _ => self.pitch,
        };
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-pitch)
    }

    /// Moves on to where all of `points` and the truck are in view.
    pub fn follow(&mut self, truck: Truck, points: &[Vec3], area: Vec2, fold: f32, dt: f32) {
        // Look along the side that the trailer comes around to.
        if fold.abs() > 0.12 {
            self.side = -fold.signum();
        }
        let corners = [
            (0, vec3(1.2, 0.0, BUMPER)),
            (0, vec3(-1.2, 0.0, BUMPER)),
            (0, vec3(0.0, 3.0, CAB_BACK)),
            (1, vec3(HALF_WIDTH, 0.0, TAIL)),
            (1, vec3(-HALF_WIDTH, 0.0, TAIL)),
        ]
        .map(|(part, at): (usize, Vec3)| truck[part].0 + truck[part].1 * at);
        let turn = self.facing();
        let (right, up) = (turn * Vec3::X, turn * Vec3::Y);
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        for at in corners.iter().chain(points) {
            let at = Vec2::new(at.dot(right), at.dot(up));
            low = low.min(at);
            high = high.max(at);
        }
        if self.view == View::Above {
            // Straight below the eye, the tall cab reaches further down the screen.
            low.y -= 7.0;
        }
        let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0 + 1.6);
        // The part of the screen that nothing covers.
        let free = Vec2::new(area.x, (area.y - ABOVE - BELOW).max(120.0));
        let reach = (FIELD / 2.0).tan();
        let far = (half * area.y / free / reach).max_element();
        let far = far.clamp(RANGE.0, RANGE.1) / self.zoom;
        // From close by, it is the trailer's back that matters.
        let tail = (corners[3] + corners[4]) / 2.0;
        let tail = Vec2::new(tail.dot(right), tail.dot(up));
        let middle = middle.lerp(tail, (1.0 - 1.0 / self.zoom).max(0.0));
        // Its middle lies above the middle of the screen.
        let drop = (BELOW - ABOVE) / area.y * reach * far;
        // The same point on the ground.
        let at = right * middle.x + up * (middle.y - drop);
        let ahead = turn * Vec3::NEG_Z;
        let to = at + ahead * (at.y / -ahead.y.min(-0.1));
        let share = 1.0 - (-dt * CHASE).exp();
        self.now = Some(match self.now {
            Some((was, from)) => (was.lerp(to, share), from + (far - from) * share),
            None => (to, far),
        });
    }

    pub fn sight(&self, [tractor, trailer]: Truck) -> Sight {
        let on = |(at, turn): (Vec3, Quat), point: Vec3| at + turn * point;
        let from = |at: Vec3, to: Vec3, field: f32| {
            let way = (to - at).normalize();
            let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
            let facing = Mat3::from_cols(side, side.cross(way), -way);
            Sight {
                at,
                turn: Quat::from_mat3(&facing),
                field,
            }
        };
        match self.view {
            View::Tail => from(
                on(trailer, vec3(0.0, 11.0, TAIL + 6.0)),
                on(trailer, vec3(0.0, 0.0, TAIL - 0.5)),
                1.1 / self.zoom.max(0.7),
            ),
            View::Side => from(
                on(tractor, vec3(self.side * 2.3, 3.4, STEER_Z - 0.6)),
                // Low, for the controls cover the bottom.
                on(trailer, vec3(self.side * 2.2, -1.8, TAIL)),
                0.95 / self.zoom.max(0.7),
            ),
            View::Yard | View::Above => {
                let (to, far) = self.now.unwrap_or((tractor.0, RANGE.1));
                let turn = self.facing();
                Sight {
                    at: to + turn * Vec3::Z * far,
                    turn,
                    field: FIELD,
                }
            }
        }
    }
}
