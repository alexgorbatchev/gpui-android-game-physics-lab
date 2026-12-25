//! What the engines share about cars, walkers and wind.

use bevy::math::{Quat, Vec2, Vec3};

/// The furthest front wheels turn, in radians.
const LOCK: f32 = 0.6;
/// From the front axle to the rear one, in meters.
const WHEELBASE: f32 = 2.0;
/// How hard a car corners, in m/s². Its tires hold a little more.
const CORNERING: f32 = 10.0;
/// The top speed in reverse, as a share of the one ahead.
const REVERSE: f32 = 0.5;
/// How fast a car rolls on in a turn without throttle at most, as a share of its top speed.
const ROLL: f32 = 0.45;
/// How far a stick is pushed before it counts, as a share of the whole way.
const SLACK: f32 = 0.14;
/// The top speeds, in m/s.
pub const DRIVE: f32 = 10.0;
pub const WALK: f32 = 4.5;
/// How tall a step a walker climbs, in an engine whose walkers climb.
pub const STEP: f32 = 0.45;

/// How far to turn the front wheels of a car that goes at `speed`, to the left above 0, and its
/// speed as a share of the top one, below 0 in reverse. `stick` is as its driver sees it: ahead
/// along z and to the left along x.
pub fn drive(speed: f32, stick: Vec3) -> (f32, f32) {
    // A stick goes round in a circle. Halfway between two directions it is all the way in both.
    let most = stick.x.abs().max(stick.z.abs());
    let scale = stick.length().min(1.0) / most.max(1e-3);
    let [side, ahead] = [stick.x, stick.z].map(|part| {
        // A thumb that means straight ahead is never quite straight.
        let part = part * scale;
        ((part.abs() - SLACK).max(0.0) / (1.0 - SLACK)).copysign(part)
    });
    // The faster it goes the less it steers, so it neither slides nor tips.
    let lock = (WHEELBASE * CORNERING / (speed * speed).max(1.0))
        .atan()
        .min(LOCK);
    // It slows down for a sharp turn.
    let ease = 1.0 - 0.55 * side.abs();
    let pedal = if ahead < 0.0 {
        ahead * ease * REVERSE
    } else {
        // Pushed to a side it does not drive off, but if it moves it rolls on through a turn.
        let roll = if speed > 1.0 {
            speed * 0.75 / DRIVE
        } else {
            0.0
        };
        (ahead * ease).max(roll.min(ROLL * side.abs()))
    };
    (side * lock, pedal)
}

/// How fast a wheel rolls as a share of the car's speed while the front ones are turned by
/// `lock`: the outer wheels go the longer way round. `at` is where it sits on the car.
pub fn round(lock: f32, at: Vec3) -> f32 {
    let bend = lock.tan() / WHEELBASE;
    Vec2::new(1.0 - bend * at.x, bend * (at.z + WHEELBASE / 2.0)).length()
}

/// Whether a car that goes at `speed` must brake to change it by `short`.
pub fn slows(short: f32, speed: f32) -> bool {
    short * speed < 0.0 && short.abs() > 0.5 && speed.abs() > 0.3
}

/// How a walker moves, but for what stands in its way.
#[derive(Clone, Copy, Debug)]
pub struct Gait {
    pub body: usize,
    /// Where it is told to go.
    pub to: Vec3,
    pub turn: Quat,
    /// How fast it falls, below 0.
    pub fall: f32,
}

impl Gait {
    pub fn new(body: usize) -> Self {
        Self {
            body,
            to: Vec3::ZERO,
            turn: Quat::IDENTITY,
            fall: 0.0,
        }
    }

    /// The velocity it wants, and which way it then faces.
    pub fn stride(&mut self, dt: f32, gravity: f32) -> Vec3 {
        let stride = self.to.with_y(0.0).clamp_length_max(1.0) * WALK;
        if stride.length() > 0.2 {
            let ahead = Quat::from_rotation_y(stride.x.atan2(stride.z));
            self.turn = self.turn.slerp(ahead, (dt * 12.0).min(1.0));
        }
        self.fall = (self.fall - gravity * dt).clamp(-25.0, 25.0);
        stride.with_y(self.fall)
    }
}

/// The wind `time` seconds after a flat scene began, in m/s: gusts to either side.
pub fn breeze(time: f32) -> Vec3 {
    Vec3::X * (9.0 * (time * 0.5).cos() + 3.0 * (time * 2.3).sin())
}

/// The same for a 3D scene, where it also turns.
pub fn wind(time: f32) -> Vec3 {
    let speed = 9.0 + 3.5 * (time * 0.8).sin() + 1.5 * (time * 2.7).sin();
    Quat::from_rotation_y((time * 0.25).sin() * 0.9) * Vec3::X * speed
}
