//! Crash: cars that crumple, and things to wreck them with. The cars are soft bodies of the
//! app's own, the same with every engine. The engine moves everything else, and the two push
//! each other. A tape keeps the last while, to go back to.

mod bomb;
mod grain;
mod place;
mod plan;
mod road;
mod side;
mod tape;
mod toys;

use std::{
    collections::VecDeque,
    f32::consts::{FRAC_PI_2, PI},
    sync::Arc,
};

use bevy::math::{Quat, Vec2, Vec3, vec3};

use bomb::{Boom, NOOKS};
pub use grain::{Grain, Matter};
use place::{Held, Home, Mark};
pub use plan::{BACK, FAR, Prop, SIDE, Stand, Thing, names};
use plan::{Plan, Plant, Under, plan};
pub use road::{CROSS, CROSSING, HOMES, ROAD, WALK, YARD};
pub use tape::View;
use tape::{Moment, Tape};
use toys::{Aim, HEIGHTS, SHOT, TILTS, Tool, Toy};

use super::{Field, Game, Hud, Key, Reach, Reel, Sight, Sign, Tip, Touch, Wind};
use crate::{
    camera::Orbit,
    crumple::{
        blast,
        car::{self, Car},
        health,
        lattice::lattice,
        make::Make,
        shell::Finish,
        soft::{Block, Form},
    },
    panel::{self, Panel, Row},
    scene::{Body, Dice, Layer, Recipe, Scene, Shape},
};

const REPAIR: usize = 0;
const ACT: usize = 1;
const SLOWLY: usize = 2;
const XRAY: usize = 3;
const STRAIN: usize = 4;
const BRAKE: usize = 5;
const TILT: usize = 6;
const REPORT: usize = 7;
const WEIGH: usize = 8;
const MOVE: usize = 9;
/// Whether a grenade goes off as real ones do, or as in a movie.
const REAL: usize = 13;
const FILM: usize = 14;
/// Extra action toggle/trigger for side-view games (e.g. roof rocket / Boost!, Blow piers!).
const EXTRA: usize = 15;
/// In the panel: which model the cars follow, and which one the player has.
const MODEL: usize = 0;
const VEHICLE: usize = 1;
/// The first of three.
const POWER: usize = 10;

/// How fast time goes in a crash, and how long that lasts after the last hard knock, in
/// seconds of the scene.
const SLOW: f32 = 0.1;
const AFTER: f32 = 0.16;
/// On the street it lasts no longer than this, and then not again for a while.
const SPELL: f32 = 0.18;
const WAKE: f32 = 3.0;
/// How far ahead it looks for what it is about to hit, in seconds.
const SOON: f32 = 0.05;
/// A knock harder than this counts, in g, and so does bending at this many watts.
const HARD: f32 = 9.0;
const BENDS: f32 = 9.0e4;
/// A jolt harder than this, in g, makes the car worked out as in a crash for that long.
const ROUGH: f32 = 2.0;
const FOLDS: f32 = 0.4;
/// A motor stops at a jolt this hard, in g, as fuel is cut off, or this far out of its place.
const CUT: f32 = 20.0;
const LOOSE: f32 = 0.1;
/// How fast the other driver comes, in m/s.
const ONCOMING: f32 = 15.0;
/// How many bits of debris, and pieces of tire marks, there may be at once.
const GRAINS: usize = 7_000;
const SKIDS: usize = 900;
/// How many places bits come off a car at once.
const BITS: usize = 550;
/// How long what fell stays on the ground, in seconds.
const LASTS: f32 = 900.0;
/// How many shots lie around.
const SHOTS: usize = 10;
/// How long a hydrant runs after somebody took it along, in seconds.
const RUNS: f32 = 14.0;

/// What something that joins two bodies is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Steel,
    Yellow,
    Rope,
}

pub struct Crash {
    scene: Scene,
    level: usize,
    pub stand: Stand,
    /// What the player has.
    make: Make,
    pub cars: Vec<Car>,
    pub props: Vec<Prop>,
    pub grains: VecDeque<Grain>,
    /// Tire marks and soot on the ground, each by its corners and how dark these are. `laid` counts all there ever were.
    pub skids: VecDeque<([Vec3; 4], [f32; 4])>,
    pub laid: usize,
    /// Where each wheel of the player's car last left one.
    marks: [Option<[Vec3; 2]>; 4],
    /// Wheels that came off, by body, with the car and the place each is from.
    pub loose: Vec<(usize, usize, usize)>,
    /// Shows what holds the car together instead of its panels, or how far these are bent.
    pub xray: bool,
    pub strain: bool,
    /// The cars only dent, instead of being worked out as a whole.
    light: bool,
    /// Which tab of the report is open.
    report: Option<usize>,
    toy: Toy,
    plants: Vec<Plant>,
    /// Which bodies the player's car ran into.
    met: Vec<bool>,
    shots: VecDeque<usize>,
    /// The last explosion.
    boom: Option<Boom>,
    /// Hydrants that are gone, and when they went.
    leaks: Vec<(Vec3, f32)>,
    tape: Tape,
    /// Slows down for crashes.
    slowly: bool,
    /// How long time went slowly on the street of late, and whether it has done so for now.
    slowed: f32,
    slept: bool,
    share: f32,
    /// Seconds since the last hard knock.
    since: f32,
    /// Seconds since the last jolt that bends anything.
    rough: f32,
    clock: f32,
    /// Nothing moved in the last step.
    still: bool,
    stick: Vec2,
    typed: [bool; 5],
    handbrake: bool,
    begun: bool,
    /// The player turned the eye since the crash.
    turned: bool,
    /// The eye stands beside the car to watch it crash.
    watching: bool,
    /// Which way the car went when that began.
    course: f32,
    /// Where it will be hit. If the player chose that, the spot on the car, and where the car was
    /// when `aim` was worked out.
    aim: Aim,
    mark: Option<Mark>,
    framed: (Vec3, Quat),
    /// The player may move the car, and a finger does.
    moving: bool,
    held: Option<Held>,
    /// Where the player last put it.
    home: Option<Home>,
    /// How far the eye is behind the car after that.
    lag: Vec3,
    /// How much of the machine is in the picture besides the car, from 0 to 1. All of it until it
    /// hit something, and from which side it does.
    wide: f32,
    beside: Vec3,
    /// How far from the eye the ball is that a finger holds.
    reach: Option<f32>,
    /// The car and the node on it that the eye is close to.
    closeup: Option<(usize, usize)>,
    /// The car that the report is about.
    told: usize,
    /// The last knock: how fast the car went, in km/h, and how hard it was, in g.
    impact: Option<(f32, f32)>,
    /// Side-scroller camera focus `(z, y)` and distance `-x` for side-view Crash scenes.
    side_cam: (Vec2, f32),
    start_z: f32,
    fresh: bool,
    dice: Dice,
}

pub fn build(scene: Scene, level: usize) -> (Recipe, Box<dyn Game>) {
    let stand = Stand::of(scene, level);
    let make = Make::default();
    let (recipe, crash) = Crash::new(scene, level, make, plan(stand, make), false);
    (recipe, Box::new(crash))
}

/// A body of the engine as the car meets it.
fn block(body: &Body, at: Vec3, turn: Quat, velocity: Vec3) -> Option<Block> {
    let (half, form, turn) = match body.shape {
        Shape::Cuboid(half) => (half, Form::Box, turn),
        // Its axle lies along x.
        Shape::Wheel(half, r) => (
            vec3(r, half, 0.0),
            Form::Drum,
            turn * Quat::from_rotation_z(-FRAC_PI_2),
        ),
        Shape::Ball(r) => (Vec3::X * r, Form::Ball, turn),
        _ => return None,
    };
    let mut block = Block::new(at, turn, half, form);
    if !body.fixed && !body.guided {
        block.light = 1.0 / mass(body);
    }
    block.velocity = velocity;
    Some(block)
}

/// In kilograms.
fn mass(body: &Body) -> f32 {
    let volume = match body.shape {
        Shape::Cuboid(half) => 8.0 * half.element_product(),
        Shape::Wheel(half, r) => PI * r * r * half * 2.0,
        Shape::Ball(r) => 4.0 / 3.0 * PI * r * r * r,
        _ => 1.0,
    };
    volume * body.density
}

/// The box that a car fills while it is whole.
fn hull(car: &Car) -> Block {
    let size = car.make.figures().size;
    let half = size.with_y(size.y / 2.0);
    let middle = car.at + car.turn * Vec3::Y * half.y;
    Block::new(middle, car.turn, half, Form::Box)
}

impl Crash {
    fn new(scene: Scene, level: usize, make: Make, plan: Plan, light: bool) -> (Recipe, Self) {
        let Plan {
            recipe,
            props,
            cars,
            mut toy,
            plants,
        } = plan;
        let stand = Stand::of(scene, level);
        let build = if stand.crowded() || light && !stand.tears() {
            Car::light
        } else {
            Car::new
        };
        let mut cars: Vec<Car> = cars
            .into_iter()
            .map(|(make, at, turn)| build(make, at, turn))
            .collect();
        if !matches!(stand, Stand::Pileup | Stand::Head) {
            for parked in &mut cars[1..] {
                parked.handbrake = true;
            }
        }
        toy.begin(&mut cars[0]);
        let aim = place::usual(&cars[0], &toy);
        toy.ready(aim);
        if let Toy::Bomb(bomb) = &mut toy {
            bomb.settle(aim, &cars[0]);
            blast::prepare(cars[0].make);
        }
        let mut tape = Tape::default();
        let mut bodies: Vec<(Vec3, Quat)> = recipe
            .bodies
            .iter()
            .map(|body| (body.at, body.turn))
            .collect();
        for (body, at, turn) in toy.places() {
            bodies[body] = (at, turn);
        }
        let first = Moment {
            clock: 0.0,
            seen: 0.0,
            cars: cars.iter().map(Car::shot).collect(),
            bodies: Arc::new(bodies),
            laid: 0,
            hook: toy.hook(),
            speed: 0.0,
            gear: 1,
            rpm: cars[0].drive.rpm(),
        };
        tape.add(first, true);
        let framed = (cars[0].at, cars[0].turn);
        let start = cars[0].at;
        let cam = stand.side_cam(start);
        let side_cam = (cam.start_focus, cam.start_dist);
        let crash = Self {
            scene,
            level,
            stand,
            make,
            cars,
            met: vec![false; props.len()],
            props,
            grains: VecDeque::new(),
            skids: VecDeque::new(),
            laid: 0,
            marks: [None; 4],
            loose: Vec::new(),
            xray: false,
            strain: false,
            light,
            report: None,
            toy,
            plants,
            shots: VecDeque::new(),
            boom: None,
            leaks: Vec::new(),
            tape,
            slowly: true,
            slowed: 0.0,
            slept: false,
            share: 1.0,
            since: 9.0,
            rough: 9.0,
            clock: 0.0,
            still: true,
            stick: Vec2::ZERO,
            typed: [false; 5],
            handbrake: false,
            begun: false,
            turned: false,
            watching: false,
            course: 0.0,
            aim,
            mark: None,
            framed,
            moving: false,
            held: None,
            home: None,
            lag: Vec3::ZERO,
            wide: 1.0,
            beside: -aim.way,
            reach: None,
            closeup: None,
            told: 0,
            impact: None,
            side_cam,
            start_z: start.z,
            fresh: false,
            dice: Dice(0x0BAD_CA5E),
        };
        (recipe, crash)
    }

    /// The blocks that cars meet, and which body each is. The ground is seen to elsewhere, and
    /// what the player hits with comes last.
    fn blocks(&self, field: &Field) -> (Vec<Block>, Vec<usize>) {
        let mut all = (Vec::new(), Vec::new());
        let mover = self.toy.mover();
        let kinematics = self.toy.kinematics();
        for (k, body) in field.bodies.iter().enumerate() {
            let prop = self.props[k];
            if prop == Prop::Ground
                || body.layer == Layer::Ghost
                || mover.is_some_and(|mover| mover.body == k)
            {
                continue;
            }
            let (mut at, mut turn) = field.world.pose(k);
            if at.y < -20.0 {
                continue;
            }
            let mut velocity = if body.fixed {
                Vec3::ZERO
            } else {
                field.world.velocity(k)
            };
            if let Some(&(_, k_at, k_turn, k_vel)) = kinematics.iter().find(|&&(id, ..)| id == k) {
                (at, turn, velocity) = (k_at, k_turn, k_vel);
            }
            if let Some(mut block) = block(body, at, turn, velocity) {
                block.road = matches!(prop, Prop::Ramp | Prop::Deck | Prop::Cliff);
                all.0.push(block);
                all.1.push(k);
            }
        }
        for plant in self.plants.iter().filter(|plant| !plant.loose) {
            if let Some(j) = all.1.iter().position(|&k| k == plant.body) {
                // It is as hard to move as what holds it, so that about 4 m/s break it off.
                all.0[j].light = 1.0 / (plant.bears * 0.004);
                all.0[j].velocity = Vec3::ZERO;
            }
        }
        if let Some(mover) = mover.filter(|_| !self.toy.hauls())
            && let Some(mut block) = block(
                &field.bodies[mover.body],
                mover.at,
                mover.turn,
                mover.velocity,
            )
        {
            block.light = if mover.loose { 1.0 / mover.mass } else { 0.0 };
            all.0.push(block);
            all.1.push(mover.body);
        }
        all
    }

    /// Whether something is about to hit the player's car, or the other way around.
    fn looms(&self, blocks: &[Block], bodies: &[usize]) -> bool {
        let car = &self.cars[0];
        // What comes flying.
        let hull = hull(car);
        let comes = |block: &Block| {
            let way = block.velocity - car.velocity;
            let radius = block.half.x.min(0.5);
            way.length() > 2.5
                && way.dot(car.at - block.at) > 0.0
                && [0.35, 0.7, 1.0]
                    .iter()
                    .any(|&share| hull.out(block.at + way * SOON * share, radius).is_some())
        };
        let mover = self.toy.mover().map(|mover| mover.body);
        let flies = |k: usize| self.props[k] == Prop::Shot || mover == Some(k);
        if blocks
            .iter()
            .zip(bodies)
            .any(|(block, &k)| flies(k) && comes(block))
        {
            return true;
        }
        let speed = car.velocity.length();
        if speed < 5.0 {
            return false;
        }
        let way = car.velocity / speed;
        let long = (car.turn.inverse() * way).abs();
        // From its middle to its end, whichever goes ahead.
        let size = car.make.figures().size;
        let reach = (long.x * size.x + long.z * size.z).max(1.0);
        let nose = car.at + car.turn * Vec3::Y * 0.6 + way * (reach - 0.6);
        let to = nose + car.velocity * SOON;
        let floor = match self.stand {
            Stand::Drop(Under::Car) => 1.6,
            Stand::Drop(Under::Posts) => 1.0,
            _ => 0.05,
        };
        let falls = car.velocity.y < -4.5 && car.low() + car.velocity.y * SOON < floor;
        let others = self.cars[1..].iter().map(self::hull);
        let hits = |block: &Block| {
            block.light < 0.03
                && [nose, to].iter().any(|&at| {
                    block
                        .out(at, 0.45)
                        .is_some_and(|(out, _)| out.dot(way) < -0.55)
                })
        };
        // The road is no obstacle, and what stands along a street is none to speak of.
        let soft = |k: &usize| matches!(self.props[*k], Prop::Ramp | Prop::Street(_));
        let mut stand = blocks.iter().zip(bodies).filter(|(_, k)| !soft(k));
        falls || stand.any(|(block, _)| hits(block)) || others.into_iter().any(|block| hits(&block))
    }

    fn grain(&mut self, matter: Matter, at: Vec3, velocity: Vec3, life: f32, size: f32) {
        let cap = if self.stand.crowded() { 2_200 } else { GRAINS };
        if self.grains.len() >= cap {
            self.grains.pop_front();
        }
        let luck = self.dice.spread(0.5) + 0.5;
        self.grains.push_back(Grain {
            matter,
            at,
            velocity,
            born: self.clock,
            life: life * (0.6 + 0.8 * luck),
            size: size * (0.6 + 0.8 * luck),
            luck,
        });
    }

    fn anywhere(&mut self, reach: f32) -> Vec3 {
        let dice = &mut self.dice;
        vec3(dice.spread(reach), dice.spread(reach), dice.spread(reach))
    }

    /// Sends off what breaks, scrapes and burns.
    fn scatter(&mut self) {
        for which in 0..self.cars.len() {
            let car = &mut self.cars[which];
            let sparks = std::mem::take(&mut car.sparks);
            let bits = std::mem::take(&mut car.bits);
            for &(at, velocity) in sparks.iter().take(14) {
                let up = self.dice.spread(0.5) + 0.8;
                let velocity = velocity * 0.75 + self.anywhere(1.3) + Vec3::Y * up;
                self.grain(Matter::Spark, at, velocity, 0.35, 0.012);
            }
            // All windows at once would leave no room for anything else.
            let crowded = self.stand.crowded();
            let skips = bits.len() / BITS + 1;
            for (at, velocity, finish) in bits.into_iter().step_by(skips) {
                let (matter, count, off, throw, size) = match finish {
                    Finish::Glass => (
                        Matter::Glass,
                        if crowded { 1 } else { 4 },
                        0.03,
                        1.1,
                        0.0062,
                    ),
                    Finish::Windshield => (Matter::Glass, 1, 0.02, 0.9, 0.003),
                    Finish::Brakelight => (Matter::Plastic(0xb0_10_12), 1, 0.05, 1.6, 0.016),
                    Finish::Signal => (Matter::Plastic(0xe0_78_10), 1, 0.05, 1.6, 0.014),
                    _ => (Matter::Plastic(0xc8_d2_d8), 1, 0.06, 1.6, 0.018),
                };
                for _ in 0..count {
                    let (off, throw) = (self.anywhere(off), self.anywhere(throw));
                    self.grain(matter, at + off, velocity * 0.85 + throw, LASTS, size);
                }
            }
            let car = &self.cars[which];
            // Fire leaves nothing that could steam.
            let burnt = self.boom.is_some_and(|boom| boom.film);
            if !car.runs && !burnt && !car.asleep && self.dice.spread(0.5) > 0.1 {
                let motor = car.at + car.turn * car.make.figures().grow(vec3(0.0, 0.8, 1.6));
                let drift = self.anywhere(0.35) + Vec3::Y * 0.7;
                let at = motor + self.anywhere(0.3);
                self.grain(Matter::Steam, at, drift, 2.4, 0.34);
            }
            for k in 0..4 {
                let wheel = self.cars[which].wheels[k];
                if let Some(foot) = wheel.foot
                    && !self.cars[which].asleep
                    && wheel.slip > 3.5
                    && self.dice.spread(0.5) > 0.0
                {
                    let drift = self.anywhere(0.5) + Vec3::Y * 0.3;
                    self.grain(Matter::Smoke, foot + Vec3::Y * 0.1, drift, 0.9, 0.3);
                }
            }
        }
        for k in 0..self.leaks.len() {
            let (at, since) = self.leaks[k];
            let left = 1.0 - (self.clock - since) / RUNS;
            if left <= 0.0 {
                continue;
            }
            for _ in 0..3 {
                let up = Vec3::Y * (8.5 * left.sqrt() + self.dice.spread(0.6));
                let throw = self.anywhere(0.55).with_y(0.0) + up;
                self.grain(Matter::Water, at, throw, 1.7, 0.075);
            }
        }
        // As long as one can go back to when it was there.
        let first = self.tape.first().map_or(0.0, |moment| moment.clock);
        self.grains.retain(|grain| first < grain.born + grain.life);
    }

    /// Lays tire marks.
    fn mark(&mut self) {
        let car = &self.cars[0];
        for k in 0..4 {
            let wheel = &car.wheels[k];
            let Some(foot) = wheel.foot.filter(|_| wheel.slip > 1.2 && !wheel.lost) else {
                self.marks[k] = None;
                continue;
            };
            let (hub, turn, velocity) = car.hub(k);
            if (hub - foot).normalize_or_zero().y < 0.7 {
                // It rubs on a wall.
                self.marks[k] = None;
                continue;
            }
            let along = velocity.with_y(0.0).normalize_or(Vec3::Z);
            let wide =
                car.make.figures().tread * 0.8 * (0.5 + 0.5 * (turn * Vec3::Z).dot(along).abs());
            let side = along.cross(Vec3::Y) * wide;
            let edge = [foot - side, foot + side].map(|at| at + Vec3::Y * 0.014);
            if let Some([a, b]) = self.marks[k] {
                if a.distance(edge[0]) < 0.12 {
                    continue;
                }
                let dark = (wheel.slip / 7.0).clamp(0.25, 0.75);
                self.skids.push_back(([a, b, edge[1], edge[0]], [dark; 4]));
                self.laid += 1;
                if self.skids.len() > SKIDS {
                    self.skids.pop_front();
                }
            }
            self.marks[k] = Some(edge);
        }
    }

    /// Drives the car that comes the other way: at the player, as straight as it can.
    fn oncoming(&mut self) {
        if self.stand != Stand::Head || !self.begun {
            return;
        }
        let to = self.cars[0].at;
        let car = &mut self.cars[1];
        if car.jolt > HARD || !car.runs {
            car.stick = Vec2::ZERO;
            car.handbrake = true;
            return;
        }
        let off = car.turn.inverse() * (to - car.at);
        let aim = if off.z > 9.0 { off.x / off.z } else { 0.0 };
        let gas = ((ONCOMING - car.speed()) * 0.4).clamp(-0.4, 1.0);
        car.stick = Vec2::new((-aim * 4.0).clamp(-0.6, 0.6), gas);
    }

    /// Lets go of what was pushed too hard, and puts back what was not.
    fn uproot(&mut self, field: &mut Field, blocks: &[Block], bodies: &[usize], dt: f32) {
        let mut gone: Vec<(usize, Vec3)> = Vec::new();
        for plant in self.plants.iter().filter(|plant| !plant.loose) {
            let block = bodies.iter().position(|&k| k == plant.body);
            let block = block.map(|j| &blocks[j]);
            let own = field.world.velocity(plant.body);
            if let Some(block) = block.filter(|block| block.push.length() > plant.bears * dt) {
                gone.push((plant.group, block.velocity));
            } else if own.length() > 2.5 {
                // Something else hit it.
                gone.push((plant.group, own));
            }
        }
        for plant in &mut self.plants {
            if plant.loose {
                continue;
            }
            let Some(&(_, velocity)) = gone.iter().find(|(group, _)| *group == plant.group) else {
                let (at, turn) = field.world.pose(plant.body);
                if at.distance(plant.at) > 0.002 || turn.angle_between(plant.turn) > 0.004 {
                    field.world.place(plant.body, plant.at, plant.turn);
                }
                continue;
            };
            plant.loose = true;
            field
                .world
                .push(plant.body, velocity.clamp_length_max(24.0));
            if self.props[plant.body] == Prop::Street(Thing::Hydrant) {
                self.leaks.push((plant.at.with_y(0.1), self.clock));
            }
        }
        for (group, velocity) in gone {
            let Some(plant) = self.plants.iter().find(|plant| plant.body == group) else {
                continue;
            };
            let at = plant.at;
            let Prop::Street(thing) = self.props[group] else {
                continue;
            };
            if thing.wooden() {
                for _ in 0..16 {
                    let off = self.anywhere(0.12) + Vec3::Y * self.dice.spread(0.3);
                    let throw = velocity * 0.6 + self.anywhere(2.2) + Vec3::Y * 1.2;
                    let from = (at + off).with_y((at.y * 0.6 + off.y).max(0.05));
                    self.grain(Matter::Splinter, from, throw, LASTS, 0.055);
                }
            }
        }
    }

    fn fire(&mut self, field: &mut Field, at: Vec3, velocity: Vec3) {
        let mut body = Body::new(Shape::Ball(SHOT), at);
        body.density = 7_800.0;
        body.velocity = velocity;
        body.bounce = Some(0.2);
        body.drag = 0.5;
        let shot = field.add(body);
        field.world.push(shot, velocity);
        self.props.push(Prop::Shot);
        self.met.push(false);
        self.shots.push_back(shot);
        if self.shots.len() > SHOTS
            && let Some(old) = self.shots.pop_front()
        {
            field.remove(old);
        }
        field.thump(0.5);
        for _ in 0..14 {
            let drift = velocity * 0.05 + self.anywhere(0.9) + Vec3::Y * 0.3;
            self.grain(Matter::Smoke, at, drift, 1.6, 0.34);
        }
    }

    fn lean(&self) -> Vec2 {
        if !self.stand.drives() {
            return Vec2::ZERO;
        }
        let [up, down, left, right, _] = self.typed.map(|on| f32::from(u8::from(on)));
        (self.stick + Vec2::new(right - left, up - down)).clamp(Vec2::NEG_ONE, Vec2::ONE)
    }

    /// Whether the player's car hit something hard since it was last whole.
    pub fn hit(&self) -> bool {
        self.impact.is_some()
    }

    /// Whether nothing in the crash scene is moving, animating, or being played back.
    pub fn is_idle(&self) -> bool {
        if self.tape.past.is_some_and(|past| past.plays) {
            return false;
        }
        if self.tape.past.is_some() {
            return true;
        }
        if !self.still
            || self.held.is_some()
            || self.lean() != Vec2::ZERO
            || self.lag.length_squared() > 1e-6
            || self.burning()
            || !self.cars.iter().all(|car| car.asleep)
            || self
                .leaks
                .iter()
                .any(|&(_, since)| self.clock - since < RUNS)
        {
            return false;
        }
        if self
            .grains
            .iter()
            .any(|g| self.clock >= g.born && self.clock < g.born + g.life && g.flies(self.clock))
        {
            return false;
        }
        // Check toy activity: if a toy is active (not waiting/resting) or wide/beside is still
        // easing, keep ticking.
        let target_wide = f32::from(u8::from(self.toy.waits() && self.impact.is_none()));
        if (self.wide - target_wide).abs() > 1e-3
            || (self.beside + self.aim.way).length_squared() > 1e-5
        {
            return false;
        }
        self.toy.resting()
    }

    /// What to draw, `blend` of the way from the last step but one to the last.
    pub fn seen(&self, blend: f32) -> View<'_> {
        self.tape
            .view(blend)
            .expect("it has a moment from the start")
    }

    /// What nothing should hide from the eye: which car, the spot on it, and how far from the
    /// line of sight things must stay. Below zero, they may reach that far across it.
    pub fn near(&self, view: &View) -> Option<(usize, Vec3, f32)> {
        if let Some((which, node)) = self.closeup {
            return Some((which, view.to.cars[which].moment.node(node), 0.3));
        }
        // Around a car that was driven somewhere, once the player looks at it from other sides.
        let stands = self.turned && self.cars[0].velocity.length() < 1.0;
        if !self.stand.drives() || !stands && self.tape.past.is_none() {
            return None;
        }
        let (at, turn) = view.to.cars[0].moment.stood();
        Some((0, at + turn * Vec3::Y * 0.9, -0.25))
    }

    /// What of the picture joins two bodies: from where to where, how thick, and of what.
    pub fn links(&self, view: &View) -> Vec<(Vec3, Vec3, f32, Link)> {
        /// Of the crane that rides over the car: how high its beam is, and half its size.
        const HIGH: f32 = 20.0;
        const WIDE: Vec2 = Vec2::new(17.0, 27.0);
        let gantry = |from: Vec3| {
            let beam = |x: f32| vec3(x, HIGH, from.z);
            let mut all = vec![
                (from, from.with_y(HIGH), 0.022, Link::Rope),
                (beam(-WIDE.x), beam(WIDE.x), 0.22, Link::Yellow),
            ];
            for x in [-WIDE.x, WIDE.x] {
                let rail = |z: f32| vec3(x, HIGH - 0.4, z);
                all.push((rail(-WIDE.y), rail(WIDE.y), 0.16, Link::Yellow));
                for z in [-WIDE.y, WIDE.y] {
                    all.push((vec3(x, 0.0, z), rail(z), 0.18, Link::Yellow));
                }
            }
            all
        };
        let mut all = match &self.toy {
            Toy::Arm(arm) => {
                let (foot, turn) = view.body(arm.housing);
                let (cart, _) = view.body(arm.cart);
                let column = (cart, foot - Vec3::Y * 0.1, 0.08, Link::Steel);
                let (head, _) = view.body(arm.head.body);
                match arm.tool {
                    Tool::Fist => {
                        // Sleeves that slide out of each other.
                        let far = head - foot;
                        let from = foot + turn * Vec3::Z * 0.3;
                        vec![
                            column,
                            (from, foot + far * 0.45, 0.1, Link::Yellow),
                            (from, foot + far * 0.72, 0.075, Link::Steel),
                            (from, head, 0.052, Link::Steel),
                        ]
                    }
                    Tool::Mallet => vec![column, (foot, head, 0.05, Link::Steel)],
                }
            }
            Toy::Crane(crane) => {
                let (ball, _) = view.body(crane.ball.body);
                let (hook, _) = view.body(crane.block);
                let mut all = gantry(hook);
                all.push((ball, hook, 0.026, Link::Rope));
                all
            }
            Toy::Drop(drop) => gantry(view.body(drop.magnet).0),
            Toy::Stack(stack) => {
                let mut all = gantry(view.body(stack.magnet).0);
                let (weight, _) = view.body(stack.weight.body);
                for x in [-0.6, 0.6] {
                    for z in [-1.4, 1.4] {
                        let from = weight + vec3(x, toys::WEIGHT.y, z);
                        all.push((from, from.with_y(HIGH), 0.02, Link::Rope));
                    }
                }
                all
            }
            Toy::Winch(winch) => {
                let (foot, turn) = view.body(winch.stand);
                let drum = foot + turn * vec3(0.0, 0.0, 0.42);
                let hook = view.hook();
                let way = (drum - hook).normalize_or(Vec3::Y);
                let mut all = vec![
                    (drum, hook, 0.016, Link::Rope),
                    (hook, hook + way * 0.24, 0.035, Link::Yellow),
                ];
                for (_, clamp, _, sill) in winch.clamps() {
                    let from = clamp + Vec3::Y * 0.09;
                    all.push((sill, from, 0.035, Link::Steel));
                }
                all
            }
            _ => self.toy.side_links(&|body| view.body(body).0),
        };
        all.extend(self.handles());
        all
    }

    /// Everything as it is now, for the tape.
    fn moment(&self, field: &Field, dt: f32) -> Moment {
        let count = field.bodies.len();
        let mut bodies: Vec<_> = (0..count).map(|k| field.world.pose(k)).collect();
        for plant in self.plants.iter().filter(|plant| !plant.loose) {
            bodies[plant.body] = (plant.at, plant.turn);
        }
        for (body, at, turn) in self.toy.places() {
            bodies[body] = (at, turn);
        }
        let bodies = match self.tape.last() {
            Some(last)
                if last.bodies.len() == bodies.len()
                    && bodies.iter().zip(last.bodies.iter()).all(|(now, prev)| {
                        now.0.distance_squared(prev.0) <= 4.0e-7
                            && now.1.dot(prev.1).abs() >= 0.999_999
                    }) =>
            {
                last.bodies.clone()
            }
            _ => Arc::new(bodies),
        };
        let car = &self.cars[0];
        Moment {
            clock: self.clock,
            seen: self.tape.end() + dt / self.share.max(0.01),
            cars: self.cars.iter().map(Car::shot).collect(),
            bodies,
            laid: self.laid,
            hook: self.toy.hook(),
            speed: car.velocity.length(),
            gear: car.drive.gear,
            rpm: car.drive.rpm(),
        }
    }

    /// Whether anything is different from the last moment on the tape.
    fn moves(&self, now: &Moment) -> bool {
        let Some(last) = self.tape.last() else {
            return true;
        };
        let cars = now.cars.iter().zip(&last.cars);
        cars.into_iter()
            .any(|(now, last)| !Arc::ptr_eq(&now.moment, &last.moment))
            || !Arc::ptr_eq(&now.bodies, &last.bodies)
            || self.grains.iter().any(|grain| grain.flies(self.clock))
    }

    /// Aims at the spot on the car under a finger. Gives whether there is one.
    fn aim_at(&mut self, tip: Tip) -> bool {
        if !self.toy.aims() || self.tape.past.is_some() {
            return false;
        }
        let shot = &self.seen(1.0).to.cars[0];
        let spot = shot.moment.pick(tip.ray.from, tip.ray.along, 0.13);
        if let Some((_, at)) = spot {
            self.target(Aim::new(at, tip.ray.along, &self.cars[0]));
            self.closeup = None;
        }
        spot.is_some()
    }

    /// Where the eye looks, and from how far, if the car is as large as the SUV.
    fn look(&self) -> (Vec3, f32) {
        if let Some((which, node)) = self.closeup {
            let shot = &self.seen(1.0).to.cars[which];
            return (shot.moment.node(node), 0.13);
        }
        let at = match &self.held {
            Some(held) => held.gaze,
            None => self.stage().0 + self.lag,
        };
        let wide = self.wide;
        let beside = |far: f32| self.beside * (far * wide);
        match &self.toy {
            Toy::None => {}
            Toy::Press(_) => return (at + Vec3::Y * 0.9, 0.36),
            Toy::Arm(_) => return (at + beside(1.6) + Vec3::Y * 0.6, 0.47 + 0.11 * wide),
            Toy::Crane(_) => {
                let up = Vec3::Y * (1.6 + 0.9 * wide);
                return (at + beside(2.9) + up, 0.52 + 0.24 * wide);
            }
            Toy::Cannon(_) => return (at + beside(3.5) + Vec3::Y * 0.7, 0.46 + 0.22 * wide),
            Toy::Winch(_) => return (vec3(3.3, 0.2, 0.4), 0.68),
            Toy::Stack(stack) => {
                let high = 3.2 + stack.count as f32 * 0.11;
                return (vec3(0.9, high, 0.0), 0.86 + stack.count as f32 * 0.01);
            }
            Toy::Rush(_)
            | Toy::Launch(_)
            | Toy::Shredder(_)
            | Toy::Alpine(_)
            | Toy::Viaduct(_)
            | Toy::Catapult(_)
            | Toy::Lever(_)
            | Toy::Chute(_)
            | Toy::Ram(_) => {
                return (vec3(-0.6, 0.2, 75.5), 0.8);
            }
            Toy::Bomb(_) => {
                // Back a little for what goes up.
                let film = self.boom.is_some_and(|boom| boom.film);
                let high = at.y.max(0.0) * 0.05 + if film { 0.21 } else { 0.0 };
                let up = Vec3::Y * if film { 1.5 } else { 0.8 };
                let at = at * vec3(1.0, 0.6, 1.0) + beside(0.5);
                return (at + up + self.shake(), 0.37 + 0.05 * wide + high);
            }
            // From below while it hangs, so that one sees how high.
            Toy::Drop(_) => {
                return (
                    at * vec3(0.7, 0.55, 0.7) + Vec3::Y * 0.9,
                    0.42 + at.y * 0.045,
                );
            }
        }
        let haste = (self.seen(1.0).to.speed * 0.003).min(0.09);
        if self.watching {
            // Another car that it hits belongs in the picture as well.
            let ahead = vec3(self.course.sin(), 0.0, self.course.cos());
            let far = match self.stand {
                Stand::Wall | Stand::Pole | Stand::Street => 0.3,
                _ => 0.9,
            };
            return (at + ahead * far + Vec3::Y * 0.8, 0.36 + haste);
        }
        (at + Vec3::Y * 0.9, 0.33 + haste)
    }

    fn live(&mut self) {
        self.tape.past = None;
    }

    /// The car's place in the picture: where the last step left it, or where it was in the past.
    fn stage(&self) -> (Vec3, Quat) {
        self.seen(1.0).to.cars[0].moment.frame()
    }
}

impl Game for Crash {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        if !self.still {
            self.clock += dt;
        }
        self.since += dt;
        self.lag = match &self.held {
            Some(held) => held.gaze - self.cars[0].at,
            None => self.lag * (-dt * 6.0).exp(),
        };
        self.follow();
        if self.held.is_none() {
            let all = self.toy.waits() && self.impact.is_none();
            let share = 1.0 - (-dt * 3.0).exp();
            self.wide += (f32::from(u8::from(all)) - self.wide) * share;
            self.beside += (-self.aim.way - self.beside) * share;
        }
        if let Some((at, velocity)) = self.toy.step(self.aim, &mut self.cars, dt, gravity) {
            self.fire(field, at, velocity);
        }
        if let Some((at, drift)) = self.toy.exhaust(&self.cars) {
            for _ in 0..3 {
                let jitter = vec3(
                    (self.dice.unit() - 0.5) * 0.28,
                    (self.dice.unit() - 0.5) * 0.28,
                    (self.dice.unit() - 0.5) * 0.28,
                );
                self.grain(Matter::Fire, at + jitter, drift, 0.22, 0.24);
                self.grain(Matter::Smoke, at + jitter, drift * 0.5, 0.9, 0.34);
            }
        }
        for blast_at in self.toy.drain_blasts() {
            for _ in 0..24 {
                let dir = vec3(
                    (self.dice.unit() - 0.5) * 14.0,
                    2.0 + self.dice.unit() * 10.0,
                    (self.dice.unit() - 0.5) * 14.0,
                );
                self.grain(Matter::Fire, blast_at, dir * 0.7, 0.45, 0.48);
                self.grain(Matter::Smoke, blast_at, dir * 0.45, 2.4, 0.65);
                self.grain(Matter::Dust, blast_at, dir, 1.9, 0.36);
            }
            for k in 0..field.bodies.len() {
                if field.bodies[k].fixed || field.bodies[k].guided {
                    continue;
                }
                let off = field.at(k) - blast_at;
                let dist = off.length();
                if dist < 9.5 {
                    let falloff = (1.0 - dist / 9.5).powf(1.5);
                    let dir = (off.normalize_or(Vec3::Z) + Vec3::Y * 0.75).normalize();
                    let vel = field.world.velocity(k) + dir * (16.0 * falloff);
                    field.world.push(k, vel.clamp_length_max(28.0));
                }
            }
        }
        self.smolder(field, dt);
        let (mut blocks, bodies) = self.blocks(field);
        let speed = self.cars[0].velocity.length();
        self.cars[0].stick = self.lean();
        // Who does not drive it has parked it (except while launched/running in a side-view scene).
        let rolling = self.toy.rolling();
        self.cars[0].handbrake =
            self.typed[4] || self.handbrake || (!self.stand.drives() && !rolling);
        self.oncoming();
        let jolts: Vec<f32> = self.cars.iter().map(|car| car.jolt).collect();
        for car in &mut self.cars {
            car.jolt = 0.0;
        }
        let looms = self.looms(&blocks, &bodies);
        let pulls = matches!(&self.toy, Toy::Winch(winch) if winch.pulls());
        let presses = pulls || self.toy.presses();
        let crash = looms || self.rough < FOLDS || presses;
        let events = car::step(&mut self.cars, &mut blocks, dt, gravity, crash);
        if self.stand.side_view() {
            for car in &mut self.cars {
                car.steady_side(dt);
            }
            let car = &self.cars[0];
            let cam = self.stand.side_cam(vec3(0.0, car.at.y, self.start_z));
            let (target_focus, target_dist) = if self.begun {
                let lead_z = (car.velocity.z * 0.22 + 1.8).clamp(-2.0, 7.5);
                let lead_y = (car.velocity.y * 0.08).clamp(-3.0, 2.5);
                let focus = Vec2::new(
                    (car.at.z + lead_z).clamp(cam.z_bounds.0, cam.z_bounds.1),
                    (car.at.y + lead_y - 1.3).clamp(cam.y_bounds.0, cam.y_bounds.1),
                );
                let dist = (cam.follow_dist.0 + car.velocity.length() * 0.24)
                    .clamp(cam.follow_dist.0, cam.follow_dist.1);
                (focus, dist)
            } else {
                (cam.start_focus, cam.start_dist)
            };
            let rate = 1.0 - (-dt * 4.5).exp();
            self.side_cam.0 = self.side_cam.0.lerp(target_focus, rate);
            self.side_cam.1 += (target_dist - self.side_cam.1) * (1.0 - (-dt * 2.5).exp());
        }
        let felt = self.cars[0].jolt;
        let bends = self.cars[0].hurt / dt > BENDS
            && !presses
            && (felt > 0.3 || self.cars[0].velocity.length() > 0.5);
        self.rough = if felt > ROUGH || bends {
            0.0
        } else {
            self.rough + dt
        };
        for (car, jolt) in self.cars.iter_mut().zip(jolts) {
            if car.jolt > CUT || car.runs && car.shoved() > LOOSE {
                car.runs = false;
            }
            car.jolt = car.jolt.max(jolt);
        }
        let mover = self.toy.mover().map(|mover| mover.body);
        let bowled = self.bowled();
        for (block, &k) in blocks.iter().zip(&bodies) {
            if block.weight <= 0.0 {
                continue;
            }
            self.met[k] = true;
            let planted = self
                .plants
                .iter()
                .any(|plant| plant.body == k && !plant.loose);
            if block.light > 0.0 && mover != Some(k) && !planted {
                let mut push = block.push;
                if block.at.y <= block.reach() + 0.05 && push.y < 0.0 {
                    // Don't drive a grounded prop down into the floor, which bounces it back up.
                    push.y = 0.0;
                }
                if push.length_squared() > 1e-6 {
                    // Light-car contact solver models props as point masses; keep the lever arm
                    // close to center so resting contacts don't spin crates up endlessly.
                    let spot = block.at.lerp(block.spot / block.weight, 0.25);
                    field.world.shove(k, push, spot);
                }
            }
        }
        self.uproot(field, &blocks, &bodies, dt);
        let now = self.tape.end();
        let fresh = self.tape.knocks.last().is_none_or(|last| now - last > 1.5);
        if self.bowled() > bowled && fresh {
            self.tape.knocks.push(now);
        }
        let last = blocks.last().filter(|_| mover.is_some());
        let (at, velocity, touched) = last.map_or((Vec3::ZERO, Vec3::ZERO, false), |block| {
            (block.at, block.velocity, block.weight > 0.0)
        });
        self.toy.after(at, velocity, touched, dt);
        for (body, at, turn) in self.toy.places() {
            // Also while it rests: some engines let it go on at the speed it had.
            field.world.swing(body, at, turn, dt);
        }
        for (which, k) in events.wheels {
            let (at, turn, velocity) = self.cars[which].hub(k);
            let figures = self.cars[which].make.figures();
            let mut wheel = Body::new(Shape::Wheel(figures.tread, figures.tire), at);
            wheel.turn = turn;
            wheel.density = 170.0;
            wheel.drag = bomb::ROLLS;
            wheel.velocity = velocity;
            let body = field.add(wheel);
            field.world.push(body, velocity);
            self.props.push(Prop::Wheel);
            self.met.push(false);
            self.loose.push((body, which, k));
        }
        if felt > HARD || bends {
            let first = self.since > 1.0;
            if first && self.tape.knocks.last().is_none_or(|last| now - last > 0.3) {
                // Where one will want to go back to.
                self.tape.knocks.push(self.tape.end());
            }
            if felt > HARD && (first || self.impact.is_none_or(|(_, jolt)| felt > jolt)) {
                let before = self.impact.filter(|_| !first);
                self.impact = Some((before.map_or(speed * 3.6, |(speed, _)| speed), felt));
            }
            self.since = 0.0;
            field.thump((felt / 40.0).max(0.2));
        }
        if felt > HARD {
            for _ in 0..2 {
                // Beside the car, and away from it, or its panels would cut the puff off.
                let side = self.dice.spread(1.0).signum();
                let way = vec3(side, 0.0, self.dice.spread(1.0));
                let car = &self.cars[0];
                let size = car.make.figures().size;
                let turn =
                    Quat::from_rotation_y((car.turn * Vec3::Z).x.atan2((car.turn * Vec3::Z).z));
                let at = car.at + turn * (way * (size + vec3(0.4, 0.0, -0.2)).with_y(0.0));
                let drift = turn * way * vec3(1.6, 0.0, 0.6) + Vec3::Y * 0.1;
                self.grain(Matter::Dust, at.with_y(0.15), drift, 1.4, 0.24);
            }
        }
        self.scatter();
        self.mark();
        // Time slows down just before it hits, and picks up again after.
        // A winch takes its time anyway.
        let mut slow = self.slowly && !pulls && (looms || self.since < AFTER);
        if self.stand == Stand::Street && self.cars[0].runs
            || self.stand == Stand::Pileup
            || self.stand.side_view()
        {
            // Not for every mailbox in a row, and not for every car that joins in.
            self.slept = if self.slept {
                self.slowed > 0.0
            } else {
                self.slowed > SPELL
            };
            slow &= !self.slept;
            let by = if slow { dt } else { -dt * SPELL / WAKE };
            self.slowed = (self.slowed + by).max(0.0);
        }
        // An explosion has its own pace, and what lands after it does not slow time again.
        slow &= !self.burst();
        let bloom = self.bloom().filter(|_| self.slowly);
        self.share = if let Some(share) = bloom {
            share
        } else if slow {
            SLOW
        } else {
            self.share + (1.0 - self.share) * 0.22
        };
        // Whoever still drives has to see the road.
        let drives = self.stand == Stand::Street && self.cars[0].runs;
        if slow && !self.watching && self.stand.drives() && !drives {
            self.watching = true;
            let way = self.cars[0].velocity;
            self.course = way.x.atan2(way.z);
            self.turned = false;
        }
        if self.watching && self.since > 1.0 && self.lean().y != 0.0 && speed > 2.0 {
            self.watching = false;
        }
        self.begun |= self.lean() != Vec2::ZERO;
        let now = self.moment(field, dt);
        let moves = self.moves(&now);
        self.still = !moves;
        self.tape.add(now, moves);
    }

    fn drives(&mut self, stick: Vec3) -> Vec3 {
        self.stick = Vec2::new(-stick.x, stick.z);
        if self.stick != Vec2::ZERO {
            self.closeup = None;
            self.live();
        }
        Vec3::ZERO
    }

    fn stick(&self) -> bool {
        self.stand.drives()
    }

    fn typed(&mut self, key: &str, down: bool) -> bool {
        let Some(k) = ["up", "down", "left", "right", "space"]
            .iter()
            .position(|&known| known == key)
        else {
            return false;
        };
        self.typed[k] = down;
        if down {
            self.closeup = None;
            self.live();
        }
        true
    }

    fn slow(&self) -> f32 {
        self.share
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn finger(&mut self, tip: Tip, touch: Touch, field: &mut Field) -> bool {
        self.turned |= touch == Touch::Press;
        if self.lead(tip, touch, field) {
            return true;
        }
        let Toy::Crane(crane) = &mut self.toy else {
            return false;
        };
        if touch == Touch::Press {
            // The ball can be pulled back by hand.
            let off = crane.ball.at - tip.ray.from;
            let far = off.dot(tip.ray.along);
            let near = (off - tip.ray.along * far).length() < toys::BALL_SIZE + 0.35;
            if self.tape.past.is_some() || !near || far < 0.0 {
                return false;
            }
            self.reach = Some(far);
        }
        let Some(far) = self.reach else {
            return false;
        };
        if matches!(touch, Touch::Lift | Touch::Cancel) {
            self.reach = None;
            crane.hold(None);
            return true;
        }
        self.begun = true;
        self.closeup = None;
        crane.hold(Some(tip.ray.from + tip.ray.along * far));
        true
    }

    fn tap(&mut self, tip: Tip, _field: &mut Field) {
        let view = self.seen(1.0);
        let spots = view.to.cars.iter().enumerate().filter_map(|(which, shot)| {
            let (node, at) = shot.moment.pick(tip.ray.from, tip.ray.along, 0.13)?;
            Some((which, node, at))
        });
        let near = |at: &Vec3| (*at - tip.ray.from).length();
        let spot = spots.min_by(|a, b| near(&a.2).total_cmp(&near(&b.2)));
        if self.toy.aims() && self.tape.past.is_none() {
            self.aim_at(tip);
            return;
        }
        // Closer to that spot, or back again.
        self.closeup = spot.map(|(which, node, _)| (which, node));
        if let Some((which, ..)) = spot {
            self.told = which;
        }
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        let mut toys = Vec::new();
        let mut three = |labels: [&str; 3], chosen: usize| {
            for (k, label) in labels.into_iter().enumerate() {
                let mut key = Key::new(POWER + k, label);
                key.on = k == chosen;
                toys.push(key);
            }
        };
        let act = match &self.toy {
            Toy::None => None,
            Toy::Arm(arm) if arm.tool == Tool::Fist => {
                three(["Jab", "Hook", "Haymaker"], arm.power);
                Some("Punch")
            }
            Toy::Arm(arm) => {
                three(["Tap", "Hit", "Smash"], arm.power);
                Some("Strike")
            }
            Toy::Crane(crane) => {
                three(["Low", "Half", "High"], crane.power);
                Some("Swing")
            }
            Toy::Cannon(cannon) => {
                three(["Weak", "Strong", "Full"], cannon.power);
                Some("Fire")
            }
            Toy::Drop(drop) => {
                three(
                    HEIGHTS.map(|high| {
                        ["3 m", "6", "12"][match high {
                            high if high < 4.0 => 0,
                            high if high < 8.0 => 1,
                            _ => 2,
                        }]
                    }),
                    drop.high,
                );
                // The arrow tells that it goes on to the next one.
                toys.push(Key::new(TILT, format!("{} ›", TILTS[drop.tilt])));
                Some(if drop.holds { "Drop" } else { "Lift" })
            }
            Toy::Press(press) => Some(if press.presses { "Stop" } else { "Press" }),
            Toy::Winch(winch) => {
                three(["1 t", "5 t", "30 t"], winch.power);
                Some(if winch.pulls() { "Let go" } else { "Pull" })
            }
            Toy::Rush(rush) => {
                three(["50 km/h", "80", "120"], rush.power);
                Some("Go")
            }
            Toy::Launch(launch) => {
                three(["Roll", "Fast", "Full send"], launch.power);
                Some("Launch")
            }
            Toy::Shredder(shredder) => {
                three(["Normal", "Fast", "Overdrive"], shredder.power);
                Some(if shredder.running { "Stop" } else { "Run line" })
            }
            Toy::Alpine(alpine) => {
                three(["Low", "Mid", "Steep"], alpine.power);
                let mut rocket = Key::new(EXTRA, if alpine.gone { "Boost!" } else { "Rocket" });
                rocket.on = if alpine.gone {
                    alpine.firing
                } else {
                    alpine.armed
                };
                rocket.live = !alpine.gone || (alpine.fuel > 0.05 && !alpine.boosted);
                rocket.apart = true;
                toys.push(rocket);
                Some("Drop in")
            }
            Toy::Viaduct(viaduct) => {
                three(["Auto", "Early", "Manual"], viaduct.power);
                let mut blow = Key::new(EXTRA, "Blow!");
                blow.live = viaduct.any_intact();
                blow.apart = true;
                toys.push(blow);
                Some("Go")
            }
            Toy::Catapult(catapult) => {
                three(["Low", "Mid", "High"], catapult.power);
                let mut pull = Key::new(EXTRA, side::SLING_LABELS[catapult.tension]);
                pull.live = !catapult.gone;
                pull.apart = true;
                toys.push(pull);
                Some("Fire!")
            }
            Toy::Lever(lever) => {
                three(["Low", "Mid", "High"], lever.power);
                let mut boost = Key::new(EXTRA, side::ANVIL_LABELS[lever.height]);
                boost.live = !lever.dropped;
                boost.apart = true;
                toys.push(boost);
                Some("Drop!")
            }
            Toy::Chute(chute) => {
                let mut anvil = Key::new(WEIGH, "Drop 20 t");
                anvil.live = !chute.anvil_falling;
                toys.push(anvil);
                let mut blast = Key::new(EXTRA, format!("Blast! ({})", chute.charges));
                blast.live = chute.dropped && chute.charges > 0;
                blast.apart = true;
                toys.push(blast);
                Some("Drop cars")
            }
            Toy::Ram(ram) => {
                three(["Light", "Heavy", "Max"], ram.power);
                let mut rocket = Key::new(EXTRA, if ram.gone { "Boost!" } else { "Rocket" });
                rocket.on = if ram.gone { ram.firing } else { ram.armed };
                rocket.live = !ram.gone || (ram.fuel > 0.05 && !ram.boosted);
                rocket.apart = true;
                toys.push(rocket);
                Some(if ram.gone { "Boom!" } else { "Go" })
            }
            Toy::Bomb(bomb) => {
                three(NOOKS, bomb.nook);
                for (id, label, film) in [(REAL, "Real", false), (FILM, "Movie", true)] {
                    let mut key = Key::new(id, label);
                    key.on = bomb.film == film;
                    key.apart = !film;
                    toys.push(key);
                }
                Some("Pull the pin")
            }
            Toy::Stack(stack) => {
                let weigh = Key::new(
                    WEIGH,
                    if stack.hangs() {
                        "Drop 20 t"
                    } else {
                        "Lift 20 t"
                    },
                );
                toys.push(weigh);
                Some("Add a car")
            }
        };
        if let Some(act) = act {
            let mut act = Key::new(ACT, act);
            act.main = true;
            // It starts a row of its own on a phone.
            act.apart = !toys.is_empty() && !matches!(self.toy, Toy::Bomb(_));
            act.live = match &self.toy {
                Toy::Rush(rush) => !rush.gone,
                Toy::Launch(launch) => !launch.gone,
                Toy::Alpine(alpine) => !alpine.gone,
                Toy::Viaduct(viaduct) => !viaduct.gone,
                Toy::Catapult(catapult) => !catapult.gone,
                Toy::Lever(lever) => !lever.dropped,
                Toy::Chute(chute) => !chute.dropped,
                Toy::Ram(ram) => !ram.gone || !ram.bombed,
                Toy::Stack(stack) => stack.takes(self.cars.len()),
                Toy::Bomb(bomb) => bomb.waits(),
                _ => true,
            };
            toys.push(act);
        }
        if self.movable() {
            let mut key = Key::new(MOVE, "Move");
            key.on = self.moving;
            // On a phone it starts a row of its own there.
            key.apart = !matches!(self.toy, Toy::Drop(_));
            toys.push(key);
        }
        let mut keys = Vec::new();
        if self.stand.drives() {
            let mut brake = Key::new(BRAKE, "Handbrake");
            brake.on = self.handbrake;
            keys.push(brake);
        }
        let mut repair = Key::new(REPAIR, "Repair");
        repair.live = self.begun;
        keys.push(repair);
        for (id, label, on) in [
            (SLOWLY, "Slow", self.slowly),
            (XRAY, "X-ray", self.xray),
            (STRAIN, "Damage", self.strain),
            (REPORT, "Car", self.report.is_some()),
        ] {
            let mut key = Key::new(id, label);
            key.on = on;
            keys.push(key);
        }
        let mut rows = vec![toys, keys];
        rows.retain(|row| !row.is_empty());
        rows
    }

    fn strike(&mut self, key: usize, _field: &mut Field) {
        match key {
            REPAIR => {
                self.fresh = true;
                return;
            }
            SLOWLY => {
                self.slowly = !self.slowly;
                return;
            }
            XRAY => {
                self.xray = !self.xray;
                self.strain = false;
                return;
            }
            STRAIN => {
                self.strain = !self.strain;
                self.xray = false;
                return;
            }
            BRAKE => {
                self.handbrake = !self.handbrake;
                self.cars[0].wake();
                return;
            }
            REPORT => {
                self.report = if self.report.is_some() { None } else { Some(0) };
                return;
            }
            _ => {}
        }
        // The rest happens now.
        self.live();
        self.closeup = None;
        if key == MOVE {
            self.moving = !self.moving;
            return;
        }
        if let (REAL | FILM, Toy::Bomb(bomb)) = (key, &mut self.toy) {
            bomb.film = key == FILM;
            return;
        }
        if key == EXTRA {
            match &mut self.toy {
                Toy::Alpine(alpine) => alpine.toggle_or_boost(),
                Toy::Viaduct(viaduct) => {
                    self.begun = true;
                    viaduct.blow_all(&mut self.cars);
                }
                Toy::Catapult(catapult) => catapult.cycle_tension(),
                Toy::Lever(lever) => lever.cycle_height(),
                Toy::Chute(chute) => chute.floor_blast(&mut self.cars),
                Toy::Ram(ram) => ram.toggle_or_boost(),
                _ => {}
            }
            return;
        }
        if (POWER..POWER + 3).contains(&key) {
            let power = key - POWER;
            if let Some(now) = self.toy.power() {
                *now = power;
            }
            if let Toy::Drop(drop) = &mut self.toy {
                drop.high = power;
            }
            if let Toy::Lever(lever) = &mut self.toy {
                lever.sync_anvil();
            }
            return;
        }
        if key == TILT {
            if let Toy::Drop(drop) = &mut self.toy {
                drop.tilt = (drop.tilt + 1) % TILTS.len();
            }
            return;
        }
        self.begun = true;
        match &mut self.toy {
            Toy::Drop(drop) => {
                if drop.holds {
                    drop.lets = true;
                } else {
                    drop.holds = true;
                }
            }
            Toy::Press(press) => {
                press.presses = !press.presses;
                self.cars[0].wake();
            }
            Toy::Stack(stack) => {
                if key == WEIGH {
                    stack.weigh();
                } else {
                    stack.add(&self.cars);
                }
            }
            Toy::Rush(rush) => rush.go(&mut self.cars),
            Toy::Launch(launch) => launch.go(&mut self.cars),
            Toy::Shredder(shredder) => shredder.toggle(&mut self.cars),
            Toy::Alpine(alpine) => alpine.go(&mut self.cars),
            Toy::Viaduct(viaduct) => viaduct.go(&mut self.cars),
            Toy::Catapult(catapult) => catapult.go(&mut self.cars),
            Toy::Lever(lever) => lever.drop(),
            Toy::Chute(chute) => {
                if key == WEIGH {
                    chute.drop_anvil();
                } else {
                    chute.drop_cars(&mut self.cars);
                }
            }
            Toy::Ram(ram) => {
                if !ram.gone {
                    ram.go(&mut self.cars);
                } else {
                    ram.detonate(&mut self.cars);
                }
            }
            Toy::Winch(winch) if !winch.rests() => winch.let_go(),
            toy => toy.strike(),
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let mut plan = plan(self.stand, self.make);
        plan.toy.keep(&self.toy);
        // A longer car may not fit where the last one stood.
        let home = self.home.filter(|_| self.make == self.cars[0].make);
        if let Some((at, faces)) = home {
            let (_, now, turn) = &mut plan.cars[0];
            (*now, *turn) = (at.with_y(now.y), Quat::from_rotation_y(faces));
        }
        let (recipe, next) = Self::new(self.scene, self.level, self.make, plan, self.light);
        let before = std::mem::replace(self, next);
        self.home = home;
        self.moving = before.moving;
        if before.cars[0].make == self.make {
            self.mark = before.mark;
            self.aim = self.again(self.aim.way);
            self.toy.ready(self.aim);
            self.beside = -self.aim.way;
        }
        self.slowly = before.slowly;
        self.report = before.report;
        (self.xray, self.strain) = (before.xray, before.strain);
        self.laid = before.laid + 1;
        Some(recipe)
    }

    fn view(&self) -> (Vec3, f32) {
        let size = self.make.figures().size;
        // A larger car takes more of the picture.
        let more = ((size.z / 2.2 + size.y / 1.7) / 2.0 - 1.0).max(0.0) * 0.8;
        let up = (size.y - 1.7).max(0.0) * 0.4;
        let (at, far) = self.look();
        if self.closeup.is_some() || matches!(self.toy, Toy::Stack(_) | Toy::Rush(_)) {
            return (at, far);
        }
        (at + Vec3::Y * up, far * (1.0 + more))
    }

    fn orbit(&self) -> Orbit {
        let (yaw, pitch) = match &self.toy {
            Toy::None => (PI, 0.26),
            // From the side, where no post stands before the car.
            Toy::Press(_) => (1.62, 0.09),
            Toy::Drop(_) => (0.75, 0.12),
            Toy::Crane(_) => (0.55, 0.2),
            Toy::Arm(_) => (0.62, 0.3),
            Toy::Cannon(_) => (0.5, 0.26),
            Toy::Winch(_) => (0.4, 0.34),
            Toy::Stack(_) => (0.62, 0.12),
            Toy::Rush(_) => (3.0, 0.42),
            Toy::Launch(_)
            | Toy::Shredder(_)
            | Toy::Alpine(_)
            | Toy::Viaduct(_)
            | Toy::Catapult(_)
            | Toy::Lever(_)
            | Toy::Chute(_)
            | Toy::Ram(_) => (-FRAC_PI_2, 0.08),
            Toy::Bomb(_) => (0.9, 0.22),
        };
        Orbit {
            yaw,
            pitch,
            ..Orbit::default()
        }
    }

    fn behind(&self) -> Option<(f32, f32)> {
        if !self.stand.drives()
            || self.tape.past.is_some()
            || self.closeup.is_some()
            || self.watching && self.turned
        {
            return None;
        }
        if self.watching {
            // Beside the car, a little ahead of it. The side of a parked car, which it hits, shows
            // only from behind.
            let side = if self.stand == Stand::Side { 1.2 } else { 1.95 };
            return Some((self.course + PI + side, 2.4));
        }
        let car = &self.cars[0];
        let back = car.turn * Vec3::NEG_Z;
        (back.y.abs() < 0.9).then(|| (back.x.atan2(back.z), car.velocity.length()))
    }

    fn sight(&self) -> Option<Sight> {
        if !self.stand.side_view() || self.closeup.is_some() {
            return None;
        }
        let (focus, dist) = if self.tape.past.is_some() {
            let at = self.seen(1.0).to.cars[0].moment.stood().0;
            let cam = self.stand.side_cam(vec3(0.0, at.y, self.start_z));
            (
                Vec2::new(
                    at.z.clamp(cam.z_bounds.0, cam.z_bounds.1),
                    at.y.clamp(cam.y_bounds.0, cam.y_bounds.1),
                ),
                cam.follow_dist.0 + 4.0,
            )
        } else {
            self.side_cam
        };
        let tilt: f32 = 0.08;
        let at = vec3(-dist * tilt.cos(), focus.y + dist * tilt.sin(), focus.x);
        let turn = Quat::from_rotation_y(-FRAC_PI_2) * Quat::from_rotation_x(-tilt);
        Some(Sight {
            at,
            turn,
            field: 0.56,
        })
    }

    fn sun(&self) -> Option<Vec3> {
        Some(vec3(-8.0, 13.0, -6.0))
    }

    fn signs(&self) -> Vec<Sign> {
        let shows = self.toy.aims() && self.toy.waits() && self.tape.past.is_none();
        let at = match &self.toy {
            Toy::Bomb(bomb) => bomb.at,
            _ => self.aim.at,
        };
        shows
            .then_some(Sign {
                at,
                size: 0.16,
                color: 0xff_c8_57,
            })
            .into_iter()
            .collect()
    }

    fn crash(&self) -> Option<&Crash> {
        Some(self)
    }

    fn placed(&self, body: usize, blend: f32) -> Option<(Vec3, Quat)> {
        Some(self.seen(blend).body(body))
    }

    fn reel(&self) -> Option<Reel> {
        Some(Reel {
            at: self.tape.at(),
            length: self.tape.length(),
            live: self.tape.past.is_none(),
            plays: self.tape.past.is_some_and(|past| past.plays),
            marks: self.tape.marks().collect(),
        })
    }

    fn wind(&mut self, wind: Wind) {
        let at = self.tape.at();
        match wind {
            Wind::To(at) => self.tape.wind(at, false),
            Wind::Play if self.tape.past.is_none() => self.tape.replay(),
            Wind::Play if at >= self.tape.length() - 0.02 => self.tape.wind(0.0, true),
            Wind::Play => self.tape.wind(at, true),
            Wind::Pause => self.tape.wind(at, false),
            Wind::Next => self.tape.next(),
            Wind::Live => self.live(),
        }
        self.turned = true;
    }

    fn watch(&mut self, dt: f32) {
        self.tape.play(dt);
    }

    fn hud(&self) -> Hud {
        let view = self.seen(1.0);
        let hint = match self.stand {
            _ if self.ready() => Some("Drag the car to move it, or the ring around it to turn it."),
            _ if self.begun => None,
            Stand::Punch => Some("Tap the car to aim, then punch."),
            Stand::Swing => Some("Tap the car to aim, or pull the ball and let go."),
            Stand::Hammer => Some("Tap the car to aim, then strike."),
            Stand::Cannon => Some("Tap the car to aim, then fire."),
            Stand::Drop(_) => Some("Pick how high and which way up, and let go."),
            Stand::Press => Some("Press, and watch it fold."),
            Stand::Grenade => Some("Tap where the grenade goes, then pull the pin."),
            Stand::Winch => Some("Tap where the hook should hold, then pull."),
            Stand::Stack => Some("Stack cars until the lowest one gives in."),
            Stand::Pileup => Some("Press Go. Eight drivers follow too closely."),
            Stand::Cliff(_) => Some("Pick a launch speed and send it over the cliff."),
            Stand::Shredder(_) => {
                Some("Pick a belt speed and feed the car down the shredder line.")
            }
            Stand::Alpine(_) => Some("Set the lip angle, drop in, and tap Boost! in mid-air."),
            Stand::Viaduct(_) => {
                Some("Press Go to send the convoy, or tap Blow! to drop every span.")
            }
            Stand::Catapult(_) => Some("Pick an angle and tension, then fire into the tower."),
            Stand::Lever(_) => {
                Some("Set the 20 t anvil drop height and boost, then drop it onto the seesaw.")
            }
            Stand::Chute(_) => {
                Some("Drop the cars down the shaft, slam the 20 t block, or trigger Blast!")
            }
            Stand::Ram(_) => Some("Pick power, tap Go, then fire Boost! or Boom!"),
            Stand::Street => Some("A quiet street. Everything on it breaks off."),
            Stand::Wall => Some("Push the stick up and hit the wall."),
            Stand::Pole => Some("All of the car, on one pole."),
            Stand::Head => Some("They will not brake either."),
            Stand::Side => Some("Somebody parked across the road."),
            Stand::Jump => Some("Up the ramp. Two cars wait behind it."),
            Stand::Deck => Some("The road ends after 40 meters. Keep going."),
            Stand::Yard => Some("Wreck what you like. Repair starts over."),
        };
        let gave = if self.xray {
            Some("Orange and red beams gave way.")
        } else if self.strain {
            Some("Gray is whole. Blue to red is bent, red the most.")
        } else {
            None
        };
        // Along the street there is always something to hit.
        let strolls = self.stand == Stand::Street && self.cars[0].runs;
        let told = self
            .impact
            .filter(|_| {
                !strolls && self.since < 1.6 && self.tape.past.is_none() && self.stand.drives()
            })
            .map(|(speed, jolt)| format!("{speed:.0} km/h, {jolt:.0} g on the seats"));
        let dead = (!self.cars[0].runs && self.stand.drives() && self.since > 1.6)
            .then(|| "The engine is off. Repair to drive on.".to_owned());
        let dead = dead.filter(|_| self.tape.past.is_none() && self.closeup.is_none());
        let holds = matches!(&self.toy, Toy::Winch(winch) if winch.stalls())
            .then(|| "It holds. Let go and take a stronger pull.".to_owned());
        let mut facts = Vec::new();
        if self.stand.drives() {
            let moment = view.to;
            let gear = match moment.gear {
                gear if gear < 0 => "R".to_owned(),
                gear => gear.to_string(),
            };
            if self.stand == Stand::Street {
                facts.push(("Knocked down", self.bowled().to_string()));
            } else {
                facts.push(("Gear", gear));
            }
            facts.push(("", format!("{:.0} km/h", moment.speed * 3.6)));
        } else if let Toy::Winch(winch) = &self.toy {
            let tonnes = |force: f32| format!("{:.1} t", force / 9_810.0);
            // Not the pull of the moment, which is next to nothing once a part has come off.
            if winch.peak > 0.0 {
                facts.push(("Hardest pull", tonnes(winch.peak)));
            }
        } else if let Toy::Rush(_) = &self.toy {
            let hit = view.to.cars.iter().filter(|car| car.hurt()).count();
            facts.push(("Wrecked", format!("{hit} of {}", self.cars.len())));
        } else if let Toy::Viaduct(viaduct) = &self.toy {
            let dropped = view
                .to
                .cars
                .iter()
                .filter(|car| car.moment.stood().0.y < viaduct.deck_y - 3.0)
                .count();
            facts.push(("Dropped", format!("{dropped} of {}", self.cars.len())));
            facts.push((
                "Spans",
                format!("{}/{}", viaduct.blown_count(), viaduct.spans.len()),
            ));
        } else if let Toy::Chute(chute) = &self.toy {
            let pit = view
                .to
                .cars
                .iter()
                .filter(|car| car.moment.stood().0.y < 4.5)
                .count();
            facts.push(("In pit", format!("{pit} of {}", self.cars.len())));
            facts.push(("Blasts", chute.charges.to_string()));
            if let Some((_, jolt)) = self.impact {
                facts.push(("Peak", format!("{jolt:.0} g")));
            }
        } else if let Toy::Ram(ram) = &self.toy {
            let z = view.to.cars[0].moment.stood().0.z;
            let dist = (z - self.start_z).max(0.0).round() as u32;
            facts.push(("Dist", format!("{dist} m")));
            let targets = self.cars.len().saturating_sub(1);
            facts.push(("Smashed", format!("{}/{}", ram.smashed, targets)));
            if let Some((_, jolt)) = self.impact {
                facts.push(("Peak", format!("{jolt:.0} g")));
            }
        } else if let Toy::Launch(_)
        | Toy::Shredder(_)
        | Toy::Alpine(_)
        | Toy::Catapult(_)
        | Toy::Lever(_) = &self.toy
        {
            let z = view.to.cars[0].moment.stood().0.z;
            let dist = (z - self.start_z).max(0.0).round() as u32;
            facts.push(("Dist", format!("{dist} m")));
            if let Some((_, jolt)) = self.impact {
                facts.push(("Peak", format!("{jolt:.0} g")));
            }
        } else if let Toy::Stack(stack) = &self.toy {
            let room = view.to.cars[0].health.room * 100.0;
            facts.push(("Cars", stack.count.to_string()));
            facts.push(("Room in lowest car", format!("{room:.0}%")));
        } else if let Some(holes) = self.holes() {
            if self.burning() {
                facts.push(("", "On fire".to_owned()));
            }
            facts.push(("Holes", holes.to_string()));
        } else if let Some((_, jolt)) = self.impact {
            facts.push(("Last hit", format!("{jolt:.0} g")));
        }
        Hud {
            facts,
            hint: hint
                .or(gave)
                .map(str::to_owned)
                .or(holds)
                .or(told)
                .or(dead)
                // The report covers the buttons that it is about.
                .filter(|_| self.report.is_none()),
        }
    }

    fn panel(&self) -> Option<Panel> {
        let tab = self.report?;
        let view = self.seen(1.0);
        let shot = &view.to.cars[self.told.min(view.to.cars.len() - 1)];
        let rows = match tab {
            0 => vec![Row::List(health::works(shot))],
            1 => vec![Row::List(health::body(shot))],
            _ => self.garage(),
        };
        Some(Panel {
            tabs: vec!["Mechanics", "Body", "Vehicle"],
            tab,
            rows,
        })
    }

    fn turn(&mut self, dial: usize, value: f32, _field: &mut Field) {
        match dial {
            panel::TAB => self.report = Some(value as usize),
            panel::CLOSE => self.report = None,
            VEHICLE => {
                let make = Make::ALL[(value as usize).min(Make::ALL.len() - 1)];
                self.fresh |= make != self.make;
                self.make = make;
            }
            MODEL => {
                // Where only one of the two will do, it is kept for the next scene.
                let light = value > 0.5;
                let free = !self.stand.crowded() && !self.stand.tears();
                self.fresh |= free && light != self.light;
                self.light = light;
            }
            _ => {}
        }
    }

    fn verdict(&self) -> Option<&super::Verdict> {
        None
    }
}

impl Crash {
    /// What the player chose, as `turn` takes it, so that the next scene starts with it.
    pub fn choice(&self) -> [(usize, f32); 2] {
        let light = f32::from(u8::from(self.light));
        [(VEHICLE, self.make as usize as f32), (MODEL, light)]
    }

    /// The rows that choose the car and how it is worked out.
    fn garage(&self) -> Vec<Row> {
        let about = match self.make {
            Make::Suv => "1.6 t, 2.5 liters, drive on all four wheels when the front ones slip.",
            Make::Sedan => "1.5 t, 2.4 liters, front-wheel drive. Low, long and quick.",
            Make::Van => "2.5 t, a 2.1 liter diesel, rear-wheel drive. Tall and slow.",
        };
        let mut rows = vec![
            Row::Pick {
                id: VEHICLE,
                label: "Vehicle",
                options: Make::ALL.map(|make| make.name().to_owned()).into(),
                on: self.make as usize,
            },
            Row::Note(about.to_owned()),
        ];
        let light = self.cars[0].light.is_some();
        rows.push(Row::Pick {
            id: MODEL,
            label: "How cars crumple",
            options: vec!["Full".to_owned(), "Light".to_owned()],
            on: usize::from(light),
        });
        let note = if self.stand.side_view() {
            "Side-view mayhem scenes always use light cars for speed.".to_owned()
        } else if self.stand.crowded() {
            "So many cars are always light ones.".to_owned()
        } else if self.stand.tears() {
            "Only full cars come apart, so this one always is.".to_owned()
        } else if light {
            "A stiff body whose shell takes dents. Nothing tears off but its wheels. It takes a \
             hundredth of the work, so pick it if the phone is slow."
                .to_owned()
        } else {
            let lattice = lattice(self.make);
            let (nodes, beams) = (lattice.nodes.len(), lattice.kinds.len());
            format!(
                "{:.1} thousand points of mass on {:.0} thousand beams. Doors swing open, panels \
                 tear off, and everything bends where the forces are.",
                nodes as f32 / 1_000.0,
                beams as f32 / 1_000.0
            )
        };
        rows.push(Row::Note(note));
        rows.push(Row::Note(
            "Changing either starts over with a whole car.".to_owned(),
        ));
        rows
    }

    /// How many things along the street the player ran over.
    fn bowled(&self) -> usize {
        let props = self.props.iter().zip(&self.met).enumerate();
        props
            .filter(|&(k, (prop, met))| {
                let Prop::Street(thing) = prop else {
                    return false;
                };
                let plant = self.plants.iter().find(|plant| plant.body == k);
                match plant {
                    // What is mounted on it goes along and does not count.
                    Some(plant) => plant.loose && plant.group == k,
                    None => *met && *thing != Thing::House,
                }
            })
            .count()
    }
}
