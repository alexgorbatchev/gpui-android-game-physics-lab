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
    drive::{Drive, HEFT, Now},
    health::{self, Health, Held},
    lattice::{Kind, Lattice, lattice},
    light::{self, Light},
    make::{Figures, Make},
    shell::{Finish, Owner, shell},
    soft::{Block, Form, Grid, Pairs, RATE, Soft, clash, rotation},
};

/// How much less a tire holds under a kilonewton more than its usual load.
const HEAVY: f32 = 0.018;
/// How much it slips where it holds best: along, as a share of the speed, and across, as the
/// tangent of the angle.
const ALONG: f32 = 0.11;
const ACROSS: f32 = 0.16;
/// Of a tire compressed against its rim, in newtons a meter.
const RIM: f32 = 1.8e6;
/// What a wheel bears before it folds.
pub(super) const BURST: f32 = 45_000.0;
/// How far a tire gives before it is on its rim, in meters.
const WALLS: f32 = 0.06;
/// How far a spring gives either way before it hits its stop, and how hard that is.
pub(super) const TRAVEL: f32 = 0.085;
pub(super) const STOP: f32 = 4.0e5;
/// The furthest front wheels turn, in radians, and how fast hands turn them.
const LOCK: f32 = 0.61;
const HANDS: f32 = 1.5;
/// A car sleeps once its nodes move no faster than this for a while, all in all.
const STILL: f32 = 0.08;
const WAIT: f32 = 0.7;
/// How far a pane may be out of shape before it breaks, in meters.
const FLAWS: f32 = 0.028;
/// How hard the air lifts a hood that is not latched: half its density, times its area, times
/// more than a real one gets, for the road is short.
const LIFT: f32 = 0.6 * 1.3 * 2.2;
/// How fast hinges calm what swings on them, in shares a second.
const STIFF: f32 = 0.9;
/// Where the seats end that stop a loose door, in meters from the middle.
const SEAT: f32 = 0.4;
/// How high the floor of the cabin is.
const FLOOR: f32 = 0.38;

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
    /// What its spring bears at rest.
    pub(super) load: f32,
    /// How long that is then.
    first: f32,
    /// How far out of line what is left of its arms holds it.
    pub toe: f32,
    /// How much faster it turns than the ground goes by, as a share of that.
    pub(super) share: f32,
    /// How far its spring lifts it, where the nodes that hold it do not go along.
    pub(super) lift: f32,
}

impl Wheel {
    /// What the ground gives a tire that is pressed to it with `press`, along and across, while
    /// it goes over it at `(vl, vs)`. All in newton seconds.
    pub(super) fn grip(
        &mut self,
        &Figures {
            tire, grip, usual, ..
        }: &Figures,
        press: f32,
        light: f32,
        (vl, vs): (f32, f32),
        h: f32,
    ) -> (f32, f32) {
        let slip = self.rate * tire - vl;
        let load = press / h;
        let hold = grip * (1.0 - HEAVY * (load - usual) / 1_000.0).clamp(0.6, 1.08) * press;
        let pace = vl.abs().max(2.0);
        self.share = slip / pace;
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
        let most = slip.abs() / (light + tire * tire / HEFT);
        let long = long.clamp(-most, most);
        let most = vs.abs() / light * 0.5;
        let wide = wide.clamp(-most, most);
        self.rate -= long * tire / HEFT;
        self.slip = if much > 1.3 { slip.hypot(vs) } else { 0.0 };
        (long, wide)
    }

    /// Turns it for one step.
    pub(super) fn spin(&mut self, torque: f32, brake: f32, h: f32) {
        self.foot = None;
        self.slip = 0.0;
        self.share = 0.0;
        self.rate += torque * h / HEFT;
        let slow = (brake * h / HEFT).min(self.rate.abs());
        self.rate -= slow.copysign(self.rate);
    }
}

/// Where a car is at one moment. Small, for a tape keeps thousands of them.
#[derive(Clone, Debug, Default)]
pub struct Moment {
    make: Make,
    at: Vec3,
    turn: Quat,
    /// From there, in steps of half a millimeter: along the axes of the world, or along its own
    /// if it is a `light` one. Then all moments share them until it gets another dent.
    nodes: Arc<Vec<[i16; 3]>>,
    light: bool,
    /// How far each wheel is steered, how far it rolled, and how far its spring lifts it.
    wheels: [[f32; 3]; 4],
}

impl Moment {
    const FINE: f32 = 5.0e-4;

    /// How many nodes it has.
    pub fn count(&self) -> usize {
        self.nodes.len()
    }

    /// Which car it is of.
    pub fn make(&self) -> Make {
        self.make
    }

    /// Where the car stood, and how it was turned.
    pub fn stood(&self) -> (Vec3, Quat) {
        (self.at, self.turn)
    }

    pub fn node(&self, k: usize) -> Vec3 {
        let off = self.own(k);
        self.at + if self.light { self.turn * off } else { off }
    }

    fn own(&self, k: usize) -> Vec3 {
        Vec3::from_array(self.nodes[k].map(f32::from)) * Self::FINE
    }

    pub fn pack(at: Vec3) -> [i16; 3] {
        (at / Self::FINE).to_array().map(|part| part.round() as i16)
    }

    /// Where the car is and faces.
    pub fn frame(&self) -> (Vec3, Quat) {
        (self.at, self.turn)
    }

    /// The node nearest to a line from `from` along `along`, no further than `slack` from it, and
    /// where it is. The first of several that are about as near.
    pub fn pick(&self, from: Vec3, along: Vec3, slack: f32) -> Option<(usize, Vec3)> {
        let skin = &lattice(self.make).soft.radius;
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

/// How many holes a car shows at most: the latest ones.
const HOLES: usize = 1_500;

/// Where a splinter went through a panel.
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    /// Which of the pieces of the shell that do not roll, which triangle of it, and how near to
    /// the second and third corner of that.
    pub panel: u16,
    pub triangle: u32,
    pub share: [f32; 2],
    /// Its radius, in meters.
    pub size: f32,
}

/// What is broken on a car. Shared by all moments between which it does not change.
#[derive(Clone, Debug, Default)]
pub struct Wear {
    /// Bent for good, quantized 0..=255 for 0..=1, for each node.
    bent: Vec<u8>,
    /// How much of the windshield around each node is cracked (integer crack count).
    cracked: Vec<u8>,
    /// Which panes are gone.
    pub gone: Vec<bool>,
    /// Which wheels are.
    pub lost: [bool; 4],
    /// How far each beam gave, from 0 to 254, and 255 for one that broke. Empty for light cars,
    /// where X-Ray computes beam stretch directly from node positions on demand.
    pub flow: Vec<u8>,
    /// How black each node is from soot and fire. Empty until something burned.
    burnt: Vec<u8>,
    pub holes: Arc<Vec<Hole>>,
}

impl Wear {
    #[inline]
    pub fn burnt(&self, k: usize) -> f32 {
        self.burnt.get(k).map_or(0.0, |&burnt| f32::from(burnt)) * (1.0 / 255.0)
    }

    /// Whether the whole car burned, and not only a spot on it.
    pub fn charred(&self) -> bool {
        const THRESH: u8 = 128;
        let black = self.burnt.iter().filter(|&&burnt| burnt > THRESH).count();
        black * 2 > self.burnt.len() && black > 0
    }

    #[inline]
    pub fn bent(&self, k: usize) -> f32 {
        f32::from(self.bent[k]) * (1.0 / 255.0)
    }

    #[inline]
    pub fn cracked(&self, k: usize) -> f32 {
        f32::from(self.cracked[k])
    }

    #[inline]
    pub fn bent_bytes(&self) -> &[u8] {
        &self.bent
    }

    #[inline]
    pub fn cracked_bytes(&self) -> &[u8] {
        &self.cracked
    }

    #[inline]
    fn pack_bent(v: f32) -> u8 {
        (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
    }
}

/// A car at one moment, with all that it takes to draw it.
#[derive(Clone, Debug)]
pub struct Shot {
    pub moment: Arc<Moment>,
    pub wear: Arc<Wear>,
    pub health: Health,
    pub braking: bool,
    pub runs: bool,
}

impl Shot {
    /// Whether it is more than scratched.
    pub fn hurt(&self) -> bool {
        const THRESH: u8 = 31; // > 0.12 * 255 = 30.6
        self.wear.bent.iter().any(|&bent| bent >= THRESH)
    }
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
    /// Where the nodes of a light car were read from, which hold as long as it has no new dent.
    pub shape: usize,
}

/// A cable that pulls at a car.
#[derive(Clone, Debug)]
pub struct Tow {
    /// Where the hook holds, and where the cable runs to.
    pub nodes: Vec<u16>,
    pub to: Vec3,
    /// How long it is at rest, and the most that it pulls, in newtons.
    pub long: f32,
    pub most: f32,
    /// How hard it pulled in the last step.
    pub pull: f32,
}

impl Tow {
    /// How hard a cable gets longer, in newtons a meter, and what calms it.
    const STIFF: f32 = 2.0e6;
    const CALM: f32 = 2_500.0;

    fn hook(&self, at: impl Fn(usize) -> Vec3) -> Vec3 {
        let all = self.nodes.iter().map(|&k| at(usize::from(k)));
        all.sum::<Vec3>() / self.nodes.len() as f32
    }

    fn go(&mut self, soft: &mut Soft, h: f32) {
        let way = self.to - self.hook(|k| soft.at(k));
        let far = way.length().max(1e-3);
        let way = way / far;
        let pace = self.hook(|k| soft.velocity(k)).dot(way);
        let over = far - self.long;
        self.pull = if over > 0.0 {
            (over * Self::STIFF - pace * Self::CALM).clamp(0.0, self.most)
        } else {
            0.0
        };
        let push = way * (self.pull * h / self.nodes.len() as f32);
        for &k in &self.nodes {
            soft.push(usize::from(k), push);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Car {
    pub make: Make,
    /// Its structure, or nothing in a light car.
    pub soft: Soft,
    pub light: Option<Box<Light>>,
    pub wheels: [Wheel; 4],
    /// The frame of the cabin.
    pub at: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    /// How fast it turns to its left, in rad/s.
    pub(super) yaw: f32,
    /// Right and up, as the driver pushes the stick.
    pub stick: Vec2,
    pub handbrake: bool,
    /// The motor runs.
    pub runs: bool,
    pub drive: Drive,
    pub wear: Arc<Wear>,
    pub health: Health,
    pub asleep: bool,
    pub(super) calm: f32,
    /// How each pane was turned last.
    fits: Vec<Quat>,
    pub moment: Arc<Moment>,
    steer: f32,
    /// The hardest jolt that the cabin took, in g.
    pub jolt: f32,
    pub(super) pace: Vec3,
    felt: u32,
    /// Where metal struck sparks since that was last read, and how fast they fly.
    pub sparks: Vec<(Vec3, Vec3)>,
    /// The work that bent it in the last step, in joules.
    pub hurt: f32,
    /// How bent it is around its radiator, and how much the holes in that let out besides.
    leaks: f32,
    pub(super) pierced: f32,
    pub tow: Option<Tow>,
    /// Nodes that are clamped to the ground, and where.
    pins: Vec<(u32, Vec3)>,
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
    pub fn new(make: Make, at: Vec3, turn: Quat) -> Self {
        Self::build(make, at, turn, false)
    }

    /// One that is stiff but for its dents, which takes a small part of the work.
    pub fn light(make: Make, at: Vec3, turn: Quat) -> Self {
        Self::build(make, at, turn, true)
    }

    fn build(make: Make, at: Vec3, turn: Quat, is_light: bool) -> Self {
        let (lattice, figures) = (lattice(make), make.figures());
        let count = lattice.nodes.len();
        let mut car = Self {
            make,
            soft: if is_light {
                Soft::default()
            } else {
                lattice.soft.clone()
            },
            light: is_light.then(|| Box::new(Light::new(make))),
            wheels: [Wheel {
                rate: 0.0,
                roll: 0.0,
                steer: 0.0,
                lost: false,
                slip: 0.0,
                foot: None,
                load: 0.0,
                first: 0.0,
                toe: 0.0,
                share: 0.0,
                lift: 0.0,
            }; 4],
            at,
            turn,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            stick: Vec2::ZERO,
            handbrake: false,
            runs: true,
            drive: Drive::new(make),
            wear: Arc::new(Wear {
                bent: vec![0; count],
                cracked: vec![0; count],
                gone: vec![false; lattice.panes.len()],
                lost: [false; 4],
                flow: if is_light {
                    Vec::new()
                } else {
                    vec![0; lattice.kinds.len()]
                },
                burnt: Vec::new(),
                holes: Arc::default(),
            }),
            health: Health::default(),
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
            leaks: 0.0,
            pierced: 0.0,
            tow: None,
            pins: Vec::new(),
            bits: Vec::new(),
        };
        // The share of the car on each axle, and how much more a spring bears as it leans.
        let middle: f32 = lattice
            .nodes
            .iter()
            .enumerate()
            .map(|(k, node)| node.at.z / lattice.soft.light(k))
            .sum::<f32>()
            / lattice.mass;
        let front = (middle - figures.hubs[2].z) / figures.long();
        let sprung = lattice.mass - 8.0 * figures.upright;
        for (k, (wheel, corner)) in car.wheels.iter_mut().zip(&lattice.corners).enumerate() {
            let [low, top] = [corner.lower, corner.top].map(|k| lattice.nodes[k as usize].at);
            let share = if k < 2 { front } else { 1.0 - front } / 2.0;
            wheel.first = low.distance(top);

            wheel.load = sprung * 9.81 * share / ((top.y - low.y) / wheel.first);
        }
        if !is_light {
            for (k, node) in lattice.nodes.iter().enumerate() {
                car.soft.put(k, at + turn * node.at);
            }
        }
        car.moment = Arc::new(car.now());
        car
    }

    fn lattice(&self) -> &'static Lattice {
        lattice(self.make)
    }

    fn figures(&self) -> &'static Figures {
        self.make.figures()
    }

    /// Where a node is, and how fast it goes.
    pub fn node(&self, k: usize) -> Vec3 {
        match &self.light {
            Some(light) => self.at + self.turn * light.nodes[k],
            None => self.soft.at(k),
        }
    }

    pub fn pace(&self, k: usize) -> Vec3 {
        match &self.light {
            Some(light) => light.pace(self.node(k), self),
            None => self.soft.velocity(k),
        }
    }

    pub fn push(&mut self, velocity: Vec3) {
        if let Some(light) = &mut self.light {
            light.push(velocity);
        }
        for k in 0..self.soft.count() {
            self.soft.set(k, velocity);
        }
        let ahead = velocity.dot(self.turn * Vec3::Z);
        let tire = self.figures().tire;
        for wheel in &mut self.wheels {
            wheel.rate = ahead / tire;
        }
        self.velocity = velocity;
        self.pace = velocity;
        self.wake();
    }

    /// Adds `delta` (m/s) to the car's velocity without resetting its tumble or fall.
    pub fn boost(&mut self, delta: Vec3) {
        if let Some(light) = &mut self.light {
            light.boost(delta);
        }
        for k in 0..self.soft.count() {
            let now = self.soft.velocity(k);
            self.soft.set(k, now + delta);
        }
        let ahead = delta.dot(self.turn * Vec3::Z);
        let tire = self.figures().tire;
        for wheel in &mut self.wheels {
            wheel.rate += ahead / tire;
        }
        self.velocity += delta;
        self.pace += delta;
        self.wake();
    }

    /// Gently keeps a tumbling car inside the side-view lane (`x ≈ 0`) without flattening
    /// its 3D crumpling, door swings, or end-over-end rolls.
    pub fn steady_side(&mut self, dt: f32) {
        if self.asleep {
            return;
        }
        let damp = (-dt * 2.2).exp();
        let pull = if self.at.x.abs() > 1.4 {
            -(self.at.x - 1.4 * self.at.x.signum()) * 3.5 * dt
        } else {
            0.0
        };
        if let Some(light) = &mut self.light {
            light.velocity.x = light.velocity.x * damp + pull;
            self.velocity.x = light.velocity.x;
            return;
        }
        for k in 0..self.soft.count() {
            let mut v = self.soft.velocity(k);
            v.x = v.x * damp + pull;
            self.soft.set(k, v);
        }
        self.velocity.x = self.velocity.x * damp + pull;
    }

    pub(super) fn now(&self) -> Moment {
        let pack = |k: usize| Moment::pack(self.soft.at(k) - self.at);
        let nodes = match &self.light {
            Some(light) => light.shape.clone(),
            None => Arc::new((0..self.soft.count()).map(pack).collect()),
        };
        Moment {
            make: self.make,
            at: self.at,
            turn: self.turn,
            nodes,
            light: self.light.is_some(),
            wheels: self
                .wheels
                .map(|wheel| [wheel.steer + wheel.toe, wheel.roll, wheel.lift]),
        }
    }

    /// The car as it is now.
    pub fn shot(&self) -> Shot {
        Shot {
            moment: self.moment.clone(),
            wear: self.wear.clone(),
            health: self.health,
            braking: self.runs && self.drive.braking() && !self.asleep,
            runs: self.runs,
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

    /// Clamps its sills to the ground where it stands.
    pub fn clamp(&mut self) {
        let figures = self.figures();
        for spot in figures.sills() {
            let near = 0.24 * figures.coarse;
            for (k, node) in self.lattice().nodes.iter().enumerate() {
                if node.owner == Owner::Frame && node.like.y < 0.3 && node.at.distance(spot) < near
                {
                    self.pins.push((k as u32, self.node(k)));
                }
            }
        }
    }

    pub fn unclamp(&mut self) {
        self.pins.clear();
    }

    /// The nodes that a hook takes hold of at `at`: a wheel, or a hand's breadth of a panel.
    pub fn grab(&self, at: Vec3) -> Vec<u16> {
        let lattice = self.lattice();
        for (k, corner) in lattice.corners.iter().enumerate() {
            if !self.wheels[k].lost && self.axle(k).0.distance(at) < 0.3 {
                return vec![corner.upper as u16, corner.lower as u16];
            }
        }
        let far = |k: &usize| self.node(*k).distance(at);
        let solid = || {
            let all = lattice.nodes.iter().enumerate();
            all.filter(|(k, node)| {
                self.soft.radius[*k] > 0.0 && !node.class.glass() && node.like.y > 0.3
            })
            .map(|(k, _)| k)
        };
        let Some(first) = solid().min_by(|a, b| far(a).total_cmp(&far(b))) else {
            return Vec::new();
        };
        let owner = lattice.nodes[first].owner;
        let mut near: Vec<usize> = solid()
            .filter(|&k| lattice.nodes[k].owner == owner)
            .collect();
        let far = |k: &usize| self.node(*k).distance(self.node(first));
        near.sort_by(|a, b| far(a).total_cmp(&far(b)));
        near.truncate(7);
        near.into_iter().map(|k| k as u16).collect()
    }

    /// Where the hook holds it now.
    pub fn hook(&self) -> Option<Vec3> {
        self.tow.as_ref().map(|tow| tow.hook(|k| self.node(k)))
    }

    /// The corners of a box around its nodes, in the world.
    pub fn reach(&self) -> (Vec3, Vec3) {
        let nodes = (0..self.lattice().nodes.len()).map(|k| self.node(k));
        nodes.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        })
    }

    /// The lowest that any of it reaches above the ground.
    pub fn low(&self) -> f32 {
        let tires = (0..4).filter(|&k| !self.wheels[k].lost);
        let tires = tires.map(|k| self.axle(k).0.y - self.figures().tire);
        let nodes = (0..self.lattice().nodes.len()).map(|k| self.node(k).y - 0.04);
        tires.chain(nodes).fold(f32::MAX, f32::min)
    }

    pub fn wake(&mut self) {
        self.asleep = false;
        self.calm = 0.0;
    }

    /// Puts it to sleep, whatever still trembles on it.
    pub fn rest(&mut self) {
        if !self.asleep {
            self.push(Vec3::ZERO);
            self.asleep = true;
            self.moment = Arc::new(self.now());
        }
    }

    /// How far the motor is out of its place, in meters.
    pub fn shoved(&self) -> f32 {
        let lattice = self.lattice();
        let (mut off, mut count) = (Vec3::ZERO, 0.0);
        for &k in &lattice.motor {
            let k = k as usize;
            off += self.turn.inverse() * (self.node(k) - self.at) - lattice.nodes[k].at;
            count += 1.0;
        }
        (off / count).length()
    }

    /// How fast it goes forward, in m/s.
    pub fn speed(&self) -> f32 {
        self.velocity.dot(self.turn * Vec3::Z)
    }

    /// The middle of a wheel, and how its axle lies: its x to the left of the car.
    pub(super) fn axle(&self, k: usize) -> (Vec3, Quat) {
        let steer = self.wheels[k].steer + self.wheels[k].toe;
        let node = |node| self.node(node);
        let (at, turn) = axle(self.lattice(), k, node, self.turn, steer);
        (at + self.turn * Vec3::Y * self.wheels[k].lift, turn)
    }

    /// Pushes a wheel at the ground: `press` out of it, and `drag` along it.
    fn load(&mut self, k: usize, press: Vec3, drag: Vec3, side: Vec3) {
        let corner = &self.lattice().corners[k];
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
        let figures = self.figures();
        let axis = turn * Vec3::X;
        let corner = &self.lattice().corners[k];
        let moves = |car: &Self| {
            let [a, b] = [corner.upper, corner.lower].map(|k| car.soft.velocity(k as usize));
            a * 0.42 + b * 0.58
        };
        let (size, walls) = (figures.tire, WALLS);
        // The ground, and then whatever else it stands on or runs into.
        let lean = axis.y.abs();
        let deep = size * (1.0 - lean * lean).sqrt() + figures.tread * lean - at.y;
        let mut deepest = (deep > 0.0).then_some((Vec3::Y, deep, usize::MAX));
        for (j, block) in blocks.iter().enumerate() {
            if let Some((out, deep)) = block.out(at, size)
                && deepest.is_none_or(|(_, most, _)| deep > most)
            {
                deepest = Some((out, deep, j));
            }
        }
        self.wheels[k].spin(torque, brake, h);
        if let Some((out, deep, j)) = deepest {
            let ground = blocks.get(j).map_or(Vec3::ZERO, |block| block.velocity);
            let velocity = moves(self) - ground;
            let into = -velocity.dot(out);
            let force =
                figures.bouncy * deep.min(walls) + RIM * (deep - walls).max(0.0) + 2_400.0 * into;
            // No more than what stops the wheel within two steps.
            let light = self.soft.light(corner.upper as usize) / 2.0;
            let most = (into.max(0.0) + (deep / h * 0.15).min(0.5)) / light;
            let press = (force.clamp(0.0, BURST) * h).min(most.max(0.0));
            let ahead = axis.cross(out).normalize_or(Vec3::Z);
            let side = out.cross(ahead);
            let (vl, vs) = (velocity.dot(ahead), velocity.dot(side));
            let wheel = &mut self.wheels[k];
            let (long, wide) = wheel.grip(figures, press, light, (vl, vs), h);
            wheel.foot = Some(at - out * (size - deep));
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
        let (lattice, figures) = (self.lattice(), self.figures());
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
            let long = way.length();
            if long < self.wheels[k].first * 0.4 {
                // A strut crushed flat no longer acts as a live spring.
                continue;
            }
            let way = way / long;
            let swing = (self.soft.velocity(top) - self.soft.velocity(low)).dot(way);
            let give = gives[k];
            let past = give.abs() - TRAVEL;
            let mut force = self.wheels[k].load + figures.spring[k / 2] * give;
            // A damper takes no more than what there is to take.
            let light = self.soft.light(top) + self.soft.light(low);
            let damper = if past > 0.0 {
                figures.damper * 3.0
            } else {
                figures.damper
            };
            force -= swing * (1.0 - (-damper * h * light).exp()) / (h * light);
            force += figures.level[k / 2] * (give - gives[k ^ 1]);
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
        if let Some(light) = &self.light {
            self.velocity = light.pace(self.at + self.turn * self.lattice().middle, self);
            self.yaw = light.spin.dot(self.turn * Vec3::Y);
            return;
        }
        let ahead = self.turn * Vec3::Z;
        (self.at, self.turn) = frame(self.lattice(), |k| self.soft.at(k), self.turn);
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
        let lattice = self.lattice();
        let all = lattice.cabin.iter().zip(&lattice.shares);
        all.map(|(&k, &share)| self.soft.velocity(k as usize) * share)
            .sum()
    }

    /// Where a wheel is, how it is turned and how fast it goes, in the world.
    pub fn hub(&self, k: usize) -> (Vec3, Quat, Vec3) {
        let (at, turn) = self.axle(k);
        let corner = &self.lattice().corners[k];
        let ends = [corner.upper, corner.lower].map(|k| self.pace(k as usize));
        (at, turn, (ends[0] + ends[1]) / 2.0)
    }

    /// Finds wheels that are bent or came off. Gives those that just did.
    fn inspect(&mut self) -> Vec<usize> {
        let lattice = self.lattice();
        let mut off = Vec::new();
        let mut astray = [0.0_f32; 4];
        for (k, astray) in astray.iter_mut().enumerate() {
            if self.wheels[k].lost {
                continue;
            }
            let corner = &lattice.corners[k];
            let dead = |arm: &&u32| {
                let beam = self.soft.beams.get(**arm as usize);
                beam.is_some_and(|beam| !beam.alive)
            };
            let gone = corner.arms.iter().filter(dead).count();
            let middle = |all: &dyn Fn(u32) -> Vec3| {
                let hub = (all(corner.upper) + all(corner.lower)) / 2.0;
                let base = corner.pivots.iter().map(|&k| all(k)).sum::<Vec3>() / 4.0;
                hub - base
            };
            let back = self.turn.inverse();
            let now = middle(&|k| back * (self.node(k as usize) - self.at));
            let was = middle(&|k| lattice.nodes[k as usize].at);
            let bent = |way: Vec3| (-way.z * way.x.signum()).atan2(way.x.abs());
            // Whole arms flex a little too.
            let toe = (bent(now) - bent(was)) * was.x.signum();
            *astray = now.distance(was);
            self.wheels[k].toe = toe - toe.clamp(-FLEX, FLEX);
            if gone > 1 || now.distance(was) > 0.42 {
                self.wheels[k].lost = true;
                Arc::make_mut(&mut self.wear).lost[k] = true;
                off.push(k);
            }
        }
        let bent = astray[0].max(astray[1]);
        self.health.stuck = self
            .health
            .stuck
            .max(((bent - 0.05) / 0.25).clamp(0.0, 0.85));
        self.health.pull = (self.wheels[0].toe + self.wheels[1].toe) / 2.0;
        off
    }

    /// Lets go of scraps that flew off the edge of the ground, which would fall forever and keep
    /// the car awake.
    fn shed(&mut self) {
        const BELOW: f32 = -6.0;
        if self.light.is_some() || self.at.y < BELOW / 2.0 {
            return;
        }
        for k in 0..self.soft.count() {
            if self.soft.at(k).y < BELOW && self.soft.light(k) > 0.0 {
                // A beam between two that weigh nothing any more has no length to keep.
                for &beam in &self.lattice().held[k] {
                    self.soft.cut(beam as usize);
                }
                self.soft.drop(k);
            }
        }
    }

    /// Looks after its doors, its hood and its hatch: lets go of latches that gave way, and moves
    /// what swings.
    fn swing(&mut self, dt: f32, gravity: f32) {
        if self.light.is_some() {
            return;
        }
        let lattice = self.lattice();
        let up = self.turn * Vec3::Y;
        let ahead = self.speed().max(0.0);
        for (gate, held) in lattice.gates.iter().zip(&mut self.health.gates) {
            if *held == Held::Torn {
                continue;
            }
            let soft = &mut self.soft;
            let holds = |soft: &Soft, beams: &[u32]| {
                let alive = beams.iter().filter(|&&k| soft.beams[k as usize].alive);
                alive.count()
            };
            if *held == Held::Shut {
                if holds(soft, &gate.latch) * 2 > gate.latch.len() {
                    continue;
                }
                for &beam in gate.latch.iter().chain(&gate.seal) {
                    soft.cut(beam as usize);
                }
            }
            let hinges = holds(soft, &gate.hinges);
            if hinges < 2 {
                for &beam in gate.hinges.iter().chain(&gate.strap) {
                    soft.cut(beam as usize);
                }
                *held = Held::Torn;
                continue;
            }
            let open = gate.open(lattice, |k| soft.at(k), self.turn);
            *held = Held::Loose(open);
            let calm = STIFF * dt;
            // Of the air that gets under the hood, and of the struts that hold up the hatch.
            let lift = match gate.owner {
                Owner::Hood => {
                    let mass: f32 = gate
                        .nodes
                        .iter()
                        .map(|&k| 1.0 / soft.light(k as usize))
                        .sum();
                    LIFT * ahead * ahead * (0.3 + open.clamp(0.0, 1.2).sin()) / mass
                }
                Owner::Hatch if open < 1.3 && up.y > 0.3 && self.health.room > 0.5 => gravity * 1.3,
                _ => 0.0,
            };
            let [from, to] = gate.pins.map(|k| soft.at(k as usize));
            let axis = (to - from).normalize_or(Vec3::X) * gate.way;
            for &k in &gate.nodes {
                let k = k as usize;
                if soft.light(k) <= 0.0 {
                    continue;
                }
                let off = soft.at(k) - from;
                let out = axis.cross(off);
                let push = if gate.owner == Owner::Hood {
                    out.normalize_or_zero() * lift
                } else {
                    up * lift
                };
                let whole = self.velocity + up.cross(soft.at(k) - self.at) * self.yaw;
                let velocity = soft.velocity(k);
                soft.set(k, velocity + push * dt + (whole - velocity) * calm);
            }
        }
    }

    /// Slows a wheel when torn metal rubs on its tire.
    fn rub(&mut self, dt: f32) {
        let lattice = self.lattice();
        let Figures { tire, tread, .. } = self.figures();
        for k in 0..4 {
            let fast = self.wheels[k].rate.abs() * tire;
            if self.wheels[k].lost || fast < 1.0 {
                continue;
            }
            let (hub, turn) = self.axle(k);
            let back = turn.inverse();
            let cuts = lattice.arches[k].iter().any(|&node| {
                let node = usize::from(node);
                let off = back * (self.node(node) - hub);
                self.wear.bent(node) > 0.08
                    && (self.light.is_some() || self.soft.light(node) > 0.0)
                    && off.x.abs() < tread * 0.9
                    && off.y.hypot(off.z) < tire - 0.015
            });
            if cuts {
                self.wheels[k].rate *= 1.0 - (3.0 * dt).min(1.0);
            }
        }
    }

    /// How much of its room the cabin has left.
    fn room(&self) -> f32 {
        let lattice = self.lattice();
        let back = self.turn.inverse();
        let rest = |k: u32| lattice.nodes[k as usize].at - lattice.middle;
        let ends = lattice.cabin.iter().map(|&k| rest(k).abs());
        let ends = ends.fold(Vec3::ZERO, Vec3::max) * 0.8;
        let (mut now, mut was) = (Vec3::ZERO, Vec3::ZERO);
        for &k in &lattice.cabin {
            let rest = rest(k);
            let at = back * (self.node(k as usize) - self.at) - lattice.middle;
            // How far its walls, its roof and its floor are apart.
            let end = Vec3::from(rest.abs().cmpge(ends));
            now += at * rest.signum() * end;
            was += rest.abs() * end;
        }
        (now / was).clamp(Vec3::ZERO, Vec3::ONE).element_product()
    }

    /// Lets the engine run hot, or not.
    fn run(&mut self, dt: f32) {
        let load = if self.runs { self.drive.load() } else { 0.0 };
        self.health
            .run(dt, self.leaks + self.pierced, load, self.runs);
        self.drive.power = self.health.power();
        self.runs &= !self.health.seized;
    }

    /// Reads what broke since the last time.
    fn wear(&mut self, dt: f32) {
        self.run(dt);
        if self.light.is_some() {
            self.dents();
            return;
        }
        let lattice = self.lattice();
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
                    wear.cracked[end as usize] = wear.cracked[end as usize].saturating_add(1);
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
            if lattice.lamps[k] != Finish::Paint && wear.bent(k) < lamp && bent >= lamp {
                let (at, velocity) = (self.soft.at(k), self.soft.velocity(k));
                self.bits.extend([(at, velocity, lattice.lamps[k]); 14]);
            }
            wear.bent[k] = Wear::pack_bent(bent);
        }
        self.leaks = health::radiator(self.make, wear.bent_bytes());
        self.health.room = self.room();
    }

    /// Reads how a light car is dented now.
    fn dents(&mut self) {
        self.hurt = 0.0;
        let Some(light) = &mut self.light else {
            return;
        };
        self.hurt = std::mem::take(&mut light.work);
        self.sparks.append(&mut light.sparks);
        if !std::mem::take(&mut light.dented) {
            return;
        }
        let packed: Vec<[i16; 3]> = light.nodes.iter().map(|&at| Moment::pack(at)).collect();
        if *light.shape == packed {
            return;
        }
        light.shape = Arc::new(packed);
        let lattice = lattice(self.make);
        let bent: Vec<u8> = light.bent().into_iter().map(Wear::pack_bent).collect();
        for (k, &packed_bent) in bent.iter().enumerate() {
            let bent_val = f32::from(packed_bent) * (1.0 / 255.0);
            let lamp = Lattice::LAMPS;
            if lattice.lamps[k] != Finish::Paint && self.wear.bent(k) < lamp && bent_val >= lamp {
                let bit = (self.node(k), self.pace(k), lattice.lamps[k]);
                self.bits.extend([bit; 14]);
            }
        }
        if self.wear.bent != bent {
            let wear = Arc::make_mut(&mut self.wear);
            wear.bent = bent;
        }
        self.shatter(&[]);
        self.leaks = health::radiator(self.make, self.wear.bent_bytes());
        self.health.room = self.room();
    }

    /// About how a pane is turned.
    fn guess(&self, pane: usize) -> Quat {
        if self.light.is_some() {
            self.turn
        } else {
            self.fits[pane]
        }
    }

    /// Breaks panes that are bent, or whose beams broke. Hardened glass goes all at once.
    fn shatter(&mut self, broken: &[u32]) {
        let lattice = self.lattice();
        for (k, pane) in lattice.panes.iter().enumerate() {
            if self.wear.gone[k] {
                continue;
            }
            let ((at, turn), off) = pane.fit(lattice, |k| self.node(k), self.guess(k));
            self.fits[k] = turn;
            let whole = self.wear.cracked[usize::from(pane.nodes[0])] == 0;
            if pane.laminated {
                if off > FLAWS && whole {
                    // It gives way where it is furthest out of shape.
                    let wear = Arc::make_mut(&mut self.wear);
                    for &node in &pane.nodes {
                        let node = usize::from(node);
                        let to = at + turn * (lattice.nodes[node].at - pane.middle);
                        let from = match &self.light {
                            Some(light) => self.at + self.turn * light.nodes[node],
                            None => self.soft.at(node),
                        };
                        if from.distance(to) > FLAWS * 0.5 {
                            wear.cracked[node] = wear.cracked[node].saturating_add(1);
                        }
                    }
                }
                continue;
            }
            let hurt = broken.iter().filter(|k| pane.beams.contains(k)).count();
            if off < FLAWS && hurt < 2 {
                continue;
            }
            self.crumble(k);
        }
    }

    /// Lets a pane of hardened glass fall to crumbs.
    pub(super) fn crumble(&mut self, k: usize) {
        let lattice = self.lattice();
        let pane = &lattice.panes[k];
        let ((at, turn), _) = pane.fit(lattice, |k| self.node(k), self.guess(k));
        Arc::make_mut(&mut self.wear).gone[k] = true;
        let piece = &shell(self.make)[pane.piece];
        let bonds = &lattice.bonds[pane.panel];
        for (rest, bond) in piece.points.iter().zip(bonds) {
            let node = usize::from(bond.nodes[0]);
            let at = at + turn * (*rest - pane.middle);
            self.bits.push((at, self.pace(node), Finish::Glass));
        }
        if self.light.is_some() {
            return;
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

    /// Cracks the windshield around a node.
    pub(super) fn crack(&mut self, k: usize) {
        let wear = Arc::make_mut(&mut self.wear);
        wear.cracked[k] = wear.cracked[k].saturating_add(1);
    }

    /// Blackens a node to `share` at least.
    pub(super) fn singe(&mut self, k: usize, share: f32) {
        let to = Wear::pack_bent(share);
        if to > self.wear.burnt.get(k).copied().unwrap_or(0) {
            let count = self.wear.bent.len();
            let wear = Arc::make_mut(&mut self.wear);
            wear.burnt.resize(count, 0);
            wear.burnt[k] = to;
        }
    }

    /// Adds holes to its panels.
    pub(super) fn drill(&mut self, holes: Vec<Hole>) {
        if !holes.is_empty() {
            let wear = Arc::make_mut(&mut self.wear);
            let all = Arc::make_mut(&mut wear.holes);
            all.extend(holes);
            all.drain(..all.len().saturating_sub(HOLES));
        }
    }

    /// Turns the wheels where the driver wants to go, no faster than hands turn a steering
    /// wheel, and lets the drivetrain know.
    pub(super) fn helm(&mut self, dt: f32) {
        let ahead = self.speed();
        let speed = ahead.abs();
        let figures = self.figures();
        let (long, wide) = (figures.long(), figures.wide());
        // As far as the tires can use, and a little more.
        let lock = LOCK * (1.0 - self.health.stuck);
        let most = ((long * 8.8 / (speed * speed).max(1.0)).atan() + 0.07).min(lock);
        let to = -self.stick.x * most;
        let hands = HANDS * dt * if self.stick.x == 0.0 { 1.4 } else { 1.0 };
        self.steer += (to - self.steer).clamp(-hands, hands);
        // The wheel on the inside runs a tighter circle.
        let bend = self.steer.tan() / long;
        for (wheel, hub) in self.wheels.iter_mut().zip(&figures.hubs).take(2) {
            let side = hub.x.signum();
            wheel.steer = (long * bend / (1.0 - side * bend * wide / 2.0)).atan();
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
        let drag = self.velocity * (-figures.air * speed * dt / self.lattice().mass);
        self.soft.waft(drag);
        if let Some(light) = &mut self.light {
            light.velocity += drag;
        }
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
        if let Some(tow) = &mut self.tow {
            tow.go(&mut self.soft, h);
        }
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
        self.soft.ground(h, 0.5);
        self.seats();
        for block in &mut some {
            self.soft.collide(block, h);
        }
        if calm {
            self.soft.calm();
            if self.hurt < 1.0
                && self.velocity.length() < 0.25
                && self.stick == Vec2::ZERO
                && self.tow.is_none()
            {
                self.soft.settle_damp((-24.0 * h).exp());
            }
        }
        for &(k, at) in &self.pins {
            self.soft.put(k as usize, at);
            self.soft.set(k as usize, Vec3::ZERO);
        }
        some
    }

    /// Seats and the console between them stop a door that came off and would fly through the
    /// cabin, and the floor bears it.
    fn seats(&mut self) {
        let lattice = self.lattice();
        let high = self.figures().size.y;
        let floor = self.figures().grow(Vec3::Y * FLOOR).y;
        let mut back = None;
        for (gate, held) in lattice.gates.iter().zip(&self.health.gates) {
            // The hood and the doors at the back of a van end in the middle.
            let edge = lattice.nodes[gate.tip as usize].at;
            if *held == Held::Shut || edge.x.abs() < 0.5 {
                continue;
            }
            let (back, velocity) = *back.get_or_insert_with(|| {
                let turn = self.turn;
                let all = || lattice.cabin.iter().zip(&lattice.shares);
                let middle: Vec3 = all().map(|(&k, &by)| self.soft.at(k as usize) * by).sum();
                let at = middle - turn * lattice.middle;
                let back = move |now: Vec3| turn.inverse() * (now - at);
                (back, self.drift())
            });
            let [side, up] = [Vec3::X * edge.x.signum(), Vec3::Y].map(|way| self.turn * way);
            let mut taken = Vec3::ZERO;
            for &k in &gate.nodes {
                let rest = lattice.nodes[k as usize].at;
                let k = k as usize;
                let light = self.soft.light(k);
                let now = back(self.soft.at(k));
                let out = now.x * edge.x.signum();
                if light <= 0.0 || (now.z - rest.z).abs() > 0.8 || out.abs() > 0.7 {
                    continue;
                }
                let loose = velocity - self.soft.velocity(k);
                let mut push = Vec3::ZERO;
                if out.abs() < SEAT && (floor..high).contains(&now.y) {
                    push += side * loose.dot(side).max(0.0);
                }
                if (floor - 0.25..floor).contains(&now.y) {
                    push += up * loose.dot(up).max(0.0);
                }
                self.soft.push(k, push / light);
                taken += push / light;
            }
            if taken != Vec3::ZERO {
                for (&k, &share) in lattice.cabin.iter().zip(&lattice.shares) {
                    self.soft.push(k as usize, -taken * share);
                }
            }
        }
    }

    /// Whether another car is so close that they may touch.
    pub(super) fn near(&self, other: &Self) -> bool {
        self.at.distance(other.at) < self.lattice().reach + other.lattice().reach + 0.2
    }

    /// Whether something that moves is close enough to wake it.
    fn stirred(&self, blocks: &[Block]) -> bool {
        blocks.iter().any(|block| {
            let speed = block.velocity.length();
            speed > 0.4
                && (block.light < 0.005 || speed > 2.0)
                && block.at.distance(self.at) < block.reach() + self.lattice().reach + 0.3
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
            let near = cars[k].near(&cars[j]);
            if k != j && near && cars[k].asleep && cars[j].velocity.length() > 0.4 {
                cars[k].wake();
            }
        }
    }
    if cars.iter().any(|car| car.light.is_some()) {
        light::step(cars, blocks, dt, gravity);
        return settle(cars, dt, gravity);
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
                if one.asleep && two[0].asleep || !one.near(&two[0]) {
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
    settle(cars, dt, gravity)
}

/// Reads what the last step did to all cars.
fn settle(cars: &mut [Car], dt: f32, gravity: f32) -> Events {
    let settle_one = |which: usize, car: &mut Car| -> Vec<(usize, usize)> {
        if car.asleep {
            car.hurt = 0.0;
            return Vec::new();
        }
        car.look(dt);
        car.shed();
        car.wear(dt);
        car.swing(dt, gravity);
        car.rub(dt);
        let wheels: Vec<_> = car.inspect().into_iter().map(|k| (which, k)).collect();
        let inner = match &car.light {
            Some(light) => light.stir(),
            None => car.soft.stir(),
        };
        car.calm = if inner < STILL && car.stick == Vec2::ZERO && car.tow.is_none() {
            car.calm + dt
        } else {
            0.0
        };
        if car.calm > WAIT {
            car.push(Vec3::ZERO);
            car.asleep = true;
        }
        car.moment = Arc::new(car.now());
        wheels
    };
    let awake = cars.iter().filter(|car| !car.asleep).count();
    let mut events = Events::default();
    if awake > 1
        && let Some(pool) = ComputeTaskPool::try_get()
    {
        let per_car = pool.scope(|scope| {
            for (which, car) in cars.iter_mut().enumerate() {
                scope.spawn(async move { settle_one(which, car) });
            }
        });
        for wheels in per_car {
            events.wheels.extend(wheels);
        }
    } else {
        for (which, car) in cars.iter_mut().enumerate() {
            events.wheels.extend(settle_one(which, car));
        }
    }
    events
}

/// Updates only the rigid transform and wheels of `pose`, skipping node and rotation updates.
pub fn pose_rigid(from: &Moment, to: &Moment, share: f32, pose: &mut Pose) {
    let lattice = lattice(to.make);
    pose.at = from.at.lerp(to.at, share);
    pose.turn = from.turn.slerp(to.turn, share).normalize();
    pose_wheels(lattice, from, to, share, pose);
}

fn pose_wheels(lattice: &Lattice, from: &Moment, to: &Moment, share: f32, pose: &mut Pose) {
    for (k, hub) in to.make.figures().hubs.iter().enumerate() {
        let [steer, roll, lift] = [0, 1, 2].map(|j| {
            let (a, b) = (from.wheels[k][j], to.wheels[k][j]);
            // It goes around and starts over.
            let b = if j == 1 && (b - a).abs() > 3.0 {
                b + (a - b).signum() * TAU
            } else {
                b
            };
            a + (b - a) * share
        });
        let (at, turn) = axle(lattice, k, |node| pose.nodes[node], Quat::IDENTITY, steer);
        let out = hub.x.signum();
        let face = if out < 0.0 {
            Quat::from_rotation_y(PI)
        } else {
            Quat::IDENTITY
        };
        let at = at + Vec3::Y * lift;
        pose.wheels[k] = (at, turn * face, Quat::from_rotation_x(roll * out));
    }
}

/// The car as it was `share` of the way from one moment to the next. `pose` is how it was drawn
/// last.
pub fn pose(from: &Moment, to: &Moment, share: f32, pose: &mut Pose) {
    let lattice = lattice(to.make);
    let shape = Arc::as_ptr(&to.nodes).addr();
    let still = from.light && Arc::ptr_eq(&from.nodes, &to.nodes);
    if from.light {
        pose.at = from.at.lerp(to.at, share);
        pose.turn = from.turn.slerp(to.turn, share).normalize();
        if !still || pose.shape != shape {
            pose.shape = if still { shape } else { 0 };
            let count = from.nodes.len();
            if pose.nodes.len() == count && pose.turns.len() == count {
                let mut dirty = vec![false; count];
                let mut any = false;
                for (k, (slot, flag)) in pose.nodes.iter_mut().zip(&mut dirty).enumerate() {
                    let next = if still {
                        to.own(k)
                    } else {
                        from.own(k).lerp(to.own(k), share)
                    };
                    if slot.distance_squared(next) > 1e-8 {
                        *slot = next;
                        *flag = true;
                        any = true;
                    }
                }
                if any {
                    turns(lattice, pose, Some(&dirty));
                }
            } else {
                pose.nodes.clear();
                pose.nodes
                    .extend((0..count).map(|k| from.own(k).lerp(to.own(k), share)));
                turns(lattice, pose, None);
            }
        }
    } else {
        pose.nodes.clear();
        let nodes = 0..from.nodes.len();
        pose.nodes
            .extend(nodes.map(|k| from.node(k).lerp(to.node(k), share)));
        (pose.at, pose.turn) = frame(lattice, |k| pose.nodes[k], to.turn);
        let back = pose.turn.inverse();
        for node in &mut pose.nodes {
            *node = back * (*node - pose.at);
        }
        turns(lattice, pose, None);
    }
    pose_wheels(lattice, from, to, share, pose);
}

/// Finds how what is around each node is turned, and where the panes are.
fn turns(lattice: &Lattice, pose: &mut Pose, dirty: Option<&[bool]>) {
    pose.turns.resize(pose.nodes.len(), Quat::IDENTITY);
    for (k, near) in lattice.near.iter().enumerate() {
        if let Some(dirty) = dirty
            && !dirty[k]
            && !near.iter().any(|&j| dirty[usize::from(j)])
        {
            continue;
        }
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
    let init_panes = pose.panes.len() != lattice.panes.len();
    pose.panes
        .resize(lattice.panes.len(), (Vec3::ZERO, Quat::IDENTITY));
    for (pane, place) in lattice.panes.iter().zip(&mut pose.panes) {
        if !init_panes
            && let Some(dirty) = dirty
            && !pane.nodes.iter().any(|&k| dirty[usize::from(k)])
        {
            continue;
        }
        *place = pane.fit(lattice, |k| pose.nodes[k], place.1).0;
    }
}

/// Where the frame of a car is and faces, by where its nodes are.
fn frame(lattice: &Lattice, at: impl Fn(usize) -> Vec3, turn: Quat) -> (Vec3, Quat) {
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
fn axle(
    lattice: &Lattice,
    k: usize,
    at: impl Fn(usize) -> Vec3,
    turn: Quat,
    steer: f32,
) -> (Vec3, Quat) {
    let corner = &lattice.corners[k];
    let [up, low] = [corner.upper, corner.lower].map(|k| at(k as usize));
    let upright = (up - low).normalize_or(Vec3::Y);
    let across = turn * (Quat::from_rotation_y(steer) * Vec3::X);
    let across = (across - upright * across.dot(upright)).normalize_or(Vec3::X);
    let turn = Quat::from_mat3(&Mat3::from_cols(across, upright, across.cross(upright)));
    let out = lattice.make.figures().hubs[k].x - lattice.nodes[corner.upper as usize].at.x;
    // Where the hub is between the ends of the upright.
    (low + (up - low) * 0.42 + across * out, turn)
}
