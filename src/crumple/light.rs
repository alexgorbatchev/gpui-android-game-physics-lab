//! A car that dents but has no structure to work out: one stiff body, whose shell gives way
//! where something presses harder than it bears. Takes a small part of the time that the soft
//! body does, so that many cars can crash at once.
//!
//! The method is that of the vehicle damage plugin of threepipe by Palash Bansal: what the car
//! hits is pressed into the lattice in the axes of the car, edges there yield to their limits,
//! and what the shell bears meanwhile slows the car down, but never throws it back. See
//! `src/crumple/LICENSE-THREEPIPE`. Here the shell bears a set force for each node instead of
//! being solved, which is where the time goes there.

use std::{
    f32::consts::TAU,
    sync::{Arc, OnceLock},
};

use bevy::math::{Mat3, Quat, Vec3, Vec4};

use super::{
    car::{BURST, Car, Moment, STOP, TRAVEL},
    lattice::{Class, lattice},
    make::Make,
    soft::{Block, Grid},
};

/// Steps a second, at least.
const RATE: f32 = 360.0;
/// How often each step goes over all contacts.
const ROUNDS: usize = 10;
/// Wide enough that no node slips through the net of the other car.
const APART: f32 = 0.17;
const GRIP: [f32; 2] = [0.5, 0.42];
/// How far apart the ends of an edge may get, as a share of what it was. Past that it is torn
/// and pulls no more.
const LONGEST: f32 = 1.05;
const TORN: f32 = 1.7;
/// How often an edge passes a dent on to the next in one step.
const SWEEPS: usize = 3;

/// What all light cars of one make share.
struct Stuff {
    /// What each node bears before it gives way, in newtons, and how strong it is next to others
    /// when they press each other.
    bears: Vec<f32>,
    /// The nodes that each one is tied to, how far they are at first, and how close they get.
    ties: Vec<Vec<(u16, f32, f32)>>,
    /// The middle of its mass, one over that, and one over how hard it is to turn about each axis.
    middle: Vec3,
    light: f32,
    turns: Vec3,
    hard: Vec<bool>,
}

fn stuff(make: Make) -> &'static Stuff {
    static ALL: [OnceLock<Stuff>; 3] = [const { OnceLock::new() }; 3];
    ALL[make as usize].get_or_init(|| {
        let lattice = lattice(make);
        // A heavy car folds up no further than one that weighs less.
        let heavy = lattice.mass / Make::Suv.figures().mass;
        let mass = |k: usize| 1.0 / lattice.soft.light(k);
        let count = lattice.nodes.len();
        let middle = (0..count).map(|k| lattice.nodes[k].at * mass(k));
        let middle = middle.sum::<Vec3>() / lattice.mass;
        let mut hard_to_turn = Vec3::ZERO;
        for (k, node) in lattice.nodes.iter().enumerate() {
            let off = node.at - middle;
            hard_to_turn += (Vec3::splat(off.length_squared()) - off * off) * mass(k);
        }
        // The cabin, and the ends that fold up.
        let cabin = |at: Vec3| {
            let front = ((1.05 - at.z) / 0.3).clamp(0.0, 1.0);
            front.min(((at.z + 1.35) / 0.3).clamp(0.0, 1.0))
        };
        let bears = lattice.nodes.iter().enumerate().map(|(k, node)| {
            let base = match node.class {
                Class::Sheet => 1_500.0,
                Class::Glass | Class::Screen => 500.0,
                Class::Pillar | Class::Wall | Class::Floor => 4_000.0,
                Class::Bumper => 5_000.0,
                Class::Rail => 8_000.0,
                Class::Motor | Class::Upright | Class::Pivot => 40_000.0,
            };
            // No two bear quite the same, or it would fold as smoothly as clay.
            let luck = (k as f32 * 12.9898).sin() * 43_758.547;
            let luck = luck - luck.floor();
            let strong = if node.class.glass() { 0.0 } else { 2.2 };
            // The roof bears a few tonnes, and then its pillars fold.
            let roof = 1.0 - 0.9 * ((node.like.y - 0.85) / 0.2).clamp(0.0, 1.0);
            base * heavy * (0.65 + 0.7 * luck) * (1.0 + strong * cabin(node.like)) * roof
        });
        let ties = lattice.near.iter().enumerate().map(|(a, near)| {
            let from = &lattice.nodes[a];
            let mut near = near.clone();
            near.sort_unstable();
            near.dedup();
            let ties = near.into_iter().map(|b| {
                let to = &lattice.nodes[usize::from(b)];
                let block = |class| matches!(class, Class::Motor | Class::Upright | Class::Pivot);
                let least = if block(from.class) && block(to.class) {
                    1.0
                } else {
                    let middle = (from.like + to.like) / 2.0;
                    // What stands up there folds up.
                    let up = ((middle.y - 0.85) / 0.2).clamp(0.0, 1.0);
                    let steep = (from.at.y - to.at.y).abs() / from.at.distance(to.at).max(0.01);
                    0.42 + 0.46 * cabin(middle) * (1.0 - up * steep) - 0.25 * up * steep
                };
                let long = from.at.distance(to.at);
                (b, long, long * least)
            });
            ties.collect()
        });
        Stuff {
            bears: bears.collect(),
            ties: ties.collect(),
            middle,
            light: 1.0 / lattice.mass,
            turns: hard_to_turn.recip(),
            hard: lattice
                .nodes
                .iter()
                .map(|node| node.class == Class::Motor)
                .collect(),
        }
    })
}

#[derive(Clone, Debug)]
pub struct Light {
    make: Make,
    /// Where its nodes are, in the axes of the car, and the same as a moment keeps them.
    pub nodes: Vec<Vec3>,
    pub shape: Arc<Vec<[i16; 3]>>,
    /// How fast the middle of its mass goes, and how fast it turns.
    pub velocity: Vec3,
    pub spin: Vec3,
    /// It got a new dent since that was last read.
    pub dented: bool,
    /// The work that took, in joules.
    pub work: f32,
    pub sparks: Vec<(Vec3, Vec3)>,
}

impl Light {
    pub fn new(make: Make) -> Self {
        let nodes: Vec<Vec3> = lattice(make).nodes.iter().map(|node| node.at).collect();
        Self {
            make,
            shape: Arc::new(nodes.iter().map(|&at| Moment::pack(at)).collect()),
            nodes,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            dented: false,
            work: 0.0,
            sparks: Vec::new(),
        }
    }

    pub fn push(&mut self, velocity: Vec3) {
        self.velocity = velocity;
        self.spin = Vec3::ZERO;
    }

    /// How fast it goes at `at`.
    pub fn pace(&self, at: Vec3, car: &Car) -> Vec3 {
        self.velocity + self.spin.cross(at - middle(car))
    }

    pub fn stir(&self) -> f32 {
        self.velocity.length().max(self.spin.length())
    }

    /// How bent it is around each node, from 0 to 1.
    pub fn bent(&self) -> Vec<f32> {
        let bent = stuff(self.make).ties.iter().enumerate().map(|(a, ties)| {
            let off = ties.iter().map(|&(b, long, _)| {
                let now = self.nodes[a].distance(self.nodes[usize::from(b)]);
                (now / long - 1.0).abs().min(0.6)
            });
            let off = off.sum::<f32>() / ties.len().max(1) as f32;
            ((off - 0.004) * 3.4).clamp(0.0, 1.0)
        });
        bent.collect()
    }
}

/// The middle of its mass.
fn middle(car: &Car) -> Vec3 {
    car.at + car.turn * stuff(car.make).middle
}

/// A car as the contacts see it for one step.
struct Rigid {
    middle: Vec3,
    velocity: Vec3,
    spin: Vec3,
    /// One over its mass, and one over how hard it is to turn, in the axes of the world.
    light: f32,
    turns: Mat3,
}

impl Rigid {
    fn new(car: &Car) -> Self {
        let light = car.light.as_ref().expect("all cars here are light");
        let stuff = stuff(car.make);
        let turn = Mat3::from_quat(car.turn);
        Self {
            middle: middle(car),
            velocity: light.velocity,
            spin: light.spin,
            light: stuff.light,
            turns: turn * Mat3::from_diagonal(stuff.turns) * turn.transpose(),
        }
    }

    fn pace(&self, off: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(off)
    }

    fn push(&mut self, off: Vec3, push: Vec3) {
        self.velocity += push * self.light;
        self.spin += self.turns * off.cross(push);
    }

    /// How easily it moves along `out` at `off`, in 1/kg.
    fn gives(&self, off: Vec3, out: Vec3) -> f32 {
        let arm = off.cross(out);
        self.light + arm.dot(self.turns * arm)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum With {
    Ground,
    Block(usize),
    Car(usize, u16),
}

struct Contact {
    car: usize,
    node: u16,
    with: With,
    /// From the middles of both to where they touch.
    off: Vec3,
    other: Vec3,
    /// Out of what it hit.
    out: Vec3,
    /// How deep it is in it.
    deep: f32,
    most: f32,
    grip: f32,
    /// One over what it takes to part them.
    whole: f32,
    press: f32,
    drag: Vec3,
}

fn bears(light: &Light, k: usize) -> f32 {
    let off = light.nodes[k].distance(lattice(light.make).nodes[k].at);
    // The more is folded up before it, the more there is to push.
    stuff(light.make).bears[k] * (1.0 + 4.0 * (off / 0.5).powi(3)).min(9.0)
}

/// Finds what of a car touches the ground and the blocks.
fn touch(which: usize, car: &Car, body: &Rigid, blocks: &[Block], h: f32, all: &mut Vec<Contact>) {
    let light = car.light.as_ref().expect("all cars here are light");
    let lattice = lattice(car.make);
    let (skin, long) = (&lattice.soft.radius, lattice.reach);
    let turn = Mat3::from_quat(car.turn);
    let mut add = |k: usize, with: With, out: Vec3, deep: f32, grip: f32, middle: Vec3| {
        let at = car.at + turn * light.nodes[k];
        all.push(Contact {
            car: which,
            node: k as u16,
            with,
            off: at - body.middle,
            other: at - middle,
            out,
            deep,
            most: bears(light, k) * h,
            grip,
            whole: 0.0,
            press: 0.0,
            drag: Vec3::ZERO,
        });
    };
    let fast = body.velocity.length() + body.spin.length() * long;
    let slack = fast * h + 0.008;
    let up = turn.transpose() * Vec3::Y;
    for (k, &at) in light.nodes.iter().enumerate() {
        let gap = car.at.y + up.dot(at) - skin[k];
        if gap < slack && skin[k] > 0.0 {
            add(k, With::Ground, Vec3::Y, -gap, GRIP[0], Vec3::ZERO);
        }
    }
    for (j, block) in blocks.iter().enumerate() {
        let slack = (fast + block.velocity.length()) * h + 0.008;
        let reach = block.reach() + long + slack;
        if block.form != super::soft::Form::Box && block.at.distance(body.middle) > reach {
            continue;
        }
        let from = block.turn.transpose() * (body.middle - block.at);
        let half = match block.form {
            super::soft::Form::Box => block.half,
            _ => Vec3::splat(block.reach()),
        };
        if (from.abs() - half).max(Vec3::ZERO).length() > long + slack {
            continue;
        }
        // In the axes of the car it stands still, and all nodes are tried against it.
        let mut own = block.clone();
        own.at = turn.transpose() * (block.at - car.at);
        own.turn = turn.transpose() * block.turn;
        let reach = own.turn.abs() * half + 0.1 + slack;
        let edge = if block.road { 0.05 } else { 0.0 };
        for (k, &at) in light.nodes.iter().enumerate() {
            if skin[k] <= 0.0 || (at - own.at).abs().cmpgt(reach).any() {
                continue;
            }
            if let Some((out, deep)) = own.out(at, skin[k] - edge + slack) {
                add(
                    k,
                    With::Block(j),
                    turn * out,
                    deep - slack,
                    block.grip,
                    block.at,
                );
            }
        }
    }
}

/// Finds what of two cars touches.
fn meet(
    (i, one, a): (usize, &Car, &Rigid),
    (j, two, b): (usize, &Car, &Rigid),
    h: f32,
    grid: &mut Grid,
    places: &mut Vec<Vec4>,
    all: &mut Vec<Contact>,
) {
    let [skin, other_skin] = [one, two].map(|car| &lattice(car.make).soft.radius);
    let slack = ((a.velocity - b.velocity).length() * h + 0.004).min(Grid::CELL - APART);
    let [first, second] = [one, two].map(|car| car.light.as_ref().expect("all cars are light"));
    let (low, high) = second
        .nodes
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(low, high), &at| {
            (low.min(at), high.max(at))
        });
    let pad = Vec3::splat(APART + slack);
    let (low, high) = (low - pad, high + pad);
    let back = two.turn.inverse();
    let near: Vec<(usize, Vec3)> = (0..first.nodes.len())
        .filter(|&k| skin[k] > 0.0)
        .map(|k| (k, one.at + one.turn * first.nodes[k]))
        .filter(|(_, at)| {
            let off = back * (*at - two.at);
            off.cmpge(low).all() && off.cmple(high).all()
        })
        .collect();
    if near.is_empty() {
        return;
    }
    let (from, to) = near
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(low, high), (_, at)| {
            (low.min(*at), high.max(*at))
        });
    let (from, to) = (from - pad, to + pad);
    places.clear();
    let turn = Mat3::from_quat(two.turn);
    places.extend(
        second
            .nodes
            .iter()
            .map(|&at| (two.at + turn * at).extend(0.0)),
    );
    let within = |at: Vec3| at.cmpge(from).all() && at.cmple(to).all();
    grid.fill(places, within);
    for (k, at) in near {
        let from = all.len();
        grid.near(at, |n| {
            let other = places[n].truncate();
            let off = at - other;
            let far = off.length();
            if other_skin[n] <= 0.0 || far > APART + slack || far < 1e-4 {
                return;
            }
            let spot = (at + other) / 2.0;
            all.push(Contact {
                car: i,
                node: k as u16,
                with: With::Car(j, n as u16),
                off: spot - a.middle,
                other: spot - b.middle,
                out: off / far,
                deep: APART - far,
                most: bears(first, k).min(bears(second, n)) * h,
                grip: GRIP[1],
                whole: 0.0,
                press: 0.0,
                drag: Vec3::ZERO,
            });
        });
        // It bears no more for touching several of them.
        let count = (all.len() - from) as f32;
        for contact in &mut all[from..] {
            contact.most /= count;
        }
    }
}

/// Where a tire stands, and how hard it is pressed there.
struct Foot {
    wheel: usize,
    off: Vec3,
    at: Vec3,
    out: Vec3,
    along: Vec3,
    side: Vec3,
    /// In newtons.
    force: f32,
    on: Option<usize>,
}

/// Moves the wheels of a car: how far the ground lifts them, and what they do there.
fn roll(
    which: usize,
    car: &mut Car,
    body: &mut Rigid,
    blocks: &mut [Block],
    h: f32,
    all: &mut Vec<Contact>,
) {
    /// Wheels turn too easily for steps as long as those of the car.
    const FINE: usize = 3;
    let (lattice, figures) = (lattice(car.make), car.make.figures());
    let up = car.turn * Vec3::Y;
    let before = car.wheels.map(|wheel| wheel.lift);
    let mut feet: Vec<Foot> = Vec::with_capacity(4);
    for k in 0..4 {
        if car.wheels[k].lost {
            continue;
        }
        let size = figures.size_of(car.health.flat[k]);
        let (at, turn) = car.axle(k);
        // As far down as its spring lets it.
        let low = at - up * (before[k] + TRAVEL);
        let deep = size - low.y;
        let mut deepest = (deep > 0.0).then_some((Vec3::Y, deep, None));
        for (j, block) in blocks.iter().enumerate() {
            let Some((out, deep)) = block.out(low, size) else {
                continue;
            };
            if out.dot(up) > 0.35 {
                if deepest.is_none_or(|(_, most, _)| deep > most) {
                    deepest = Some((out, deep, Some(j)));
                }
                continue;
            }
            // It runs into something, which holds it as hard as a wheel bears.
            let foot = at - out * size;
            all.push(Contact {
                car: which,
                node: lattice.corners[k].lower as u16,
                with: With::Block(j),
                off: foot - body.middle,
                other: foot - block.at,
                out,
                deep,
                most: BURST * h,
                grip: 0.3,
                whole: 0.0,
                press: 0.0,
                drag: Vec3::ZERO,
            });
        }
        let wheel = &mut car.wheels[k];
        let Some((out, deep, on)) = deepest.filter(|(out, ..)| out.dot(up) > 0.35) else {
            wheel.lift = (wheel.lift - 2.5 * h).max(-TRAVEL);
            continue;
        };
        let wants = deep / out.dot(up) - TRAVEL;
        let lift = wants.min(TRAVEL);
        let pace = ((lift - before[k]) / h).clamp(-1.6, 1.6);
        wheel.lift = lift;
        let force = wheel.load
            + figures.spring[k / 2] * lift
            + figures.damper * pace
            + figures.level[k / 2] * (lift - before[k ^ 1])
            + STOP * (wants - TRAVEL).max(0.0);
        let foot = low + up * (lift + TRAVEL) - out * size;
        let along = (turn * Vec3::X).cross(out).normalize_or(Vec3::Z);
        feet.push(Foot {
            wheel: k,
            off: foot - body.middle,
            at: foot,
            out,
            along,
            side: out.cross(along),
            force: force.clamp(0.0, 9.0e4),
            on,
        });
    }
    let h = h / FINE as f32;
    let front = car.turn * Vec3::Z;
    for _ in 0..FINE {
        let turns = car.drive.turn(
            car.wheels.map(|wheel| wheel.rate),
            car.wheels.map(|wheel| wheel.share),
            body.velocity.dot(front),
            car.runs,
            h,
        );
        for (wheel, (torque, brake)) in car.wheels.iter_mut().zip(turns) {
            wheel.spin(torque, brake, h);
        }
        for foot in &feet {
            let wheel = &mut car.wheels[foot.wheel];
            let ground = foot.on.map_or(Vec3::ZERO, |j| blocks[j].velocity);
            let velocity = body.pace(foot.off) - ground;
            let over = (velocity.dot(foot.along), velocity.dot(foot.side));
            let press = foot.force * h;
            // Each stops its share of the car.
            let flat = car.health.flat[foot.wheel];
            let (long, wide) = wheel.grip(figures, press, body.light * 4.0, over, flat, h);
            wheel.foot = Some(foot.at);
            let push = foot.out * press + foot.along * long + foot.side * wide;
            body.push(foot.off, push);
            if let Some(block) = foot.on.map(|j| &mut blocks[j]) {
                block.velocity -= push * block.light;
                block.push -= push;
                block.spot += foot.at * press;
                block.weight += press;
            }
        }
        for wheel in &mut car.wheels {
            wheel.roll = (wheel.roll + wheel.rate * h) % TAU;
        }
    }
}

/// Parts what touches, no harder than the shell bears.
fn part(bodies: &mut [Rigid], blocks: &mut [Block], contacts: &mut [Contact], h: f32) {
    for contact in contacts.iter_mut() {
        let mut gives = bodies[contact.car].gives(contact.off, contact.out);
        gives += match contact.with {
            With::Ground => 0.0,
            With::Block(j) => blocks[j].light,
            With::Car(j, _) => bodies[j].gives(contact.other, contact.out),
        };
        contact.whole = 1.0 / gives;
    }
    for _ in 0..ROUNDS {
        for contact in contacts.iter_mut() {
            let now = parting(bodies, blocks, contact);
            let deep = contact.deep;
            // What is deep comes out slowly, and what does not touch yet may come that close.
            let wants = if deep > 0.0 {
                (deep * 0.2 / h).min(0.8)
            } else {
                deep / h
            };
            let along = now.dot(contact.out);
            let press = (contact.press + (wants - along) * contact.whole).clamp(0.0, contact.most);
            let slide = now - contact.out * along;
            let drag =
                (contact.drag - slide * contact.whole * 0.6).clamp_length_max(press * contact.grip);
            let push = contact.out * (press - contact.press) + drag - contact.drag;
            (contact.press, contact.drag) = (press, drag);
            bodies[contact.car].push(contact.off, push);
            match contact.with {
                With::Ground => {}
                With::Block(j) => blocks[j].velocity -= push * blocks[j].light,
                With::Car(j, _) => bodies[j].push(contact.other, -push),
            }
        }
    }
}

fn parting(bodies: &[Rigid], blocks: &[Block], contact: &Contact) -> Vec3 {
    let other = match contact.with {
        With::Ground => Vec3::ZERO,
        With::Block(j) => blocks[j].velocity,
        With::Car(j, _) => bodies[j].pace(contact.other),
    };
    bodies[contact.car].pace(contact.off) - other
}

/// Presses `by` into the shell around each of `nodes`, in the axes of the car, and lets what
/// they are tied to come along or fold up.
fn dent(light: &mut Light, dents: &[(u16, Vec3)]) {
    let Stuff {
        ties, bears, hard, ..
    } = stuff(light.make);
    let mut held = vec![false; light.nodes.len()];
    let mut now: Vec<u16> = Vec::new();
    for &(k, by) in dents {
        let k = usize::from(k);
        light.nodes[k] += by.clamp_length_max(0.12);
        if !std::mem::replace(&mut held[k], true) {
            now.push(k as u16);
        }
    }
    let rest = &lattice(light.make).nodes;
    for _ in 0..SWEEPS * 4 {
        let mut next: Vec<u16> = Vec::new();
        let mut queued = vec![false; light.nodes.len()];
        for &a in &now {
            let a = usize::from(a);
            for &(b, long, least) in &ties[a] {
                let b = usize::from(b);
                let way = light.nodes[b] - light.nodes[a];
                let far = way.length();
                let most = long * LONGEST;
                let off = if far < least {
                    least - far
                } else if far > most && far < long * TORN {
                    most - far
                } else {
                    continue;
                };
                // The weaker end moves, unless something still presses on it.
                let (own, other) = (bears[a], bears[b]);
                let share = match (held[a], held[b]) {
                    (true, false) => 1.0,
                    (false, true) => 0.0,
                    _ => own / (own + other),
                };
                // The motor stays in one piece.
                let share = if hard[b] && !hard[a] {
                    share * 0.5
                } else {
                    share
                };
                let by = way / far.max(1e-4) * off;
                light.nodes[b] += by * share;
                light.nodes[a] -= by * (1.0 - share);
                for (k, moved) in [(b, share), (a, 1.0 - share)] {
                    if moved * off.abs() > 0.0008 && !queued[k] {
                        queued[k] = true;
                        next.push(k as u16);
                    }
                }
            }
        }
        if next.is_empty() {
            break;
        }
        now = next;
    }
    // Nothing gets so far out of place that it would show on the other side.
    for &(k, _) in dents {
        let k = usize::from(k);
        let off = light.nodes[k] - rest[k].at;
        light.nodes[k] = rest[k].at + off.clamp_length_max(1.1);
    }
    light.dented = true;
}

/// Moves all cars on by `dt` seconds among `blocks`.
pub fn step(cars: &mut [Car], blocks: &mut [Block], dt: f32, gravity: f32) {
    let count = (dt * RATE).round().max(1.0) as usize;
    let h = dt / count as f32;
    let mut grid = Grid::default();
    let mut places = Vec::new();
    let mut contacts: Vec<Contact> = Vec::new();
    let mut felt = vec![Vec3::ZERO; cars.len()];
    for (felt, car) in felt.iter_mut().zip(cars.iter()) {
        *felt = car
            .light
            .as_ref()
            .map_or(Vec3::ZERO, |light| light.velocity);
    }
    for _ in 0..count {
        let mut bodies: Vec<Rigid> = cars.iter().map(Rigid::new).collect();
        contacts.clear();
        for (k, car) in cars.iter_mut().enumerate() {
            if car.asleep {
                // It lies there as if it were part of the ground, until it wakes.
                (bodies[k].light, bodies[k].turns) = (0.0, Mat3::ZERO);
                continue;
            }
            bodies[k].velocity.y -= gravity * h;
            roll(k, car, &mut bodies[k], blocks, h, &mut contacts);
            touch(k, car, &bodies[k], blocks, h, &mut contacts);
        }
        for k in 1..cars.len() {
            for j in 0..k {
                if !cars[j].near(&cars[k]) || cars[j].asleep && cars[k].asleep {
                    continue;
                }
                let (one, two) = ((j, &cars[j], &bodies[j]), (k, &cars[k], &bodies[k]));
                meet(one, two, h, &mut grid, &mut places, &mut contacts);
            }
        }
        part(&mut bodies, blocks, &mut contacts, h);
        let mut dents: Vec<Vec<(u16, Vec3)>> = vec![Vec::new(); cars.len()];
        for contact in &contacts {
            if contact.press <= 0.0 {
                continue;
            }
            let now = parting(&bodies, blocks, contact);
            let foot = bodies[contact.car].middle + contact.off;
            if let With::Block(j) = contact.with {
                // It was sped up as they were parted.
                let push = contact.out * contact.press + contact.drag;
                blocks[j].push -= push;
                blocks[j].spot += foot * contact.press;
                blocks[j].weight += contact.press;
            }
            let node = contact.node;
            let slide = now - contact.out * now.dot(contact.out);
            if slide.length() > 3.0
                && contact.press / h > 150.0
                && !lattice(cars[contact.car].make).nodes[usize::from(node)]
                    .class
                    .glass()
                && let Some(light) = &mut cars[contact.car].light
                && light.sparks.len() < 14
            {
                light.sparks.push((foot, slide));
            }
            if contact.press < contact.most * 0.98 {
                continue;
            }
            let deep = contact.deep.min(0.05) - now.dot(contact.out) * h;
            if deep <= 0.0 {
                continue;
            }
            let mut share = 1.0;
            if let With::Car(j, other) = contact.with {
                let [own, theirs] = [(contact.car, node), (j, other)].map(|(car, node)| {
                    let light = cars[car].light.as_ref().expect("all cars are light");
                    bears(light, usize::from(node))
                });
                share = theirs / (own + theirs);
                let back = cars[j].turn.inverse();
                dents[j].push((other, back * (-contact.out * deep * (1.0 - share))));
            }
            let back = cars[contact.car].turn.inverse();
            dents[contact.car].push((node, back * (contact.out * deep * share)));
            if let Some(light) = &mut cars[contact.car].light {
                light.work += contact.press / h * deep;
            }
        }
        for ((car, body), dents) in cars.iter_mut().zip(&bodies).zip(&mut dents) {
            if car.asleep {
                continue;
            }
            let light = car.light.as_mut().expect("all cars here are light");
            if !dents.is_empty() {
                // A node that several press on gives way as far as the worst of them pushes it.
                dents.sort_by_key(|(k, _)| *k);
                dents.dedup_by(|b, a| {
                    let same = a.0 == b.0;
                    if same && b.1.length_squared() > a.1.length_squared() {
                        a.1 = b.1;
                    }
                    same
                });
                dent(light, dents);
            }
            light.velocity = body.velocity;
            light.spin = body.spin.clamp_length_max(14.0);
            let middle = body.middle + body.velocity * h;
            let turn = light.spin * h;
            let angle = turn.length();
            if angle > 1e-7 {
                car.turn = (Quat::from_axis_angle(turn / angle, angle) * car.turn).normalize();
            }
            car.at = middle - car.turn * stuff(car.make).middle;
        }
        for block in blocks.iter_mut() {
            block.at += block.velocity * h;
        }
    }
    for (felt, car) in felt.into_iter().zip(cars.iter_mut()) {
        let Some(light) = &car.light else { continue };
        let jolt = (light.velocity - felt).length() / dt / 9.81;
        car.jolt = car.jolt.max(jolt);
    }
}
