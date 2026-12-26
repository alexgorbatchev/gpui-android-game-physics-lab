//! What the engines share about cars, walkers and wind.

use bevy::math::{Quat, Vec2, Vec3};

use crate::scene::truck::{self, Truck};

/// The furthest front wheels turn, in radians.
const LOCK: f32 = 0.6;
/// From the front axle to the rear one, in meters.
pub const WHEELBASE: f32 = 2.0 * truck::HALF_BASE;
/// How a truck is geared.
#[derive(Clone, Copy, Debug)]
pub struct Gear {
    /// How hard it corners, in m/s². Its tires hold a little more.
    cornering: f32,
    /// Base speed for steering and throttle, in m/s.
    drive: f32,
    /// What full throttle adds to it.
    boost: f32,
    /// How much of the throttle a sharp turn takes away, as a share.
    ease: f32,
    /// The top speed in reverse, in m/s.
    reverse: f32,
    /// How fast it rolls on in a turn without throttle at most, in m/s.
    roll: f32,
    /// Added torque at each wheel, in newton meters: always, at full throttle, and to brake.
    pull: f32,
    kick: f32,
    bite: f32,
    /// How quickly the front wheels follow the stick, a second.
    quick: f32,
    /// How far a stick is pushed to a side before it counts, as a share of the whole way.
    slack: f32,
    /// How hard it brakes once the stick is let go of, as a share of all its brakes.
    coast: f32,
    /// Whether it is helped to stay on its course.
    steady: bool,
}

/// For climbing about among crates.
const CRAWL: Gear = Gear {
    cornering: 10.0,
    drive: 10.0,
    boost: 4.0,
    ease: 0.55,
    reverse: 5.0,
    roll: 4.5,
    pull: 0.0,
    kick: 24.0,
    bite: 0.0,
    quick: 10.0,
    slack: SLACK,
    coast: 1.0,
    steady: false,
};
/// For a race track.
pub const RACE: Gear = Gear {
    cornering: 26.0,
    drive: 16.0,
    boost: 8.0,
    ease: 0.25,
    reverse: 6.0,
    roll: 10.0,
    pull: 24.0,
    kick: 24.0,
    bite: 34.0,
    quick: 30.0,
    slack: 0.08,
    coast: 0.4,
    steady: true,
};
/// How quickly a frame in a race takes up the turn that its front wheels ask for, and how quickly
/// it stops sliding to a side, a second.
const TURNS: f32 = 18.0;
const HOLDS: f32 = 18.0;
/// The same for how it comes back onto its wheels when it tips.
const RIGHTS: f32 = 10.0;
/// How far a stick is pushed before it counts, as a share of the whole way.
const SLACK: f32 = 0.14;
/// A walker's top speed, in m/s.
pub const WALK: f32 = 4.5;
/// How tall a step a walker climbs, in an engine whose walkers climb.
pub const STEP: f32 = 0.45;

/// Front wheel angle (positive to the left) and throttle (negative in reverse).
/// The driver pushes `stick` ahead along z and to the left along x.
fn drive(gear: &Gear, speed: f32, stick: Vec3) -> (f32, f32) {
    // A stick goes round in a circle. Halfway between two directions it is all the way in both.
    let most = stick.x.abs().max(stick.z.abs());
    let scale = stick.length().min(1.0) / most.max(1e-3);
    let [side, ahead] = [(stick.x, gear.slack), (stick.z, SLACK)].map(|(part, slack)| {
        // A thumb that means straight ahead is never quite straight.
        let part = part * scale;
        ((part.abs() - slack).max(0.0) / (1.0 - slack)).copysign(part)
    });
    let lock = most_lock(gear, speed);
    // It slows down for a sharp turn.
    let ease = 1.0 - gear.ease * side.abs();
    let pedal = if ahead < 0.0 {
        ahead * ease * gear.reverse / gear.drive
    } else {
        // Pushed to a side it does not drive off, but if it moves it rolls on through a turn.
        let roll = if speed > 1.0 { speed * 0.75 } else { 0.0 };
        (ahead * ease).max(roll.min(gear.roll * side.abs()) / gear.drive)
    };
    (side * lock, pedal)
}

/// How to hold the stick at `speed` so that `drive` turns the front wheels by `angle` and goes
/// for `goal`, in m/s, or as near to that as it gets.
pub fn hold(gear: &Gear, speed: f32, angle: f32, goal: f32) -> Vec3 {
    let side = (angle / most_lock(gear, speed)).clamp(-1.0, 1.0);
    let pedal = if goal > 0.5 * gear.drive {
        // The top half of the throttle has the extra power.
        (goal + gear.boost) / (gear.drive + 2.0 * gear.boost)
    } else {
        goal / gear.drive
    };
    let ahead = (pedal / (1.0 - gear.ease * side.abs())).clamp(-1.0, 1.0);
    let past = |part: f32, slack: f32| match part {
        0.0 => 0.0,
        part => (part.abs() * (1.0 - slack) + slack).copysign(part),
    };
    let to = Vec3::new(past(side, gear.slack), 0.0, past(ahead, SLACK));
    // From the square back to the circle that a stick goes round in.
    to.normalize_or_zero() * to.abs().max_element()
}

/// The faster it goes the less it steers, so it neither slides nor tips.
fn most_lock(gear: &Gear, speed: f32) -> f32 {
    (WHEELBASE * gear.cornering / (speed * speed).max(1.0))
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
    pub wheels: [usize; 4],
    gear: Gear,
    lock: f32,
}

/// How a frame moves.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub at: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
}

pub struct Targets {
    pub angles: [f32; 2],
    pub rates: [f32; 4],
    pub braking: bool,
    /// How much of its torque a wheel may use, as a share.
    pub share: f32,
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
            wheels: truck.wheels,
            gear: if truck.slim { RACE } else { CRAWL },
            lock: 0.0,
        }
    }

    /// What keeps a truck in a race on its course: how much to add to the velocity and the spin
    /// of its frame, with its wheels at `wheels`. Tires alone answer late and drift, which no
    /// thumb can correct in time.
    pub fn steady(&self, dt: f32, frame: Motion, wheels: [Vec3; 4]) -> Option<(Vec3, Vec3)> {
        if !self.gear.steady {
            return None;
        }
        let Motion { at, turn, .. } = frame;
        // Wheels hang down in the air, where nothing helps.
        let bears = |k: usize| {
            let hangs = truck::seat(k).y - (turn.inverse() * (wheels[k] - at)).y;
            (1.0 - (hangs - 0.02) / 0.08).clamp(0.0, 1.0)
        };
        let loaded = (0..4).map(bears).sum::<f32>() / 4.0;
        let [left, up, ahead] = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| turn * axis);
        let speed = frame.velocity.dot(ahead);
        let goal = self.lock.tan() / WHEELBASE * speed;
        let turns = (goal - frame.spin.dot(up)) * (1.0 - (-dt * TURNS).exp());
        // The rear wheels go where they point, and the frame's middle swings out ahead of them.
        let drift = frame.velocity.dot(left) - goal * truck::HALF_BASE;
        let most = self.gear.cornering * dt;
        let slides = (-drift * (1.0 - (-dt * HOLDS).exp())).clamp(-most, most);
        // It never tips over for long, wherever it comes down.
        let rights = |tilt: f32, free: f32, rate: f32| {
            let past = tilt.abs() - free;
            let share = (past / 0.2).clamp(0.0, 1.0) * (1.0 - (-dt * RIGHTS).exp());
            (-(past * RIGHTS).min(5.0).copysign(tilt) - rate) * share
        };
        let roll = rights(left.y.atan2(up.y), 0.2, frame.spin.dot(ahead));
        let nose = rights(
            (-ahead.y).clamp(-1.0, 1.0).asin(),
            0.45,
            frame.spin.dot(left),
        );
        let spin = up * turns * loaded + ahead * roll + left * nose;
        Some((left * slides * loaded, spin))
    }

    pub fn targets(&mut self, dt: f32, speed: f32) -> Targets {
        let (lock, pedal) = drive(&self.gear, speed, self.to);
        self.lock += (lock - self.lock) * (1.0 - (-dt * self.gear.quick).exp());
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
        let target = pedal * self.gear.drive + self.gear.boost * boost;
        let rates = std::array::from_fn(|k| target * path(k).length() / truck::RADIUS);
        let braking = target == 0.0 || slows(target - speed, speed);
        Targets {
            angles,
            rates,
            braking,
            share: if pedal == 0.0 { self.gear.coast } else { 1.0 },
            extra_torque: match braking {
                true => self.gear.bite,
                false => self.gear.pull + self.gear.kick * boost,
            },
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
