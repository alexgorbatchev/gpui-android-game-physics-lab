//! What moves the truck: 18 tires, air brakes, an engine that is slow to pull, and the plate
//! the trailer rests on. All of it ends up as pushes on two bodies, which the engine moves.
//!
//! Each tire is a brush: it bends where it touches the ground until that takes more grip than
//! it has. Bent tires hold the truck still, make it rock when it stops, and let the four axles
//! that cannot steer scrub sideways in a tight turn.

use bevy::math::{Quat, Vec2, Vec3, vec3};

use crate::{
    scene::semi::{
        self, DRIVES_Z, DUAL_X, PLATE, Part, RADIUS, STEER_X, STEER_Z, TANDEM, TANDEM_Z, WHEELBASE,
    },
    worlds::World,
};

const EARTH: f32 = 9.8;
/// The furthest the front wheels turn, in radians, and how fast they do, in radians a second.
pub const LOCK: f32 = 0.8;
const SWIVEL: f32 = 0.75;
/// The fastest it goes ahead and back, in m/s.
const FASTEST: [f32; 2] = [4.6, 1.8];
/// How soon it reaches a speed and loses it without brakes, in m/s².
const PICKUP: f32 = 0.55;
const COAST: f32 = 0.4;
/// The engine's hardest pull, and how hard it holds back, in newtons.
const PULL: f32 = 95_000.0;
const HOLD: f32 = 7_000.0;
/// How hard the brakes and the tires' own drag stop it, as a share of its weight.
const BRAKES: f32 = 0.5;
const DRAG: f32 = 0.008;
/// How long air takes to reach the brakes and to leave them, in seconds, on the tractor and
/// at the far end of the trailer.
const AIR: [[f32; 2]; 2] = [[0.16, 0.3], [0.32, 0.45]];
/// How far a tire bends sideways and along, in newtons a meter.
const BEND: f32 = 260_000.0;
/// How far a tire rolls until it has bent as far as it will, in meters.
const SETTLE: f32 = 0.5;
/// How much a tire grips for each of the world's own friction.
const GRIP: f32 = 1.25;
/// How far the springs give under the truck's own weight, in meters.
const SAG: f32 = 0.07;
/// How stiff the plate under the trailer is, in newtons a meter, how far its edges are to
/// either side, and how much it resists turning, in newton meters.
const EDGE: f32 = 1_400_000.0;
const REACH: f32 = 0.45;
const GREASE: f32 = 4_000.0;
/// How far the trailer folds before it meets the cab, in radians, and how hard that stops it.
pub const FOLD: f32 = 1.5;
const STOP: f32 = 1_800_000.0;

/// What the driver does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// All the way to the left is 1, and to the right −1.
    pub wheel: f32,
    /// Both from 0 to 1.
    pub throttle: f32,
    pub brake: f32,
    pub gear: Gear,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gear {
    Ahead,
    #[default]
    Neutral,
    Back,
    /// Out of gear, with the brakes set.
    Park,
}

struct Tire {
    trailer: bool,
    x: f32,
    z: f32,
    /// What it carries when the truck stands still, in newtons.
    load: f32,
    /// How far it is bent, ahead and to the left, in meters.
    bent: Vec2,
    steer: f32,
    roll: f32,
    lift: f32,
}

impl Tire {
    fn driven(&self) -> bool {
        !self.trailer && self.z < 1.0
    }

    fn steered(&self) -> bool {
        self.z > 1.0
    }
}

/// How the truck moves now, for the player and the renderer.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    /// Ahead, in m/s.
    pub speed: f32,
    /// How far the trailer is folded: 0 when straight, and above 0 with its nose turned left
    /// of the tractor's.
    pub fold: f32,
    /// It is folded all the way.
    pub jammed: bool,
}

pub struct Drive {
    pub tractor: usize,
    pub trailer: usize,
    tires: Vec<Tire>,
    /// How far the front wheels are turned, in radians.
    pub lock: f32,
    /// The speed the engine is after.
    after: f32,
    /// How far the brakes are on, on the tractor and the trailer.
    air: [f32; 2],
    /// How far the plate's grease has given.
    twist: f32,
    /// Where both parts were one step ago. How fast a tire slips is told from that, for an
    /// engine's own speeds hold a trace of the pushes it has yet to answer.
    before: Option<[(Vec3, Quat); 2]>,
    pub state: State,
    /// What both weigh together, in kilograms.
    mass: f32,
}

fn level(way: Vec3) -> Vec3 {
    way.with_y(0.0).normalize_or(Vec3::Z)
}

fn heading(turn: Quat) -> f32 {
    let way = turn * Vec3::Z;
    way.x.atan2(way.z)
}

/// The same angle, between −π and π.
pub fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

impl Drive {
    pub fn new(tractor: usize, trailer: usize) -> Self {
        let (cab, cab_z) = Part::Tractor.weight();
        let (van, van_z) = Part::Trailer.weight();
        // The trailer lies on its axles and on the plate, and the plate on the tractor's.
        let tandem = van * van_z / TANDEM;
        let plate = van - tandem;
        let middle = (DRIVES_Z[0] + DRIVES_Z[1]) / 2.0;
        let front = (cab * (cab_z - middle) - plate * middle) / (STEER_Z - middle);
        let drives = cab + plate - front;
        let mut tires = Vec::new();
        let mut axle = |trailer: bool, z: f32, across: &[f32], load: f32| {
            for side in [-1.0, 1.0] {
                tires.extend(across.iter().map(|x| Tire {
                    trailer,
                    x: side * x,
                    z,
                    load: load * EARTH / (across.len() * 2) as f32,
                    bent: Vec2::ZERO,
                    steer: 0.0,
                    roll: 0.0,
                    lift: 0.0,
                }));
            }
        };
        axle(false, STEER_Z, &[STEER_X], front);
        for z in DRIVES_Z {
            axle(false, z, &DUAL_X, drives / 2.0);
        }
        for z in TANDEM_Z {
            axle(true, z, &DUAL_X, tandem / 2.0);
        }
        Self {
            tractor,
            trailer,
            tires,
            lock: 0.0,
            after: 0.0,
            air: [0.0; 2],
            twist: 0.0,
            before: None,
            state: State::default(),
            mass: cab + van,
        }
    }

    /// Whether the brakes are on far enough to light the lamps.
    pub fn braking(&self) -> bool {
        self.air[1] > 0.04
    }

    pub fn tires(&self) -> [semi::Tire; 18] {
        std::array::from_fn(|k| {
            let tire = &self.tires[k];
            semi::Tire {
                trailer: tire.trailer,
                at: vec3(tire.x, RADIUS - tire.lift, tire.z),
                steer: tire.steer,
                roll: tire.roll,
            }
        })
    }

    /// Pushes the truck for one step of `dt` seconds.
    pub fn step(&mut self, world: &mut dyn World, to: Controls, dt: f32, gravity: f32) {
        let grip = world.friction() * GRIP;
        let poses = [self.tractor, self.trailer].map(|body| world.pose(body));
        let before = self.before.replace(poses).unwrap_or(poses);
        let drift = |part: usize, at: Vec3| {
            let place = |(middle, turn): (Vec3, Quat)| middle + turn * at;
            (place(poses[part]) - place(before[part])) / dt
        };
        let speed = drift(0, Vec3::ZERO).dot(level(poses[0].1 * Vec3::Z));
        self.steer(to.wheel, dt);
        self.breathe(to, dt);
        let pull = self.pull(to, speed, dt);
        let driven = self.tires.iter().filter(|tire| tire.driven()).count() as f32;
        // Pushes come after all have been worked out, so that each sees the same truck.
        let mut pushes: Vec<(usize, Vec3, Vec3)> = Vec::with_capacity(24);
        for tire in &mut self.tires {
            let part = usize::from(tire.trailer);
            let (at, turn) = poses[part];
            let body = [self.tractor, self.trailer][part];
            let foot = vec3(tire.x, 0.0, tire.z);
            let spot = at + turn * foot;
            let drift = drift(part, foot);
            tire.lift = spot.y;
            // Springs, which never pull it down.
            let mass = tire.load / EARTH;
            let stiff = tire.load / SAG;
            let damp = 0.7 * (stiff * mass).sqrt();
            let load = (tire.load - stiff * spot.y - damp * drift.y).clamp(0.0, 4.0 * tire.load);
            let way = level(turn * Quat::from_rotation_y(tire.steer) * Vec3::Z);
            let side = Vec3::Y.cross(way);
            let slip = Vec2::new(drift.dot(way), drift.dot(side));
            tire.roll += slip.x * dt / RADIUS;

            let damp = 0.9 * (BEND * mass).sqrt();
            let brake = tire.load * (DRAG + BRAKES * self.air[part]);
            let was = tire.bent;
            // Along, the tread gives until it takes more than the brakes do to turn the wheel.
            tire.bent.x = (was.x + slip.x * dt).clamp(-brake / BEND, brake / BEND);
            // To the side, new tread that comes down straight takes the place of what is bent.
            tire.bent.y = (was.y + slip.y * dt) / (1.0 + slip.x.abs() * dt / SETTLE);
            let force = -(tire.bent * BEND + (tire.bent - was) / dt * damp);
            let mut force = Vec2::new(force.x.clamp(-brake, brake), force.y);
            if tire.driven() {
                force.x += pull / driven;
            }
            let most = grip * load;
            let share = most / force.length().max(1.0);
            if share < 1.0 {
                force *= share;
                tire.bent *= share.max(0.2);
            }
            let push = way * force.x + side * force.y + Vec3::Y * load;
            pushes.push((body, push, spot.with_y(0.0)));
        }
        self.couple(poses, before, dt, gravity, &mut pushes);
        for (body, push, at) in pushes {
            world.shove(body, push * dt, at);
        }
        self.state.speed = speed;
    }

    fn steer(&mut self, wheel: f32, dt: f32) {
        let want = wheel.clamp(-1.0, 1.0) * LOCK;
        self.lock += (want - self.lock).clamp(-SWIVEL * dt, SWIVEL * dt);
        // The wheel on the inside turns further, for both go around the same point.
        let slope = self.lock.tan();
        for tire in self.tires.iter_mut().filter(|tire| tire.steered()) {
            tire.steer = (WHEELBASE * slope / (WHEELBASE - tire.x * slope)).atan();
        }
    }

    /// Lets air into the brakes and out of them.
    fn breathe(&mut self, to: Controls, dt: f32) {
        let want = if to.gear == Gear::Park { 1.0 } else { to.brake };
        for (air, [fill, spill]) in self.air.iter_mut().zip(AIR) {
            let slow = if want > *air { fill } else { spill };
            *air += (want - *air) * (1.0 - (-dt / slow).exp());
        }
    }

    /// How hard the engine turns the wheels, in newtons ahead.
    fn pull(&mut self, to: Controls, speed: f32, dt: f32) -> f32 {
        let (way, most) = match to.gear {
            Gear::Ahead => (1.0, FASTEST[0]),
            Gear::Back => (-1.0, FASTEST[1]),
            Gear::Neutral | Gear::Park => {
                self.after = 0.0;
                return 0.0;
            }
        };
        let along = speed * way;
        let want = to.throttle * most;
        self.after += (want - self.after).clamp(-COAST * dt, PICKUP * dt);
        if to.brake > 0.02 {
            // The clutch is out.
            self.after = self.after.min(along.max(0.0));
            return 0.0;
        }
        // It does not run away from a truck that something holds up.
        self.after = self.after.min(along.max(0.0) + 0.9);
        let force = 3.0 * self.mass * (self.after - along);
        way * force.clamp(-HOLD, PULL)
    }

    /// The plate keeps the trailer from leaning on its own, its grease resists turning, and the
    /// cab stops the trailer that folds too far.
    fn couple(
        &mut self,
        poses: [(Vec3, Quat); 2],
        before: [(Vec3, Quat); 2],
        dt: f32,
        gravity: f32,
        pushes: &mut Vec<(usize, Vec3, Vec3)>,
    ) {
        let bodies = [self.tractor, self.trailer];
        let nose = level(poses[0].1 * Vec3::Z);
        let fold = wrap(heading(poses[1].1) - heading(poses[0].1));
        let rate = wrap(fold - self.state.fold) / dt;
        let grease = GREASE * (gravity / EARTH).abs();
        // A tenth of a degree takes up all the grease can hold.
        self.twist = (self.twist + rate * dt).clamp(-0.002, 0.002);
        let mut torque = -grease * self.twist / 0.002;
        let over = fold.abs() - FOLD;
        self.state.jammed = over > -0.01;
        self.state.fold = fold;
        if over > 0.0 {
            torque -= fold.signum() * STOP * over + 60_000.0 * rate.clamp(-1.0, 1.0);
        }
        for side in [-1.0, 1.0] {
            let edge = vec3(side * REACH, PLATE, 0.0);
            let spot = poses[0].0 + poses[0].1 * edge;
            // The trailer's own edge is wherever the trailer is turned, so ask how high it is
            // over this one.
            let gap = |[tractor, trailer]: [(Vec3, Quat); 2]| {
                let up = trailer.1 * Vec3::Y;
                let from = tractor.0 + tractor.1 * edge - (trailer.0 + up * PLATE);
                -from.dot(up) / up.y.max(0.5)
            };
            let (now, was) = (gap(poses), gap(before));
            let press = -(EDGE * now + 45_000.0 * (now - was) / dt);
            // Turned to the left, the left edge of the trailer goes back.
            let turn = nose * (torque / (2.0 * REACH) * -side);
            let push = Vec3::Y * press + turn;
            pushes.push((bodies[1], push, spot));
            pushes.push((bodies[0], -push, spot));
        }
    }
}
