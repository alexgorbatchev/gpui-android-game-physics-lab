//! A car that drives on its suspension and crumples: all of it is one soft body.

use std::{
    f32::consts::{PI, TAU},
    sync::Arc,
};

use bevy::{
    math::{Mat3, Quat, Vec2, Vec3},
    tasks::ComputeTaskPool,
};

use super::{
    drive::{Drive, HEFT, LONG, Now, WIDE},
    lattice::{HUBS, Kind, Lattice, TIRE, TREAD, lattice},
    shell::{Finish, shell},
    soft::{Block, Form, Grid, Pairs, RATE, Soft, clash, rotation},
};

/// How well a tire holds, and how much less under a kilonewton more than its usual load.
const GRIP: f32 = 1.02;
const HEAVY: f32 = 0.018;
const USUAL: f32 = 4_000.0;
/// How much it slips where it holds best: along, as a share of the speed, and across, as the
/// tangent of the angle.
const ALONG: f32 = 0.11;
const ACROSS: f32 = 0.16;
/// Of a tire on its rim, in newtons a meter, and once it is flat against that.
const BOUNCY: f32 = 2.4e5;
const RIM: f32 = 1.8e6;
/// What a wheel bears before it folds.
const BURST: f32 = 45_000.0;
/// How far a tire gives before it is on its rim, in meters.
const WALLS: f32 = 0.06;
/// Springs, in newtons a meter, dampers, in newton seconds a meter, and the bars that keep the
/// car level in turns, front and rear.
const SPRING: [f32; 2] = [31_000.0, 32_000.0];
const DAMPER: f32 = 2_900.0;
const LEVEL: [f32; 2] = [13_000.0, 8_000.0];
/// How far a spring gives either way before it hits its stop, and how hard that is.
const TRAVEL: f32 = 0.085;
const STOP: f32 = 4.0e5;
/// The furthest front wheels turn, in radians, and how fast hands turn them.
const LOCK: f32 = 0.61;
const HANDS: f32 = 1.5;
/// How much the air holds it back, in newtons for each m²/s².
const AIR: f32 = 0.52;
/// A car sleeps once its nodes move no faster than this for a while, all in all.
const STILL: f32 = 0.08;
const WAIT: f32 = 0.7;
/// How far a pane may be out of shape before it breaks, in meters.
const FLAWS: f32 = 0.028;

#[derive(Clone, Copy, Debug)]
pub struct Wheel {
    /// How fast and how far it turned.
    pub rate: f32,
    pub roll: f32,
    pub steer: f32,
    /// Came off.
    pub lost: bool,
    /// How hard it slides over the ground, in m/s, and where, if it touches.
    pub slip: f32,
    pub foot: Option<Vec3>,
    /// How long its spring was at the last step.
    long: f32,
    /// What its spring bears at rest.
    load: f32,
    first: f32,
    /// How far out of line what is left of its arms holds it.
    pub toe: f32,
    /// How much faster it turns than the ground goes by, as a share of that.
    share: f32,
}

/// Where a car is at one moment. Small, for a tape keeps thousands of them.
#[derive(Clone, Debug, Default)]
pub struct Moment {
    at: Vec3,
    turn: Quat,
    /// From there along the axes of the world, in steps of half a millimeter.
    nodes: Vec<[i16; 3]>,
    /// How far each wheel is steered, and how far it rolled.
    wheels: [[f32; 2]; 4],
}

impl Moment {
    const FINE: f32 = 5.0e-4;

    pub fn node(&self, k: usize) -> Vec3 {
        self.at + Vec3::from_array(self.nodes[k].map(f32::from)) * Self::FINE
    }

    /// Where the car is and faces.
    pub fn frame(&self) -> (Vec3, Quat) {
        (self.at, self.turn)
    }

    /// The node nearest to a line from `from` along `along`, no further than `slack` from it, and
    /// where it is. The first of several that are about as near.
    pub fn pick(&self, from: Vec3, along: Vec3, slack: f32) -> Option<(usize, Vec3)> {
        let skin = &lattice().soft.radius;
        let near = (0..self.nodes.len()).filter_map(|k| {
            let at = self.node(k);
            let far = (at - from).dot(along);
            let off = (at - from - along * far).length();
            (skin[k] > 0.0 && far > 0.0 && off < slack).then_some((k, at, far + off * 1.5))
        });
        near.min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(k, at, _)| (k, at))
    }
}

/// What is broken on a car. Shared by all moments between which it does not change.
#[derive(Clone, Debug, Default)]
pub struct Wear {
    /// Bent for good, from 0 to 1, for each node.
    pub bent: Vec<f32>,
    /// How much of the windshield around each node is cracked.
    pub cracked: Vec<f32>,
    /// Which panes are gone.
    pub gone: Vec<bool>,
    /// Which wheels are.
    pub lost: [bool; 4],
    /// How far each beam gave, from 0 to 254, and 255 for one that broke.
    pub flow: Vec<u8>,
}

/// A car at one moment, with all that it takes to draw it.
#[derive(Clone, Debug)]
pub struct Shot {
    pub moment: Arc<Moment>,
    pub wear: Arc<Wear>,
    pub braking: bool,
}

/// Where a car and its nodes are, to draw it.
#[derive(Clone, Debug, Default)]
pub struct Pose {
    pub at: Vec3,
    pub turn: Quat,
    /// In the axes of the car, as all that follows.
    pub nodes: Vec<Vec3>,
    pub turns: Vec<Quat>,
    /// The middle of each wheel, how it is turned, with its outside at positive x, and how it
    /// rolled.
    pub wheels: [(Vec3, Quat, Quat); 4],
    /// Where each pane is as a whole, and how it is turned.
    pub panes: Vec<(Vec3, Quat)>,
}

#[derive(Clone, Debug)]
pub struct Car {
    pub soft: Soft,
    pub wheels: [Wheel; 4],
    /// The frame of the cabin.
    pub at: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    /// How fast it turns to its left, in rad/s.
    yaw: f32,
    /// Right and up, as the driver pushes the stick.
    pub stick: Vec2,
    pub handbrake: bool,
    /// The motor runs.
    pub runs: bool,
    pub drive: Drive,
    pub wear: Arc<Wear>,
    pub asleep: bool,
    calm: f32,
    /// How each pane was turned last.
    fits: Vec<Quat>,
    pub moment: Arc<Moment>,
    steer: f32,
    /// The hardest jolt that the cabin took, in g.
    pub jolt: f32,
    pace: Vec3,
    felt: u32,
    /// Where metal struck sparks since that was last read, and how fast they fly.
    pub sparks: Vec<(Vec3, Vec3)>,
    /// The work that bent it in the last step, in joules.
    pub hurt: f32,
    /// Bits of glass and of clear plastic that came off since that was last read: where, how
    /// fast, and what they are of.
    pub bits: Vec<(Vec3, Vec3, Finish)>,
}

/// How long the cabin takes a jolt before it counts, in steps: 8 ms, about as crash tests do.
const FELT: u32 = 8;
/// How many times shorter steps are in a crash.
const CRASH: u32 = 3;
/// How far the arms of a wheel turn it without being bent.
const FLEX: f32 = 0.02;

impl Car {
    pub fn new(at: Vec3, turn: Quat) -> Self {
        let lattice = lattice();
        let count = lattice.nodes.len();
        let mut car = Self {
            soft: lattice.soft.clone(),
            wheels: [Wheel {
                rate: 0.0,
                roll: 0.0,
                steer: 0.0,
                lost: false,
                slip: 0.0,
                foot: None,
                long: 0.0,
                load: 0.0,
                first: 0.0,
                toe: 0.0,
                share: 0.0,
            }; 4],
            at,
            turn,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            stick: Vec2::ZERO,
            handbrake: false,
            runs: true,
            drive: Drive::default(),
            wear: Arc::new(Wear {
                bent: vec![0.0; count],
                cracked: vec![0.0; count],
                gone: vec![false; lattice.panes.len()],
                lost: [false; 4],
                flow: vec![0; lattice.kinds.len()],
            }),
            asleep: false,
            calm: 0.0,
            fits: vec![turn; lattice.panes.len()],
            moment: Arc::default(),
            steer: 0.0,
            jolt: 0.0,
            pace: Vec3::ZERO,
            felt: 0,
            sparks: Vec::new(),
            hurt: 0.0,
            bits: Vec::new(),
        };
        // The share of the car on each axle, and how much more a spring bears as it leans.
        let middle: f32 = lattice
            .nodes
            .iter()
            .enumerate()
            .map(|(k, node)| node.at.z / car.soft.light(k))
            .sum::<f32>()
            / lattice.mass;
        let front = (middle - HUBS[2].z) / (HUBS[0].z - HUBS[2].z);
        let sprung = lattice.mass - 8.0 * 19.0;
        for (k, (wheel, corner)) in car.wheels.iter_mut().zip(&lattice.corners).enumerate() {
            let [low, top] = [corner.lower, corner.top].map(|k| lattice.nodes[k as usize].at);
            let share = if k < 2 { front } else { 1.0 - front } / 2.0;
            wheel.first = low.distance(top);
            wheel.long = wheel.first;
            wheel.load = sprung * 9.81 * share / ((top.y - low.y) / wheel.first);
        }
        for (k, node) in lattice.nodes.iter().enumerate() {
            car.soft.put(k, at + turn * node.at);
        }
        car.moment = Arc::new(car.now());
        car
    }

    pub fn push(&mut self, velocity: Vec3) {
        for k in 0..self.soft.count() {
            self.soft.set(k, velocity);
        }
        let ahead = velocity.dot(self.turn * Vec3::Z);
        for wheel in &mut self.wheels {
            wheel.rate = ahead / TIRE;
        }
        self.velocity = velocity;
        self.pace = velocity;
        self.wake();
    }

    fn now(&self) -> Moment {
        let pack = |k: usize| {
            let from = (self.soft.at(k) - self.at) / Moment::FINE;
            from.to_array().map(|part| part.round() as i16)
        };
        Moment {
            at: self.at,
            turn: self.turn,
            nodes: (0..self.soft.count()).map(pack).collect(),
            wheels: self
                .wheels
                .map(|wheel| [wheel.steer + wheel.toe, wheel.roll]),
        }
    }

    /// The car as it is now.
    pub fn shot(&self) -> Shot {
        Shot {
            moment: self.moment.clone(),
            wear: self.wear.clone(),
            braking: self.runs && self.drive.braking() && !self.asleep,
        }
    }

    /// Moves all of it, as it is, so that its frame is at `at`, turned by `turn`, and holds it
    /// there.
    pub fn carry(&mut self, at: Vec3, turn: Quat) {
        let by = (turn * self.turn.inverse()).normalize();
        for k in 0..self.soft.count() {
            self.soft.put(k, at + by * (self.soft.at(k) - self.at));
        }
        for fit in &mut self.fits {
            *fit = by * *fit;
        }
        (self.at, self.turn) = (at, turn);
        self.push(Vec3::ZERO);
        self.moment = Arc::new(self.now());
    }

    /// The lowest that any of it reaches above the ground.
    pub fn low(&self) -> f32 {
        let tires = (0..4).filter(|&k| !self.wheels[k].lost);
        let tires = tires.map(|k| self.axle(k).0.y - TIRE);
        tires.fold(self.soft.bounds().0.y - 0.04, f32::min)
    }

    pub fn wake(&mut self) {
        self.asleep = false;
        self.calm = 0.0;
    }

    /// How far the motor is out of its place, in meters.
    pub fn shoved(&self) -> f32 {
        let lattice = lattice();
        let (mut off, mut count) = (Vec3::ZERO, 0.0);
        for &k in &lattice.motor {
            let k = k as usize;
            off += self.turn.inverse() * (self.soft.at(k) - self.at) - lattice.nodes[k].at;
            count += 1.0;
        }
        (off / count).length()
    }

    /// How fast it goes forward, in m/s.
    pub fn speed(&self) -> f32 {
        self.velocity.dot(self.turn * Vec3::Z)
    }

    /// The middle of a wheel, and how its axle lies: its x to the left of the car.
    fn axle(&self, k: usize) -> (Vec3, Quat) {
        let steer = self.wheels[k].steer + self.wheels[k].toe;
        axle(k, |node| self.soft.at(node), self.turn, steer)
    }

    /// Pushes a wheel at the ground: `press` out of it, and `drag` along it.
    fn load(&mut self, k: usize, press: Vec3, drag: Vec3, side: Vec3) {
        let corner = &lattice().corners[k];
        let (u, l) = (corner.upper as usize, corner.lower as usize);
        // What pushes at the foot of the tire to a side tips the upright.
        for (node, share, tips) in [(u, 0.42, -0.6), (l, 0.58, 1.6)] {
            let push = (press + drag) * share + side * tips;
            self.soft.push(node, push);
        }
    }

    fn tire(&mut self, k: usize, (torque, brake): (f32, f32), blocks: &mut [Block], h: f32) {
        if self.wheels[k].lost {
            return;
        }
        let (at, turn) = self.axle(k);
        let axis = turn * Vec3::X;
        let corner = &lattice().corners[k];
        let moves = |car: &Self| {
            let [a, b] = [corner.upper, corner.lower].map(|k| car.soft.velocity(k as usize));
            a * 0.42 + b * 0.58
        };
        // The ground, and then whatever else it stands on or runs into.
        let lean = axis.y.abs();
        let deep = TIRE * (1.0 - lean * lean).sqrt() + TREAD * lean - at.y;
        let mut deepest = (deep > 0.0).then_some((Vec3::Y, deep, usize::MAX));
        for (j, block) in blocks.iter().enumerate() {
            if let Some((out, deep)) = block.out(at, TIRE)
                && deepest.is_none_or(|(_, most, _)| deep > most)
            {
                deepest = Some((out, deep, j));
            }
        }
        let wheel = &mut self.wheels[k];
        wheel.foot = None;
        wheel.slip = 0.0;
        wheel.share = 0.0;
        wheel.rate += torque * h / HEFT;
        let slow = (brake * h / HEFT).min(wheel.rate.abs());
        wheel.rate -= slow.copysign(wheel.rate);
        if let Some((out, deep, j)) = deepest {
            let ground = blocks.get(j).map_or(Vec3::ZERO, |block| block.velocity);
            let velocity = moves(self) - ground;
            let into = -velocity.dot(out);
            let force = BOUNCY * deep.min(WALLS) + RIM * (deep - WALLS).max(0.0) + 2_400.0 * into;
            // No more than what stops the wheel within two steps.
            let light = self.soft.light(corner.upper as usize) / 2.0;
            let most = (into.max(0.0) + deep / h * 0.3) / light;
            let press = (force.clamp(0.0, BURST) * h).min(most.max(0.0));
            let ahead = axis.cross(out).normalize_or(Vec3::Z);
            let side = out.cross(ahead);
            let (vl, vs) = (velocity.dot(ahead), velocity.dot(side));
            let wheel = &mut self.wheels[k];
            let slip = wheel.rate * TIRE - vl;
            let load = press / h;
            let hold = GRIP * (1.0 - HEAVY * (load - USUAL) / 1_000.0).clamp(0.6, 1.08) * press;
            let pace = vl.abs().max(2.0);
            wheel.share = slip / pace;
            // The magic formula: both ways share what the tire can hold.
            let (along, across) = (slip / pace / ALONG, vs / pace / ACROSS);
            let much = along.hypot(across);
            let pull = if much > 1e-6 {
                (1.4 * (2.084 * much).atan()).sin() / much
            } else {
                0.0
            };
            let (long, wide) = (along * pull * hold, -across * pull * hold);
            // No more than what ends the slip within a step.
            let most = slip.abs() / (light + TIRE * TIRE / HEFT);
            let long = long.clamp(-most, most);
            let most = vs.abs() / light * 0.5;
            let wide = wide.clamp(-most, most);
            wheel.rate -= long * TIRE / HEFT;
            wheel.slip = if much > 1.3 { slip.hypot(vs) } else { 0.0 };
            wheel.foot = Some(at - out * (TIRE - deep));
            self.load(k, out * press, ahead * long, side * wide);
            if let Some(block) = blocks.get_mut(j) {
                let push = out * press + ahead * long + side * wide;
                block.velocity -= push * block.light;
                block.push -= push;
                block.spot += at * press;
                block.weight += press;
            }
        }
        let wheel = &mut self.wheels[k];
        wheel.roll = (wheel.roll + wheel.rate * h) % TAU;
    }

    fn springs(&mut self, h: f32) {
        let lattice = lattice();
        let mut gives = [0.0; 4];
        for (k, give) in gives.iter_mut().enumerate() {
            let corner = &lattice.corners[k];
            let [low, top] = [corner.lower, corner.top].map(|k| self.soft.at(k as usize));
            *give = self.wheels[k].first - low.distance(top);
        }
        for k in 0..4 {
            if self.wheels[k].lost {
                continue;
            }
            let corner = &lattice.corners[k];
            let (low, top) = (corner.lower as usize, corner.top as usize);
            let way = self.soft.at(top) - self.soft.at(low);
            let long = way.length().max(1e-3);
            let way = way / long;
            let swing = (self.soft.velocity(top) - self.soft.velocity(low)).dot(way);
            let give = gives[k];
            let past = give.abs() - TRAVEL;
            let mut force = self.wheels[k].load + SPRING[k / 2] * give;
            // A damper takes no more than what there is to take.
            let light = self.soft.light(top) + self.soft.light(low);
            force -= swing * (1.0 - (-DAMPER * h * light).exp()) / (h * light);
            force += LEVEL[k / 2] * (give - gives[k ^ 1]);
            if past > 0.0 {
                force += (STOP * past).copysign(give);
            }
            let push = way * (force.clamp(-9.0e4, 9.0e4) * h);
            self.soft.push(top, push);
            self.soft.push(low, -push);
        }
    }

    /// Finds where the cabin is and faces.
    fn look(&mut self, dt: f32) {
        let ahead = self.turn * Vec3::Z;
        (self.at, self.turn) = frame(|k| self.soft.at(k), self.turn);
        let now = self.turn * Vec3::Z;
        self.yaw = ahead
            .cross(now)
            .dot(self.turn * Vec3::Y)
            .clamp(-1.0, 1.0)
            .asin()
            / dt;
        self.velocity = self.drift();
    }

    /// How fast the cabin goes.
    fn drift(&self) -> Vec3 {
        let lattice = lattice();
        let all = lattice.cabin.iter().zip(&lattice.shares);
        all.map(|(&k, &share)| self.soft.velocity(k as usize) * share)
            .sum()
    }

    /// Where a wheel is, how it is turned and how fast it goes, in the world.
    pub fn hub(&self, k: usize) -> (Vec3, Quat, Vec3) {
        let (at, turn) = self.axle(k);
        let corner = &lattice().corners[k];
        let ends = [corner.upper, corner.lower].map(|k| self.soft.velocity(k as usize));
        (at, turn, (ends[0] + ends[1]) / 2.0)
    }

    /// Finds wheels that are bent or came off. Gives those that just did.
    fn inspect(&mut self) -> Vec<usize> {
        let lattice = lattice();
        let mut off = Vec::new();
        for k in 0..4 {
            if self.wheels[k].lost {
                continue;
            }
            let corner = &lattice.corners[k];
            let gone = corner
                .arms
                .iter()
                .filter(|&&arm| !self.soft.beams[arm as usize].alive)
                .count();
            let middle = |all: &dyn Fn(u32) -> Vec3| {
                let hub = (all(corner.upper) + all(corner.lower)) / 2.0;
                let base = corner.pivots.iter().map(|&k| all(k)).sum::<Vec3>() / 4.0;
                hub - base
            };
            let back = self.turn.inverse();
            let now = middle(&|k| back * (self.soft.at(k as usize) - self.at));
            let was = middle(&|k| lattice.nodes[k as usize].at);
            let bent = |way: Vec3| (-way.z * way.x.signum()).atan2(way.x.abs());
            // Whole arms flex a little too.
            let toe = (bent(now) - bent(was)) * was.x.signum();
            self.wheels[k].toe = toe - toe.clamp(-FLEX, FLEX);
            if gone > 1 || now.distance(was) > 0.42 {
                self.wheels[k].lost = true;
                Arc::make_mut(&mut self.wear).lost[k] = true;
                off.push(k);
            }
        }
        off
    }

    /// Reads what broke since the last time.
    fn wear(&mut self, dt: f32) {
        let lattice = lattice();
        let broken = std::mem::take(&mut self.soft.broken);
        let work = std::mem::take(&mut self.soft.work);
        self.hurt = work;
        for (k, class) in lattice.nodes.iter().map(|node| node.class).enumerate() {
            // Faster than 3 m/s.
            if self.soft.scrape[k] > 3.0 * dt && !class.glass() {
                self.sparks.push((self.soft.at(k), self.soft.velocity(k)));
            }
            self.soft.scrape[k] = 0.0;
        }
        self.shatter(&broken);
        if work < 0.5 && broken.is_empty() {
            return;
        }
        let wear = Arc::make_mut(&mut self.wear);
        for &k in &broken {
            let beam = self.soft.beams[k as usize];
            if beam.laminated {
                for end in [beam.a, beam.b] {
                    wear.cracked[end as usize] += 1.0;
                    let (at, velocity) =
                        (self.soft.at(end as usize), self.soft.velocity(end as usize));
                    if self.bits.len() < 40 {
                        self.bits.push((at, velocity, Finish::Windshield));
                    }
                }
            }
        }
        for (flow, beam) in wear.flow.iter_mut().zip(&self.soft.beams) {
            *flow = if beam.alive {
                (beam.flow * 254.0).min(254.0) as u8
            } else {
                255
            };
        }
        for (k, held) in lattice.held.iter().enumerate() {
            let mut flow = 0.0;
            for &j in held {
                let beam = &self.soft.beams[j as usize];
                if !matches!(lattice.kinds[j as usize], Kind::Glass | Kind::Mount) {
                    flow += if beam.alive { beam.flow } else { 0.4 };
                }
            }
            let bent = (flow * 0.32).min(1.0);
            // A lamp breaks once what is around it is bent this much.
            let lamp = Lattice::LAMPS;
            if lattice.lamps[k] != Finish::Paint && wear.bent[k] < lamp && bent >= lamp {
                let (at, velocity) = (self.soft.at(k), self.soft.velocity(k));
                self.bits.extend([(at, velocity, lattice.lamps[k]); 14]);
            }
            wear.bent[k] = bent;
        }
    }

    /// Breaks panes that are bent, or whose beams broke. Hardened glass goes all at once.
    fn shatter(&mut self, broken: &[u32]) {
        let lattice = lattice();
        for (k, pane) in lattice.panes.iter().enumerate() {
            if self.wear.gone[k] {
                continue;
            }
            let ((at, turn), off) = pane.fit(|k| self.soft.at(k), self.fits[k]);
            self.fits[k] = turn;
            let whole = self.wear.cracked[usize::from(pane.nodes[0])] < 0.5;
            if pane.laminated {
                if off > FLAWS && whole {
                    // It gives way where it is furthest out of shape.
                    let wear = Arc::make_mut(&mut self.wear);
                    for &node in &pane.nodes {
                        let node = usize::from(node);
                        let to = at + turn * (lattice.nodes[node].at - pane.middle);
                        if self.soft.at(node).distance(to) > FLAWS * 0.5 {
                            wear.cracked[node] += 1.0;
                        }
                    }
                }
                continue;
            }
            let hurt = broken.iter().filter(|k| pane.beams.contains(k)).count();
            if off < FLAWS && hurt < 2 {
                continue;
            }
            Arc::make_mut(&mut self.wear).gone[k] = true;
            let piece = &shell()[pane.piece];
            let bonds = &lattice.bonds[pane.panel];
            for (rest, bond) in piece.points.iter().zip(bonds) {
                let node = usize::from(bond.nodes[0]);
                let at = at + turn * (*rest - pane.middle);
                self.bits
                    .push((at, self.soft.velocity(node), Finish::Glass));
            }
            for &beam in &pane.beams {
                self.soft.cut(beam as usize);
            }
            for node in pane.nodes.iter().map(|&k| usize::from(k)) {
                if lattice.nodes[node].class.glass() {
                    self.soft.drop(node);
                }
            }
        }
    }

    /// Turns the wheels where the driver wants to go, no faster than hands turn a steering
    /// wheel, and lets the drivetrain know.
    fn helm(&mut self, dt: f32) {
        let ahead = self.speed();
        let speed = ahead.abs();
        // As far as the tires can use, and a little more.
        let most = ((LONG * 8.8 / (speed * speed).max(1.0)).atan() + 0.07).min(LOCK);
        let to = -self.stick.x * most;
        let hands = HANDS * dt * if self.stick.x == 0.0 { 1.4 } else { 1.0 };
        self.steer += (to - self.steer).clamp(-hands, hands);
        // The wheel on the inside runs a tighter circle.
        let bend = self.steer.tan() / LONG;
        for (wheel, hub) in self.wheels.iter_mut().zip(&HUBS).take(2) {
            let side = hub.x.signum();
            wheel.steer = (LONG * bend / (1.0 - side * bend * WIDE / 2.0)).atan();
        }
        let now = Now {
            pedal: self.stick.y,
            handbrake: self.handbrake,
            ahead,
            aside: self.velocity.dot(self.turn * Vec3::X),
            yaw: self.yaw,
            steer: self.steer,
            runs: self.runs,
        };
        self.drive.mind(now, dt);
        // The air holds it back.
        let speed = self.velocity.length();
        self.soft
            .waft(self.velocity * (-AIR * speed * dt / lattice().mass));
    }

    /// Goes on by `h` seconds among those of `blocks` that are `near`, and gives these as it
    /// left them.
    fn go(
        &mut self,
        blocks: &[Block],
        near: &[usize],
        h: f32,
        gravity: f32,
        calm: bool,
    ) -> Vec<Block> {
        self.springs(h);
        let mut some: Vec<Block> = near.iter().map(|&k| blocks[k].clone()).collect();
        let speed = self.velocity.dot(self.turn * Vec3::Z);
        let turns = self.drive.turn(
            self.wheels.map(|wheel| wheel.rate),
            self.wheels.map(|wheel| wheel.share),
            speed,
            self.runs,
            h,
        );
        for (k, turns) in turns.into_iter().enumerate() {
            self.tire(k, turns, &mut some, h);
        }
        self.soft.fall(h, gravity);
        self.soft.bear(h);
        if calm {
            self.soft.calm();
        }
        self.soft.ground(h, 0.5);
        for block in &mut some {
            self.soft.collide(block, h);
        }
        some
    }

    /// Whether something that moves is close enough to wake it.
    fn stirred(&self, blocks: &[Block]) -> bool {
        blocks.iter().any(|block| {
            block.velocity.length() > 0.4 && block.at.distance(self.at) < block.reach() + 3.2
        })
    }
}

/// What came of a step.
#[derive(Clone, Debug, Default)]
pub struct Events {
    /// Wheels that came off, by car.
    pub wheels: Vec<(usize, usize)>,
}

/// Moves all cars on by `dt` seconds among `blocks`.
/// A `crash` takes shorter steps, for the forces in it would bend an intact car like rubber.
pub fn step(cars: &mut [Car], blocks: &mut [Block], dt: f32, gravity: f32, crash: bool) -> Events {
    let times = if crash { CRASH } else { 1 };
    let count = (dt * RATE).round().max(1.0) as u32 * times;
    let h = dt / count as f32;
    for car in cars.iter_mut() {
        if car.asleep && (car.stick != Vec2::ZERO || car.stirred(blocks)) {
            car.wake();
        }
        if !car.asleep {
            car.helm(dt);
        }
    }
    // One that comes near wakes the other.
    for k in 0..cars.len() {
        for j in 0..cars.len() {
            let near = cars[k].at.distance(cars[j].at) < 5.6;
            if k != j && near && cars[k].asleep && cars[j].velocity.length() > 0.4 {
                cars[k].wake();
            }
        }
    }
    let mut close: Vec<Vec<usize>> = Vec::new();
    for car in cars.iter() {
        let (low, high) = car.soft.bounds();
        let (middle, half) = ((low + high) / 2.0, (high - low).length() / 2.0);
        let reach = half + car.velocity.length() * dt + 0.6;
        let near = (0..blocks.len()).filter(|&k| {
            let block = &blocks[k];
            let fast = block.velocity.length() * dt;
            if block.form != Form::Box {
                return block.at.distance(middle) < reach + block.reach() + fast;
            }
            // Large walls are near along one side only.
            let from = block.turn.transpose() * (middle - block.at);
            let past = (from.abs() - block.half).max(Vec3::ZERO);
            past.length() < reach + fast
        });
        close.push(near.collect());
    }
    let several = cars.iter().filter(|car| !car.asleep).count() > 1;
    let mut grid = Grid::default();
    let mut pairs = vec![Pairs::default(); cars.len() * cars.len()];
    for s in 0..count {
        let calm = s % (2 * times) == 0;
        let awake: Vec<(&mut Car, &Vec<usize>)> = cars
            .iter_mut()
            .zip(&close)
            .filter(|(car, _)| !car.asleep)
            .collect();
        let nears: Vec<&Vec<usize>> = awake.iter().map(|&(_, near)| near).collect();
        let now = &*blocks;
        let go = |(car, near): (&mut Car, &Vec<usize>)| car.go(now, near, h, gravity, calm);
        let moved: Vec<Vec<Block>> = match ComputeTaskPool::try_get() {
            Some(pool) if several => pool.scope(|scope| {
                for one in awake {
                    scope.spawn(async move { go(one) });
                }
            }),
            _ => awake.into_iter().map(go).collect(),
        };
        let before = if several { blocks.to_vec() } else { Vec::new() };
        for (near, moved) in nears.into_iter().zip(moved) {
            for (&k, block) in near.iter().zip(moved) {
                // Two cars may have pushed the same one.
                match before.get(k) {
                    Some(before) => blocks[k].add(before, &block),
                    None => blocks[k] = block,
                }
            }
        }
        for block in blocks.iter_mut() {
            block.at += block.velocity * h;
        }
        for k in 1..cars.len() {
            let (one, two) = cars.split_at_mut(k);
            for (j, one) in one.iter_mut().enumerate() {
                if one.asleep && two[0].asleep || one.at.distance(two[0].at) > 6.0 {
                    continue;
                }
                let pairs = &mut pairs[k * (k - 1) / 2 + j];
                clash(&mut one.soft, &mut two[0].soft, h, pairs, &mut grid);
            }
        }
        for car in cars.iter_mut().filter(|car| !car.asleep) {
            car.felt += 1;
            if car.felt >= FELT * times {
                car.felt = 0;
                let now = car.drift();
                let jolt = now.distance(car.pace) / ((FELT * times) as f32 * h) / 9.81;
                if jolt > car.jolt {
                    car.jolt = jolt;
                }
                car.pace = now;
            }
        }
    }
    let mut events = Events::default();
    for (which, car) in cars.iter_mut().enumerate() {
        if car.asleep {
            car.hurt = 0.0;
            continue;
        }
        car.look(dt);
        car.wear(dt);
        events
            .wheels
            .extend(car.inspect().into_iter().map(|k| (which, k)));
        let inner = car.soft.stir();
        car.calm = if inner < STILL && car.stick == Vec2::ZERO {
            car.calm + dt
        } else {
            0.0
        };
        if car.calm > WAIT {
            car.push(Vec3::ZERO);
            car.asleep = true;
        }
        car.moment = Arc::new(car.now());
    }
    events
}

/// The car as it was `share` of the way from one moment to the next. `pose` is how it was drawn
/// last.
pub fn pose(from: &Moment, to: &Moment, share: f32, pose: &mut Pose) {
    let lattice = lattice();
    pose.nodes.clear();
    let nodes = 0..from.nodes.len();
    pose.nodes
        .extend(nodes.map(|k| from.node(k).lerp(to.node(k), share)));
    (pose.at, pose.turn) = frame(|k| pose.nodes[k], to.turn);
    let back = pose.turn.inverse();
    for node in &mut pose.nodes {
        *node = back * (*node - pose.at);
    }
    pose.turns.resize(pose.nodes.len(), Quat::IDENTITY);
    for (k, near) in lattice.near.iter().enumerate() {
        let (at, rest) = (pose.nodes[k], lattice.nodes[k].at);
        let mut shape = Mat3::ZERO;
        for &j in near {
            let j = usize::from(j);
            let now = pose.nodes[j] - at;
            // A neighbor that is torn off says nothing about how this one lies.
            if now.length_squared() > 0.3 {
                continue;
            }
            let from = lattice.nodes[j].at - rest;
            shape.x_axis += now * from.x;
            shape.y_axis += now * from.y;
            shape.z_axis += now * from.z;
        }
        pose.turns[k] = rotation(shape, pose.turns[k], 3);
    }
    for (k, hub) in HUBS.iter().enumerate() {
        let [steer, roll] = [0, 1].map(|j| {
            let (a, b) = (from.wheels[k][j], to.wheels[k][j]);
            // It goes around and starts over.
            let b = if j == 1 && (b - a).abs() > 3.0 {
                b + (a - b).signum() * TAU
            } else {
                b
            };
            a + (b - a) * share
        });
        let (at, turn) = axle(k, |node| pose.nodes[node], Quat::IDENTITY, steer);
        let out = hub.x.signum();
        let face = if out < 0.0 {
            Quat::from_rotation_y(PI)
        } else {
            Quat::IDENTITY
        };
        pose.wheels[k] = (at, turn * face, Quat::from_rotation_x(roll * out));
    }
    pose.panes
        .resize(lattice.panes.len(), (Vec3::ZERO, Quat::IDENTITY));
    for (pane, place) in lattice.panes.iter().zip(&mut pose.panes) {
        *place = pane.fit(|k| pose.nodes[k], place.1).0;
    }
}

/// Where the frame of a car is and faces, by where its nodes are.
fn frame(at: impl Fn(usize) -> Vec3, turn: Quat) -> (Vec3, Quat) {
    let lattice = lattice();
    let all = || lattice.cabin.iter().zip(&lattice.shares);
    let middle: Vec3 = all().map(|(&k, &share)| at(k as usize) * share).sum();
    let mut shape = Mat3::ZERO;
    for (&k, &share) in all() {
        let from = (lattice.nodes[k as usize].at - lattice.middle) * share;
        let now = at(k as usize) - middle;
        shape.x_axis += now * from.x;
        shape.y_axis += now * from.y;
        shape.z_axis += now * from.z;
    }
    let turn = rotation(shape, turn, 8);
    (middle - turn * lattice.middle, turn)
}

/// The middle of a wheel on a car turned by `turn`, and how its axle lies.
fn axle(k: usize, at: impl Fn(usize) -> Vec3, turn: Quat, steer: f32) -> (Vec3, Quat) {
    let corner = &lattice().corners[k];
    let [up, low] = [corner.upper, corner.lower].map(|k| at(k as usize));
    let upright = (up - low).normalize_or(Vec3::Y);
    let across = turn * (Quat::from_rotation_y(steer) * Vec3::X);
    let across = (across - upright * across.dot(upright)).normalize_or(Vec3::X);
    let turn = Quat::from_mat3(&Mat3::from_cols(across, upright, across.cross(upright)));
    let out = HUBS[k].x - lattice().nodes[corner.upper as usize].at.x;
    // Where the hub is between the ends of the upright.
    (low + (up - low) * 0.42 + across * out, turn)
}
