//! What toys share: a tray that is the phone itself, seen from right above. Its floor is the
//! screen, at z = 0, and what stands on it reaches out toward the player.

use bevy::math::{Quat, Vec2, Vec3};

use super::{Field, Sight};
use crate::{
    feel::EARTH,
    scene::{Body, FLAT_HALF_WIDTH, Shape, WOOD},
};

/// Where the light comes from over a tray.
pub const SUN: Vec3 = Vec3::new(-6.0, 9.0, 15.0);
/// How much the eye sees from top to bottom, in radians. Little enough that walls barely hide
/// what is behind them.
const FIELD: f32 = 0.5;
/// How much of the phone's lean the eye follows, and how far it goes, in radians.
const FOLLOW: f32 = 0.35;
const FURTHEST: f32 = 0.16;
/// How long the phone must be held still to learn how that is, in seconds.
const LEARN: f32 = 0.35;
/// How much what pulls may change while it is held still, in m/s², and how long to wait for
/// that at most, in seconds.
const STEADY: f32 = 0.9;
const PATIENCE: f32 = 1.5;
/// Things at rest wake when what pulls at them changes by this much, in m/s².
const NOTICE: f32 = 0.35;

/// How the phone is held. Nobody plays with it lying flat, so the way it is held at first
/// counts as level.
#[derive(Default)]
pub struct Hold {
    /// What pulled at first, as a direction, and for how long that was watched.
    rest: Vec3,
    watched: f32,
    waited: f32,
    /// What pulled when everything last woke.
    woke: Vec3,
    /// Where the eye went, as far to the right and up as it looks from.
    lean: Vec2,
}

impl Hold {
    /// Turns `pull` so that it points straight into the screen when the phone is held as it was
    /// at first. With `drift`, any other way becomes level after about so many seconds.
    pub fn level(&mut self, pull: Vec3, drift: Option<f32>, dt: f32) -> Vec3 {
        // While it falls or is shaken hard, it says little about which way is down.
        let calm = (pull.length() - EARTH).abs() < 2.5;
        if self.watched < LEARN {
            self.waited += dt;
            if calm {
                let mean = self.rest / self.watched.max(1e-4);
                let moved = self.watched > 0.0 && mean.distance(pull) > STEADY;
                if moved && self.waited < PATIENCE {
                    (self.rest, self.watched) = (Vec3::ZERO, 0.0);
                }
                self.rest += pull * dt;
                self.watched += dt;
            }
            return Vec3::NEG_Z * EARTH;
        }
        if let (Some(drift), true) = (drift, calm) {
            let share = (dt / drift).min(1.0);
            self.rest = self
                .rest
                .normalize_or(Vec3::NEG_Z)
                .lerp(pull / EARTH, share);
        }
        Quat::from_rotation_arc(self.rest.normalize_or(Vec3::NEG_Z), Vec3::NEG_Z) * pull
    }

    /// Makes everything fall along `gravity`, and wakes it if that is news.
    pub fn tilt(&mut self, field: &mut Field, gravity: Vec3) {
        field.world.tilt(gravity);
        if self.woke.distance(gravity) > NOTICE {
            self.woke = gravity;
            field.world.rouse();
        }
    }

    /// Moves the eye a little to the side that `gravity` leaves, as if the tray had depth.
    pub fn look(&mut self, gravity: Vec3, dt: f32) {
        let lean = gravity.truncate() / gravity.length().max(1.0);
        let lean = (-lean * FOLLOW).clamp_length_max(FURTHEST);
        self.lean = self.lean.lerp(lean, (dt * 7.0).min(1.0));
    }

    /// The eye over a tray `half` its size to either side.
    pub fn sight(&self, half: Vec2) -> Sight {
        let turn = Quat::from_rotation_y(self.lean.x) * Quat::from_rotation_x(-self.lean.y);
        Sight {
            at: turn * Vec3::Z * half.y / (FIELD / 2.0).tan(),
            turn,
            field: FIELD,
        }
    }
}

/// Half the size of what the screen shows, if ten meters wide are `height` tall.
pub fn screen(height: f32) -> Vec2 {
    Vec2::new(FLAT_HALF_WIDTH, height / 2.0)
}

/// The low and the high corner of the tray on that screen. It leaves room for the figures at
/// the top.
pub fn inside(height: f32) -> (Vec2, Vec2) {
    let half = screen(height);
    (
        -half + Vec2::splat(0.35),
        half - Vec2::new(0.35, 1.35_f32.min(height * 0.12)),
    )
}

/// The four sides of a tray, `tall` meters high and much thicker on the outside.
pub fn sides(low: Vec2, high: Vec2, tall: f32) -> [Body; 4] {
    let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
    let thick = 1.2;
    let side = |way: Vec2| {
        let along = way.perp().abs() * (half + Vec2::splat(thick * 2.0)) + way.abs() * thick;
        let at = middle + way * (half + Vec2::splat(thick));
        let mut wall = Body::wall(
            Shape::Cuboid(along.extend(tall / 2.0 + 0.5)),
            at.extend(tall / 2.0 - 0.5),
        );
        wall.color = WOOD;
        wall
    };
    [
        side(Vec2::X),
        side(Vec2::NEG_X),
        side(Vec2::Y),
        side(Vec2::NEG_Y),
    ]
}

/// Hears when bodies knock against something: their speed changes by more than what pulls at
/// them explains.
#[derive(Default)]
pub struct Ear(Vec<Vec3>);

impl Ear {
    /// The hardest knock since the last step, as a change of speed in m/s.
    pub fn listen(&mut self, field: &Field, bodies: &[usize], gravity: Vec3, dt: f32) -> f32 {
        let now: Vec<Vec3> = bodies.iter().map(|&k| field.world.velocity(k)).collect();
        let hardest = now
            .iter()
            .zip(&self.0)
            .map(|(now, was)| (*now - *was - gravity * dt).length())
            .fold(0.0, f32::max);
        self.0 = now;
        hardest
    }
}
