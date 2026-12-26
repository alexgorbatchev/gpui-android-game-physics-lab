//! What the engines share about cars, walkers and wind.

use bevy::math::{Quat, Vec2, Vec3};

use crate::scene::truck::{self, Truck};

/// The furthest front wheels turn, in radians.
const LOCK: f32 = 0.6;
/// From the front axle to the rear one, in meters.
pub const WHEELBASE: f32 = 2.0 * truck::HALF_BASE;
/// How hard a car corners, in m/s². Its tires hold a little more.
const CORNERING: f32 = 10.0;
/// Base speed for steering and throttle, in m/s.
const DRIVE: f32 = 10.0;
/// What full throttle adds to it.
const BOOST: f32 = 4.0;
/// How much of the throttle a sharp turn takes away, as a share.
const EASE: f32 = 0.55;
/// The top speed in reverse, as a share of DRIVE.
const REVERSE: f32 = 0.5;
/// How fast a car rolls on in a turn without throttle at most, as a share of DRIVE.
const ROLL: f32 = 0.45;
/// How far a stick is pushed before it counts, as a share of the whole way.
const SLACK: f32 = 0.14;
/// A walker's top speed, in m/s.
pub const WALK: f32 = 4.5;
/// How tall a step a walker climbs, in an engine whose walkers climb.
pub const STEP: f32 = 0.45;

/// Front wheel angle (positive to the left) and throttle (negative in reverse).
/// The driver pushes `stick` ahead along z and to the left along x.
pub fn drive(speed: f32, stick: Vec3) -> (f32, f32) {
    // A stick goes round in a circle. Halfway between two directions it is all the way in both.
    let most = stick.x.abs().max(stick.z.abs());
    let scale = stick.length().min(1.0) / most.max(1e-3);
    let [side, ahead] = [stick.x, stick.z].map(|part| {
        // A thumb that means straight ahead is never quite straight.
        let part = part * scale;
        ((part.abs() - SLACK).max(0.0) / (1.0 - SLACK)).copysign(part)
    });
    let lock = most_lock(speed);
    // It slows down for a sharp turn.
    let ease = 1.0 - EASE * side.abs();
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

/// How to hold the stick at `speed` so that `drive` turns the front wheels by `angle` and goes
/// for `goal`, in m/s, or as near to that as it gets.
pub fn hold(speed: f32, angle: f32, goal: f32) -> Vec3 {
    let side = (angle / most_lock(speed)).clamp(-1.0, 1.0);
    let pedal = if goal > 0.5 * DRIVE {
        // The top half of the throttle has the extra power.
        (goal + BOOST) / (DRIVE + 2.0 * BOOST)
    } else {
        goal / DRIVE
    };
    let ahead = (pedal / (1.0 - EASE * side.abs())).clamp(-1.0, 1.0);
    let past = |part: f32| match part {
        0.0 => 0.0,
        part => (part.abs() * (1.0 - SLACK) + SLACK).copysign(part),
    };
    let to = Vec3::new(past(side), 0.0, past(ahead));
    // From the square back to the circle that a stick goes round in.
    to.normalize_or_zero() * to.abs().max_element()
}

/// The faster it goes the less it steers, so it neither slides nor tips.
fn most_lock(speed: f32) -> f32 {
    (WHEELBASE * CORNERING / (speed * speed).max(1.0))
        .atan()
        .min(LOCK)
}

/// The same six actuators in both engines. The wheel bodies turn freely on their own
/// bearings. The two steering servos move only the front knuckles.
pub struct Motors {
    pub chassis: usize,
    pub spin: [usize; 4],
    pub steer: [usize; 2],
    pub to: Vec3,
    lock: f32,
}

pub struct Targets {
    pub angles: [f32; 2],
    pub rates: [f32; 4],
    pub braking: bool,
    /// Added torque at each wheel, in newton meters.
    pub extra_torque: f32,
}

impl Motors {
    pub fn new(truck: &Truck) -> Self {
        Self {
            chassis: truck.chassis,
            spin: truck.spin,
            steer: truck.front.map(|hub| hub.steer),
            to: Vec3::ZERO,
            lock: 0.0,
        }
    }

    pub fn targets(&mut self, dt: f32, speed: f32) -> Targets {
        let (lock, pedal) = drive(speed, self.to);
        self.lock += (lock - self.lock) * (dt * 10.0).min(1.0);
        let bend = self.lock.tan() / WHEELBASE;
        // Ackermann steering. Aim the two front wheels around the same center on the
        // rear axle line, letting the outside wheels cover more ground.
        let path = |k| {
            let at = truck::seat(k);
            Vec2::new(1.0 - bend * at.x, bend * (at.z + truck::HALF_BASE))
        };
        let angles = std::array::from_fn(|k| path(k).to_angle());
        // Save the extra power for the top half of the throttle so a tight turn,
        // a gentle start and reverse all keep their low gearing.
        let boost = (2.0 * pedal - 1.0).max(0.0);
        let target = pedal * DRIVE + BOOST * boost;
        let rates = std::array::from_fn(|k| target * path(k).length() / truck::RADIUS);
        let braking = target == 0.0 || slows(target - speed, speed);
        Targets {
            angles,
            rates,
            braking,
            extra_torque: 24.0 * boost,
        }
    }
}

/// Whether a car that goes at `speed` must brake to change it by `short`.
fn slows(short: f32, speed: f32) -> bool {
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
