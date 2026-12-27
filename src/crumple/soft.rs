//! Nodes and beams that yield, fold and tear, solved in small steps.
//!
//! A beam bears no more than its yield force. Past that it flows: its rest length moves, which is
//! where the energy of a crash goes. Thin sheet buckles before it stretches, folded sheet stiffens
//! once it is packed, and stretched sheet tears.
//!
//! The method and many of its figures are from Deux Chevaux by markldn, which is calibrated
//! against a crash test of 1976. See `src/crumple/LICENSE-DEUX-CHEVAUX`.

use std::collections::VecDeque;

use bevy::math::{Mat3, Mat4, Quat, Vec3, Vec4, Vec4Swizzles};

/// Steps a second.
pub const RATE: f32 = 1020.0;
/// Nothing leaves a deep contact faster than this, in m/s.
const FASTEST: f32 = 70.0;
/// A beam is never folded to less than this share of its first length.
const PACKED: f32 = 0.2;

/// Which ways a beam bears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bears {
    #[default]
    Both,
    /// A cable or a strap: it only pulls.
    Pull,
    /// What leans on something: it only pushes.
    Push,
}

#[derive(Clone, Copy, Debug)]
pub struct Matter {
    /// In newtons a meter.
    pub stiff: f32,
    /// What it bears before it flows, squeezed and stretched, in newtons.
    pub squeeze: f32,
    pub stretch: f32,
    /// How far it stretches before it tears, as a share of its first length.
    pub snap: f32,
    pub damp: f32,
    /// Breaks without flowing, as glass does.
    pub brittle: bool,
    /// Has a film within, which still holds a little once it broke.
    pub laminated: bool,
    pub bears: Bears,
}

#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub a: u32,
    pub b: u32,
    /// How long it is at rest now, and was at first.
    pub rest: f32,
    pub first: f32,
    pub stiff: f32,
    pub squeeze: f32,
    pub stretch: f32,
    pub snap: f32,
    pub damp: f32,
    /// How far it flowed, as a share of its first length.
    pub flow: f32,
    pub brittle: bool,
    pub laminated: bool,
    pub bears: Bears,
    pub alive: bool,
}

impl Beam {
    /// Flows or breaks, now that it is `long`. Gives how far it still is from its rest length,
    /// the work that took, and whether it broke.
    fn flow(&mut self, long: f32) -> (f32, f32, bool) {
        let off = long - self.rest;
        let most = if off < 0.0 {
            self.squeeze * packed(self.rest / self.first)
        } else {
            self.stretch
        };
        let give = most / self.stiff;
        if off.abs() <= give {
            return (off, 0.0, false);
        }
        if self.brittle {
            if self.laminated {
                self.brittle = false;
                self.stiff *= 0.06;
                (self.squeeze, self.stretch, self.snap) = (350.0, 1_500.0, 0.5);
            } else {
                self.alive = false;
            }
            return (0.0, 0.0, true);
        }
        let rest = (self.rest + off - give.copysign(off)).max(self.first * PACKED);
        let moved = (rest - self.rest).abs();
        self.flow += moved / self.first;
        self.rest = rest;
        self.alive = rest <= self.first * (1.0 + self.snap) && self.flow <= self.snap * 5.0 + 2.0;
        (long - rest, moved * most, !self.alive)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Box,
    /// Round about its y.
    Drum,
    Ball,
}

/// Something hard that nodes run into.
#[derive(Clone, Debug)]
pub struct Block {
    pub at: Vec3,
    pub turn: Mat3,
    /// Half its size. Of a drum, x is the radius and y half the height. Of a ball, x is the
    /// radius.
    pub half: Vec3,
    pub form: Form,
    /// A road runs on over it, so what is just under its top only goes back up. Otherwise a car
    /// would snag on the seam with the next one.
    pub road: bool,
    pub grip: f32,
    /// What moves it, in 1/kg. Nothing moves one with 0.
    pub light: f32,
    pub velocity: Vec3,
    /// What it got since the last step of the game, in newton seconds, and where in the middle.
    pub push: Vec3,
    pub spot: Vec3,
    pub weight: f32,
}

impl Block {
    /// Takes over what changed from `before` to `after`.
    pub fn add(&mut self, before: &Self, after: &Self) {
        self.velocity += after.velocity - before.velocity;
        self.push += after.push - before.push;
        self.spot += after.spot - before.spot;
        self.weight += after.weight - before.weight;
    }

    pub fn new(at: Vec3, turn: Quat, half: Vec3, form: Form) -> Self {
        Self {
            at,
            turn: Mat3::from_quat(turn),
            half,
            form,
            road: false,
            grip: 0.55,
            light: 0.0,
            velocity: Vec3::ZERO,
            push: Vec3::ZERO,
            spot: Vec3::ZERO,
            weight: 0.0,
        }
    }

    /// How far it reaches from its middle.
    pub fn reach(&self) -> f32 {
        match self.form {
            Form::Box => self.half.length(),
            Form::Drum => self.half.x.hypot(self.half.y),
            Form::Ball => self.half.x,
        }
    }

    /// The way out for a ball of `radius` at `at`, and how far that is, if it is inside.
    pub fn out(&self, at: Vec3, radius: f32) -> Option<(Vec3, f32)> {
        let from = at - self.at;
        if self.form == Form::Ball {
            let far = from.length();
            let deep = self.half.x + radius - far;
            return (deep > 0.0).then(|| (from / far.max(1e-5), deep));
        }
        let local = Vec3::new(
            self.turn.x_axis.dot(from),
            self.turn.y_axis.dot(from),
            self.turn.z_axis.dot(from),
        );
        if self.form == Form::Drum {
            let up = local.y.abs() - self.half.y - radius;
            let flat = Vec3::new(local.x, 0.0, local.z);
            let far = flat.length();
            let side = far - self.half.x - radius;
            if up >= 0.0 || side >= 0.0 {
                return None;
            }
            return Some(if side > up {
                (self.turn * (flat / far.max(1e-5)), -side)
            } else {
                (self.turn.y_axis * local.y.signum(), -up)
            });
        }
        let deep = local.abs() - self.half - Vec3::splat(radius);
        if deep.max_element() >= 0.0 {
            return None;
        }
        const SEAM: f32 = 0.15;
        if self.road && local.y > 0.0 && deep.y > -SEAM {
            return Some((self.turn.y_axis, -deep.y));
        }
        Some(if deep.x >= deep.y && deep.x >= deep.z {
            (self.turn.x_axis * local.x.signum(), -deep.x)
        } else if deep.y >= deep.z {
            (self.turn.y_axis * local.y.signum(), -deep.y)
        } else {
            (self.turn.z_axis * local.z.signum(), -deep.z)
        })
    }
}

/// Moves a point out of whatever it got into, against friction. Gives the impulse on it.
pub fn meet(
    at: Vec3,
    velocity: Vec3,
    (out, deep): (Vec3, f32),
    block: &mut Block,
    grip: f32,
    light: f32,
    h: f32,
) -> (Vec3, Vec3) {
    let whole = light + block.light;
    let pull = deep * light / whole;
    // What it takes to get out within this step is the hardest that it presses.
    let press = deep / (h * whole);
    let now = velocity + out * (pull / h) - block.velocity;
    let slide = now - out * now.dot(out);
    let fast = slide.length();
    let drag = (grip * press).min(fast / whole) / fast.max(1e-6);
    let push = out * press - slide * drag;
    block.velocity -= push * block.light;
    block.push -= push;
    block.spot += at * press;
    block.weight += press;
    (out * pull, push)
}

/// Four beams that share no node, so that they can be solved at once.
#[derive(Clone, Copy, Debug)]
struct Batch {
    a: [u16; 4],
    b: [u16; 4],
    which: [u32; 4],
    rest: Vec4,
    /// One over twice the rest length, and over its square.
    half: Vec4,
    square: Vec4,
    /// How far they give before they flow, squeezed and stretched.
    low: Vec4,
    high: Vec4,
    /// The same, but nothing on the side that a beam does not bear.
    floor: Vec4,
    top: Vec4,
    /// How much of the way each end goes in one step. Broken ones do nothing.
    pull: [Vec4; 2],
    /// How much of what swings within them each end loses in one step.
    damp: [Vec4; 2],
}

const NONE: u32 = u32::MAX;

/// A soft body. Call `ready` once all of its nodes and beams are there.
#[derive(Clone, Debug, Default)]
pub struct Soft {
    /// Where each node is and how fast it goes. Nothing is in the fourth place.
    at: Vec<Vec4>,
    velocity: Vec<Vec4>,
    /// One over the mass of each, in 1/kg.
    light: Vec<f32>,
    /// Where each was before the last step.
    from: Vec<Vec4>,
    /// How far around each node its skin is.
    pub radius: Vec<f32>,
    pub beams: Vec<Beam>,
    batches: Vec<Batch>,
    /// The step that the batches are worked out for.
    h: f32,
    /// The hardest that each node was pressed against something since that was last read, in
    /// newton seconds, and scraped along it, in meters.
    pub hit: Vec<f32>,
    pub scrape: Vec<f32>,
    /// Beams that broke since they were last read.
    pub broken: Vec<u32>,
    /// How much work the beams took since they were last read, in joules.
    pub work: f32,
}

/// Folded sheet gets stiffer as it is packed.
fn packed(share: f32) -> f32 {
    if share > 0.45 {
        1.0
    } else {
        1.0 + (0.45 - share) * (0.45 - share) * 120.0
    }
}

/// Moves batches that share a node apart, so that the processor need not wait for one to end
/// before it begins with the next.
fn spread(batches: Vec<Batch>) -> Vec<Batch> {
    /// How many batches in a row share nothing.
    const GAP: usize = 6;
    /// How far ahead to look for one that fits.
    const AHEAD: usize = 256;
    let ends = |batch: &Batch| [batch.a, batch.b].concat();
    let mut left: VecDeque<Batch> = batches.into();
    let mut all: Vec<Batch> = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let last: Vec<u16> = all.iter().rev().take(GAP).flat_map(ends).collect();
        let shared = |batch: &Batch| ends(batch).iter().filter(|k| last.contains(k)).count();
        let ahead = left.len().min(AHEAD);
        let next = (0..ahead)
            .find(|&k| shared(&left[k]) == 0)
            .or_else(|| (0..ahead).min_by_key(|&k| shared(&left[k])));
        all.extend(next.and_then(|k| left.remove(k)));
    }
    all
}

impl Batch {
    /// Takes what beam `k` is now into its place.
    fn take(&mut self, lane: usize, beam: &Beam, light: &[f32], h: f32) {
        self.rest[lane] = beam.rest;
        self.half[lane] = 0.5 / beam.rest;
        self.square[lane] = 1.0 / (beam.rest * beam.rest);
        if beam.alive {
            let ends = [beam.a, beam.b].map(|k| light[k as usize]);
            let weight = ends[0] + ends[1];
            self.low[lane] = -beam.squeeze * packed(beam.rest / beam.first) / beam.stiff;
            self.high[lane] = beam.stretch / beam.stiff;
            // The softer the beam, the less of the way it goes in one step.
            let pull = 1.0 / (weight + 1.0 / (beam.stiff * h * h));
            for (end, light) in ends.into_iter().enumerate() {
                self.pull[end][lane] = -2.0 * pull * light;
                self.damp[end][lane] = -beam.damp / weight * light;
            }
            (self.floor[lane], self.top[lane]) = (self.low[lane], self.high[lane]);
            match beam.bears {
                Bears::Both => return,
                Bears::Pull => (self.low[lane], self.floor[lane]) = (f32::MIN, 0.0),
                Bears::Push => (self.high[lane], self.top[lane]) = (f32::MAX, 0.0),
            }
            // It would drag at what it does not hold.
            self.damp.iter_mut().for_each(|end| end[lane] = 0.0);
        } else {
            self.low[lane] = f32::MIN;
            self.high[lane] = f32::MAX;
            (self.floor[lane], self.top[lane]) = (0.0, 0.0);
            let both = self.pull.iter_mut().chain(&mut self.damp);
            both.for_each(|end| end[lane] = 0.0);
        }
    }

    /// What lies between the ends of each beam.
    fn between(&self, all: &[Vec4]) -> [Vec4; 4] {
        std::array::from_fn(|k| all[usize::from(self.a[k])] - all[usize::from(self.b[k])])
    }

    /// Moves both ends of each beam along it.
    fn shift(&self, all: &mut [Vec4], along: &[Vec4; 4], by: [Vec4; 2]) {
        let by = by.map(|by| by.to_array());
        for k in 0..4 {
            all[usize::from(self.a[k])] += along[k] * by[0][k];
            all[usize::from(self.b[k])] -= along[k] * by[1][k];
        }
    }
}

/// The dot product of each of four pairs.
fn dots(one: &[Vec4; 4], two: &[Vec4; 4]) -> Vec4 {
    let [a, b, c, d] = std::array::from_fn(|k| one[k] * two[k]);
    let all = Mat4::from_cols(a, b, c, d).transpose();
    all.x_axis + all.y_axis + all.z_axis
}

impl Soft {
    pub fn node(&mut self, at: Vec3, mass: f32, radius: f32) -> u32 {
        self.at.push(at.extend(0.0));
        self.light.push(1.0 / mass);
        self.velocity.push(Vec4::ZERO);
        self.radius.push(radius);
        self.hit.push(0.0);
        self.scrape.push(0.0);
        self.at.len() as u32 - 1
    }

    pub fn beam(&mut self, a: u32, b: u32, matter: Matter) -> usize {
        let long = self.at(a as usize).distance(self.at(b as usize));
        self.beams.push(Beam {
            a,
            b,
            rest: long,
            first: long,
            stiff: matter.stiff,
            squeeze: matter.squeeze,
            stretch: matter.stretch,
            snap: matter.snap,
            damp: matter.damp,
            flow: 0.0,
            brittle: matter.brittle,
            laminated: matter.laminated,
            bears: matter.bears,
            alive: true,
        });
        self.beams.len() - 1
    }

    /// Sorts the beams into batches.
    pub fn ready(&mut self) {
        /// How far back a beam may go to fill a batch.
        const BACK: usize = 96;
        let empty = Batch {
            a: [0; 4],
            b: [0; 4],
            which: [NONE; 4],
            rest: Vec4::ONE,
            half: Vec4::ONE,
            square: Vec4::ONE,
            low: Vec4::MIN,
            high: Vec4::MAX,
            floor: Vec4::ZERO,
            top: Vec4::ZERO,
            pull: [Vec4::ZERO; 2],
            damp: [Vec4::ZERO; 2],
        };
        let mut batches: Vec<Batch> = Vec::new();
        for (k, beam) in self.beams.iter().enumerate() {
            let ends = [beam.a as u16, beam.b as u16];
            let from = batches.len().saturating_sub(BACK);
            let fits = |batch: &Batch| {
                let lane = batch.which.iter().position(|&k| k == NONE)?;
                let taken = batch.a[..lane].iter().chain(&batch.b[..lane]);
                (!taken.into_iter().any(|end| ends.contains(end))).then_some(lane)
            };
            let found = (from..batches.len()).find_map(|j| Some((j, fits(&batches[j])?)));
            let (j, lane) = found.unwrap_or_else(|| {
                batches.push(empty);
                (batches.len() - 1, 0)
            });
            batches[j].a[lane] = ends[0];
            batches[j].b[lane] = ends[1];
            batches[j].which[lane] = k as u32;
        }
        // Empty places move nodes that the others do not touch, by nothing.
        for batch in &mut batches {
            for lane in 0..4 {
                if batch.which[lane] == NONE {
                    let free = (0..self.at.len() as u16)
                        .find(|k| !batch.a.contains(k) && !batch.b.contains(k));
                    batch.a[lane] = free.unwrap_or(0);
                    batch.b[lane] = batch.a[lane];
                }
            }
        }
        self.batches = spread(batches);
        self.from = self.at.clone();
        self.h = 0.0;
    }

    pub fn count(&self) -> usize {
        self.at.len()
    }

    pub fn at(&self, k: usize) -> Vec3 {
        self.at[k].xyz()
    }

    pub fn velocity(&self, k: usize) -> Vec3 {
        self.velocity[k].xyz()
    }

    /// One over the mass of a node, in 1/kg.
    pub fn light(&self, k: usize) -> f32 {
        self.light[k]
    }

    pub fn put(&mut self, k: usize, at: Vec3) {
        self.at[k] = at.extend(0.0);
    }

    pub fn set(&mut self, k: usize, velocity: Vec3) {
        self.velocity[k] = velocity.extend(0.0);
    }

    /// Gives a node an impulse, in newton seconds.
    pub fn push(&mut self, k: usize, impulse: Vec3) {
        self.velocity[k] += (impulse * self.light[k]).extend(0.0);
    }

    /// Makes a beam `long` meters at rest.
    pub fn lengthen(&mut self, beam: usize, long: f32) {
        (self.beams[beam].rest, self.beams[beam].first) = (long, long);
        self.h = 0.0;
    }

    /// Breaks a beam.
    pub fn cut(&mut self, beam: usize) {
        self.beams[beam].alive = false;
        // Its batch must hear of it.
        self.h = 0.0;
    }

    /// Takes a node that nothing holds any more out of the world.
    pub fn drop(&mut self, k: usize) {
        self.light[k] = 0.0;
        self.velocity[k] = Vec4::ZERO;
        self.radius[k] = 0.0;
    }

    /// Makes all of it faster by the same.
    pub fn waft(&mut self, by: Vec3) {
        for (velocity, light) in self.velocity.iter_mut().zip(&self.light) {
            if *light > 0.0 {
                *velocity += by.extend(0.0);
            }
        }
    }

    /// Lets everything fall for one step of `h` seconds.
    pub fn fall(&mut self, h: f32, gravity: f32) {
        self.from.clone_from(&self.at);
        let all = self.at.iter_mut().zip(&mut self.velocity);
        for ((at, velocity), light) in all.zip(&self.light) {
            if *light <= 0.0 {
                continue;
            }
            velocity.y -= gravity * h;
            let speed = velocity.length_squared();
            if speed > FASTEST * FASTEST {
                *velocity *= FASTEST / speed.sqrt();
            }
            *at += *velocity * h;
        }
    }

    /// Makes all beams bear what they can. Always in the same order: a car at rest trembles if
    /// that changes from step to step.
    pub fn bear(&mut self, h: f32) {
        if self.h != h {
            self.h = h;
            for batch in &mut self.batches {
                for lane in 0..4 {
                    if let Some(beam) = self.beams.get(batch.which[lane] as usize) {
                        batch.take(lane, beam, &self.light, h);
                    }
                }
            }
        }
        let count = self.batches.len();
        for k in 0..count {
            let batch = &mut self.batches[k];
            let along = batch.between(&self.at);
            let long = dots(&along, &along);
            // As good as the root, for as little as a beam gives before it flows.
            let mut off = (long * batch.square - Vec4::ONE) * batch.rest * 0.5;
            let mut half = batch.half;
            let past = off.cmplt(batch.low) | off.cmpgt(batch.high);
            if past.any() {
                for lane in 0..4 {
                    if past.test(lane) {
                        let beam = &mut self.beams[batch.which[lane] as usize];
                        let long = long[lane].sqrt();
                        let (give, work, broke) = beam.flow(long);
                        self.work += work;
                        if broke {
                            self.broken.push(batch.which[lane]);
                        }
                        batch.take(lane, beam, &self.light, h);
                        off[lane] = give;
                        half[lane] = 0.5 / long.max(1e-6);
                    }
                }
            }
            let off = off.clamp(batch.floor, batch.top);
            let step = off * half;
            batch.shift(&mut self.at, &along, batch.pull.map(|pull| pull * step));
        }
        for ((velocity, at), from) in self.velocity.iter_mut().zip(&self.at).zip(&self.from) {
            *velocity = (*at - *from) / h;
        }
    }

    /// Lets what swings within the beams die down. Only once all of them pulled: between two of
    /// them, nodes move in ways that they will not end up moving.
    pub fn calm(&mut self) {
        for batch in &self.batches {
            let along = batch.between(&self.at);
            let swing = dots(&batch.between(&self.velocity), &along) * batch.square;
            let by = batch.damp.map(|damp| damp * swing);
            batch.shift(&mut self.velocity, &along, by);
        }
    }

    /// Moves nodes out of `block`.
    pub fn collide(&mut self, block: &mut Block, h: f32) {
        let reach = (block.reach() + 0.1).powi(2);
        for k in 0..self.at.len() {
            let at = self.at(k);
            if at.distance_squared(block.at) > reach {
                continue;
            }
            let radius = self.radius[k];
            if radius <= 0.0 {
                continue;
            }
            // A low car would scrape along every ramp that curves.
            let slack = if block.road { 0.05 } else { 0.0 };
            if let Some(way) = block.out(at, radius - slack) {
                let velocity = self.velocity(k);
                let light = self.light(k);
                let grip = block.grip;
                let slid = velocity - block.velocity;
                let (moved, push) = meet(at, velocity, way, block, grip, light, h);
                self.at[k] += moved.extend(0.0);
                self.push(k, push);
                self.mark(k, push.dot(way.0), slid, way.0, h);
            }
        }
    }

    /// Remembers how hard a node was pressed and how far it slid.
    fn mark(&mut self, k: usize, press: f32, slid: Vec3, out: Vec3, h: f32) {
        self.hit[k] = self.hit[k].max(press);
        if press / h > 150.0 {
            self.scrape[k] += (slid - out * slid.dot(out)).length() * h;
        }
    }

    /// Keeps nodes above level ground at y = 0.
    pub fn ground(&mut self, h: f32, grip: f32) {
        for k in 0..self.at.len() {
            let radius = self.radius[k];
            let deep = radius - self.at[k].y;
            if deep <= 0.0 || radius <= 0.0 {
                continue;
            }
            self.at[k].y += deep;
            let slid = self.velocity(k);
            let velocity = &mut self.velocity[k];
            velocity.y += deep / h;
            let flat = Vec4::new(velocity.x, 0.0, velocity.z, 0.0);
            let fast = flat.length();
            if fast > 1e-5 {
                *velocity -= flat * ((grip * deep / h).min(fast) / fast);
            }
            let press = deep / (h * self.light(k));
            self.mark(k, press, slid, Vec3::Y, h);
        }
    }

    /// How fast its nodes move, all in all.
    pub fn stir(&self) -> f32 {
        let squares = self
            .velocity
            .iter()
            .map(|velocity| velocity.length_squared());
        (squares.sum::<f32>() / self.velocity.len() as f32).sqrt()
    }

    /// Gently damps internal node vibration relative to the body's bulk motion, conserving linear
    /// momentum so loose or flattened sheets stop flapping once the wreck comes to rest.
    pub fn settle_damp(&mut self, keep: f32) {
        let (mut sum, mut mass) = (Vec4::ZERO, 0.0_f32);
        for (&v, &light) in self.velocity.iter().zip(&self.light) {
            if light > 0.0 {
                let m = 1.0 / light;
                sum += v * m;
                mass += m;
            }
        }
        if mass <= 0.0 {
            return;
        }
        let bulk = sum / mass;
        for (v, &light) in self.velocity.iter_mut().zip(&self.light) {
            if light > 0.0 {
                *v = bulk + (*v - bulk) * keep;
            }
        }
    }

    /// How fast its nodes go on average.
    fn drift(&self) -> Vec3 {
        let all = self.velocity.iter().copied().sum::<Vec4>();
        all.xyz() / self.velocity.len() as f32
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let all = || {
            let held = self.at.iter().zip(&self.light);
            held.filter(|(_, light)| **light > 0.0).map(|(at, _)| *at)
        };
        let low = all().fold(Vec4::MAX, Vec4::min);
        let high = all().fold(Vec4::MIN, Vec4::max);
        (low.xyz(), high.xyz())
    }
}

/// Nodes of two bodies that may touch soon.
#[derive(Clone, Debug, Default)]
pub struct Pairs {
    all: Vec<(u32, u32)>,
    /// How many more steps they are good for.
    left: u32,
}

/// Wide enough that no node slips through the net of the other body.
const APART: f32 = 0.17;

/// Keeps the nodes of two bodies apart.
pub fn clash(one: &mut Soft, two: &mut Soft, h: f32, pairs: &mut Pairs, grid: &mut Grid) {
    if pairs.left == 0 {
        // Finding them takes far longer than keeping them apart.
        let slack = Grid::CELL - APART;
        let fast = (one.drift() - two.drift()).length();
        let count = ((slack - 0.03) / (fast * h).max(1e-6)).clamp(1.0, 10.0);
        pairs.left = count as u32;
        pairs.find(one, two, grid);
    }
    pairs.left -= 1;
    for &(i, j) in &pairs.all {
        let (i, j) = (i as usize, j as usize);
        let from = one.at(i) - two.at(j);
        let far = from.length_squared();
        if !(1e-10..APART * APART).contains(&far) {
            continue;
        }
        let far = far.sqrt();
        let out = from / far;
        let (la, lb) = (one.light(i), two.light(j));
        let press = (APART - far) / (la + lb);
        one.at[i] += (out * (press * la)).extend(0.0);
        two.at[j] -= (out * (press * lb)).extend(0.0);
        let press = press / h;
        let now = one.velocity(i) - two.velocity(j) + out * (press * (la + lb));
        let slide = now - out * now.dot(out);
        let fast = slide.length();
        let drag = (0.4 * press).min(fast / (la + lb)) / fast.max(1e-6);
        let push = out * press - slide * drag;
        one.push(i, push);
        two.push(j, -push);
        one.mark(i, press, slide, out, h);
        two.mark(j, press, slide, out, h);
    }
}

impl Pairs {
    fn find(&mut self, one: &Soft, two: &Soft, grid: &mut Grid) {
        self.all.clear();
        let ((low, high), (from, to)) = (one.bounds(), two.bounds());
        let pad = Vec3::splat(Grid::CELL);
        let (low, high) = (low.max(from) - pad, high.min(to) + pad);
        if low.cmpgt(high).any() {
            return;
        }
        let within = |at: Vec3| at.cmpge(low).all() && at.cmple(high).all();
        grid.fill(&two.at, within);
        for i in 0..one.count() {
            let at = one.at(i);
            if one.radius[i] <= 0.0 || !within(at) {
                continue;
            }
            grid.near(at, |j| {
                let near = at.distance_squared(two.at(j)) < Grid::CELL * Grid::CELL;
                if near && two.radius[j] > 0.0 {
                    self.all.push((i as u32, j as u32));
                }
            });
        }
    }
}

/// Finds nodes that are near a place.
#[derive(Clone, Debug)]
pub struct Grid {
    heads: Vec<u32>,
    next: Vec<u32>,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            heads: vec![u32::MAX; Self::SIZE],
            next: Vec::new(),
        }
    }
}

impl Grid {
    const SIZE: usize = 1 << 11;
    pub(super) const CELL: f32 = 0.24;

    fn slot(x: i32, y: i32, z: i32) -> usize {
        let mixed =
            x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791);
        mixed as u32 as usize & (Self::SIZE - 1)
    }

    fn cell(at: Vec3) -> [i32; 3] {
        (at / Self::CELL).floor().as_ivec3().to_array()
    }

    pub(super) fn fill(&mut self, all: &[Vec4], within: impl Fn(Vec3) -> bool) {
        self.heads.fill(u32::MAX);
        self.next.clear();
        self.next.resize(all.len(), u32::MAX);
        for (k, at) in all.iter().enumerate() {
            let at = at.xyz();
            if within(at) {
                let [x, y, z] = Self::cell(at);
                let slot = Self::slot(x, y, z);
                self.next[k] = self.heads[slot];
                self.heads[slot] = k as u32;
            }
        }
    }

    pub(super) fn near(&self, at: Vec3, mut found: impl FnMut(usize)) {
        let [x, y, z] = Self::cell(at);
        let mut seen = [usize::MAX; 27];
        let mut count = 0;
        for i in -1..=1 {
            for j in -1..=1 {
                for k in -1..=1 {
                    let slot = Self::slot(x + i, y + j, z + k);
                    let mut next = self.heads[slot];
                    if next == u32::MAX {
                        continue;
                    }
                    // Two cells may share a slot.
                    if seen[..count].contains(&slot) {
                        continue;
                    }
                    seen[count] = slot;
                    count += 1;
                    while next != u32::MAX {
                        found(next as usize);
                        next = self.next[next as usize];
                    }
                }
            }
        }
    }
}

/// Turns `turn` toward the rotation in `shape`, which sends a body at rest to where it is now.
/// After Müller and others, "A Robust Method to Extract the Rotational Part of Deformations".
pub fn rotation(shape: Mat3, mut turn: Quat, rounds: u32) -> Quat {
    for _ in 0..rounds {
        let now = Mat3::from_quat(turn);
        let twist = now.x_axis.cross(shape.x_axis)
            + now.y_axis.cross(shape.y_axis)
            + now.z_axis.cross(shape.z_axis);
        let size = now.x_axis.dot(shape.x_axis)
            + now.y_axis.dot(shape.y_axis)
            + now.z_axis.dot(shape.z_axis);
        let twist = twist / (size.abs() + 1e-9);
        let angle = twist.length();
        if angle < 1e-6 {
            break;
        }
        turn = (Quat::from_axis_angle(twist / angle, angle) * turn).normalize();
    }
    turn
}
