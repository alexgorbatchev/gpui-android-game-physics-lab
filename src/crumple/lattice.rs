//! The structure of a car: nodes on a grid wherever its shell is, stronger parts within, and
//! beams between neighbors. Worked out once from the shell, and shared by all cars.

use std::{collections::HashMap, sync::OnceLock};

use bevy::math::{IVec3, Mat3, Quat, Vec3, ivec3, vec3};

use super::{
    make::{Figures, Hang, Make},
    shell::{Finish, Owner, shell},
    soft::{Beam, Bears, Matter, Soft, rotation},
};

/// A node belongs to the shell that is no further away than this, if cells are as large as those
/// of the SUV.
const CLOSE: f32 = 0.09;

/// What each end of an arm weighs where the frame holds it, in kilograms.
const PIVOT: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    Sheet,
    Floor,
    Rail,
    Motor,
    Glass,
    Wall,
    Bumper,
    /// The windshield.
    Screen,
    /// The pillars and the edges of the roof.
    Pillar,
    /// The ends of the uprights that carry the wheels, and what they hang on.
    Upright,
    Pivot,
}

impl Class {
    pub fn glass(self) -> bool {
        matches!(self, Self::Glass | Self::Screen)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub at: Vec3,
    /// Where that would be on the SUV, by which one tells what part of a car it is.
    pub like: Vec3,
    pub owner: Owner,
    pub class: Class,
    /// On the grid, unless it is one of the suspension's.
    spot: Option<IVec3>,
}

/// What holds one wheel.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub upper: u32,
    pub lower: u32,
    /// Where the spring stands.
    pub top: u32,
    /// The four beams that hold the ends of the upright.
    pub arms: [u32; 4],
    pub pivots: [u32; 4],
}

/// A corner of the shell and the nodes that it follows.
#[derive(Clone, Copy, Debug)]
pub struct Bond {
    pub nodes: [u16; 4],
    pub shares: [f32; 4],
}

/// One piece of glass, which does not bend.
#[derive(Clone, Debug)]
pub struct Pane {
    /// Which piece of the shell it is, and which of those that do not roll.
    pub piece: usize,
    pub panel: usize,
    pub nodes: Vec<u16>,
    pub beams: Vec<u32>,
    /// The middle of its nodes.
    pub middle: Vec3,
    /// A windshield, which cracks but holds together.
    pub laminated: bool,
}

impl Pane {
    /// Where its middle is and how it is turned, as well as one can tell by where its nodes are,
    /// and how far the worst of them is from where it would be on a flat one.
    pub fn fit(
        &self,
        lattice: &Lattice,
        at: impl Fn(usize) -> Vec3,
        turn: Quat,
    ) -> ((Vec3, Quat), f32) {
        let nodes = || self.nodes.iter().map(|&k| usize::from(k));
        let rest = |k: usize| lattice.nodes[k].at - self.middle;
        let middle = nodes().map(&at).sum::<Vec3>() / self.nodes.len() as f32;
        let mut shape = Mat3::ZERO;
        for k in nodes() {
            let (from, now) = (rest(k), at(k) - middle);
            shape.x_axis += now * from.x;
            shape.y_axis += now * from.y;
            shape.z_axis += now * from.z;
        }
        let turn = rotation(shape, turn, 4);
        let off = nodes()
            .map(|k| at(k).distance(middle + turn * rest(k)))
            .fold(0.0, f32::max);
        ((middle, turn), off)
    }
}

/// A door, the hood or the hatch: it turns on hinges once its latch gives way.
#[derive(Clone, Debug)]
pub struct Gate {
    pub owner: Owner,
    pub nodes: Vec<u32>,
    pub latch: Vec<u32>,
    pub hinges: Vec<u32>,
    pub strap: Vec<u32>,
    /// What presses its edge to the frame while it is shut.
    pub seal: Vec<u32>,
    /// The ends of the line it turns about, and what lies farthest from that.
    pub pins: [u32; 2],
    pub tip: u32,
    /// Which way it turns about that line to open.
    pub way: f32,
}

impl Gate {
    /// How far it is open, in radians.
    pub fn open(&self, lattice: &Lattice, at: impl Fn(usize) -> Vec3, turn: Quat) -> f32 {
        let nodes = &lattice.nodes;
        let [a, b] = self.pins.map(|k| nodes[k as usize].at);
        let axis = (b - a).normalize() * self.way;
        let rest = nodes[self.tip as usize].at - a;
        let back = turn.inverse();
        let now = back * (at(self.tip as usize) - at(self.pins[0] as usize));
        let [rest, now] = [rest, now].map(|way| way - axis * way.dot(axis));
        rest.cross(now).dot(axis).atan2(rest.dot(now))
    }
}

/// What a beam holds together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Within,
    /// Keeps sheet from folding too easily.
    Bend,
    Glass,
    /// Holds a panel to the frame.
    Mount,
    Arm,
}

pub struct Lattice {
    pub make: Make,
    pub nodes: Vec<Node>,
    pub soft: Soft,
    pub kinds: Vec<Kind>,
    pub corners: [Corner; 4],
    /// The nodes that each node is held by, within its own panel.
    pub near: Vec<Vec<u16>>,
    /// The beams that end at each node.
    pub held: Vec<Vec<u32>>,
    /// For each piece of the shell that is neither wheel nor brake.
    pub bonds: Vec<Vec<Bond>>,
    pub panes: Vec<Pane>,
    pub gates: Vec<Gate>,
    /// The nodes around each wheel that may be bent into it.
    pub arches: [Vec<u16>; 4],
    /// Which lamp is around each node, or `Paint` where there is none.
    pub lamps: Vec<Finish>,
    /// Nodes of the cabin, by which one tells where the car is and faces.
    pub cabin: Vec<u32>,
    pub motor: Vec<u32>,
    /// How much of the cabin's mass each of them is, and where its middle is.
    pub shares: Vec<f32>,
    pub middle: Vec3,
    pub mass: f32,
    /// How far it is at most from its frame to one of its nodes.
    pub reach: f32,
}

const SHEET: Matter = Matter {
    stiff: 3.0e6,
    squeeze: 8_000.0,
    stretch: 24_000.0,
    snap: 0.45,
    damp: 0.48,
    brittle: false,
    laminated: false,
    bears: Bears::Both,
};
const FLOOR: Matter = Matter {
    stiff: 6.0e6,
    squeeze: 24_000.0,
    stretch: 52_000.0,
    snap: 0.7,
    ..SHEET
};
const RAIL: Matter = Matter {
    stiff: 9.0e6,
    squeeze: 44_000.0,
    stretch: 90_000.0,
    snap: 0.7,
    ..SHEET
};
/// Holds the suspension. A road does not bend it, however it curves.
const HOLD: Matter = Matter {
    squeeze: RAIL.squeeze * 0.8,
    stretch: RAIL.stretch * 0.8,
    ..RAIL
};
const MOTOR_BLOCK: Matter = Matter {
    stiff: 3.0e7,
    squeeze: 6.0e5,
    stretch: 6.0e5,
    snap: 9.0,
    damp: 0.6,
    ..SHEET
};
const MOTOR_MOUNT: Matter = Matter {
    stiff: 8.0e6,
    squeeze: 22_000.0,
    stretch: 30_000.0,
    snap: 0.6,
    ..SHEET
};
const PILLAR: Matter = Matter {
    stiff: 6.0e6,
    squeeze: 26_000.0,
    stretch: 48_000.0,
    snap: 0.7,
    ..SHEET
};
const WALL: Matter = Matter {
    stiff: 6.0e6,
    squeeze: 21_000.0,
    stretch: 42_000.0,
    snap: 0.6,
    ..SHEET
};
const BUMPER: Matter = Matter {
    stiff: 5.0e6,
    squeeze: 20_000.0,
    stretch: 40_000.0,
    snap: 0.6,
    ..SHEET
};
const PANE: Matter = Matter {
    stiff: 3.0e6,
    squeeze: 34_000.0,
    stretch: 26_000.0,
    snap: 0.01,
    damp: 0.48,
    brittle: true,
    ..SHEET
};
const SCREEN: Matter = Matter {
    laminated: true,
    ..PANE
};
/// Clips and bolts of bumpers.
const CLIP: Matter = Matter {
    stiff: 2.0e6,
    squeeze: 7_000.0,
    stretch: 7_500.0,
    snap: 0.25,
    ..SHEET
};
/// What a closed panel leans on, all around.
const REST: Matter = Matter {
    stiff: 4.0e6,
    squeeze: 14_000.0,
    bears: Bears::Push,
    ..SHEET
};
/// Each of the bolts of a hinge, and each side of a latch. Standards ask for 11 kN of either.
const HINGE: Matter = Matter {
    stiff: 6.0e6,
    squeeze: 26_000.0,
    stretch: 9_000.0,
    snap: 0.3,
    ..SHEET
};
const LATCH: Matter = Matter {
    stiff: 5.0e6,
    squeeze: 20_000.0,
    stretch: 7_500.0,
    snap: 0.16,
    ..SHEET
};
const SEAL: Matter = Matter {
    stiff: 1.0e6,
    squeeze: 3_500.0,
    stretch: 1_800.0,
    snap: 0.15,
    ..SHEET
};
/// Keeps an open panel from going all the way around.
const STRAP: Matter = Matter {
    stiff: 3.0e6,
    stretch: 14_000.0,
    snap: 0.2,
    bears: Bears::Pull,
    ..SHEET
};
const ARM: Matter = Matter {
    stiff: 1.6e7,
    squeeze: 62_000.0,
    stretch: 80_000.0,
    snap: 0.22,
    damp: 0.6,
    ..SHEET
};

/// The strength of the cabin, and how much stiffer it is, next to what folds up around it.
const CABIN: f32 = 8.0;
const STURDY: f32 = 4.0;

/// How much stronger the cabin is than what folds up in front of it and behind it.
fn zone(z: f32, tail: f32) -> f32 {
    let front = ((1.1 - z) / 0.25).clamp(0.0, 1.0);
    let rear = ((z + 1.3) / 0.3).clamp(0.0, 1.0);
    (1.0 + (CABIN - 1.0) * front).min(tail + (CABIN - tail) * rear)
}

/// The nearest that a panel of each finish comes to every spot on the grid.
fn survey(make: Make) -> HashMap<(Owner, IVec3), [f32; Finish::ALL.len()]> {
    let (figures, lines) = (make.figures(), make.lines());
    let close = CLOSE * figures.coarse;
    let mut near = HashMap::new();
    let mut mark = |owner: Owner, finish: Finish, at: Vec3| {
        let from = lines.before(figures.shrink(at));
        for k in 0..8 {
            let spot = from + ivec3(k & 1, k >> 1 & 1, k >> 2);
            if spot.cmplt(IVec3::ZERO).any() || spot.cmpge(lines.count()).any() {
                continue;
            }
            let far = figures.grow(lines.at(spot)).distance(at);
            if far < close {
                let all = near
                    .entry((owner, spot))
                    .or_insert([f32::MAX; Finish::ALL.len()]);
                let best = &mut all[finish as usize];
                *best = best.min(far);
            }
        }
    };
    for piece in shell(make) {
        let bears = matches!(
            piece.finish,
            Finish::Paint | Finish::Trim | Finish::Mechanical | Finish::Windshield | Finish::Glass
        );
        if !bears || piece.rolls() {
            continue;
        }
        for t in piece.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| piece.points[t[k] as usize]);
            for at in [a, b, c, (a + b + c) / 3.0, (a + b) / 2.0, (b + c) / 2.0] {
                mark(piece.owner, piece.finish, at);
            }
        }
    }
    near
}

/// What stands within the shell, at a place of the SUV.
fn within(make: Make, at: Vec3) -> Option<Class> {
    let x = at.x.abs();
    let on = |value: f32, line: f32| (value - line).abs() < 0.04;
    // The motor lies across, over the front axle, with the gearbox beside it.
    if x < 0.4 && (0.35..0.85).contains(&at.y) && (1.15..1.7).contains(&at.z) {
        return Some(Class::Motor);
    }
    // Two rails run forward and two back, with a beam across each end.
    let beam = on(at.z, 2.03) || on(at.z, -2.05);
    if beam && x < 0.7 && (0.35..0.7).contains(&at.y) {
        return Some(Class::Bumper);
    }
    let front = (0.95..2.0).contains(&at.z) && (0.35..0.7).contains(&at.y);
    let rear = (-2.0..-0.95).contains(&at.z) && (0.35..0.55).contains(&at.y);
    if (on(x, 0.465) || on(x, 0.62)) && (front || rear) {
        return Some(Class::Rail);
    }
    // The sills under the doors and the tunnel between the seats, deep enough not to buckle.
    let sill = on(x, 0.775) && at.y < 0.55 || x < 0.1 && at.y < 0.4;
    if sill && (-1.0..1.0).contains(&at.z) {
        return Some(Class::Rail);
    }
    // Beams in the doors, high enough to keep the floor from bowing.
    if on(x, 0.775) && on(at.y, 0.812) && (-1.0..1.05).contains(&at.z) {
        return Some(Class::Rail);
    }
    // Lighter rails above the wheels, which keep the nose from diving under the car.
    if on(x, 0.62) && on(at.y, 0.955) && (0.95..1.9).contains(&at.z) {
        return Some(Class::Rail);
    }
    // The pillars between the doors.
    if on(x, 0.775) && on(at.z, -0.254) && at.y < 1.2 {
        return Some(Class::Pillar);
    }
    // Towers over the wheels that the springs stand on.
    let towers = (1.1..1.6).contains(&at.z) || (-1.6..-1.1).contains(&at.z);
    if (0.45..0.65).contains(&x) && (0.5..0.98).contains(&at.y) && towers {
        return Some(Class::Rail);
    }
    // The wall between the seats and the hold of the van.
    if make == Make::Van && on(at.z, -0.254) && at.y > 0.5 {
        return Some(Class::Wall);
    }
    // The wall ahead of the dashboard, and what the rear seats lean on.
    if on(at.z, 0.887) && x < 0.8 && at.y < 1.05 || on(at.z, -1.069) && x < 0.7 && at.y < 0.85 {
        return Some(Class::Wall);
    }
    None
}

fn matter(a: Class, b: Class) -> (Matter, Kind) {
    use Class::{Bumper, Floor, Glass, Motor, Pillar, Rail, Screen, Wall};
    let any = |class| a == class || b == class;
    if any(Screen) {
        (SCREEN, Kind::Glass)
    } else if any(Glass) {
        (PANE, Kind::Glass)
    } else if a == Motor && b == Motor {
        (MOTOR_BLOCK, Kind::Within)
    } else if any(Motor) {
        (MOTOR_MOUNT, Kind::Within)
    } else if a == Rail && b == Rail {
        (RAIL, Kind::Within)
    } else if any(Rail) || any(Floor) {
        (FLOOR, Kind::Within)
    } else if any(Pillar) {
        (PILLAR, Kind::Within)
    } else if any(Bumper) {
        (BUMPER, Kind::Within)
    } else if any(Wall) {
        (WALL, Kind::Within)
    } else {
        (SHEET, Kind::Within)
    }
}

/// Half of the ways to a neighbor. The other half are their opposites.
fn ways() -> impl Iterator<Item = IVec3> {
    (-1..=1)
        .flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| ivec3(x, y, z))))
        .filter(|way| (way.z, way.y, way.x) > (0, 0, 0))
}

/// Whether the frame is a pillar or the edge of the roof at a place of the SUV above its belt.
/// Most of the van's walls are only sheet.
fn pillar(make: Make, at: Vec3) -> bool {
    make != Make::Van || at.y > 1.5 || at.z > -0.36 || at.z < -1.95
}

/// Whether the inner side of a door is there at a place of the SUV. The model of the van shows
/// little of that of its back doors, and one sheet alone would bow.
fn braced(make: Make, owner: Owner, spot: IVec3, at: Vec3) -> bool {
    let side = match owner {
        Owner::RearLeft => at.x,
        Owner::RearRight => -at.x,
        _ => return false,
    };
    let window = (1.1..1.5).contains(&at.y) && (0.1..0.7).contains(&side);
    make == Make::Van
        && spot.z == 1
        && (-0.01..0.8).contains(&side)
        && (0.5..1.6).contains(&at.y)
        && !window
}

fn build(make: Make) -> Lattice {
    let (figures, lines) = (make.figures(), make.lines());
    let count = lines.count();
    let near = survey(make);
    let mut nodes: Vec<Node> = Vec::new();
    let mut index: HashMap<(Owner, IVec3), u32> = HashMap::new();
    let owners = Owner::ALL.into_iter();
    for owner in owners.filter(|owner| !matches!(owner, Owner::Wheel | Owner::Caliper)) {
        for k in 0..count.element_product() {
            let spot = ivec3(k % count.x, k / count.x % count.y, k / (count.x * count.y));
            let at = lines.at(spot);
            let inner = within(make, at).filter(|_| owner == Owner::Frame);
            let class = match (inner, near.get(&(owner, spot))) {
                (Some(class), _) => class,
                _ if braced(make, owner, spot, at) => Class::Sheet,
                (None, None) => continue,
                (None, Some(far)) => {
                    let screen = far[Finish::Windshield as usize];
                    let glass = screen.min(far[Finish::Glass as usize]);
                    let sheet = far[Finish::Paint as usize]
                        .min(far[Finish::Trim as usize])
                        .min(far[Finish::Mechanical as usize]);
                    if owner == Owner::Frame && spot.y == 0 && at.z > 1.1 {
                        // A thin tray under the motor. The rails above it bear the load.
                        Class::Sheet
                    } else if owner == Owner::Frame && spot.y == 0 {
                        let rail = (0.4..0.7).contains(&at.x.abs()) || at.x.abs() > 0.75;
                        if rail { Class::Rail } else { Class::Floor }
                    } else if glass < sheet && glass < f32::MAX {
                        if glass == screen {
                            Class::Screen
                        } else {
                            Class::Glass
                        }
                    } else if owner == Owner::Frame && at.y > 1.55 && at.x.abs() < 0.5 {
                        // The skin of the roof, between its rails.
                        Class::Sheet
                    } else if owner == Owner::Frame && at.y > 1.0 && at.z < 1.1 && pillar(make, at)
                    {
                        Class::Pillar
                    } else {
                        Class::Sheet
                    }
                }
            };
            index.insert((owner, spot), nodes.len() as u32);
            nodes.push(Node {
                at: figures.grow(at),
                like: at,
                owner,
                class,
                spot: Some(spot),
            });
        }
    }
    let grid = nodes.len();
    let mut extra = |at: Vec3, class| {
        nodes.push(Node {
            at,
            like: figures.shrink(at),
            owner: Owner::Frame,
            class,
            spot: None,
        });
        nodes.len() as u32 - 1
    };
    let corners = figures.hubs.map(|hub| {
        let side = hub.x.signum();
        let at = |x: f32, y: f32, z: f32| hub + vec3(-side * x, y, z);
        let upper = extra(at(0.152, 0.197, 0.0), Class::Upright);
        let lower = extra(at(0.152, -0.143, 0.0), Class::Upright);
        let top = extra(at(0.272, 0.477, 0.0), Class::Pivot);
        let pivots = [
            extra(at(0.452, 0.167, 0.17), Class::Pivot),
            extra(at(0.452, 0.167, -0.17), Class::Pivot),
            extra(at(0.512, -0.113, 0.2), Class::Pivot),
            extra(at(0.512, -0.113, -0.2), Class::Pivot),
        ];
        Corner {
            upper,
            lower,
            top,
            pivots,
            arms: [0; 4],
        }
    });

    // What each node weighs.
    let heavy = |node: &Node| match (node.owner, node.class) {
        (Owner::Frame, Class::Floor) => 3.0,
        (Owner::Frame, Class::Rail) if node.like.y < 0.3 => 3.6,
        (Owner::Frame, Class::Rail) => 1.7,
        (Owner::Frame, Class::Glass | Class::Screen) => 0.7,
        (Owner::Frame, Class::Pillar) => 0.8,
        (Owner::Frame, _) => 1.3,
        (Owner::Front | Owner::Hood | Owner::Back | Owner::Hatch, _) => 0.42,
        (_, Class::Glass) => 0.55,
        _ => 0.75,
    };
    let motors = nodes.iter().filter(|n| n.class == Class::Motor).count();
    let own = |node: &Node| match node.class {
        Class::Motor => Some(figures.motor / motors as f32),
        Class::Upright => Some(figures.upright),
        Class::Pivot => Some(PIVOT),
        _ => None,
    };
    let fixed: f32 = nodes.iter().filter_map(own).sum();
    let shares: f32 = nodes
        .iter()
        .filter(|node| own(node).is_none())
        .map(heavy)
        .sum();
    let mut soft = Soft::default();
    for node in &nodes {
        let mass = own(node).unwrap_or_else(|| heavy(node) / shares * (figures.mass - fixed));
        soft.node(node.at, mass, 0.04);
    }

    let mut kinds = Vec::new();
    let mut near = vec![Vec::new(); nodes.len()];
    let mut join = |soft: &mut Soft, a: u32, b: u32, matter: Matter, kind: Kind| {
        let mut matter = matter;
        if matches!(kind, Kind::Within | Kind::Bend) && matter.squeeze < 1.0e5 {
            let z = (nodes[a as usize].like.z + nodes[b as usize].like.z) / 2.0;
            let strength = figures.strength;
            let zone = zone(z, figures.tail) * strength;
            // Strength alone would let the floor bow like a spring.
            matter.stiff *= 1.0 + (STURDY - 1.0) * (zone - strength) / (CABIN - 1.0) / strength;
            matter.squeeze *= zone;
            matter.stretch *= zone;
        }
        if kind != Kind::Mount {
            near[a as usize].push(b as u16);
            near[b as usize].push(a as u16);
        }
        kinds.push(kind);
        soft.beam(a, b, matter) as u32
    };
    for a in 0..grid {
        let Node {
            owner, class, spot, ..
        } = nodes[a];
        let spot = spot.expect("the first nodes are on the grid");
        for way in ways() {
            let Some(&b) = index.get(&(owner, spot + way)) else {
                continue;
            };
            let (matter, kind) = matter(class, nodes[b as usize].class);
            join(&mut soft, a as u32, b, matter, kind);
            // Three in a row do not fold as easily as two hinges would.
            let straight = way.abs().element_sum() < 3;
            if let Some(&c) = index.get(&(owner, spot + way * 2)).filter(|_| straight) {
                let (matter, kind) = self::matter(class, nodes[c as usize].class);
                if kind == Kind::Within {
                    let matter = Matter {
                        stiff: matter.stiff * 0.5,
                        squeeze: matter.squeeze * 0.6,
                        stretch: matter.stretch * 0.6,
                        ..matter
                    };
                    join(&mut soft, a as u32, c, matter, Kind::Bend);
                }
            }
        }
    }
    // Panels hang on the frame next to them.
    let mut gates = Vec::new();
    for hang in figures.hangs {
        gates.push(hinge(figures, hang, &nodes[..grid], &mut soft, &mut join));
    }
    for a in 0..grid {
        let node = nodes[a];
        if node.owner == Owner::Frame || node.class.glass() {
            continue;
        }
        let spot = node.spot.expect("the first nodes are on the grid");
        let gate = gates.iter().position(|gate| gate.owner == node.owner);
        // Which way it goes as it opens. It leans on nothing that is there.
        let mut opens = Vec3::ZERO;
        if let Some(gate) = gate.map(|k| &gates[k]) {
            // What is next to its hinges goes inward as it opens.
            let [from, to] = gate.pins.map(|k| nodes[k as usize].at);
            let axis = (to - from).normalize();
            let off = node.at - from;
            let tip = nodes[gate.tip as usize].at - from;
            let flat = |way: Vec3| way - axis * way.dot(axis);
            if flat(off).dot(flat(tip).normalize()) < 0.12 {
                continue;
            }
            opens = (axis * gate.way).cross(off).normalize_or_zero();
        }
        let mut found: Vec<(f32, u32)> = Vec::new();
        for k in 0..27 {
            let way = ivec3(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
            if let Some(&b) = index.get(&(Owner::Frame, spot + way))
                && way != IVec3::ZERO
                && (nodes[b as usize].at - node.at).dot(opens) < 0.03
                && !matches!(
                    nodes[b as usize].class,
                    Class::Motor | Class::Glass | Class::Screen
                )
            {
                found.push((node.at.distance(nodes[b as usize].at), b));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let rest = Matter {
            squeeze: REST.squeeze * figures.frame,
            ..REST
        };
        let matter = if gate.is_some() { rest } else { CLIP };
        for &(_, b) in found.iter().take(3) {
            join(&mut soft, a as u32, b, matter, Kind::Mount);
            if let Some(gate) = gate
                && node.like.y > 1.25
            {
                let seal = join(&mut soft, a as u32, b, SEAL, Kind::Mount);
                gates[gate].seal.push(seal);
            }
        }
    }
    // The suspension.
    let bears = |node: &Node| {
        node.owner == Owner::Frame
            && node.spot.is_some()
            && matches!(node.class, Class::Rail | Class::Floor | Class::Wall)
    };
    let mut corners = corners;
    for corner in &mut corners {
        for pivot in corner.pivots.into_iter().chain([corner.top]) {
            let at = nodes[pivot as usize].at;
            let mut found: Vec<(f32, u32)> = (0..grid as u32)
                .filter(|&k| bears(&nodes[k as usize]))
                .map(|k| (nodes[k as usize].at.distance(at), k))
                .collect();
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            for &(_, k) in found.iter().take(9) {
                join(&mut soft, pivot, k, HOLD, Kind::Arm);
            }
        }
        let block = Matter {
            snap: 9.0,
            ..MOTOR_BLOCK
        };
        join(&mut soft, corner.upper, corner.lower, block, Kind::Arm);
        let ends = [corner.upper, corner.upper, corner.lower, corner.lower];
        for (k, end) in ends.into_iter().enumerate() {
            corner.arms[k] = join(&mut soft, end, corner.pivots[k], ARM, Kind::Arm);
        }
    }
    drop(join);

    let mut held = vec![Vec::new(); nodes.len()];
    for (k, &Beam { a, b, .. }) in soft.beams.iter().enumerate() {
        held[a as usize].push(k as u32);
        held[b as usize].push(k as u32);
    }
    let bonds = bind(make, &nodes, &index);
    girth(make, &mut soft, &nodes, &bonds);
    let (panes, lamps) = panes(make, &nodes, &soft, &kinds, &bonds);
    soft.ready();
    let cabin: Vec<u32> = (0..grid as u32)
        .filter(|&k| {
            let node = nodes[k as usize];
            node.owner == Owner::Frame && !node.class.glass() && (-1.0..0.95).contains(&node.like.z)
        })
        .collect();
    let motor = (0..grid as u32)
        .filter(|&k| nodes[k as usize].class == Class::Motor)
        .collect();
    let shares: Vec<f32> = cabin
        .iter()
        .map(|&k| 1.0 / soft.light(k as usize))
        .collect();
    let whole: f32 = shares.iter().sum();
    let shares: Vec<f32> = shares.iter().map(|share| share / whole).collect();
    let middle = cabin.iter().zip(&shares);
    let middle = middle
        .map(|(&k, &share)| nodes[k as usize].at * share)
        .sum();
    let arches = figures.hubs.map(|hub| {
        let near = |k: &u16| {
            let node = &nodes[usize::from(*k)];
            let off = node.at - hub;
            let holds = matches!(node.class, Class::Upright | Class::Pivot | Class::Motor);
            // What is there from the start does no harm.
            let within = off.x.abs() < figures.tread && off.y.hypot(off.z) < figures.tire;
            !holds && !within && off.length() < 0.75
        };
        (0..nodes.len() as u16).filter(near).collect()
    });
    Lattice {
        make,
        reach: nodes
            .iter()
            .map(|node| node.at.length())
            .fold(0.0, f32::max),
        arches,
        mass: (0..nodes.len()).map(|k| 1.0 / soft.light(k)).sum(),
        nodes,
        soft,
        kinds,
        corners,
        near,
        held,
        bonds,
        panes,
        gates,
        lamps,
        cabin,
        motor,
        shares,
        middle,
    }
}

/// Hangs a panel on two hinges and a latch.
fn hinge(
    figures: &Figures,
    hang: &Hang,
    nodes: &[Node],
    soft: &mut Soft,
    join: &mut impl FnMut(&mut Soft, u32, u32, Matter, Kind) -> u32,
) -> Gate {
    let own: Vec<u32> = (0..nodes.len() as u32)
        .filter(|&k| nodes[k as usize].owner == hang.owner)
        .collect();
    let solid = || {
        let own = own.iter().copied();
        own.filter(|&k| !nodes[k as usize].class.glass())
    };
    let nearest = |to: Vec3| {
        let far = |k: &u32| nodes[*k as usize].at.distance(to);
        let best = solid().min_by(|a, b| far(a).total_cmp(&far(b)));
        best.expect("every panel has nodes")
    };
    // Both on one line along an axis of the grid, or it could not turn freely.
    let first = nearest(hang.pins[0]);
    let spot = |k: u32| {
        nodes[k as usize]
            .spot
            .expect("the first nodes are on the grid")
    };
    let along = (hang.pins[1] - hang.pins[0]).abs();
    let line = |k: &u32| {
        let off = spot(*k) - spot(first);
        if along.x > along.y {
            off.y == 0 && off.z == 0 && off.x != 0
        } else {
            off.x == 0 && off.z == 0 && off.y != 0
        }
    };
    let far = |k: &u32| nodes[*k as usize].at.distance(hang.pins[1]);
    let second = solid()
        .filter(line)
        .min_by(|a, b| far(a).total_cmp(&far(b)));
    let pins = [first, second.expect("a panel is wider than one node")];
    let frame = |from: Vec3, count: usize| {
        let mut near: Vec<(f32, u32)> = (0..nodes.len() as u32)
            .filter(|&k| {
                let node = &nodes[k as usize];
                node.owner == Owner::Frame && !node.class.glass() && node.class != Class::Motor
            })
            .map(|k| (nodes[k as usize].at.distance(from), k))
            // One right there would hold it to nothing but its place.
            .filter(|(far, _)| *far > 0.05)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(count);
        near
    };
    // Those of a heavy car are made for it.
    let bolt = Matter {
        stretch: HINGE.stretch * figures.mass / 1_620.0,
        ..HINGE
    };
    let mut hinges = Vec::new();
    for pin in pins {
        for (_, k) in frame(nodes[pin as usize].at, 5) {
            hinges.push(join(soft, pin, k, bolt, Kind::Mount));
        }
    }
    let lock = nearest(hang.latch);
    let latch = frame(nodes[lock as usize].at, 4);
    let latch = latch
        .into_iter()
        .map(|(_, k)| join(soft, lock, k, LATCH, Kind::Mount));
    let latch = latch.collect();
    // The strap goes taut once it is open as far as it goes.
    let [from, to] = pins.map(|k| nodes[k as usize].at);
    let axis = (to - from).normalize();
    let out = (nodes[lock as usize].at - from).normalize();
    let out = (out - axis * out.dot(axis)).normalize();
    let held = nearest((from + to) / 2.0 + out * hang.arm);
    // It starts on the same side of the hinges as the closed panel, or opening would slacken it.
    let astray = |k: u32| {
        let off = nodes[k as usize].at - from;
        (off.dot(out) - 0.2).abs() + off.dot(axis.cross(out)).abs()
    };
    let near = pins.map(|pin| frame(nodes[pin as usize].at, 40));
    let base = near.into_iter().flatten().map(|(_, k)| k);
    let base = base.min_by(|&a, &b| astray(a).total_cmp(&astray(b)));
    let base = base.expect("hinges hold on to something");
    let strap = join(soft, held, base, STRAP, Kind::Mount);
    let opened = Quat::from_axis_angle(axis * hang.way, hang.most);
    let opened = from + opened * (nodes[held as usize].at - from);
    soft.lengthen(strap as usize, opened.distance(nodes[base as usize].at));
    Gate {
        owner: hang.owner,
        nodes: own,
        latch,
        hinges,
        strap: vec![strap],
        seal: Vec::new(),
        pins,
        tip: lock,
        way: hang.way,
    }
}

/// Finds the panes and the lamps.
fn panes(
    make: Make,
    nodes: &[Node],
    soft: &Soft,
    kinds: &[Kind],
    bonds: &[Vec<Bond>],
) -> (Vec<Pane>, Vec<Finish>) {
    let mut panes = Vec::new();
    let mut lamps = vec![Finish::Paint; nodes.len()];
    let pieces = shell(make).iter().enumerate();
    let pieces = pieces.filter(|(_, piece)| !piece.rolls());
    for (panel, ((k, piece), bonds)) in pieces.zip(bonds).enumerate() {
        let mut own: Vec<u16> = bonds.iter().flat_map(|bond| bond.nodes).collect();
        own.sort_unstable();
        own.dedup();
        if piece.lamp() {
            for bond in bonds {
                lamps[usize::from(bond.nodes[0])] = piece.finish;
            }
        }
        if !piece.glass() {
            continue;
        }
        let beams = soft.beams.iter().zip(kinds).enumerate();
        let beams = beams.filter(|(_, (beam, kind))| {
            let ends = [beam.a as u16, beam.b as u16];
            **kind == Kind::Glass && ends.iter().any(|end| own.binary_search(end).is_ok())
        });
        panes.push(Pane {
            piece: k,
            panel,
            beams: beams.map(|(k, _)| k as u32).collect(),
            middle: own.iter().map(|&k| nodes[usize::from(k)].at).sum::<Vec3>() / own.len() as f32,
            nodes: own,
            laminated: piece.finish == Finish::Windshield,
        });
    }
    (panes, lamps)
}

impl Lattice {
    /// How bent a node must be for a lamp around it to break.
    pub const LAMPS: f32 = 0.3;
}

/// Ties every corner of the shell to the nodes around it.
fn bind(make: Make, nodes: &[Node], index: &HashMap<(Owner, IVec3), u32>) -> Vec<Vec<Bond>> {
    let (figures, lines) = (make.figures(), make.lines());
    let panels = shell(make).iter().filter(|piece| !piece.rolls());
    panels
        .map(|piece| {
            let glass = piece.glass();
            let ok = |node: &Node| match node.class {
                Class::Motor => piece.finish == Finish::Mechanical,
                Class::Glass | Class::Screen => glass,
                // Seats stand on the floor, not on what is in the way of the wheels.
                _ => true,
            };
            piece
                .points
                .iter()
                .map(|&at| {
                    let spot = lines.nearest(figures.shrink(at));
                    let mut found: Vec<(f32, u32)> = Vec::new();
                    for reach in 1..8 {
                        found.clear();
                        for x in -reach..=reach {
                            for y in -reach..=reach {
                                for z in -reach..=reach {
                                    let way = ivec3(x, y, z);
                                    if let Some(&k) = index.get(&(piece.owner, spot + way))
                                        && ok(&nodes[k as usize])
                                    {
                                        found.push((nodes[k as usize].at.distance(at), k));
                                    }
                                }
                            }
                        }
                        if found.len() >= 4 {
                            break;
                        }
                    }
                    found.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let nearest = found.first().expect("every panel has nodes").0;
                    let mut bond = Bond {
                        nodes: [found[0].1 as u16; 4],
                        shares: [0.0; 4],
                    };
                    for (k, &(far, node)) in found.iter().take(4).enumerate() {
                        bond.nodes[k] = node as u16;
                        bond.shares[k] = (1.0 - (far - nearest) / (0.2 * figures.coarse)).max(0.0)
                            / (far * far + 0.0025);
                    }
                    let whole: f32 = bond.shares.iter().sum();
                    bond.shares = bond.shares.map(|share| share / whole);
                    bond
                })
                .collect()
        })
        .collect()
}

/// Gives nodes the size of the shell around them, so that what touches is what one sees.
fn girth(make: Make, soft: &mut Soft, nodes: &[Node], bonds: &[Vec<Bond>]) {
    let most = 0.075 * make.figures().coarse;
    let middle = vec3(0.0, 0.8, 0.0);
    let mut out = vec![0.03_f32; nodes.len()];
    let panels = shell(make).iter().filter(|piece| !piece.rolls());
    let panels = panels.zip(bonds);
    for (piece, bonds) in panels.filter(|(piece, _)| piece.finish != Finish::Radiator) {
        for (&at, bond) in piece.points.iter().zip(bonds) {
            let k = usize::from(bond.nodes[0]);
            let from = at - nodes[k].at;
            let way = ((nodes[k].at - middle) * vec3(1.0, 1.2, 0.5)).normalize_or(Vec3::Y);
            out[k] = out[k].max(from.dot(way).min(most));
        }
    }
    for (k, node) in nodes.iter().enumerate() {
        soft.radius[k] = match node.class {
            Class::Motor => 0.08,
            Class::Rail | Class::Bumper if node.like.y > 0.3 => 0.05,
            Class::Upright | Class::Pivot => 0.0,
            // Low enough to scrape, and high enough to drive.
            _ if node.like.y < 0.3 => 0.03,
            _ => out[k],
        };
    }
}

pub fn lattice(make: Make) -> &'static Lattice {
    static ALL: [OnceLock<Lattice>; 3] = [const { OnceLock::new() }; 3];
    ALL[make as usize].get_or_init(|| build(make))
}
