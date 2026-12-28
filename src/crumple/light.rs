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
    cell::RefCell,
    f32::consts::TAU,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

use bevy::{
    math::{Mat3, Quat, Vec2, Vec3},
    tasks::ComputeTaskPool,
};

use super::{
    car::{BURST, Car, Moment, STOP, TRAVEL},
    lattice::{Class, lattice},
    make::Make,
    soft::{Block, Form},
};

/// Steps a second, at least.
const RATE: f32 = 300.0;
/// How often each step goes over all contacts.
const ROUNDS: usize = 7;
/// Wide enough that no node slips through the net of the other car.
const APART: f32 = 0.17;
/// Resting overlap absorbed without injecting outward position-correction velocity.
const SLOP: f32 = 0.008;
/// Maximum predictive slack for car-car contacts.
const MAX_SLACK: f32 = 0.25 - APART;
const GRIP: [f32; 2] = [0.5, 0.42];
/// How far apart the ends of an edge may get, as a share of what it was. Light cars are one
/// continuous denting shell, so stretched ties keep pulling neighbors along instead of snapping
/// into detached shards.
const LONGEST: f32 = 1.05;
/// How often an edge passes a dent on to the next in one step.
const SWEEPS: usize = 3;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy)]
struct Tie {
    to: u16,
    long: f32,
    least: f32,
    least_sq: f32,
    most: f32,
    most_sq: f32,
}

/// What all light cars of one make share.
struct Stuff {
    /// What each node bears before it gives way, in newtons, and how strong it is next to others
    /// when they press each other.
    bears: Vec<f32>,
    /// CSR offsets into `ties` for each node.
    tie_starts: Vec<u32>,
    /// Flat array of neighbor edges with precomputed squared thresholds.
    ties: Vec<Tie>,
    /// Nodes with non-zero contact radius.
    active: Vec<u16>,
    /// Largest contact radius across active nodes.
    max_skin: f32,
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
        let mut tie_starts = Vec::with_capacity(count + 1);
        let mut ties = Vec::new();
        for (a, near) in lattice.near.iter().enumerate() {
            tie_starts.push(ties.len() as u32);
            let from = &lattice.nodes[a];
            let mut near = near.clone();
            near.sort_unstable();
            near.dedup();
            for b in near {
                let to = &lattice.nodes[usize::from(b)];
                let block = |class| matches!(class, Class::Motor | Class::Upright | Class::Pivot);
                let least_share = if block(from.class) && block(to.class) {
                    1.0
                } else {
                    let middle = (from.like + to.like) / 2.0;
                    // What stands up there folds up.
                    let up = ((middle.y - 0.85) / 0.2).clamp(0.0, 1.0);
                    let steep = (from.at.y - to.at.y).abs() / from.at.distance(to.at).max(0.01);
                    0.42 + 0.46 * cabin(middle) * (1.0 - up * steep) - 0.25 * up * steep
                };
                let long = from.at.distance(to.at);
                let least = long * least_share;
                let most = long * LONGEST;
                ties.push(Tie {
                    to: b,
                    long,
                    least,
                    least_sq: least * least,
                    most,
                    most_sq: most * most,
                });
            }
        }
        tie_starts.push(ties.len() as u32);
        let mut bears: Vec<f32> = bears.collect();
        // Spatially thin active collision nodes to ~11 cm spacing (half-diagonal 7.8 cm < APART/2
        // = 8.5 cm, so hulls stay mathematically gap-free), prioritizing outermost nodes first and
        // transferring merged bearing capacity to the nearest kept neighbor.
        const MIN_SPACE_SQ: f32 = 0.11 * 0.11;
        let mut candidates: Vec<usize> = lattice
            .soft
            .radius
            .iter()
            .enumerate()
            .filter_map(|(k, &r)| (r > 0.0).then_some(k))
            .collect();
        candidates.sort_by(|&a, &b| {
            let da = lattice.nodes[a].at.distance_squared(middle);
            let db = lattice.nodes[b].at.distance_squared(middle);
            db.total_cmp(&da)
        });
        let mut active: Vec<u16> = Vec::with_capacity(candidates.len());
        let mut extra_bears = vec![0.0_f32; count];
        for k in candidates {
            let at = lattice.nodes[k].at;
            let nearest = active
                .iter()
                .map(|&kept| {
                    let ki = usize::from(kept);
                    (ki, at.distance_squared(lattice.nodes[ki].at))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((ki, d_sq)) = nearest
                && d_sq < MIN_SPACE_SQ
            {
                extra_bears[ki] += bears[k];
            } else {
                active.push(k as u16);
            }
        }
        active.sort_unstable();
        for &k in &active {
            let k = usize::from(k);
            bears[k] = (bears[k] + extra_bears[k]).min(bears[k] * 2.0);
        }
        let max_skin = lattice.soft.radius.iter().copied().fold(0.0_f32, f32::max);
        Stuff {
            bears,
            tie_starts,
            ties,
            active,
            max_skin,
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
    id: u64,
    make: Make,
    /// Where its nodes are, in the axes of the car, and the same as a moment keeps them.
    pub nodes: Vec<Vec3>,
    pub shape: Arc<Vec<[i16; 3]>>,
    /// Cached local bounding box of `nodes`.
    low: Vec3,
    high: Vec3,
    /// Cached per-node bearing force (updated incrementally when dented).
    bears: Vec<f32>,
    /// Cumulative upper bound on local node movement from dents, for `PairCache` validity.
    dent_drift: f32,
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
        let (low, high) = nodes.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &at| {
            (lo.min(at), hi.max(at))
        });
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            make,
            shape: Arc::new(nodes.iter().map(|&at| Moment::pack(at)).collect()),
            nodes,
            low,
            high,
            bears: stuff(make).bears.clone(),
            dent_drift: 0.0,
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

    pub fn boost(&mut self, delta: Vec3) {
        self.velocity += delta;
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
        let stuff = stuff(self.make);
        (0..self.nodes.len())
            .map(|a| {
                let ties =
                    &stuff.ties[stuff.tie_starts[a] as usize..stuff.tie_starts[a + 1] as usize];
                let off = ties.iter().map(|tie| {
                    let now = self.nodes[a].distance(self.nodes[usize::from(tie.to)]);
                    (now / tie.long - 1.0).abs().min(0.6)
                });
                let off = off.sum::<f32>() / ties.len().max(1) as f32;
                ((off - 0.004) * 3.4).clamp(0.0, 1.0)
            })
            .collect()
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

/// Cached per-car orientation and world bounds for a substep.
#[derive(Clone, Copy)]
struct CarFrame {
    turn: Mat3,
    inv: Mat3,
    world_low: Vec3,
    world_high: Vec3,
    reach: f32,
}

impl CarFrame {
    fn new(car: &Car) -> Self {
        let light = car.light.as_ref().expect("all cars here are light");
        let turn = Mat3::from_quat(car.turn);
        let center = (light.low + light.high) * 0.5;
        let half = (light.high - light.low) * 0.5;
        let wc = car.at + turn * center;
        let wh = turn.abs() * half;
        Self {
            turn,
            inv: turn.transpose(),
            world_low: wc - wh,
            world_high: wc + wh,
            reach: lattice(car.make).reach,
        }
    }
}

/// Collision-free local-space 3D grid with O(1) generation-stamped clearing.
struct LocalGrid {
    origin: Vec3,
    dims: [usize; 3],
    heads: Vec<u32>,
    stamp: Vec<u32>,
    next: Vec<u32>,
    epoch: u32,
}

impl Default for LocalGrid {
    fn default() -> Self {
        Self {
            origin: Vec3::ZERO,
            dims: [0; 3],
            heads: Vec::new(),
            stamp: Vec::new(),
            next: Vec::new(),
            epoch: 0,
        }
    }
}

impl LocalGrid {
    const CELL: f32 = 0.26;
    const INV_CELL: f32 = 1.0 / Self::CELL;

    fn fill(&mut self, nodes: &[Vec3], active: &[u16], from: Vec3, to: Vec3) {
        let span = ((to - from) * Self::INV_CELL).floor().as_ivec3() + 1;
        let dims = [
            span.x.max(1) as usize,
            span.y.max(1) as usize,
            span.z.max(1) as usize,
        ];
        let total = dims[0] * dims[1] * dims[2];
        self.origin = from;
        self.dims = dims;
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.stamp.fill(0);
            self.epoch = 1;
        }
        if self.heads.len() < total {
            self.heads.resize(total, u32::MAX);
            self.stamp.resize(total, 0);
        }
        if self.next.len() < nodes.len() {
            self.next.resize(nodes.len(), u32::MAX);
        }
        let epoch = self.epoch;
        let [nx, ny, _] = dims;
        for &n in active {
            let n = usize::from(n);
            let at = nodes[n];
            if !at.cmpge(from).all() || !at.cmple(to).all() {
                continue;
            }
            let c = ((at - from) * Self::INV_CELL).floor().as_ivec3();
            let slot = (c.z as usize * ny + c.y as usize) * nx + c.x as usize;
            let head = if self.stamp[slot] == epoch {
                self.heads[slot]
            } else {
                self.stamp[slot] = epoch;
                u32::MAX
            };
            self.next[n] = head;
            self.heads[slot] = n as u32;
        }
    }

    fn near(&self, at: Vec3, mut found: impl FnMut(usize)) {
        let [nx, ny, nz] = self.dims;
        let c = ((at - self.origin) * Self::INV_CELL).floor().as_ivec3();
        let x0 = (c.x - 1).max(0) as usize;
        let x1 = (c.x + 1).min(nx as i32 - 1);
        let y0 = (c.y - 1).max(0) as usize;
        let y1 = (c.y + 1).min(ny as i32 - 1);
        let z0 = (c.z - 1).max(0) as usize;
        let z1 = (c.z + 1).min(nz as i32 - 1);
        if x0 as i32 > x1 || y0 as i32 > y1 || z0 as i32 > z1 {
            return;
        }
        let (x1, y1, z1) = (x1 as usize, y1 as usize, z1 as usize);
        let epoch = self.epoch;
        for z in z0..=z1 {
            let z_off = z * ny;
            for y in y0..=y1 {
                let row = (z_off + y) * nx;
                for x in x0..=x1 {
                    let slot = row + x;
                    if self.stamp[slot] != epoch {
                        continue;
                    }
                    let mut next = self.heads[slot];
                    while next != u32::MAX {
                        found(next as usize);
                        next = self.next[next as usize];
                    }
                }
            }
        }
    }
}

/// Cached candidate node pairs between two cars, guaranteed complete while relative motion
/// (including local dent drift) stays within the cached margin.
#[derive(Default)]
struct PairCache {
    id_j: u64,
    id_k: u64,
    rel_off: Vec3,
    rel_quat: Quat,
    drift_j: f32,
    drift_k: f32,
    radius: f32,
    pairs: Vec<(u16, u16)>,
}

/// Reusable scratch arrays for `dent`.
#[derive(Default)]
struct DentScratch {
    held: Vec<u32>,
    queued: Vec<u32>,
    touched: Vec<u32>,
    held_gen: u32,
    queued_gen: u32,
    touched_gen: u32,
    now: Vec<u16>,
    next: Vec<u16>,
    moved: Vec<u16>,
    prev: Vec<Vec3>,
}

/// Persistent cross-frame scratch buffers and pair caches for `step`.
#[derive(Default)]
struct StepScratch {
    car_grids: Vec<(u64, f32, LocalGrid)>,
    contacts: Vec<Contact>,
    bodies: Vec<Rigid>,
    frames: Vec<CarFrame>,
    close: Vec<Vec<usize>>,
    dents: Vec<Vec<(u16, Vec3)>>,
    frame_dents: Vec<Vec<u16>>,
    dent_scratch: DentScratch,
    pair_caches: Vec<PairCache>,
    felt: Vec<Vec3>,
}

thread_local! {
    static SCRATCH: RefCell<StepScratch> = RefCell::new(StepScratch::default());
    static WORKER_DENT: RefCell<DentScratch> = RefCell::new(DentScratch::default());
}

/// Finds what of a car touches the ground and nearby blocks.
#[allow(clippy::too_many_arguments)]
fn touch(
    which: usize,
    car: &Car,
    frame: &CarFrame,
    body: &Rigid,
    blocks: &[Block],
    near: &[usize],
    h: f32,
    all: &mut Vec<Contact>,
) {
    let light = car.light.as_ref().expect("all cars here are light");
    let lattice = lattice(car.make);
    let stuff = stuff(car.make);
    let (skin, long) = (&lattice.soft.radius, lattice.reach);
    let turn = frame.turn;
    let inv = frame.inv;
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
            most: light.bears[k] * h,
            grip,
            whole: 0.0,
            press: 0.0,
            drag: Vec3::ZERO,
        });
    };
    let fast = body.velocity.length() + body.spin.length() * long;
    let slack = fast * h + 0.008;
    let up = inv * Vec3::Y;
    let min_up = (up * light.low).min(up * light.high).element_sum();
    if car.at.y + min_up - stuff.max_skin < slack {
        for &k in &stuff.active {
            let k = usize::from(k);
            let gap = car.at.y + up.dot(light.nodes[k]) - skin[k];
            if gap < slack {
                add(k, With::Ground, Vec3::Y, -gap, GRIP[0], Vec3::ZERO);
            }
        }
    }
    for &j in near {
        let block = &blocks[j];
        let slack = (fast + block.velocity.length()) * h + 0.008;
        let reach = block.reach() + long + slack;
        if block.form != Form::Box && block.at.distance(body.middle) > reach {
            continue;
        }
        let from = block.turn.transpose() * (body.middle - block.at);
        let half = match block.form {
            Form::Box => block.half,
            _ => Vec3::splat(block.reach()),
        };
        if (from.abs() - half).max(Vec3::ZERO).length() > long + slack {
            continue;
        }
        // In the axes of the car it stands still, and all nodes are tried against it.
        let mut own = block.clone();
        own.at = inv * (block.at - car.at);
        own.turn = inv * block.turn;
        let reach = own.turn.abs() * half + 0.1 + slack;
        if (own.at - reach).cmpgt(light.high).any() || (own.at + reach).cmplt(light.low).any() {
            continue;
        }
        let edge = if block.road { 0.05 } else { 0.0 };
        for &k in &stuff.active {
            let k = usize::from(k);
            let at = light.nodes[k];
            if (at - own.at).abs().cmpgt(reach).any() {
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

/// Finds what of two cars touches. Keeps only the single closest contact per node of car 1.
#[allow(clippy::too_many_arguments)]
fn meet(
    (i, one, fa, a): (usize, &Car, &CarFrame, &Rigid),
    (j, two, fb, b): (usize, &Car, &CarFrame, &Rigid),
    h: f32,
    grid: &LocalGrid,
    cache: &mut PairCache,
    all: &mut Vec<Contact>,
) {
    let rel_speed = (a.velocity - b.velocity).length();
    let slack = (rel_speed * h + 0.004).min(MAX_SLACK);
    let limit = APART + slack;
    let pad = Vec3::splat(limit);
    if (fa.world_high + pad).cmplt(fb.world_low).any()
        || (fb.world_high + pad).cmplt(fa.world_low).any()
    {
        return;
    }
    let [first, second] = [one, two].map(|car| car.light.as_ref().expect("all cars are light"));
    let rel_turn = fb.inv * fa.turn;
    let rel_off = fb.inv * (one.at - two.at);
    let rel_quat = two.turn.inverse() * one.turn;
    let limit_sq = limit * limit;

    let cache_valid = cache.id_j == first.id && cache.id_k == second.id && {
        let move_rel = (rel_off - cache.rel_off).length()
            + rel_quat.angle_between(cache.rel_quat) * fa.reach
            + (first.dent_drift - cache.drift_j)
            + (second.dent_drift - cache.drift_k);
        move_rel + limit <= cache.radius
    };

    let car_most = |k: u16, n: u16| -> f32 {
        let base = if one.asleep {
            second.bears[usize::from(n)]
        } else if two.asleep {
            first.bears[usize::from(k)]
        } else {
            first.bears[usize::from(k)].min(second.bears[usize::from(n)])
        };
        // Once two cars are nearly at rest, weak glass/sheet nodes should support static weight
        // instead of letting a resting car sink and re-dent forever.
        let bears = if rel_speed < 0.15 {
            base.max(3_000.0)
        } else {
            base
        };
        bears * h
    };

    if cache_valid {
        let mut cur_k = u16::MAX;
        let mut at_local = Vec3::ZERO;
        let mut best: Option<(u16, f32, Vec3, Vec3)> = None;
        let push_best = |k: u16,
                         best: Option<(u16, f32, Vec3, Vec3)>,
                         at_local: Vec3,
                         all: &mut Vec<Contact>| {
            if let Some((n, far_sq, off_local, other)) = best {
                let far = far_sq.sqrt();
                let spot = two.at + fb.turn * ((at_local + other) * 0.5);
                all.push(Contact {
                    car: i,
                    node: k,
                    with: With::Car(j, n),
                    off: spot - a.middle,
                    other: spot - b.middle,
                    out: fb.turn * (off_local / far),
                    deep: APART - far,
                    most: car_most(k, n),
                    grip: GRIP[1],
                    whole: 0.0,
                    press: 0.0,
                    drag: Vec3::ZERO,
                });
            }
        };
        for &(k, n) in &cache.pairs {
            if k != cur_k {
                if cur_k != u16::MAX {
                    push_best(cur_k, best.take(), at_local, all);
                }
                cur_k = k;
                at_local = rel_off + rel_turn * first.nodes[usize::from(k)];
            }
            let other = second.nodes[usize::from(n)];
            let off_local = at_local - other;
            let far_sq = off_local.length_squared();
            if far_sq > limit_sq || far_sq < 1e-8 {
                continue;
            }
            if best.is_none_or(|(_, b_sq, ..)| far_sq < b_sq) {
                best = Some((n, far_sq, off_local, other));
            }
        }
        if cur_k != u16::MAX {
            push_best(cur_k, best, at_local, all);
        }
        return;
    }

    let margin = (rel_speed * h * 2.0 + 0.02).clamp(0.02, 0.05);
    let radius = (limit + margin).min(LocalGrid::CELL);
    let radius_sq = radius * radius;
    let rpad = Vec3::splat(radius);
    let (low, high) = (second.low - rpad, second.high + rpad);

    cache.id_j = first.id;
    cache.id_k = second.id;
    cache.rel_off = rel_off;
    cache.rel_quat = rel_quat;
    cache.drift_j = first.dent_drift;
    cache.drift_k = second.dent_drift;
    cache.radius = radius;
    cache.pairs.clear();

    // Exact OBB-vs-AABB overlap test of car 1 in car 2's local axes.
    let c1 = (first.low + first.high) * 0.5;
    let h1 = (first.high - first.low) * 0.5;
    let c1_in_2 = rel_off + rel_turn * c1;
    let h1_in_2 = rel_turn.abs() * h1;
    if (c1_in_2 + h1_in_2).cmplt(low).any() || (c1_in_2 - h1_in_2).cmpgt(high).any() {
        return;
    }

    let stuff_one = stuff(one.make);
    for &k in &stuff_one.active {
        let at_local = rel_off + rel_turn * first.nodes[usize::from(k)];
        if !at_local.cmpge(low).all() || !at_local.cmple(high).all() {
            continue;
        }
        // Keep at most the 4 closest candidates per node in `cache.pairs` so deeply crushed cars
        // do not blow up pair lists quadratically; `meet` only emits the single closest contact.
        let mut top: [(u16, f32); 4] = [(u16::MAX, f32::INFINITY); 4];
        let mut best: Option<(u16, f32, Vec3, Vec3)> = None;
        grid.near(at_local, |n| {
            let other = second.nodes[n];
            let off_local = at_local - other;
            let far_sq = off_local.length_squared();
            if far_sq > radius_sq {
                return;
            }
            if far_sq < top[3].1 {
                top[3] = (n as u16, far_sq);
                for idx in (1..4).rev() {
                    if top[idx].1 < top[idx - 1].1 {
                        top.swap(idx - 1, idx);
                    } else {
                        break;
                    }
                }
            }
            if far_sq > limit_sq || far_sq < 1e-8 {
                return;
            }
            if best.is_none_or(|(_, b_sq, ..)| far_sq < b_sq) {
                best = Some((n as u16, far_sq, off_local, other));
            }
        });
        for (n, _) in top {
            if n != u16::MAX {
                cache.pairs.push((k, n));
            }
        }
        if let Some((n, far_sq, off_local, other)) = best {
            let far = far_sq.sqrt();
            let spot = two.at + fb.turn * ((at_local + other) * 0.5);
            all.push(Contact {
                car: i,
                node: k,
                with: With::Car(j, n),
                off: spot - a.middle,
                other: spot - b.middle,
                out: fb.turn * (off_local / far),
                deep: APART - far,
                most: car_most(k, n),
                grip: GRIP[1],
                whole: 0.0,
                press: 0.0,
                drag: Vec3::ZERO,
            });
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
    near: &[usize],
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
        let size = figures.tire;
        let (at, turn) = car.axle(k);
        // As far down as its spring lets it.
        let low = at - up * (before[k] + TRAVEL);
        let deep = size - low.y;
        let mut deepest = (deep > 0.0).then_some((Vec3::Y, deep, None));
        for &j in near {
            let block = &blocks[j];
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
        let foot = low + up * (lift + TRAVEL) - out * size;
        let pace = if wants > TRAVEL {
            (-body.pace(foot - body.middle).dot(out)).clamp(-1.6, 1.6)
        } else {
            ((lift - before[k]) / h).clamp(-1.6, 1.6)
        };
        wheel.lift = lift;
        let force = wheel.load
            + figures.spring[k / 2] * lift
            + figures.damper * pace
            + figures.level[k / 2] * (lift - before[k ^ 1])
            + STOP * (wants - TRAVEL).max(0.0);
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
            let (long, wide) = wheel.grip(figures, press, body.light * 4.0, over, h);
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
    if contacts.is_empty() {
        return;
    }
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
        let mut changed = false;
        for contact in contacts.iter_mut() {
            let now = parting(bodies, blocks, contact);
            let deep = contact.deep;
            // What is deep comes out slowly, leaving a small slop so resting contacts settle.
            let wants = if deep > SLOP {
                ((deep - SLOP) * 0.18 / h).min(0.6)
            } else if deep > 0.0 {
                0.0
            } else {
                deep / h
            };
            let along = now.dot(contact.out);
            let press = (contact.press + (wants - along) * contact.whole).clamp(0.0, contact.most);
            if press == 0.0 && contact.press == 0.0 {
                continue;
            }
            let slide = now - contact.out * along;
            let drag =
                (contact.drag - slide * contact.whole * 0.6).clamp_length_max(press * contact.grip);
            let push = contact.out * (press - contact.press) + drag - contact.drag;
            (contact.press, contact.drag) = (press, drag);
            if push.length_squared() <= 1e-4 {
                continue;
            }
            changed = true;
            bodies[contact.car].push(contact.off, push);
            match contact.with {
                With::Ground => {}
                With::Block(j) => blocks[j].velocity -= push * blocks[j].light,
                With::Car(j, _) => bodies[j].push(contact.other, -push),
            }
        }
        if !changed {
            break;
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

/// Presses `by` into the shell around each of `dents`, in the axes of the car, and runs
/// `rounds` neighbor relaxation sweeps.
fn dent_pass(light: &mut Light, dents: &[(u16, Vec3)], scratch: &mut DentScratch, rounds: usize) {
    let Stuff {
        tie_starts,
        ties,
        bears,
        hard,
        ..
    } = stuff(light.make);
    let count = light.nodes.len();
    if scratch.held.len() < count {
        scratch.held.resize(count, 0);
        scratch.queued.resize(count, 0);
        scratch.touched.resize(count, 0);
    }
    scratch.held_gen = scratch.held_gen.wrapping_add(1);
    if scratch.held_gen == 0 {
        scratch.held.fill(0);
        scratch.held_gen = 1;
    }
    scratch.touched_gen = scratch.touched_gen.wrapping_add(1);
    if scratch.touched_gen == 0 {
        scratch.touched.fill(0);
        scratch.touched_gen = 1;
    }
    let held_gen = scratch.held_gen;
    let touched_gen = scratch.touched_gen;
    scratch.now.clear();
    scratch.moved.clear();
    scratch.prev.clear();
    for &(k, by) in dents {
        let k = usize::from(k);
        if scratch.touched[k] != touched_gen {
            scratch.touched[k] = touched_gen;
            scratch.moved.push(k as u16);
            scratch.prev.push(light.nodes[k]);
        }
        light.nodes[k] += by.clamp_length_max(0.12);
        if scratch.held[k] != held_gen {
            scratch.held[k] = held_gen;
            scratch.now.push(k as u16);
        }
    }
    relax_ties(light, scratch, tie_starts, ties, bears, hard, rounds);
    // Nothing gets so far out of place that it would show on the other side or float away.
    let rest = &lattice(light.make).nodes;
    for (&(k, by), &was) in dents.iter().zip(&scratch.prev) {
        let k = usize::from(k);
        let off = light.nodes[k] - rest[k].at;
        light.nodes[k] = rest[k].at + off.clamp_length_max(0.85);
        let req = by.clamp_length_max(0.12);
        let req_len = req.length();
        if req_len > 1e-4 && off.length_squared() > 0.35 * 0.35 {
            let actual = (light.nodes[k] - was).dot(req / req_len);
            if actual < req_len * 0.2 {
                // Bottomed out against packed ties or travel limit; stiffen so static loads rest.
                light.bears[k] = (light.bears[k] * 1.35).min(60_000.0);
            }
        }
    }
    finish_dent(light, scratch, rest, bears);
}

/// Runs full multi-sweep tie propagation once at the end of a frame from all nodes dented during
/// its substeps.
fn dent_relax(light: &mut Light, held_nodes: &[u16], scratch: &mut DentScratch, rounds: usize) {
    let Stuff {
        tie_starts,
        ties,
        bears,
        hard,
        ..
    } = stuff(light.make);
    let count = light.nodes.len();
    if scratch.held.len() < count {
        scratch.held.resize(count, 0);
        scratch.queued.resize(count, 0);
        scratch.touched.resize(count, 0);
    }
    scratch.held_gen = scratch.held_gen.wrapping_add(1);
    if scratch.held_gen == 0 {
        scratch.held.fill(0);
        scratch.held_gen = 1;
    }
    scratch.touched_gen = scratch.touched_gen.wrapping_add(1);
    if scratch.touched_gen == 0 {
        scratch.touched.fill(0);
        scratch.touched_gen = 1;
    }
    let held_gen = scratch.held_gen;
    scratch.now.clear();
    scratch.moved.clear();
    scratch.prev.clear();
    for &k in held_nodes {
        let ki = usize::from(k);
        if scratch.held[ki] != held_gen {
            scratch.held[ki] = held_gen;
            scratch.now.push(k);
        }
    }
    relax_ties(light, scratch, tie_starts, ties, bears, hard, rounds);
    let rest = &lattice(light.make).nodes;
    finish_dent(light, scratch, rest, bears);
}

#[allow(clippy::too_many_arguments)]
fn relax_ties(
    light: &mut Light,
    scratch: &mut DentScratch,
    tie_starts: &[u32],
    ties: &[Tie],
    bears: &[f32],
    hard: &[bool],
    rounds: usize,
) {
    let held_gen = scratch.held_gen;
    let touched_gen = scratch.touched_gen;
    for _ in 0..rounds {
        scratch.next.clear();
        scratch.queued_gen = scratch.queued_gen.wrapping_add(1);
        if scratch.queued_gen == 0 {
            scratch.queued.fill(0);
            scratch.queued_gen = 1;
        }
        let queued_gen = scratch.queued_gen;
        for &a in &scratch.now {
            let a = usize::from(a);
            let held_a = scratch.held[a] == held_gen;
            let edge_slice = &ties[tie_starts[a] as usize..tie_starts[a + 1] as usize];
            for tie in edge_slice {
                let b = usize::from(tie.to);
                let way = light.nodes[b] - light.nodes[a];
                let far_sq = way.length_squared();
                if far_sq >= tie.least_sq && far_sq <= tie.most_sq {
                    continue;
                }
                let far = far_sq.sqrt();
                let off = if far < tie.least {
                    tie.least - far
                } else {
                    tie.most - far
                };
                // The weaker end moves, unless something still presses on it.
                let (own, other) = (bears[a], bears[b]);
                let held_b = scratch.held[b] == held_gen;
                let share = match (held_a, held_b) {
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
                for (k, moved) in [(b, share), (a, 1.0 - share)] {
                    if moved > 0.0 && scratch.touched[k] != touched_gen {
                        scratch.touched[k] = touched_gen;
                        scratch.moved.push(k as u16);
                        scratch.prev.push(light.nodes[k]);
                    }
                }
                let by = way / far.max(1e-4) * off;
                light.nodes[b] += by * share;
                light.nodes[a] -= by * (1.0 - share);
                let abs_off = off.abs();
                for (k, moved) in [(b, share), (a, 1.0 - share)] {
                    if moved * abs_off > 0.003 && scratch.queued[k] != queued_gen {
                        scratch.queued[k] = queued_gen;
                        scratch.next.push(k as u16);
                    }
                }
            }
        }
        if scratch.next.is_empty() {
            break;
        }
        std::mem::swap(&mut scratch.now, &mut scratch.next);
    }
}

fn finish_dent(
    light: &mut Light,
    scratch: &DentScratch,
    rest: &[super::lattice::Node],
    bears: &[f32],
) {
    // Incrementally update local AABB, bearing forces, and exact max displacement for moved nodes.
    let mut max_move_sq = 0.0_f32;
    for (&k, &was) in scratch.moved.iter().zip(&scratch.prev) {
        let k = usize::from(k);
        let at = light.nodes[k];
        max_move_sq = max_move_sq.max(at.distance_squared(was));
        light.low = light.low.min(at);
        light.high = light.high.max(at);
        let off = at.distance(rest[k].at);
        let hardened = bears[k] * (1.0 + 4.0 * (off / 0.5).powi(3)).min(9.0);
        light.bears[k] = light.bears[k].max(hardened);
    }
    if max_move_sq > 1e-8 {
        light.dent_drift += max_move_sq.sqrt();
        light.dented = true;
    }
}

/// Moves all cars on by `dt` seconds among `blocks`.
pub fn step(cars: &mut [Car], blocks: &mut [Block], dt: f32, gravity: f32) {
    let count = (dt * RATE).round().max(1.0) as usize;
    let h = dt / count as f32;
    SCRATCH.with(|cell| {
        let s = &mut *cell.borrow_mut();
        if s.car_grids.len() < cars.len() {
            s.car_grids
                .resize_with(cars.len(), || (0, -1.0, LocalGrid::default()));
        }
        if s.dents.len() < cars.len() {
            s.dents.resize_with(cars.len(), Vec::new);
        }
        if s.frame_dents.len() < cars.len() {
            s.frame_dents.resize_with(cars.len(), Vec::new);
        }
        for fd in &mut s.frame_dents[..cars.len()] {
            fd.clear();
        }
        if s.close.len() < cars.len() {
            s.close.resize_with(cars.len(), Vec::new);
        }
        // Broadphase-filter nearby blocks per car once per frame instead of every substep.
        for (k, car) in cars.iter().enumerate() {
            let near = &mut s.close[k];
            near.clear();
            if car.asleep {
                continue;
            }
            let light = car.light.as_ref().expect("all cars here are light");
            let mid = middle(car);
            let speed = light.velocity.length() + light.spin.length() * lattice(car.make).reach;
            let reach = lattice(car.make).reach + speed * dt + 0.6;
            for (j, block) in blocks.iter().enumerate() {
                let fast = block.velocity.length() * dt;
                if block.form != Form::Box {
                    if block.at.distance(mid) < reach + block.reach() + fast {
                        near.push(j);
                    }
                    continue;
                }
                let from = block.turn.transpose() * (mid - block.at);
                let past = (from.abs() - block.half).max(Vec3::ZERO);
                if past.length() < reach + fast {
                    near.push(j);
                }
            }
        }
        let pair_count = cars.len() * cars.len().saturating_sub(1) / 2;
        if s.pair_caches.len() < pair_count {
            s.pair_caches.resize_with(pair_count, PairCache::default);
        }
        s.felt.clear();
        s.felt.extend(cars.iter().map(|car| {
            car.light
                .as_ref()
                .map_or(Vec3::ZERO, |light| light.velocity)
        }));
        for _ in 0..count {
            s.bodies.clear();
            s.bodies.extend(cars.iter().map(Rigid::new));
            s.frames.clear();
            s.frames.extend(cars.iter().map(CarFrame::new));
            s.contacts.clear();
            for (k, car) in cars.iter_mut().enumerate() {
                if car.asleep {
                    // It lies there as if it were part of the ground, until it wakes.
                    (s.bodies[k].light, s.bodies[k].turns) = (0.0, Mat3::ZERO);
                    continue;
                }
                s.bodies[k].velocity.y -= gravity * h;
                roll(
                    k,
                    car,
                    &mut s.bodies[k],
                    blocks,
                    &s.close[k],
                    h,
                    &mut s.contacts,
                );
            }
            let awake_cars: Vec<usize> = (0..cars.len()).filter(|&k| !cars[k].asleep).collect();
            if awake_cars.len() > 2
                && let Some(pool) = ComputeTaskPool::try_get()
            {
                let cars_ref = &*cars;
                let frames_ref = &s.frames;
                let bodies_ref = &s.bodies;
                let blocks_ref = &*blocks;
                let close_ref = &s.close;
                let chunk_size = awake_cars.len().div_ceil(4);
                let per_chunk = pool.scope(|scope| {
                    for chunk in awake_cars.chunks(chunk_size) {
                        scope.spawn(async move {
                            let mut out = Vec::new();
                            for &k in chunk {
                                touch(
                                    k,
                                    &cars_ref[k],
                                    &frames_ref[k],
                                    &bodies_ref[k],
                                    blocks_ref,
                                    &close_ref[k],
                                    h,
                                    &mut out,
                                );
                            }
                            out
                        });
                    }
                });
                for out in per_chunk {
                    s.contacts.extend(out);
                }
            } else {
                for &k in &awake_cars {
                    touch(
                        k,
                        &cars[k],
                        &s.frames[k],
                        &s.bodies[k],
                        blocks,
                        &s.close[k],
                        h,
                        &mut s.contacts,
                    );
                }
            }
            let mut active_pairs: Vec<(usize, usize, usize)> = Vec::new();
            let mut need_grid = [false; 32];
            for k in 1..cars.len() {
                let row = k * (k - 1) / 2;
                for j in 0..k {
                    if (cars[j].asleep && cars[k].asleep) || !cars[j].near(&cars[k]) {
                        continue;
                    }
                    active_pairs.push((j, k, row + j));
                    if k < need_grid.len() {
                        need_grid[k] = true;
                    }
                }
            }
            // Refresh each second car's local-space grid at most once per substep, and only when
            // its local node positions actually changed due to a dent.
            for (k, car) in cars.iter().enumerate() {
                if k < need_grid.len() && !need_grid[k] {
                    continue;
                }
                let light = car.light.as_ref().expect("all cars here are light");
                let (gid, gdrift, grid) = &mut s.car_grids[k];
                if *gid != light.id || *gdrift != light.dent_drift {
                    let stuff_k = stuff(car.make);
                    grid.fill(&light.nodes, &stuff_k.active, light.low, light.high);
                    *gid = light.id;
                    *gdrift = light.dent_drift;
                }
            }
            if active_pairs.len() > 2
                && let Some(pool) = ComputeTaskPool::try_get()
            {
                let cars_ref = &*cars;
                let frames_ref = &s.frames;
                let bodies_ref = &s.bodies;
                let grids_ref = &s.car_grids;
                let mut tasks: Vec<(usize, usize, &mut PairCache)> =
                    Vec::with_capacity(active_pairs.len());
                let mut ap_idx = 0usize;
                for (slot, cache) in s.pair_caches.iter_mut().enumerate() {
                    if ap_idx < active_pairs.len() && active_pairs[ap_idx].2 == slot {
                        tasks.push((active_pairs[ap_idx].0, active_pairs[ap_idx].1, cache));
                        ap_idx += 1;
                    }
                }
                let chunk_size = tasks.len().div_ceil(4);
                let per_chunk = pool.scope(|scope| {
                    for chunk in tasks.chunks_mut(chunk_size) {
                        scope.spawn(async move {
                            let mut out = Vec::new();
                            for (j, k, cache) in chunk.iter_mut() {
                                let one = (*j, &cars_ref[*j], &frames_ref[*j], &bodies_ref[*j]);
                                let two = (*k, &cars_ref[*k], &frames_ref[*k], &bodies_ref[*k]);
                                meet(one, two, h, &grids_ref[*k].2, cache, &mut out);
                            }
                            out
                        });
                    }
                });
                for out in per_chunk {
                    s.contacts.extend(out);
                }
            } else {
                for (j, k, slot) in active_pairs {
                    let one = (j, &cars[j], &s.frames[j], &s.bodies[j]);
                    let two = (k, &cars[k], &s.frames[k], &s.bodies[k]);
                    meet(
                        one,
                        two,
                        h,
                        &s.car_grids[k].2,
                        &mut s.pair_caches[slot],
                        &mut s.contacts,
                    );
                }
            }
            part(&mut s.bodies, blocks, &mut s.contacts, h);
            for d in &mut s.dents[..cars.len()] {
                d.clear();
            }
            for contact in &s.contacts {
                if contact.press <= 0.0 {
                    continue;
                }
                let now = parting(&s.bodies, blocks, contact);
                let foot = s.bodies[contact.car].middle + contact.off;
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
                let closing = -now.dot(contact.out);
                if closing <= 0.06 {
                    continue;
                }
                let deep = ((contact.deep - SLOP).clamp(0.0, 0.04) + closing * h).min(0.05);
                let mut share = 1.0;
                if let With::Car(j, other) = contact.with
                    && !cars[j].asleep
                {
                    let [own, theirs] = [(contact.car, node), (j, other)].map(|(car, node)| {
                        let light = cars[car].light.as_ref().expect("all cars are light");
                        light.bears[usize::from(node)]
                    });
                    share = theirs / (own + theirs);
                    let back = cars[j].turn.inverse();
                    let dir = back * (-contact.out);
                    let inward = stuff(cars[j].make).middle
                        - lattice(cars[j].make).nodes[usize::from(other)].at;
                    if dir.dot(inward) > -0.15 * inward.length() {
                        s.dents[j].push((other, dir * (deep * (1.0 - share))));
                    }
                }
                let back = cars[contact.car].turn.inverse();
                let dir = back * contact.out;
                let inward = stuff(cars[contact.car].make).middle
                    - lattice(cars[contact.car].make).nodes[usize::from(node)].at;
                if dir.dot(inward) > -0.15 * inward.length() {
                    s.dents[contact.car].push((node, dir * (deep * share)));
                    if let Some(light) = &mut cars[contact.car].light {
                        light.work += contact.press / h * deep;
                    }
                }
            }
            for (c, ((car, body), dents)) in
                cars.iter_mut().zip(&s.bodies).zip(&mut s.dents).enumerate()
            {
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
                    s.frame_dents[c].extend(dents.iter().map(|&(k, _)| k));
                    dent_pass(light, dents, &mut s.dent_scratch, 2);
                }
                light.velocity = body.velocity;
                light.spin = (body.spin * (-0.8 * h).exp()).clamp_length_max(14.0);
                if car.stick == Vec2::ZERO && (car.handbrake || !car.runs) && light.stir() < 0.25 {
                    let damp = (-3.0 * h).exp();
                    light.velocity *= damp;
                    light.spin *= damp;
                }
                let middle = body.middle + light.velocity * h;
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
        // Run full tie-propagation once per frame across all dented cars (in parallel when
        // multiple cars dented).
        let car_count = cars.len();
        let dented_count = s.frame_dents[..car_count]
            .iter()
            .filter(|fd| !fd.is_empty())
            .count();
        if dented_count > 1
            && let Some(pool) = ComputeTaskPool::try_get()
        {
            let frame_dents = &s.frame_dents[..car_count];
            pool.scope(|scope| {
                for (car, held) in cars.iter_mut().zip(frame_dents) {
                    if held.is_empty() || car.asleep {
                        continue;
                    }
                    let Some(light) = car.light.as_deref_mut() else {
                        continue;
                    };
                    scope.spawn(async move {
                        WORKER_DENT.with(|cell| {
                            let scratch = &mut *cell.borrow_mut();
                            dent_relax(light, held, scratch, SWEEPS * 2);
                        });
                    });
                }
            });
        } else {
            for (car, held) in cars.iter_mut().zip(&s.frame_dents[..car_count]) {
                if held.is_empty() || car.asleep {
                    continue;
                }
                if let Some(light) = car.light.as_deref_mut() {
                    dent_relax(light, held, &mut s.dent_scratch, SWEEPS * 2);
                }
            }
        }
        for (&felt, car) in s.felt.iter().zip(cars.iter_mut()) {
            let Some(light) = &car.light else { continue };
            let jolt = (light.velocity - felt).length() / dt / 9.81;
            car.jolt = car.jolt.max(jolt);
        }
    });
}
