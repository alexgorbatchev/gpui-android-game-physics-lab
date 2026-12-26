//! What there is to run into, level by level. The road goes along z, and the car begins at its
//! start, facing the far end.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::{Quat, Vec3, vec3};

use crate::scene::{Body, Recipe, Shape, UNSEEN};

pub const NAMES: [&str; 8] = [
    "Wall",
    "Pole",
    "Head-on",
    "Broadside",
    "Big jump",
    "Off the deck",
    "Crusher",
    "Junkyard",
];

/// How far the ground reaches from the middle of the road, and along it.
pub const SIDE: f32 = 34.0;
pub const BACK: f32 = -26.0;
pub const FAR: f32 = 150.0;
/// The deck that one drives off: how high it is and where it ends.
const DECK: (f32, f32) = (8.0, 42.0);
/// What the press does: how high its plate hangs, and how low it goes.
pub const HIGH: f32 = 2.6;
pub const LOW: f32 = 0.4;

/// What a body looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Ground,
    Concrete,
    /// A crash wall, with a target on the side that faces the start.
    Target,
    Pole,
    Ramp,
    Deck,
    Container,
    Barrel,
    Tire,
    Crate,
    /// The part of the press that moves, its bed, and what guides it.
    Plate,
    Post,
    Crown,
    /// A wheel that came off a car.
    Wheel,
}

pub struct Plan {
    pub recipe: Recipe,
    pub props: Vec<Prop>,
    /// Where cars stand, and how they are turned. The first is the player's.
    pub cars: Vec<(Vec3, Quat)>,
    /// The plate of the press.
    pub plate: Option<usize>,
}

impl Plan {
    fn add(&mut self, prop: Prop, shape: Shape, at: Vec3, turn: Quat) -> usize {
        let density = match prop {
            Prop::Barrel => 90.0,
            Prop::Tire => 110.0,
            Prop::Crate => 120.0,
            _ => 1000.0,
        };
        let loose = matches!(prop, Prop::Barrel | Prop::Tire | Prop::Crate);
        let mut body = Body::new(shape, at);
        body.turn = turn;
        body.density = density;
        body.fixed = !loose && prop != Prop::Plate;
        body.guided = prop == Prop::Plate;
        body.bounce = Some(0.05);
        body.drag = 0.1;
        if prop == Prop::Ground {
            body.color = UNSEEN;
        }
        self.recipe.bodies.push(body);
        self.props.push(prop);
        self.recipe.bodies.len() - 1
    }

    /// Stands on the ground.
    fn block(&mut self, prop: Prop, x: f32, z: f32, half: Vec3, yaw: f32) -> usize {
        self.add(
            prop,
            Shape::Cuboid(half),
            vec3(x, half.y, z),
            Quat::from_rotation_y(yaw),
        )
    }

    fn pole(&mut self, x: f32, z: f32) {
        let upright = Quat::from_rotation_z(FRAC_PI_2);
        let shape = Shape::Wheel(2.6, 0.16);
        self.add(Prop::Pole, shape, vec3(x, 2.6, z), upright);
    }

    /// A ramp that curves up, for a car would knock its nose on a straight one.
    fn rise(&mut self, x: f32, z: f32, wide: f32) {
        const LONG: f32 = 2.6;
        let mut low = 0.0;
        for k in 0..13 {
            let high = LONG * ((k as f32 + 0.7) * 0.016).tan();
            self.ramp(x, z + k as f32 * LONG, (LONG, low, high), wide);
            low += high;
        }
    }

    /// Goes up by `high` over `long` meters, beginning at `z` and `low` above the ground.
    fn ramp(&mut self, x: f32, z: f32, (long, low, high): (f32, f32, f32), wide: f32) {
        let slope = (high / long).atan();
        let half = vec3(wide, 0.4, long.hypot(high) / 2.0);
        let turn = Quat::from_rotation_x(-slope);
        let top = vec3(x, low + high / 2.0, z + long / 2.0);
        let at = top - turn * Vec3::Y * half.y;
        self.add(Prop::Ramp, Shape::Cuboid(half), at, turn);
    }

    fn barrel(&mut self, x: f32, y: f32, z: f32) {
        let upright = Quat::from_rotation_z(FRAC_PI_2);
        let shape = Shape::Wheel(0.44, 0.29);
        self.add(Prop::Barrel, shape, vec3(x, y + 0.44, z), upright);
    }

    fn tires(&mut self, x: f32, z: f32, count: usize) {
        for k in 0..count {
            let flat = Quat::from_rotation_z(FRAC_PI_2);
            let at = vec3(x, 0.11 + k as f32 * 0.221, z);
            self.add(Prop::Tire, Shape::Wheel(0.11, 0.33), at, flat);
        }
    }

    /// A wall of barrels, six at the bottom.
    fn stack(&mut self, x: f32, z: f32) {
        for row in 0..3 {
            for k in 0..6 - row {
                let off = k as f32 - (5 - row) as f32 / 2.0;
                self.barrel(x + off * 0.62, row as f32 * 0.885, z);
            }
        }
    }

    fn car(&mut self, x: f32, y: f32, z: f32, yaw: f32) {
        self.cars.push((vec3(x, y, z), Quat::from_rotation_y(yaw)));
    }
}

pub fn plan(level: usize) -> Plan {
    let mut plan = Plan {
        recipe: Recipe::default(),
        props: Vec::new(),
        cars: Vec::new(),
        plate: None,
    };
    let middle = (BACK + FAR) / 2.0;
    let ground = Shape::Cuboid(vec3(120.0, 1.0, 200.0));
    plan.add(
        Prop::Ground,
        ground,
        vec3(0.0, -1.0, middle),
        Quat::IDENTITY,
    );
    // Barriers all around, for cars that nothing stopped.
    let (wide, long) = (SIDE - 3.0, (FAR - BACK) / 2.0 - 3.0);
    for side in [-1.0, 1.0] {
        let along = vec3(0.32, 0.5, long);
        plan.block(Prop::Concrete, side * wide, middle, along, 0.0);
        let across = vec3(0.32, 0.5, wide);
        plan.block(Prop::Concrete, 0.0, middle + side * long, across, FRAC_PI_2);
    }
    let deck = level == 5;
    plan.car(0.0, if deck { DECK.0 } else { 0.0 }, 0.0, 0.0);
    match level {
        0 => {
            plan.block(Prop::Target, 0.0, 62.0, vec3(2.6, 1.1, 0.9), 0.0);
        }
        1 => {
            plan.pole(0.0, 60.0);
            plan.pole(-5.0, 78.0);
            plan.pole(5.0, 78.0);
        }
        2 => {
            plan.car(0.0, 0.0, 118.0, PI);
            for side in [-1.0, 1.0] {
                for k in 0..7 {
                    let z = 25.0 + k as f32 * 11.0;
                    plan.block(Prop::Concrete, side * 6.0, z, vec3(0.3, 0.42, 2.0), 0.0);
                }
            }
        }
        3 => {
            plan.car(0.0, 0.0, 60.0, -FRAC_PI_2);
            plan.tires(-6.0, 80.0, 4);
            plan.tires(6.0, 80.0, 4);
        }
        4 => {
            plan.rise(0.0, 28.0, 2.4);
            plan.car(0.0, 0.0, 111.0, FRAC_PI_2);
            plan.car(0.3, 0.0, 114.6, -FRAC_PI_2);
            plan.stack(0.0, 124.0);
        }
        5 => {
            let (high, end) = DECK;
            let half = vec3(5.0, high / 2.0, (end + 14.0) / 2.0);
            plan.block(Prop::Deck, 0.0, end - half.z, half, 0.0);
            plan.car(0.4, 0.0, end + 17.0, 0.35);
            plan.car(-0.5, 0.0, end + 33.0, FRAC_PI_2);
            plan.stack(0.0, end + 42.0);
        }
        6 => {
            // It hangs over the car from the start.
            let half = vec3(1.7, 0.35, 2.9);
            let at = vec3(0.0, HIGH + half.y, 0.25);
            let plate = plan.add(Prop::Plate, Shape::Cuboid(half), at, Quat::IDENTITY);
            plan.plate = Some(plate);
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let at = vec3(x * 2.0, 2.5, 0.25 + z * 2.4);
                let half = vec3(0.16, 2.5, 0.16);
                plan.add(Prop::Post, Shape::Cuboid(half), at, Quat::IDENTITY);
            }
            // The plate's rods go up through a beam on top of the posts.
            let half = vec3(2.16, 0.24, 2.56);
            let at = vec3(0.0, 5.0 + half.y, 0.25);
            plan.add(Prop::Crown, Shape::Cuboid(half), at, Quat::IDENTITY);
        }
        _ => {
            plan.rise(-9.0, 20.0, 2.2);
            plan.car(-9.0, 0.0, 70.0, 1.2);
            plan.block(Prop::Target, 10.0, 48.0, vec3(2.6, 1.1, 0.9), 0.0);
            plan.block(Prop::Container, 16.0, 26.0, vec3(1.22, 1.3, 6.1), 0.12);
            plan.block(
                Prop::Container,
                -19.0,
                66.0,
                vec3(1.22, 1.3, 6.1),
                FRAC_PI_2,
            );
            plan.car(1.0, 0.0, 74.0, 2.3);
            plan.pole(3.5, 36.0);
            plan.pole(-3.0, 92.0);
            plan.stack(4.0, 60.0);
            for (x, z) in [(-4.0, 24.0), (-3.2, 24.4), (7.0, 70.0), (-14.0, 80.0)] {
                plan.tires(x, z, 5);
            }
            for k in 0..9 {
                let at = vec3(
                    12.0 + (k % 3) as f32 * 1.05,
                    0.5,
                    78.0 + (k / 3) as f32 * 1.05,
                );
                let shape = Shape::Cuboid(Vec3::splat(0.5));
                plan.add(Prop::Crate, shape, at, Quat::IDENTITY);
            }
        }
    }
    plan
}
