//! What it all looks like: the banks and the river, the truck, and every part of a bridge.

use bevy::math::{Quat, Vec3};

use super::plan::{CELL, Kind, Level, Load, Part, Spot, TOP};
use crate::scene::{
    BRASS, Body, GLASS, GLOW, GRASS, Joint, Layer, PALE, POND, RED, ROCK, RUBBER, RUBBLE, Recipe,
    SAND, STEEL, STONE, Shape, Trim, UNSEEN, WOOD,
};

/// Half as far apart as the two sides of a bridge are.
pub const SIDE: f32 = 1.75;
/// Half as thick as the road.
pub const SLAB: f32 = 0.09;
/// How far the banks and the river go behind the bridge and in front of it. The front is short,
/// or from the side it would hide what the banks hold up.
const DEEP: f32 = 7.0;
const FRONT: f32 = 4.0;
/// Their middle and half of their width, across the bridge.
const ACROSS: [f32; 2] = [(FRONT - DEEP) / 2.0, (FRONT + DEEP) / 2.0];
/// How long the road on each bank is.
const BANK: f32 = 11.0;
/// The middle of a boat's way across, and how far it sails to either side.
const VOYAGE: [f32; 2] = [-1.5, 3.4];
/// The colors of a load, from the least to the most, among those of the palette.
const HEAT: [u8; 5] = [9, 10, 11, 12, 13];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Where a point of the grid is, halfway between the two sides.
pub fn place(level: &Level, at: Spot) -> Vec3 {
    let x = f32::from(at.0) - f32::from(level.span) / 2.0;
    v(x * CELL, f32::from(at.1) * CELL, 0.0)
}

/// The color for a share of what a part bears.
pub fn heat(load: f32) -> u8 {
    HEAT[[0.25, 0.5, 0.7, 0.88].iter().filter(|&&k| load > k).count()]
}

pub fn water(level: &Level) -> f32 {
    f32::from(-level.depth) * CELL - 0.3
}

/// A part around its middle, along x: where each piece is, half its size and its color. Those
/// that show the load come first: four of steel, two of anything else.
pub fn dress(part: &Part) -> Vec<(Vec3, Vec3, u8)> {
    let half = part.length() / 2.0;
    let pair = |size: Vec3, color: u8| [-SIDE, SIDE].map(|z| (Vec3::Z * z, size, color));
    match part.kind {
        Kind::Road => {
            let mut all = pair(v(half, 0.15, 0.1), STEEL).to_vec();
            // Up to the next one, for a gap thinner than a pixel would flicker.
            all.push((Vec3::ZERO, v(half, SLAB, SIDE - 0.1), RUBBER));
            all.push((Vec3::Y * SLAB, v(0.4, 0.012, 0.06), PALE));
            all
        }
        Kind::Wood => pair(v(half, 0.12, 0.12), WOOD).to_vec(),
        Kind::Steel => {
            let mut all = pair(v(half, 0.06, 0.16), STEEL).to_vec();
            all.extend(pair(v(half, 0.15, 0.05), STEEL));
            all
        }
        Kind::Cable => pair(v(half, 0.045, 0.045), PALE).to_vec(),
    }
}

/// How a part turns from lying along x.
pub fn slope(from: Vec3, to: Vec3) -> Quat {
    let along = to - from;
    Quat::from_rotation_z(along.y.atan2(along.x))
}

/// What joins the two sides at a point, or a pin on each if a truck must pass there.
pub fn crossbar(level: &Level, plan: &[Part], at: Spot, color: u8) -> Vec<(Vec3, Vec3, u8)> {
    let x = f32::from(at.0);
    let low = |part: &Part| {
        let [a, b] = part.ends;
        let share = (x - f32::from(a.0)) / f32::from(b.0 - a.0).max(0.1);
        let road = f32::from(a.1) + f32::from(b.1 - a.1) * share;
        (0.0..=1.0).contains(&share) && (0.1..1.9).contains(&(f32::from(at.1) - road))
    };
    let banks = [(0, 0), (level.span, level.rise)];
    let passes = plan.iter().any(|part| part.kind == Kind::Road && low(part))
        || banks
            .iter()
            .any(|&(end, y)| at.0 == end && (1..2).contains(&(at.1 - y)));
    if passes {
        [-SIDE, SIDE]
            .map(|z| (Vec3::Z * z, v(0.17, 0.17, 0.2), color))
            .to_vec()
    } else {
        let road = |part: &Part| part.kind == Kind::Road && part.ends.contains(&at);
        let beam = if plan.iter().any(road) { RUBBER } else { STEEL };
        vec![
            // Below the top of a road that ends here, and dark like it where the road opens.
            (Vec3::Y * -0.04, v(0.08, 0.06, SIDE), beam),
            (Vec3::Z * SIDE, v(0.17, 0.17, 0.2), color),
            (Vec3::NEG_Z * SIDE, v(0.17, 0.17, 0.2), color),
        ]
    }
}

pub fn trims(body: usize, pieces: Vec<(Vec3, Vec3, u8)>) -> impl Iterator<Item = Trim> {
    pieces
        .into_iter()
        .map(move |(at, half, color)| Trim::new(body, at, half, color))
}

fn wall(recipe: &mut Recipe, at: Vec3, half: Vec3, color: u8) {
    recipe.bodies.push(Body {
        color,
        ..Body::wall(Shape::Cuboid(half), at)
    });
}

fn round(body: usize, at: Vec3, half: Vec3, color: u8) -> Trim {
    Trim {
        round: true,
        ..Trim::new(body, at, half, color)
    }
}

/// The banks, the river and what stands in it. Body 0 meets nothing and holds what never
/// moves. Gives the boat, if one sails here.
pub fn scenery(recipe: &mut Recipe, level: &Level) -> Option<usize> {
    recipe.bodies.push(Body {
        color: UNSEEN,
        layer: Layer::Ghost,
        ..Body::wall(Shape::Cuboid(Vec3::splat(0.1)), Vec3::ZERO)
    });
    let river = water(level);
    let bed = river - 3.0;
    let edge = f32::from(level.span) * CELL / 2.0;
    let trims = &mut recipe.trims;
    // Seen from the side it is a slice of a river.
    let middle = (river + bed) / 2.0;
    trims.push(Trim::new(
        0,
        v(0.0, middle, ACROSS[0]),
        v(edge, (river - bed) / 2.0, ACROSS[1] - 0.05),
        POND,
    ));
    for (side, high) in [(-1.0, 0.0), (1.0, f32::from(level.rise) * CELL)] {
        let x = |k: f32| side * (edge + k);
        let top = high + SLAB;
        trims.push(Trim::new(
            0,
            v(x(BANK / 2.0), top, 0.0),
            v(BANK / 2.0, 0.012, SIDE - 0.1),
            RUBBER,
        ));
        for k in 0..5 {
            let at = v(x(1.2 + k as f32 * 2.2), top + 0.012, 0.0);
            trims.push(Trim::new(0, at, v(0.4, 0.012, 0.06), PALE));
        }
        for (z, deep) in [(-1.0, DEEP), (1.0, FRONT)] {
            let wide = (deep - SIDE) / 2.0;
            // It stands out of the cliff on all sides, or the two would flicker.
            let lip = 0.06;
            let turf = v(x(BANK / 2.0), top, z * (SIDE + wide + lip));
            let half = v(BANK / 2.0 + 0.12, 0.2, wide + lip);
            trims.push(Trim::new(0, turf, half, GRASS));
            // Layers of rock that stand out of the cliff.
            for (k, color) in [(0.22, RUBBLE), (0.5, SAND), (0.74, RUBBLE)] {
                let y = top + (river - top) * k;
                let out = 0.13 + 0.08 * (k * 9.0 + side + z).sin();
                let at = v(x(BANK / 2.0), y, z * (SIDE + wide + 0.1));
                trims.push(Trim::new(0, at, v(BANK / 2.0 + out, 0.22, wide), color));
            }
        }
        for (k, z, tall) in [
            (3.4, -4.6, 1.0),
            (6.8, -3.6, 1.35),
            (9.3, -5.2, 0.9),
            (4.6, -6.0, 0.7),
        ] {
            let at = v(x(k + side * 0.4), top + 0.2, z);
            let trunk = v(0.13, 0.55, 0.13) * tall;
            trims.push(Trim::new(0, at + Vec3::Y * trunk.y, trunk, WOOD));
            for (up, wide) in [(1.5, 0.95), (2.3, 0.7)] {
                let crown = at + Vec3::Y * up * tall;
                trims.push(round(0, crown, v(wide, wide * 0.9, wide) * tall, GRASS));
            }
        }
        for (k, z, r) in [(1.1, 3.2, 0.35), (1.7, -3.1, 0.6), (5.0, 3.1, 0.45)] {
            trims.push(round(0, v(x(k), top + 0.2, z), v(r, r * 0.7, r), ROCK));
        }
    }
    for &at in level.anchors {
        let foot = if at.0 == 0 {
            0.0
        } else {
            f32::from(level.rise) * CELL
        };
        let at = place(level, at);
        if at.y > foot {
            // A pylon beside the road.
            let half = (at.y - foot) / 2.0;
            let out = at.x.signum() * 0.22;
            for z in [-SIDE, SIDE] {
                let middle = v(at.x + out, foot + half, z);
                trims.push(Trim::new(0, middle, v(0.2, half + 0.2, 0.2), RED));
            }
            let beam = v(at.x + out, at.y, 0.0);
            trims.push(Trim::new(0, beam, v(0.16, 0.16, SIDE), RED));
        }
    }
    for &pier in level.piers {
        let at = place(level, pier);
        for (down, wide) in [(0.45, 0.62), (river - at.y + 4.0, 0.0)] {
            if wide > 0.0 {
                let cap = v(at.x, at.y - down + 0.1, 0.0);
                trims.push(Trim::new(0, cap, v(wide, 0.18, SIDE + 0.45), STONE));
            }
        }
    }
    for (side, high) in [(-1.0, 0.0), (1.0, f32::from(level.rise) * CELL)] {
        let top = high + SLAB;
        let half = (top - bed + 1.0) / 2.0;
        let at = v(side * (edge + BANK / 2.0), top - half, ACROSS[0]);
        wall(recipe, at, v(BANK / 2.0, half, ACROSS[1]), ROCK);
    }
    wall(
        recipe,
        v(0.0, bed - 0.5, ACROSS[0]),
        v(edge, 0.5, ACROSS[1] - 0.05),
        SAND,
    );
    for &pier in level.piers {
        let at = place(level, pier);
        let top = at.y - 0.5;
        let half = (top - bed) / 2.0;
        wall(
            recipe,
            v(at.x, bed + half, 0.0),
            v(0.42, half, SIDE + 0.2),
            STONE,
        );
    }
    let (from, to, high) = level.lane?;
    let boat = recipe.bodies.len();
    let x = (f32::from(from + to) - f32::from(level.span)) / 2.0 * CELL;
    recipe.bodies.push(Body {
        color: RED,
        ..Body::mover(Shape::Cuboid(v(0.75, 0.4, 1.9)), v(x, river + 0.15, 0.0))
    });
    let mast = (f32::from(high) * CELL - river - 1.4) / 2.0;
    let white = [
        (v(0.0, 0.45, 0.0), v(0.82, 0.07, 2.0)),
        (v(0.0, 0.85, 0.6), v(0.5, 0.4, 0.7)),
        (v(0.0, 0.5 + mast, -0.5), v(0.06, mast, 0.06)),
    ];
    for (at, half) in white {
        recipe.trims.push(Trim::new(boat, at, half, PALE));
    }
    let sail = v(0.035, mast * 0.6, 0.55);
    recipe
        .trims
        .push(Trim::new(boat, v(0.0, 0.8 + mast, 0.15), sail, BRASS));
    recipe.trims.push(Trim::new(
        boat,
        v(0.0, 0.95, 0.6),
        v(0.52, 0.16, 0.5),
        RUBBER,
    ));
    Some(boat)
}

/// Where the boat is `time` seconds after a test began.
pub fn voyage(time: f32) -> f32 {
    VOYAGE[0] + VOYAGE[1] * (time * 0.2).cos()
}

/// The frame around the water that a boat needs, on the near side.
pub fn frame(level: &Level) -> Vec<Trim> {
    let Some((from, to, high)) = level.lane else {
        return Vec::new();
    };
    let (low, y) = (water(level), f32::from(high) * CELL - 0.35);
    let [left, right] = [from, to].map(|x| place(level, (x, 0)).x);
    let up = v(0.05, (y - low) / 2.0, 0.05);
    let middle = (y + low) / 2.0;
    let mut all = vec![
        Trim::new(0, v(left, middle, SIDE), up, RED),
        Trim::new(0, v(right, middle, SIDE), up, RED),
        Trim::new(
            0,
            v((left + right) / 2.0, y, SIDE),
            v((right - left) / 2.0, 0.05, 0.05),
            RED,
        ),
    ];
    let glass = v((right - left) / 2.0, up.y, 0.02);
    all.push(Trim::new(
        0,
        v((left + right) / 2.0, middle, SIDE),
        glass,
        GLASS,
    ));
    all
}

/// Where a plan may have joints, and those it has: for every open point, in a fixed order.
pub fn grid(level: &Level, joined: impl Fn(Spot) -> bool, shown: bool) -> Vec<Trim> {
    let dot = |at: Spot| {
        let (half, color) = match (level.holds(at), joined(at)) {
            (true, _) => (0.22, BRASS),
            (_, true) => (0.17, PALE),
            _ => (0.055, STONE),
        };
        // What a bank holds stands out of it, to be seen.
        let out = match at.0 {
            0 => 0.12,
            x if x == level.span => -0.12,
            _ => 0.0,
        };
        let at = place(level, at) + v(out, 0.0, SIDE + 0.25);
        Trim::new(0, at, Vec3::splat(half), color)
    };
    let spots = level.spots().filter(|_| shown);
    spots.filter(|at| at.1 <= TOP).map(dot).collect()
}

/// What an engine needs to know to drive a truck.
#[derive(Clone, Debug)]
pub struct Truck {
    pub chassis: usize,
    /// Each hinge, and which side of the truck it is on.
    pub wheels: [(usize, f32); 4],
    pub radius: f32,
    /// In m/s.
    pub speed: f32,
    /// At each wheel, in newton meters.
    pub torque: f32,
}

struct Size {
    /// Half of the frame.
    half: Vec3,
    /// How far each axle is from the middle.
    base: f32,
    track: f32,
    radius: f32,
    mass: f32,
    speed: f32,
}

impl Load {
    fn size(self) -> Size {
        match self {
            Self::Pickup => Size {
                half: v(1.85, 0.2, 0.78),
                base: 1.2,
                track: 0.82,
                radius: 0.42,
                mass: 1300.0,
                speed: 3.6,
            },
            Self::Lorry => Size {
                half: v(2.5, 0.22, 0.85),
                base: 1.6,
                track: 0.92,
                radius: 0.5,
                mass: 3900.0,
                speed: 2.8,
            },
        }
    }

    /// The bodywork, from the middle of the frame. The truck faces along x.
    fn dress(self) -> Vec<(Vec3, Vec3, u8)> {
        let sides = |at: Vec3, half: Vec3, color: u8| {
            [-1.0, 1.0].map(|z| (at.with_z(at.z * z), half, color))
        };
        match self {
            // A pickup in red.
            Self::Pickup => {
                let mut all = vec![
                    (v(0.0, 0.05, 0.0), v(1.85, 0.2, 0.78), 1),
                    (v(1.3, 0.34, 0.0), v(0.52, 0.14, 0.74), 1),
                    (v(0.32, 0.36, 0.0), v(0.55, 0.16, 0.77), 1),
                    (v(0.27, 0.72, 0.0), v(0.46, 0.24, 0.7), RUBBER),
                    (v(0.22, 0.98, 0.0), v(0.44, 0.045, 0.72), 1),
                    (v(-1.78, 0.4, 0.0), v(0.06, 0.18, 0.76), 1),
                    (v(-1.0, 0.24, 0.0), v(0.76, 0.02, 0.68), RUBBER),
                    (v(-1.05, 0.42, 0.1), v(0.5, 0.18, 0.4), WOOD),
                    (v(1.88, -0.05, 0.0), v(0.08, 0.1, 0.8), PALE),
                    (v(-1.88, -0.05, 0.0), v(0.08, 0.1, 0.8), PALE),
                    (v(1.83, 0.2, 0.0), v(0.03, 0.08, 0.4), RUBBER),
                ];
                all.extend(sides(v(-1.03, 0.4, 0.73), v(0.72, 0.18, 0.05), 1));
                all.extend(sides(v(0.72, 0.7, 0.66), v(0.04, 0.24, 0.05), 1));
                all.extend(sides(v(-0.17, 0.7, 0.66), v(0.05, 0.24, 0.05), 1));
                all.extend(sides(v(1.83, 0.22, 0.58), v(0.04, 0.09, 0.13), GLOW));
                all.extend(sides(v(-1.86, 0.24, 0.64), v(0.03, 0.1, 0.09), RED));
                all
            }
            // A lorry in yellow, loaded with rock.
            Self::Lorry => {
                let mut all = vec![
                    (v(0.0, 0.0, 0.0), v(2.5, 0.16, 0.6), RUBBER),
                    (v(1.8, 0.45, 0.0), v(0.7, 0.4, 0.92), 2),
                    (v(1.72, 1.08, 0.0), v(0.58, 0.27, 0.86), RUBBER),
                    (v(1.68, 1.4, 0.0), v(0.62, 0.06, 0.92), 2),
                    (v(-0.75, 0.3, 0.0), v(1.7, 0.08, 0.98), STEEL),
                    (v(-2.4, 0.65, 0.0), v(0.06, 0.3, 0.98), 2),
                    (v(0.92, 0.75, 0.0), v(0.06, 0.4, 0.98), 2),
                    (v(-0.75, 0.62, 0.0), v(1.55, 0.26, 0.84), ROCK),
                    (v(-1.3, 0.95, 0.15), v(0.5, 0.2, 0.45), RUBBLE),
                    (v(-0.2, 1.0, -0.15), v(0.55, 0.24, 0.5), RUBBLE),
                    (v(2.52, 0.0, 0.0), v(0.08, 0.13, 0.95), PALE),
                    (v(2.5, 0.42, 0.0), v(0.03, 0.14, 0.5), RUBBER),
                ];
                all.extend(sides(v(-0.75, 0.65, 0.95), v(1.7, 0.3, 0.05), 2));
                all.extend(sides(v(2.27, 1.08, 0.86), v(0.05, 0.27, 0.05), 2));
                all.extend(sides(v(2.5, 0.35, 0.74), v(0.04, 0.1, 0.13), GLOW));
                all.extend(sides(v(-2.47, 0.35, 0.8), v(0.03, 0.1, 0.12), RED));
                all
            }
        }
    }
}

/// Parks a truck on the left bank. Its frame and its wheels are bodies, and each wheel turns
/// on a hinge.
pub fn truck(recipe: &mut Recipe, level: &Level, fixed: bool) -> Truck {
    let size = level.load.size();
    let edge = -f32::from(level.span) * CELL / 2.0;
    let r = size.radius;
    let axle = v(edge - size.half.x - 1.6, SLAB + r, 0.0);
    let rise = size.half.y + 0.03;
    let chassis = recipe.bodies.len();
    let volume = 8.0 * size.half.element_product();
    let tires = size.mass * 0.05;
    recipe.bodies.push(Body {
        color: UNSEEN,
        fixed,
        ballast: if fixed { 0.0 } else { 0.1 },
        ..Body::new(Shape::Cuboid(size.half), axle + Vec3::Y * rise)
            .density((size.mass - 4.0 * tires) / volume)
    });
    recipe.trims.extend(trims(chassis, level.load.dress()));
    let wide = 0.15;
    let wheels = std::array::from_fn(|k| {
        let x = if k < 2 { size.base } else { -size.base };
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let at = axle + v(x, 0.0, side * size.track);
        let body = recipe.bodies.len();
        recipe.bodies.push(Body {
            color: RUBBER,
            fixed,
            grip: 2.5,
            bounce: Some(0.0),
            // The axle of a wheel lies along x until it is turned.
            turn: Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
            ..Body::new(Shape::Wheel(wide, r), at)
                .density(tires / (std::f32::consts::TAU * r * r * wide))
        });
        for turn in [0.0, 1.0, 2.0] {
            recipe.trims.push(Trim {
                turn: Quat::from_rotation_x(turn * std::f32::consts::FRAC_PI_3),
                ..Trim::new(body, Vec3::ZERO, v(wide + 0.015, r * 0.62, 0.06), PALE)
            });
        }
        recipe.joints.push(Joint {
            a: chassis,
            b: body,
            anchor: at,
            limits: None,
            slide: None,
            axis: Some(Vec3::Z),
            hold: 1.0,
        });
        (recipe.joints.len() - 1, side)
    });
    Truck {
        chassis,
        wheels,
        radius: r,
        speed: size.speed,
        torque: size.mass * r * 2.2,
    }
}
