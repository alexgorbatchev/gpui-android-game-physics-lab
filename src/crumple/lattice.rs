//! The structure of a car: nodes on a grid wherever its shell is, stronger parts within, and
//! beams between neighbors. Worked out once from the shell, and shared by all cars.

use std::{collections::HashMap, sync::OnceLock};

use bevy::math::{IVec3, Vec3, ivec3, vec3};

use super::{
    shell::{Finish, Owner, shell},
    soft::{Beam, Matter, Soft},
};

/// How far apart nodes are, and where the first one is.
const STEP: Vec3 = Vec3::new(0.16, 0.145, 0.16);
const FROM: Vec3 = Vec3::new(-1.12, 0.13, -1.92);
const COUNT: IVec3 = IVec3::new(15, 8, 28);
/// A node belongs to the shell that is no further away than this.
const CLOSE: f32 = 0.09;

/// Where wheels are, front left, front right, rear left and rear right, and how large.
pub const HUBS: [Vec3; 4] = [
    Vec3::new(0.976, 0.384, 1.486),
    Vec3::new(-0.976, 0.384, 1.486),
    Vec3::new(0.982, 0.384, -1.314),
    Vec3::new(-0.982, 0.384, -1.314),
];
pub const TIRE: f32 = 0.38;
/// Half the width of a tire.
pub const TREAD: f32 = 0.14;

/// How strong all but the motor is, to fold as far as cars do in crash tests: about 0.5 m at
/// 56 km/h into a wall, with the cabin whole and 40 g on its seats.
const YIELD: f32 = 0.25;
/// In kilograms.
const WHOLE: f32 = 1480.0;
const MOTOR: f32 = 230.0;
/// At each end of an upright, with half of the wheel.
const UPRIGHT: f32 = 19.0;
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
    /// The pillars and the edges of the roof.
    Pillar,
    /// The ends of the uprights that carry the wheels, and what they hang on.
    Upright,
    Pivot,
}

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub at: Vec3,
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
    /// Nodes of the cabin, by which one tells where the car is and faces.
    pub cabin: Vec<u32>,
    pub motor: Vec<u32>,
    /// How much of the cabin's mass each of them is, and where its middle is.
    pub shares: Vec<f32>,
    pub middle: Vec3,
    pub mass: f32,
}

const SHEET: Matter = Matter {
    stiff: 3.0e6,
    squeeze: 8_000.0,
    stretch: 24_000.0,
    snap: 0.45,
    damp: 0.48,
    brittle: false,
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
    squeeze: RAIL.squeeze * 0.5,
    stretch: RAIL.stretch * 0.5,
    ..RAIL
};
const MOTOR_BLOCK: Matter = Matter {
    stiff: 3.0e7,
    squeeze: 6.0e5,
    stretch: 6.0e5,
    snap: 9.0,
    damp: 0.6,
    brittle: false,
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
};
/// Clips and bolts of panels, and the hinges and locks of doors.
const CLIP: Matter = Matter {
    stiff: 2.0e6,
    squeeze: 7_000.0,
    stretch: 7_500.0,
    snap: 0.25,
    ..SHEET
};
const HINGE: Matter = Matter {
    stiff: 5.0e6,
    squeeze: 16_000.0,
    stretch: 21_000.0,
    snap: 0.4,
    ..SHEET
};
const ARM: Matter = Matter {
    stiff: 1.6e7,
    squeeze: 62_000.0,
    stretch: 80_000.0,
    snap: 0.22,
    damp: 0.6,
    brittle: false,
};

fn place(spot: IVec3) -> Vec3 {
    FROM + spot.as_vec3() * STEP
}

/// The strength of the cabin, and how much stiffer it is, next to what folds up around it.
const CABIN: f32 = 8.0;
const STURDY: f32 = 4.0;

/// How much stronger the cabin is than what folds up in front of it and behind it.
fn zone(z: f32) -> f32 {
    let front = ((1.35 - z) / 0.25).clamp(0.0, 1.0);
    let rear = ((z + 1.15) / 0.3).clamp(0.0, 1.0);
    1.0 + (CABIN - 1.0) * front.min(rear)
}

/// The nearest that a panel of each finish comes to every spot on the grid.
fn survey() -> HashMap<(Owner, IVec3), [f32; Finish::ALL.len()]> {
    let mut near = HashMap::new();
    let mut mark = |owner: Owner, finish: Finish, at: Vec3| {
        let from = ((at - FROM) / STEP).floor().as_ivec3();
        for k in 0..8 {
            let spot = from + ivec3(k & 1, k >> 1 & 1, k >> 2);
            if spot.cmplt(IVec3::ZERO).any() || spot.cmpge(COUNT).any() {
                continue;
            }
            let far = place(spot).distance(at);
            if far < CLOSE {
                let all = near
                    .entry((owner, spot))
                    .or_insert([f32::MAX; Finish::ALL.len()]);
                let best = &mut all[finish as usize];
                *best = best.min(far);
            }
        }
    };
    for piece in shell() {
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

/// What stands within the shell, at a spot on the grid.
fn within(at: Vec3) -> Option<Class> {
    let x = at.x.abs();
    let on = |value: f32, line: f32| (value - line).abs() < 0.03;
    // The motor, low between the front wheels, and the radiator support ahead of it.
    if x < 0.34 && (0.25..0.6).contains(&at.y) && (1.4..1.8).contains(&at.z) {
        return Some(Class::Motor);
    }
    // Two rails run forward and two back, with a bumper across each end.
    if on(at.z, 2.24) && x < 0.7 && (0.25..0.6).contains(&at.y) {
        return Some(Class::Bumper);
    }
    if on(at.z, -1.76) && x < 0.7 && (0.25..0.45).contains(&at.y) {
        return Some(Class::Bumper);
    }
    // Those in front lie as high as the middle of the car, or the nose would dive.
    let front = (1.1..2.2).contains(&at.z) && (0.25..0.6).contains(&at.y)
        || (1.1..1.4).contains(&at.z) && (0.25..0.45).contains(&at.y);
    let rear = (-1.7..-0.9).contains(&at.z) && (0.25..0.45).contains(&at.y);
    if (on(x, 0.48) || on(x, 0.64)) && (front || rear) {
        return Some(Class::Rail);
    }
    // The sills under the doors and the tunnel between the seats, deep enough not to buckle.
    let sill = on(x, 0.8) && at.y < 0.6 || x < 0.1 && at.y < 0.3;
    if sill && (-1.0..1.15).contains(&at.z) {
        return Some(Class::Rail);
    }
    // Beams in the doors, high enough to keep the floor from bowing.
    if on(x, 0.8) && on(at.y, 0.71) && (-1.0..1.15).contains(&at.z) {
        return Some(Class::Rail);
    }
    // Lighter rails above the wheels, which keep the nose from diving under the car.
    if on(x, 0.64) && (0.65..0.75).contains(&at.y) && (1.1..2.1).contains(&at.z) {
        return Some(Class::Rail);
    }
    // What carries the roof: a hoop behind the seats, and the pillars beside the windshield.
    let side = on(x, 0.8) || on(x, 0.64);
    let hoop = on(at.y, 1.0) && (-0.85..-0.45).contains(&at.z)
        || on(at.y, 0.855) && (-1.0..-0.75).contains(&at.z);
    let post = on(at.y, 1.0) && (0.3..0.7).contains(&at.z)
        || on(at.y, 0.855) && (0.6..1.15).contains(&at.z);
    if side && hoop || on(x, 0.8) && post {
        return Some(Class::Pillar);
    }
    // Towers over the wheels that the springs stand on.
    let towers = (1.25..1.8).contains(&at.z) || (-1.65..-1.05).contains(&at.z);
    if (0.45..0.68).contains(&x) && (0.4..0.75).contains(&at.y) && towers {
        return Some(Class::Rail);
    }
    // Walls ahead of the dashboard and behind the seats.
    if (on(at.z, 1.12) || on(at.z, -0.96)) && x < 0.98 && at.y < 0.75 {
        return Some(Class::Wall);
    }
    None
}

fn matter(a: Class, b: Class) -> (Matter, Kind) {
    use Class::{Bumper, Floor, Glass, Motor, Pillar, Rail, Wall};
    let any = |class| a == class || b == class;
    if any(Glass) {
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

fn build() -> Lattice {
    let near = survey();
    let mut nodes: Vec<Node> = Vec::new();
    let mut index: HashMap<(Owner, IVec3), u32> = HashMap::new();
    for owner in [
        Owner::Frame,
        Owner::Nose,
        Owner::Tail,
        Owner::DoorLeft,
        Owner::DoorRight,
    ] {
        for k in 0..COUNT.element_product() {
            let spot = ivec3(k % COUNT.x, k / COUNT.x % COUNT.y, k / (COUNT.x * COUNT.y));
            let at = place(spot);
            let inner = within(at).filter(|_| owner == Owner::Frame);
            let class = match (inner, near.get(&(owner, spot))) {
                (Some(class), _) => class,
                (None, None) => continue,
                (None, Some(far)) => {
                    let glass = far[Finish::Windshield as usize].min(far[Finish::Glass as usize]);
                    let sheet = far[Finish::Paint as usize]
                        .min(far[Finish::Trim as usize])
                        .min(far[Finish::Mechanical as usize]);
                    if owner == Owner::Frame && spot.y == 0 && at.z > 1.3 {
                        // A thin tray under the motor. The rails above it bear the load.
                        Class::Sheet
                    } else if owner == Owner::Frame && spot.y == 0 {
                        let rail = (0.3..0.7).contains(&at.x.abs()) || at.x.abs() > 0.9;
                        if rail { Class::Rail } else { Class::Floor }
                    } else if glass < sheet && glass < f32::MAX {
                        Class::Glass
                    } else if owner == Owner::Frame && at.y > 0.68 && at.z.abs() < 1.2 {
                        Class::Pillar
                    } else {
                        Class::Sheet
                    }
                }
            };
            index.insert((owner, spot), nodes.len() as u32);
            nodes.push(Node {
                at,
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
            owner: Owner::Frame,
            class,
            spot: None,
        });
        nodes.len() as u32 - 1
    };
    let corners = HUBS.map(|hub| {
        let side = hub.x.signum();
        let at = |x: f32, y: f32, z: f32| vec3(side * x, y, hub.z + z);
        let upper = extra(at(0.82, 0.58, 0.0), Class::Upright);
        let lower = extra(at(0.82, 0.24, 0.0), Class::Upright);
        let top = extra(at(0.6, 0.72, 0.0), Class::Pivot);
        let pivots = [
            extra(at(0.5, 0.55, 0.17), Class::Pivot),
            extra(at(0.5, 0.55, -0.17), Class::Pivot),
            extra(at(0.42, 0.24, 0.2), Class::Pivot),
            extra(at(0.42, 0.24, -0.2), Class::Pivot),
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
        (Owner::Frame, Class::Rail) if node.at.y < 0.2 => 3.6,
        (Owner::Frame, Class::Rail) => 1.7,
        (Owner::Frame, Class::Glass) => 0.7,
        (Owner::Frame, Class::Pillar) => 0.8,
        (Owner::Frame, _) => 1.3,
        (Owner::Nose | Owner::Tail, _) => 0.42,
        (_, Class::Glass) => 0.55,
        _ => 0.75,
    };
    let motors = nodes.iter().filter(|n| n.class == Class::Motor).count();
    let own = |node: &Node| match node.class {
        Class::Motor => Some(MOTOR / motors as f32),
        Class::Upright => Some(UPRIGHT),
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
        let mass = own(node).unwrap_or_else(|| heavy(node) / shares * (WHOLE - fixed));
        soft.node(node.at, mass, 0.04);
    }

    let mut kinds = Vec::new();
    let mut near = vec![Vec::new(); nodes.len()];
    let mut join = |soft: &mut Soft, a: u32, b: u32, matter: Matter, kind: Kind| {
        let mut matter = matter;
        if matches!(kind, Kind::Within | Kind::Bend) && matter.squeeze < 1.0e5 {
            let z = (soft.at(a as usize).z + soft.at(b as usize).z) / 2.0;
            let zone = zone(z) * YIELD;
            // Strength alone would let the floor bow like a spring.
            matter.stiff *= 1.0 + (STURDY - 1.0) * (zone - YIELD) / (CABIN - 1.0) / YIELD;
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
    for a in 0..grid {
        let node = nodes[a];
        if node.owner == Owner::Frame {
            continue;
        }
        let spot = node.spot.expect("the first nodes are on the grid");
        let door = matches!(node.owner, Owner::DoorLeft | Owner::DoorRight);
        if door {
            // Two hinges at the front of a door and a lock at its back.
            let hinge = node.at.z > 0.7;
            let lock = node.at.z < -0.45 && (0.4..0.8).contains(&node.at.y);
            if !hinge && !lock || node.class == Class::Glass {
                continue;
            }
        } else if node.class == Class::Glass {
            continue;
        }
        let mut found: Vec<(f32, u32)> = Vec::new();
        for k in 0..27 {
            let way = ivec3(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
            if let Some(&b) = index.get(&(Owner::Frame, spot + way))
                && way != IVec3::ZERO
                && !matches!(nodes[b as usize].class, Class::Motor | Class::Glass)
            {
                found.push((node.at.distance(nodes[b as usize].at), b));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let matter = if door { HINGE } else { CLIP };
        for &(_, b) in found.iter().take(3) {
            join(&mut soft, a as u32, b, matter, Kind::Mount);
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
    let bonds = bind(&nodes, &index);
    girth(&mut soft, &nodes, &bonds);
    soft.ready();
    let cabin: Vec<u32> = (0..grid as u32)
        .filter(|&k| {
            let node = nodes[k as usize];
            node.owner == Owner::Frame
                && node.class != Class::Glass
                && (-0.9..1.1).contains(&node.at.z)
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
    Lattice {
        mass: (0..nodes.len()).map(|k| 1.0 / soft.light(k)).sum(),
        nodes,
        soft,
        kinds,
        corners,
        near,
        held,
        bonds,
        cabin,
        motor,
        shares,
        middle,
    }
}

/// Ties every corner of the shell to the nodes around it.
fn bind(nodes: &[Node], index: &HashMap<(Owner, IVec3), u32>) -> Vec<Vec<Bond>> {
    let panels = shell().iter().filter(|piece| !piece.rolls());
    panels
        .map(|piece| {
            let glass = matches!(piece.finish, Finish::Glass | Finish::Windshield);
            let ok = |node: &Node| match node.class {
                Class::Motor => piece.finish == Finish::Mechanical,
                Class::Glass => glass,
                // Seats stand on the floor, not on what is in the way of the wheels.
                _ => true,
            };
            piece
                .points
                .iter()
                .map(|&at| {
                    let spot = ((at - FROM) / STEP).round().as_ivec3();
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
                        bond.shares[k] =
                            (1.0 - (far - nearest) / 0.2).max(0.0) / (far * far + 0.0025);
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
fn girth(soft: &mut Soft, nodes: &[Node], bonds: &[Vec<Bond>]) {
    let middle = vec3(0.0, 0.5, 0.2);
    let mut out = vec![0.03_f32; nodes.len()];
    let panels = shell().iter().filter(|piece| !piece.rolls());
    for (piece, bonds) in panels.zip(bonds) {
        for (&at, bond) in piece.points.iter().zip(bonds) {
            let k = usize::from(bond.nodes[0]);
            let from = at - nodes[k].at;
            let way = ((nodes[k].at - middle) * vec3(1.0, 1.2, 0.5)).normalize_or(Vec3::Y);
            out[k] = out[k].max(from.dot(way).min(0.075));
        }
    }
    for (k, node) in nodes.iter().enumerate() {
        soft.radius[k] = match node.class {
            Class::Motor => 0.08,
            Class::Rail | Class::Bumper if node.at.y > 0.2 => 0.05,
            Class::Upright | Class::Pivot => 0.0,
            // Low enough to scrape, and high enough to drive.
            _ if node.at.y < 0.2 => 0.03,
            _ => out[k],
        };
    }
}

pub fn lattice() -> &'static Lattice {
    static LATTICE: OnceLock<Lattice> = OnceLock::new();
    LATTICE.get_or_init(build)
}
