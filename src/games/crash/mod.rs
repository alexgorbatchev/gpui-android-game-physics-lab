//! Crash: a car that crumples, and things to drive it into. The car is a soft body of the
//! app's own, the same with every engine. The engine moves everything else, and the two push
//! each other.

mod bill;
mod plan;

use std::{collections::VecDeque, f32::consts::PI};

use bevy::math::{Quat, Vec2, Vec3, vec3};

pub use bill::dollars;
use bill::{WORTH, bill, sum};
pub use plan::{BACK, FAR, NAMES, Prop, SIDE};
use plan::{HIGH, LOW, Plan, plan};

use super::{Field, Game, Hud, Key, Reach, Tip, Touch, Verdict};
use crate::{
    camera::Orbit,
    crumple::{
        car::{self, Car},
        lattice::{TIRE, TREAD, lattice},
        soft::Block,
    },
    scene::{Body, Dice, Recipe, Shape},
};

const REPAIR: usize = 0;
const PRESS: usize = 1;
const SLOWLY: usize = 2;
const XRAY: usize = 3;

/// How fast time goes in a crash, and how long that lasts after the last hard knock, in
/// seconds of the scene.
const SLOW: f32 = 0.1;
const AFTER: f32 = 0.2;
/// How far ahead it looks for what it is about to hit, in seconds.
const SOON: f32 = 0.05;
/// A knock harder than this counts, in g.
const HARD: f32 = 9.0;
/// A jolt harder than this, in g, makes the car worked out as in a crash for that long.
const ROUGH: f32 = 2.0;
const FOLDS: f32 = 0.4;
/// How long the wreck must lie still before the damage is assessed.
const REST: f32 = 1.1;
/// Damage below this is no crash.
const DENT: u32 = 900;
/// What earns each star, in thousands of dollars, by level. Three take full throttle.
const STARS: [[u32; 3]; NAMES.len()] = [
    [10, 25, 42],
    [10, 28, 41],
    [10, 24, 36],
    [8, 14, 20],
    [7, 13, 18],
    [8, 13, 18],
    [8, 30, 50],
    [10, 25, 40],
];
/// How fast the other driver comes, in m/s.
const ONCOMING: f32 = 15.0;
const PLATE: f32 = 0.42;
/// How many bits of debris, and pieces of tire marks, there may be at once.
const GRAINS: usize = 900;
const SKIDS: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter {
    Spark,
    Glass,
    /// Flakes of paint, in the color of the car.
    Flake(u8),
    Dust,
    Steam,
    Smoke,
}

/// A bit of debris or a puff, for show only.
#[derive(Clone, Copy, Debug)]
pub struct Grain {
    pub matter: Matter,
    pub at: Vec3,
    pub velocity: Vec3,
    /// When it began, by the clock of the scene, and how long it stays.
    pub born: f32,
    pub life: f32,
    pub size: f32,
    /// Anything from 0 to 1, by which it differs from others.
    pub luck: f32,
}

impl Grain {
    /// Where it is at `now`.
    pub fn place(&self, now: f32) -> Vec3 {
        let t = (now - self.born).max(0.0);
        match self.matter {
            Matter::Dust | Matter::Steam | Matter::Smoke => {
                // The air stops it soon, and what is hot rises.
                let rise = match self.matter {
                    Matter::Steam => 0.9,
                    Matter::Smoke => 0.5,
                    _ => 0.15,
                };
                self.at + self.velocity * (1.0 - (-t * 2.5).exp()) / 2.5 + Vec3::Y * rise * t
            }
            _ => {
                let mut at = self.at + self.velocity * t;
                at.y -= 4.905 * t * t;
                if at.y < 0.01 {
                    // It landed, and slides on a little.
                    let fall = self.velocity.y;
                    let land = (fall + (fall * fall + 19.62 * self.at.y.max(0.0)).sqrt()) / 9.81;
                    let slid = 0.12 * (1.0 - (-(t - land).max(0.0) * 6.0).exp());
                    at = self.at + self.velocity * (land + slid);
                    at.y = 0.01;
                }
                at
            }
        }
    }
}

pub struct Crash {
    level: usize,
    pub cars: Vec<Car>,
    pub props: Vec<Prop>,
    pub grains: VecDeque<Grain>,
    /// Tire marks, each by its corners and how dark it is. `laid` counts all there ever were.
    pub skids: VecDeque<([Vec3; 4], f32)>,
    pub laid: usize,
    /// Where each wheel of the player's car last left one.
    marks: [Option<[Vec3; 2]>; 4],
    /// Wheels that came off, by body, with the car and the place each is from.
    pub loose: Vec<(usize, usize, usize)>,
    /// Shows what holds the car together instead of its panels.
    pub xray: bool,
    /// Goes up when everything starts over, so that the stage does too.
    pub edition: u32,
    plate: Option<usize>,
    pressing: bool,
    lifting: bool,
    down: f32,
    /// Slows down for crashes.
    slowly: bool,
    share: f32,
    /// Seconds since the last hard knock.
    since: f32,
    /// Seconds since the last jolt that bends anything.
    rough: f32,
    clock: f32,
    stick: Vec2,
    typed: [bool; 5],
    begun: bool,
    /// The player turned the eye since the crash.
    turned: bool,
    /// The eye stands beside the car to watch it crash.
    watching: bool,
    /// Which way the car went when that began.
    course: f32,
    /// The last knock and the hardest: how fast the car went, in km/h, and how hard, in g.
    impact: Option<(f32, f32)>,
    worst: Option<(f32, f32)>,
    costs: Vec<(&'static str, u32)>,
    still: f32,
    fresh: bool,
    dice: Dice,
    verdict: Option<Verdict>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let Plan {
        recipe,
        props,
        cars,
        plate,
    } = plan(level);
    let game = Crash {
        level,
        cars: cars
            .into_iter()
            .map(|(at, turn)| Car::new(at, turn))
            .collect(),
        props,
        grains: VecDeque::new(),
        skids: VecDeque::new(),
        laid: 0,
        marks: [None; 4],
        loose: Vec::new(),
        xray: false,
        edition: 0,
        plate,
        pressing: false,
        lifting: false,
        down: 0.0,
        slowly: true,
        share: 1.0,
        since: 9.0,
        rough: 9.0,
        clock: 0.0,
        stick: Vec2::ZERO,
        typed: [false; 5],
        begun: false,
        turned: false,
        watching: false,
        course: 0.0,
        impact: None,
        worst: None,
        costs: Vec::new(),
        still: 0.0,
        fresh: false,
        dice: Dice(0x0BAD_CA5E),
        verdict: None,
    };
    (recipe, Box::new(game))
}

/// A body of the engine as the car meets it.
fn block(body: &Body, at: Vec3, turn: Quat, velocity: Vec3) -> Option<Block> {
    let (half, round, turn, volume) = match body.shape {
        Shape::Cuboid(half) => (half, false, turn, 8.0 * half.element_product()),
        Shape::Wheel(half, r) => (
            vec3(r, half, 0.0),
            true,
            // Its axle lies along x.
            turn * Quat::from_rotation_z(-PI / 2.0),
            PI * r * r * half * 2.0,
        ),
        _ => return None,
    };
    let mut block = Block::new(at, turn, half, round);
    if !body.fixed && !body.guided {
        block.light = 1.0 / (volume * body.density);
    }
    block.velocity = velocity;
    Some(block)
}

impl Crash {
    /// The blocks that cars meet, and which body each is. The ground is seen to elsewhere.
    fn blocks(&self, field: &Field) -> (Vec<Block>, Vec<usize>) {
        let mut all = (Vec::new(), Vec::new());
        for (k, body) in field.bodies.iter().enumerate() {
            if self.props.get(k) == Some(&Prop::Ground) {
                continue;
            }
            let (at, turn) = field.world.pose(k);
            let velocity = if self.plate == Some(k) {
                Vec3::Y * self.pace()
            } else if body.fixed {
                Vec3::ZERO
            } else {
                field.world.velocity(k)
            };
            if let Some(mut block) = block(body, at, turn, velocity) {
                block.road = self.props.get(k) == Some(&Prop::Ramp);
                all.0.push(block);
                all.1.push(k);
            }
        }
        all
    }

    /// How fast the plate of the press goes up, in m/s.
    fn pace(&self) -> f32 {
        match (self.pressing, self.lifting) {
            (false, _) => 0.0,
            (true, false) => -PLATE,
            (true, true) => 2.0 * PLATE,
        }
    }

    /// Whether the player's car is about to hit something.
    fn looms(&self, blocks: &[Block], bodies: &[usize]) -> bool {
        let car = &self.cars[0];
        let speed = car.velocity.length();
        if speed < 5.0 {
            return false;
        }
        let way = car.velocity / speed;
        let long = (car.turn.inverse() * way).abs();
        // From its middle to its end, whichever goes ahead.
        let reach = (long.x * 1.0 + long.z * 2.2).max(1.0);
        let nose = car.at + car.turn * vec3(0.0, 0.55, 0.2) + way * (reach - 0.6);
        let to = nose + car.velocity * SOON;
        let falls = car.velocity.y < -4.5 && car.at.y + car.velocity.y * SOON < 0.35;
        let others = self.cars[1..].iter().map(|other| {
            let middle = other.at + other.turn * vec3(0.0, 0.6, 0.2);
            Block::new(middle, other.turn, vec3(1.0, 0.6, 2.1), false)
        });
        // The road is no obstacle.
        let hits = |block: &Block| {
            block.light < 0.03
                && [nose, to].iter().any(|&at| {
                    block
                        .out(at, 0.45)
                        .is_some_and(|(out, _)| out.dot(way) < -0.55)
                })
        };
        let ramp = |k: &usize| self.props.get(*k) == Some(&Prop::Ramp);
        let mut stand = blocks.iter().zip(bodies).filter(|(_, k)| !ramp(k));
        falls || stand.any(|(block, _)| hits(block)) || others.into_iter().any(|block| hits(&block))
    }

    fn grain(&mut self, matter: Matter, at: Vec3, velocity: Vec3, life: f32, size: f32) {
        if self.grains.len() >= GRAINS {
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
        let lattice = lattice();
        for which in 0..self.cars.len() {
            let car = &mut self.cars[which];
            let sparks = std::mem::take(&mut car.sparks);
            let shards = std::mem::take(&mut car.shards);
            for (k, &(at, velocity)) in sparks.iter().enumerate() {
                if k >= 14 {
                    break;
                }
                let up = self.dice.spread(0.5) + 0.8;
                let velocity = velocity * 0.75 + self.anywhere(1.3) + Vec3::Y * up;
                self.grain(Matter::Spark, at, velocity, 0.35, 0.012);
                if k % 3 == 0 {
                    let velocity = velocity * 0.4;
                    self.grain(Matter::Flake(which as u8), at, velocity, 6.0, 0.022);
                }
            }
            for (k, &node) in shards.iter().enumerate() {
                if k >= 24 {
                    break;
                }
                let node = node as usize;
                // Laminated glass holds together.
                let front = lattice.nodes[node].at.z > 0.2;
                for _ in 0..if front { 1 } else { 5 } {
                    let car = &self.cars[which];
                    let (at, velocity) = (car.soft.at(node), car.soft.velocity(node));
                    let (off, throw) = (self.anywhere(0.09), self.anywhere(1.6));
                    self.grain(Matter::Glass, at + off, velocity * 0.8 + throw, 9.0, 0.016);
                }
            }
            let car = &self.cars[which];
            if !car.runs && !car.asleep {
                let motor = car.at + car.turn * vec3(0.0, 0.75, 1.6);
                if self.dice.spread(0.5) > 0.1 {
                    let drift = self.anywhere(0.35) + Vec3::Y * 0.7;
                    let at = motor + self.anywhere(0.3);
                    self.grain(Matter::Steam, at, drift, 2.4, 0.34);
                }
            }
            for k in 0..4 {
                let wheel = self.cars[which].wheels[k];
                if let Some(foot) = wheel.foot
                    && wheel.slip > 3.5
                    && self.dice.spread(0.5) > 0.0
                {
                    let drift = self.anywhere(0.5) + Vec3::Y * 0.3;
                    self.grain(Matter::Smoke, foot + Vec3::Y * 0.1, drift, 0.9, 0.3);
                }
            }
        }
        let clock = self.clock;
        self.grains.retain(|grain| clock - grain.born < grain.life);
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
            let (_, turn, velocity) = car.hub(k);
            let along = velocity.with_y(0.0).normalize_or(Vec3::Z);
            let wide = TREAD * 0.8 * (0.5 + 0.5 * (turn * Vec3::Z).dot(along).abs());
            let side = along.cross(Vec3::Y) * wide;
            let edge = [foot - side, foot + side].map(|at| at + Vec3::Y * 0.008);
            if let Some([a, b]) = self.marks[k] {
                if a.distance(edge[0]) < 0.12 {
                    continue;
                }
                let dark = (wheel.slip / 7.0).clamp(0.25, 0.75);
                self.skids.push_back(([a, b, edge[1], edge[0]], dark));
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
        if self.level != 2 || !self.begun {
            return;
        }
        let to = self.cars[0].at;
        let car = &mut self.cars[1];
        if car.jolt > HARD || !car.runs {
            car.stick = Vec2::ZERO;
            return;
        }
        let off = car.turn.inverse() * (to - car.at);
        let aim = if off.z > 9.0 { off.x / off.z } else { 0.0 };
        let gas = ((ONCOMING - car.speed()) * 0.4).clamp(-0.4, 1.0);
        car.stick = Vec2::new((-aim * 4.0).clamp(-0.6, 0.6), gas);
    }

    /// Ends the level once the wreck lies still.
    fn assess(&mut self, dt: f32) {
        // A bent part springs a little as the car settles, which repairs nothing.
        let costs = bill(&self.cars[0]);
        if self.verdict.is_none() && sum(&costs) > sum(&self.costs) {
            self.costs = costs;
        }
        let cost = sum(&self.costs);
        let car = &self.cars[0];
        let free = self.level == NAMES.len() - 1;
        let lies = car.velocity.length() < 0.35 && self.stick == Vec2::ZERO && !self.pressing;
        self.still = if lies { self.still + dt } else { 0.0 };
        if free || self.verdict.is_some() || cost < DENT || self.still < REST {
            return;
        }
        let stars = STARS[self.level].iter();
        let stars = stars.filter(|&&star| cost >= star * 1000).count() as u8;
        let mut costs = self.costs.clone();
        costs.sort_by_key(|&(_, cost)| std::cmp::Reverse(cost));
        let parts: Vec<String> = costs
            .iter()
            .take(4)
            .map(|&(name, cost)| format!("{name} {}", dollars(cost)))
            .collect();
        let rest: u32 = costs.iter().skip(4).map(|(_, cost)| cost).sum();
        let mut text = parts.join(", ");
        if rest > 0 {
            text += &format!(", the rest {}", dollars(rest));
        }
        text = text[..1].to_uppercase() + &text[1..] + ".";
        if let Some((speed, jolt)) = self.worst {
            text = format!("{speed:.0} km/h, {jolt:.0} g on the seats. {text}");
        }
        self.verdict = Some(Verdict {
            title: if cost >= WORTH {
                "Written off".into()
            } else {
                format!("{} of damage", dollars(cost))
            },
            text,
            stars: Some(stars),
            score: Some(cost),
        });
    }

    fn lean(&self) -> Vec2 {
        if self.plate.is_some() {
            // Nobody drives a car that is about to be scrap.
            return Vec2::ZERO;
        }
        let [up, down, left, right, _] = self.typed.map(|on| f32::from(u8::from(on)));
        (self.stick + Vec2::new(right - left, up - down)).clamp(Vec2::NEG_ONE, Vec2::ONE)
    }

    /// Whether the player's car hit something hard since it was last whole.
    pub fn hit(&self) -> bool {
        self.impact.is_some()
    }

    /// Seconds of the scene since it began.
    pub fn now(&self) -> f32 {
        self.clock
    }
}

impl Game for Crash {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        self.clock += dt;
        self.since += dt;
        let (mut blocks, bodies) = self.blocks(field);
        let speed = self.cars[0].velocity.length();
        let over = self.verdict.is_some();
        self.cars[0].stick = if over { Vec2::ZERO } else { self.lean() };
        self.cars[0].handbrake = self.typed[4];
        self.oncoming();
        let jolts: Vec<f32> = self.cars.iter().map(|car| car.jolt).collect();
        for car in &mut self.cars {
            car.jolt = 0.0;
        }
        let looms = self.looms(&blocks, &bodies);
        let crash = looms || self.rough < FOLDS || self.pace() < 0.0;
        let events = car::step(&mut self.cars, &mut blocks, dt, gravity, crash);
        let felt = self.cars[0].jolt;
        self.rough = if felt > ROUGH { 0.0 } else { self.rough + dt };
        for (car, jolt) in self.cars.iter_mut().zip(jolts) {
            car.jolt = car.jolt.max(jolt);
        }
        for (block, &k) in blocks.iter().zip(&bodies) {
            if block.weight > 0.0 && block.light > 0.0 {
                field.world.shove(k, block.push, block.spot / block.weight);
            }
        }
        for (which, k) in events.wheels {
            let (at, turn, velocity) = self.cars[which].hub(k);
            let mut wheel = Body::new(Shape::Wheel(TREAD, TIRE), at);
            wheel.turn = turn;
            wheel.density = 170.0;
            wheel.velocity = velocity;
            let body = field.add(wheel);
            field.world.push(body, velocity);
            self.props.push(Prop::Wheel);
            self.loose.push((body, which, k));
        }
        if let Some(plate) = self.plate {
            self.down = (self.down - self.pace() * dt).clamp(0.0, HIGH - LOW);
            // Once it is all the way down it goes back up, to show what it did.
            self.lifting |= self.down >= HIGH - LOW;
            if self.lifting && self.down <= 0.0 {
                (self.pressing, self.lifting) = (false, false);
            }
            // Also while it rests: some engines let it go on at the speed it had.
            let from = field.bodies[plate].at;
            let to = from - Vec3::Y * self.down;
            field.world.swing(plate, to, Quat::IDENTITY, dt);
        }
        if felt > HARD {
            if self.since > 1.0 || self.impact.is_none_or(|(_, jolt)| felt > jolt) {
                let speed = if self.since > 1.0 {
                    speed * 3.6
                } else {
                    self.impact.map_or(speed * 3.6, |(speed, _)| speed)
                };
                self.impact = Some((speed, felt));
                if self.worst.is_none_or(|(_, jolt)| felt > jolt) {
                    self.worst = self.impact;
                }
            }
            self.since = 0.0;
            field.thump((felt / 40.0).max(0.2));
            if felt > 9.0 {
                for _ in 0..3 {
                    let at = self.cars[0].at + self.cars[0].turn * vec3(0.0, 0.4, 2.0);
                    let off = self.anywhere(0.7);
                    let drift = self.anywhere(1.6) + Vec3::Y * 0.6;
                    self.grain(Matter::Dust, at + off, drift, 1.4, 0.4);
                }
            }
        }
        for car in &mut self.cars {
            if car.runs && car.shoved() > 0.2 {
                car.runs = false;
            }
        }
        self.scatter();
        self.mark();
        // Time slows down just before it hits, and picks up again after.
        let slow = self.slowly && (looms || self.since < AFTER);
        self.share = if slow {
            SLOW
        } else {
            self.share + (1.0 - self.share) * 0.22
        };
        if slow && !self.watching {
            self.watching = true;
            let way = self.cars[0].velocity;
            self.course = way.x.atan2(way.z);
            self.turned = false;
        }
        if self.watching && self.since > 1.0 && self.cars[0].stick.y != 0.0 && speed > 2.0 {
            self.watching = false;
        }
        self.begun |= self.lean() != Vec2::ZERO || self.pressing;
        self.assess(dt);
    }

    fn drives(&mut self, stick: Vec3) -> Vec3 {
        self.stick = Vec2::new(-stick.x, stick.z);
        Vec3::ZERO
    }

    fn stick(&self) -> bool {
        self.verdict.is_none() && self.plate.is_none()
    }

    fn typed(&mut self, key: &str, down: bool) -> bool {
        let Some(k) = ["up", "down", "left", "right", "space"]
            .iter()
            .position(|&known| known == key)
        else {
            return false;
        };
        self.typed[k] = down;
        true
    }

    fn slow(&self) -> f32 {
        self.share
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn finger(&mut self, _tip: Tip, touch: Touch, _field: &mut Field) -> bool {
        // It goes on to turn the eye.
        self.turned |= touch == Touch::Press;
        false
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        let mut keys = Vec::new();
        if self.plate.is_some() {
            let mut press = Key::new(PRESS, if self.pressing { "Stop" } else { "Press" });
            press.main = !self.pressing;
            keys.push(press);
        }
        let mut repair = Key::new(REPAIR, "Repair");
        repair.live = self.begun;
        keys.push(repair);
        let mut slowly = Key::new(SLOWLY, "Slow motion");
        slowly.on = self.slowly;
        let mut xray = Key::new(XRAY, "X-ray");
        xray.on = self.xray;
        keys.extend([slowly, xray]);
        vec![keys]
    }

    fn strike(&mut self, key: usize, _field: &mut Field) {
        match key {
            REPAIR => self.fresh = true,
            PRESS => self.pressing = !self.pressing,
            SLOWLY => self.slowly = !self.slowly,
            _ => self.xray = !self.xray,
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        let Plan {
            recipe,
            props,
            cars,
            plate,
        } = plan(self.level);
        self.cars = cars
            .into_iter()
            .map(|(at, turn)| Car::new(at, turn))
            .collect();
        self.props = props;
        self.plate = plate;
        self.edition += 1;
        self.grains.clear();
        self.skids.clear();
        self.laid += 1;
        self.marks = [None; 4];
        self.loose.clear();
        (self.pressing, self.lifting, self.down) = (false, false, 0.0);
        (self.share, self.since, self.still) = (1.0, 9.0, 0.0);
        (self.begun, self.turned, self.watching) = (false, false, false);
        self.rough = 9.0;
        (self.impact, self.worst) = (None, None);
        self.costs.clear();
        self.verdict = None;
        Some(recipe)
    }

    fn view(&self) -> (Vec3, f32) {
        let car = &self.cars[0];
        let haste = (car.velocity.length() * 0.003).min(0.09);
        if self.plate.is_some() {
            return (car.at + Vec3::Y * 0.9, 0.36);
        }
        if self.watching {
            // Another car that it hits belongs in the picture as well.
            let ahead = vec3(self.course.sin(), 0.0, self.course.cos());
            let far = if self.level < 2 { 0.3 } else { 0.9 };
            return (car.at + ahead * far + Vec3::Y * 0.7, 0.35 + haste);
        }
        (car.at + Vec3::Y * 0.7, 0.31 + haste)
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            // Of the press, from the side, where no post stands before the car.
            yaw: if self.plate.is_some() { 1.62 } else { PI },
            pitch: if self.plate.is_some() { 0.09 } else { 0.26 },
            ..Orbit::default()
        }
    }

    fn behind(&self) -> Option<(f32, f32)> {
        let car = &self.cars[0];
        let back = car.turn * Vec3::NEG_Z;
        if self.watching && self.turned {
            return None;
        }
        if self.watching {
            // Beside the car, a little ahead of it. The side of a parked car, which it hits, shows
            // only from behind.
            let side = if self.level == 3 { 1.2 } else { 1.95 };
            return Some((self.course + PI + side, 2.4));
        }
        (back.y.abs() < 0.9 && self.plate.is_none())
            .then(|| (back.x.atan2(back.z), car.velocity.length()))
    }

    fn sun(&self) -> Option<Vec3> {
        Some(vec3(-8.0, 13.0, -6.0))
    }

    fn crash(&self) -> Option<&Crash> {
        Some(self)
    }

    fn hud(&self) -> Hud {
        let car = &self.cars[0];
        let cost = sum(&self.costs);
        let speed = car.velocity.length() * 3.6;
        let hint = match self.impact {
            _ if !self.begun => Some(match self.level {
                0 => "Push the stick up and hit the wall. The faster, the worse.",
                1 => "All of the car, on one pole.",
                2 => "They will not brake either.",
                3 => "Somebody parked across the road.",
                4 => "Up the ramp. Two cars wait behind it.",
                5 => "The road ends after 40 meters. Keep going.",
                6 => "Press, and watch it fold. X-ray shows what gives.",
                _ => "Wreck what you like. Repair starts over.",
            }),
            _ => None,
        };
        let told = self
            .impact
            .filter(|_| self.since < 1.6)
            .map(|(speed, jolt)| format!("{speed:.0} km/h, {jolt:.0} g"));
        let dead = (!car.runs && self.verdict.is_none() && self.since > 1.6)
            .then(|| "The motor is gone. Let go of the stick for the bill.".to_owned());
        let gave = (self.xray && self.verdict.is_none())
            .then(|| "Orange has given way, red the most.".to_owned());
        Hud {
            facts: vec![("", format!("{speed:.0} km/h")), ("Damage", dollars(cost))],
            hint: hint.map(str::to_owned).or(told).or(dead).or(gave),
        }
    }

    fn again(&self) -> &'static str {
        "Repair"
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
