//! What holds the building up and goes up and down in it, and the city around it.

use bevy::math::{Vec3, vec3};

use super::kit::Skin;
use crate::games::elevators::{
    AISLE, BACK, BEHIND, CAR_HALF, CAR_HIGH, DOOR, FRONT, GATE, PIT, PITCH, Plan, SILL, SLAB,
    STREET, WEIGHT, depth, middle, name,
};

const CONCRETE: u32 = 0xc4c0b8;
const DARKER: u32 = 0x8c8a86;
const SHAFT: u32 = 0x3c3a3a;
const STEEL: u32 = 0xb4bcc4;
const RAIL: u32 = 0x8a929a;
const DARK: u32 = 0x2a2d33;
const LAMP: u32 = 0xfff2d8;
const STONE: u32 = 0xc4baaa;
/// Every car has a color of its own.
const TRIMS: [u32; 6] = [0xe86a30, 0x1f9a8c, 0xe8b028, 0x3a78d0, 0xc0407a, 0x68a048];
const LEAF: u32 = 0x4f8a4a;
const DEEP: u32 = 0x356b3d;
const YELLOW: u32 = 0xf0b830;

/// How high the machine room is.
pub const LOFT: f32 = 2.7;
/// Where a pulley turns, over the roof of the hall, and how large it is.
pub const RADIUS: f32 = 0.42;
/// The smaller one that leads the ropes on to the counterweight.
pub const DEFLECTOR: Vec3 = Vec3::new(0.0, 0.4, BEHIND + SMALL);
const SMALL: f32 = 0.24;

/// Its front is right over the middle of the car.
pub fn sheave_at(places: usize) -> Vec3 {
    Vec3::new(0.0, 1.05, middle(places) - RADIUS)
}

/// Slabs, stairs, rails and the machine room.
pub fn frame(skin: &mut Skin, plan: &Plan, places: usize) {
    let half = plan.half();
    let [left, right] = [plan.end(0), plan.end(1)];
    let [foot, _] = plan.stairs();
    let roof = plan.roof();
    skin.glow = 0.04;
    for floor in 1..plan.floors() {
        let y = plan.level(floor) - SLAB / 2.0;
        let thick = SLAB / 2.0 - 0.002;
        // The wings go all the way back, and the hall leaves room for shafts and stairs.
        let deep = (FRONT - BACK) / 2.0;
        for side in 0..2 {
            let out = Plan::out(side);
            let x = plan.end(side) + out * (half - right) / 2.0;
            let at = vec3(x, y, (FRONT + BACK) / 2.0);
            skin.block(at, vec3((half - right) / 2.0, thick, deep), CONCRETE);
        }
        skin.block(
            vec3(0.0, y, FRONT / 2.0),
            vec3(right, thick, FRONT / 2.0),
            CONCRETE,
        );
        // The edge that the city sees.
        skin.block(
            vec3(0.0, y, FRONT + 0.05),
            vec3(half + 0.1, SLAB / 2.0 + 0.03, 0.05),
            STONE,
        );
    }
    hall(skin, plan);
    // The core behind the shafts and the stairs, and piers between the shafts.
    let (low, high) = (-PIT, roof);
    let tall = (high - low) / 2.0;
    skin.sheet(
        vec3((left + foot) / 2.0, low + tall, BACK),
        Vec3::X * (foot - left) / 2.0,
        Vec3::Y * tall,
        [1, plan.floors()],
        SHAFT,
    );
    skin.block(
        vec3(0.0, low + tall, BACK - 0.1),
        vec3(right, tall, 0.09),
        CONCRETE,
    );
    skin.sheet(
        vec3((foot + right) / 2.0, high / 2.0, BACK + 0.01),
        Vec3::X * (right - foot) / 2.0,
        Vec3::Y * high / 2.0,
        [1, plan.floors()],
        0xd2c8b8,
    );
    for k in 0..=plan.shafts {
        let x = left + k as f32 * PITCH;
        // Rails on both sides of every car, held by brackets.
        for (side, near) in [(-1.0, k > 0), (1.0, k < plan.shafts)] {
            if !near {
                continue;
            }
            let rail = x + side * (PITCH / 2.0 - CAR_HALF - 0.09);
            let z = middle(places);
            skin.block(vec3(rail, low + tall, z), vec3(0.02, tall, 0.045), RAIL);
            let mut y = low + 1.0;
            while y < high {
                skin.block(
                    vec3((rail + x) / 2.0, y, z),
                    vec3((rail - x).abs() / 2.0, 0.04, 0.03),
                    DARKER,
                );
                y += 3.5;
            }
        }
        skin.block(
            vec3(x, low + tall, BACK + 0.5),
            vec3(0.05, tall, 0.5),
            SHAFT,
        );
    }
    // The wall between the stairs and the last shaft.
    skin.block(
        vec3(foot, high / 2.0, -1.45),
        vec3(0.04, high / 2.0, 1.45),
        0xd2c8b8,
    );
    for floor in 0..plan.top() {
        flights(skin, plan, floor);
    }
    pit(skin, plan, places);
    crown(skin, plan, places);
}

fn hall(skin: &mut Skin, plan: &Plan) {
    let [left, right] = [plan.end(0), plan.end(1)];
    let [foot, _] = plan.stairs();
    for floor in 0..plan.floors() {
        let y = plan.level(floor);
        let high = if floor == plan.top() {
            plan.roof() - y
        } else {
            plan.storey(floor) - SLAB
        };
        skin.lamps.clear();
        skin.glow = 0.16;
        let mut x = left + 1.2;
        while x < right {
            skin.lamps.push((vec3(x, y + high - 0.3, 2.0), 0.6));
            x += 2.6;
        }
        let wide = right;
        let long = (right / 1.4).ceil() as usize * 2;
        skin.sheet(
            vec3(0.0, y + 0.012, FRONT / 2.0),
            Vec3::Z * FRONT / 2.0,
            Vec3::X * wide,
            [4, long],
            if floor == 0 { 0xcfc6b8 } else { 0xb8ac9c },
        );
        skin.sheet(
            vec3(0.0, y + high - 0.012, FRONT / 2.0),
            Vec3::X * wide,
            Vec3::Z * FRONT / 2.0,
            [long, 3],
            0xf2f0ea,
        );
        let mut x = left + 1.2;
        while x < right {
            skin.lamp(vec3(x, y + high - 0.05, 2.0), vec3(0.42, 0.018, 0.09), LAMP);
            x += 2.6;
        }
        // A dark strip leads along the shafts.
        skin.block(
            vec3((left + foot) / 2.0, y + 0.014, 0.42),
            vec3((foot - left) / 2.0, 0.01, 0.16),
            0x5a4a3e,
        );
        for k in 0..plan.shafts {
            portal(skin, plan.shaft(k), y, high);
        }
        // The number of the floor, on a sign that hangs at the front.
        let label = if floor == 0 {
            "L".into()
        } else {
            floor.to_string()
        };
        // The roof reaches out farther than the other slabs and would hide it.
        let drop = if floor == plan.top() { 1.25 } else { 0.72 };
        let at = vec3(right - 0.55, y + high - drop, FRONT - 0.1);
        skin.block(at - Vec3::Z * 0.03, vec3(0.42, 0.34, 0.02), 0x2a303a);
        skin.block(
            at + vec3(0.0, (drop + 0.34) / 2.0, -0.03),
            vec3(0.02, (drop - 0.34) / 2.0, 0.01),
            0x2a303a,
        );
        skin.number(&label, at, 0.44, 0xffe2a8, 1.0);
        if floor > 0 {
            // A rail along the drop beside the stairs.
            let from = foot + 1.05;
            for h in [0.5, 0.95] {
                skin.rod(
                    vec3(from, y + h, -0.03),
                    vec3(right, y + h, -0.03),
                    0.02,
                    5,
                    STEEL,
                );
            }
            for k in 0..4 {
                let x = from + (right - from) * k as f32 / 3.0;
                skin.rod(vec3(x, y, -0.03), vec3(x, y + 0.95, -0.03), 0.018, 5, STEEL);
            }
        }
    }
    skin.lamps.clear();
    skin.glow = 0.04;
}

/// The frame of a landing door: steel posts, and what is over the door.
fn portal(skin: &mut Skin, x: f32, y: f32, high: f32) {
    let wide = PITCH / 2.0;
    let pier = (wide - DOOR - 0.08) / 2.0;
    for side in [-1.0, 1.0] {
        // Glass from the frame to the next one, so only its edges are here.
        let at = x + side * (DOOR + 0.08 + pier);
        skin.block(vec3(at, y + 0.05, 0.0), vec3(pier, 0.05, 0.05), STEEL);
        skin.block(
            vec3(x + side * (DOOR + 0.04), y + 1.12, 0.02),
            vec3(0.04, 1.12, 0.08),
            STEEL,
        );
        skin.block(
            vec3(x + side * (wide - 0.03), y + high / 2.0, 0.0),
            vec3(0.03, high / 2.0, 0.05),
            STEEL,
        );
    }
    skin.block(vec3(x, y + 2.3, 0.02), vec3(DOOR + 0.08, 0.06, 0.08), STEEL);
    skin.block(
        vec3(x, y + 0.006, -0.03),
        vec3(DOOR + 0.05, 0.012, 0.09),
        RAIL,
    );
    // The plate with the buttons.
    skin.block(
        vec3(x + DOOR + 0.24, y + 1.12, 0.055),
        vec3(0.07, 0.17, 0.01),
        STEEL,
    );
    // The board that shows where the car is.
    skin.block(vec3(x, y + 2.52, 0.055), vec3(0.3, 0.12, 0.015), DARK);
}

fn flights(skin: &mut Skin, plan: &Plan, floor: usize) {
    let y = plan.level(floor);
    let way = plan.climb(floor);
    let [_, right] = plan.stairs();
    for (from, to) in [(way[0], way[1]), (way[2], way[3])] {
        let steps = 9;
        let by = (to - from) / steps as f32;
        for k in 0..steps {
            let at = from + by * (k as f32 + 0.5) + Vec3::Y * (y + by.y / 2.0);
            let half = vec3(by.x.abs() / 2.0 + 0.02, by.y / 2.0, 0.52);
            skin.block(at - Vec3::Y * by.y / 2.0, half, 0xc9bfb0);
        }
        // A handrail on the open side.
        let edge = Vec3::Y * (y + 0.95) + Vec3::Z * if from.z > -1.0 { 0.5 } else { -0.45 };
        skin.rod(from + edge, to + edge, 0.022, 5, STEEL);
        for k in 0..4 {
            let at = from.lerp(to, k as f32 / 3.0) + edge;
            skin.rod(at - Vec3::Y * 0.95, at, 0.014, 4, STEEL);
        }
    }
    let mid = y + way[1].y;
    let wide = (right - way[1].x) / 2.0 + 0.1;
    skin.block(
        vec3(right - wide, mid - 0.07, -1.38),
        vec3(wide, 0.07, 1.36),
        CONCRETE,
    );
    // And one on the next floor, where the stairs end and begin.
    skin.block(
        vec3(way[0].x - 0.05, y + way[3].y - 0.08, -1.38),
        vec3(0.5, 0.075, 1.38),
        CONCRETE,
    );
}

fn pit(skin: &mut Skin, plan: &Plan, places: usize) {
    let left = plan.end(0);
    let foot = plan.stairs()[0];
    let half = plan.half();
    // Cut open like the building, so that the pit shows.
    skin.block(
        vec3((left + foot) / 2.0, -PIT - 0.15, BACK / 2.0),
        vec3((foot - left) / 2.0, 0.15, -BACK / 2.0),
        DARKER,
    );
    for (from, to) in [(-half - 0.1, left), (foot, half + 0.1)] {
        skin.block(
            vec3((from + to) / 2.0, -PIT / 2.0 - 0.17, (FRONT + BACK) / 2.0),
            vec3(
                (to - from) / 2.0,
                PIT / 2.0 + 0.13,
                (FRONT - BACK) / 2.0 - 0.02,
            ),
            0x6e665e,
        );
    }
    skin.block(
        vec3((left + foot) / 2.0, -0.21, FRONT / 2.0),
        vec3((foot - left) / 2.0, 0.2, FRONT / 2.0),
        CONCRETE,
    );
    for k in 0..plan.shafts {
        let x = plan.shaft(k);
        // The cylinder that a buffer sinks into.
        let at = vec3(x, -PIT, middle(places));
        skin.rod(at, at + Vec3::Y * 0.42, 0.24, 10, YELLOW);
        skin.block(at + Vec3::Y * 0.03, vec3(0.42, 0.03, 0.42), DARK);
        skin.lamp(vec3(x, -1.1, BACK + 0.1), vec3(0.14, 0.05, 0.03), LAMP);
    }
}

/// The roof and what stands on it.
fn crown(skin: &mut Skin, plan: &Plan, places: usize) {
    let half = plan.half();
    let [left, right] = [plan.end(0), plan.end(1)];
    let roof = plan.roof();
    let deep = (FRONT - BACK) / 2.0;
    let level = plan.level(plan.top()) + 3.5;
    for side in 0..2 {
        let out = Plan::out(side);
        let x = plan.end(side) + out * (half - right) / 2.0;
        let wide = (half - right) / 2.0;
        if plan.open(side) {
            // A parapet of glass is drawn with the glass, and this holds it.
            let y = plan.level(plan.top());
            skin.block(
                vec3(x, y + 0.08, BACK + 0.05),
                vec3(wide, 0.08, 0.06),
                STONE,
            );
            skin.block(
                vec3(out * half, y + 0.08, deep + BACK),
                vec3(0.06, 0.08, deep),
                STONE,
            );
            continue;
        }
        skin.block(
            vec3(x, level - SLAB / 2.0, (FRONT + BACK) / 2.0),
            vec3(wide + 0.1, SLAB / 2.0, deep + 0.1),
            CONCRETE,
        );
        for (at, size) in [
            (vec3(x, level + 0.25, FRONT), vec3(wide + 0.1, 0.25, 0.08)),
            (vec3(x, level + 0.25, BACK), vec3(wide + 0.1, 0.25, 0.08)),
            (
                vec3(out * half, level + 0.25, (FRONT + BACK) / 2.0),
                vec3(0.08, 0.25, deep),
            ),
        ] {
            skin.block(at, size, STONE);
        }
        // What cools the building.
        for k in 0..2 {
            let at = vec3(x + (k as f32 * 2.6 - 1.4) * out, level + 0.55, -0.6);
            skin.block(at, vec3(0.9, 0.5, 0.7), 0xd0d4d8);
            skin.rod(at + Vec3::Y * 0.5, at + Vec3::Y * 0.6, 0.45, 12, DARK);
        }
    }
    // The hall is higher, and carries the machines.
    let foot = plan.stairs()[0];
    let thick = 0.11;
    skin.block(
        vec3(0.0, roof - thick, FRONT / 2.0),
        vec3(right + 0.1, thick, FRONT / 2.0 + 0.1),
        CONCRETE,
    );
    skin.block(
        vec3((foot + right) / 2.0, roof - thick, BACK / 2.0),
        vec3((right - foot) / 2.0 + 0.1, thick, -BACK / 2.0 + 0.1),
        CONCRETE,
    );
    // Beams that the machines stand on, with the ropes between them.
    for k in 0..plan.shafts {
        let x = plan.shaft(k);
        for z in [-0.12, -1.95, -2.85] {
            skin.block(
                vec3(x, roof - 0.12, z),
                vec3(PITCH / 2.0, 0.12, 0.1),
                DARKER,
            );
        }
        machine(skin, vec3(x, roof, 0.0), sheave_at(places));
    }
    let wide = (foot - left) / 2.0;
    let middle = (foot + left) / 2.0;
    skin.lamps.clear();
    skin.glow = 0.2;
    for k in 0..plan.shafts {
        skin.lamps
            .push((vec3(plan.shaft(k), roof + LOFT - 0.4, -0.5), 0.7));
    }
    skin.sheet(
        vec3(middle, roof + LOFT / 2.0, BACK + 0.02),
        Vec3::X * wide,
        Vec3::Y * LOFT / 2.0,
        [plan.shafts * 2, 3],
        0xc8ccd0,
    );
    skin.block(
        vec3(middle, roof + LOFT / 2.0, BACK - 0.08),
        vec3(wide + 0.1, LOFT / 2.0, 0.08),
        CONCRETE,
    );
    skin.block(
        vec3(middle, roof + LOFT + 0.1, -0.7),
        vec3(wide + 0.2, 0.1, 2.35),
        CONCRETE,
    );
    skin.sheet(
        vec3(middle, roof + LOFT - 0.01, -0.7),
        Vec3::X * wide,
        Vec3::Z * 2.2,
        [plan.shafts * 2, 3],
        0xe4e6e8,
    );
    for x in [left, foot] {
        skin.block(
            vec3(x, roof + LOFT / 2.0, -0.7),
            vec3(0.07, LOFT / 2.0, 2.2),
            0xc8ccd0,
        );
    }
    for k in 0..plan.shafts {
        let x = plan.shaft(k);
        skin.lamp(
            vec3(x, roof + LOFT - 0.06, -0.5),
            vec3(0.6, 0.02, 0.07),
            LAMP,
        );
        // Each has a cabinet with its control.
        let at = vec3(x + 0.95, roof + 0.95, BACK + 0.3);
        skin.block(at, vec3(0.22, 0.95, 0.2), 0x7a8a96);
        skin.lamp(
            at + vec3(-0.08, 0.5, 0.21),
            vec3(0.03, 0.03, 0.005),
            0x5ae07a,
        );
        skin.lamp(
            at + vec3(0.06, 0.5, 0.21),
            vec3(0.03, 0.03, 0.005),
            0xffb040,
        );
    }
    skin.lamps.clear();
    skin.glow = 0.04;
    // The roof of the stairs, with a mast.
    let mast = vec3(right - 0.9, roof, -1.2);
    skin.rod(mast, mast + Vec3::Y * 5.0, 0.05, 6, STEEL);
    skin.lamp(mast + Vec3::Y * 5.05, Vec3::splat(0.07), 0xff4030);
}

/// What drives one car. The pulley turns, so it is not here.
fn machine(skin: &mut Skin, at: Vec3, sheave: Vec3) {
    let axle = at + sheave;
    skin.block(
        at + vec3(0.0, 0.1, sheave.z),
        vec3(0.75, 0.09, 0.5),
        0x4a525a,
    );
    for x in [-0.24, 0.24] {
        skin.block(
            axle + vec3(x, -0.45, 0.0),
            vec3(0.045, 0.52, 0.16),
            0x4a525a,
        );
    }
    let motor = axle + Vec3::X * 0.28;
    skin.rod(motor, motor + Vec3::X * 0.62, 0.3, 14, 0x2f7fa8);
    skin.rod(motor + Vec3::X * 0.62, motor + Vec3::X * 0.7, 0.2, 10, DARK);
    for k in 0..5 {
        let x = 0.08 + k as f32 * 0.11;
        skin.rod(
            motor + Vec3::X * x,
            motor + Vec3::X * (x + 0.03),
            0.325,
            14,
            0x276a8e,
        );
    }
    skin.block(
        motor + vec3(0.32, -0.55, 0.0),
        vec3(0.3, 0.34, 0.2),
        0x4a525a,
    );
    // The ropes go on from one wheel to the other.
    let small = at + DEFLECTOR;
    for k in 0..4 {
        let x = Vec3::X * (k as f32 - 1.5) * 0.06;
        skin.rod(
            axle + x + vec3(0.0, 0.8, -0.6) * RADIUS,
            small + x + vec3(0.0, 0.8, 0.6) * SMALL,
            0.013,
            5,
            0x3a3e44,
        );
    }
    // The brake.
    let brake = axle - Vec3::X * 0.34;
    skin.rod(brake - Vec3::X * 0.1, brake, 0.3, 14, 0xc84a3a);
}

/// The grooved wheel of a machine, whose axle lies along x.
pub fn sheave(skin: &mut Skin) {
    skin.glow = 0.4;
    let x = Vec3::X;
    skin.rod(-x * 0.16, -x * 0.13, RADIUS + 0.05, 24, YELLOW);
    skin.rod(x * 0.13, x * 0.16, RADIUS + 0.05, 24, YELLOW);
    skin.rod(-x * 0.13, x * 0.13, RADIUS, 24, 0x5a626a);
    // Marks, by which one sees it turn.
    for k in 0..6 {
        let turn = k as f32 / 6.0 * std::f32::consts::TAU;
        let way = vec3(0.0, turn.sin(), turn.cos());
        let side = vec3(0.0, turn.cos(), -turn.sin());
        for end in [-0.165, 0.165] {
            let at = way * RADIUS * 0.58 + x * end;
            skin.brick(at, [x * 0.004, side * 0.07, way * 0.17], DARK, None);
        }
    }
}

pub fn deflector(skin: &mut Skin) {
    skin.glow = 0.4;
    skin.rod(-Vec3::X * 0.14, Vec3::X * 0.14, SMALL, 18, 0x6a727a);
}

/// The frame of a car, without its glass.
pub fn cab(skin: &mut Skin, places: usize, k: usize) {
    let trim = TRIMS[k % TRIMS.len()];
    let deep = depth(places) / 2.0;
    skin.glow = 0.42;
    skin.lamps.push((vec3(0.0, CAR_HIGH - 0.3, 0.1), 0.95));
    skin.sheet(
        Vec3::Y * 0.005,
        Vec3::Z * deep,
        Vec3::X * CAR_HALF,
        [3, 3],
        0x8a5f3f,
    );
    skin.block(
        -Vec3::Y * 0.09,
        vec3(CAR_HALF + 0.03, 0.085, deep + 0.03),
        trim,
    );
    let top = Vec3::Y * (CAR_HIGH + 0.06);
    skin.block(top, vec3(CAR_HALF + 0.03, 0.055, deep + 0.03), trim);
    skin.lamp(
        Vec3::Y * (CAR_HIGH - 0.005),
        vec3(CAR_HALF * 0.7, 0.012, deep * 0.55),
        LAMP,
    );
    // Wood up to the rail at the back, a mirror over it, and steel posts.
    skin.sheet(
        vec3(0.0, 0.5, 0.03 - deep),
        Vec3::X * CAR_HALF,
        Vec3::Y * 0.5,
        [4, 3],
        0xb07848,
    );
    skin.sheet(
        vec3(0.0, 1.68, 0.03 - deep),
        Vec3::X * CAR_HALF,
        Vec3::Y * 0.68,
        [4, 3],
        0xd4dce2,
    );
    skin.block(vec3(0.0, 1.2, -deep), vec3(CAR_HALF, 1.18, 0.02), 0x7a828a);
    skin.rod(
        vec3(0.1 - CAR_HALF, 0.95, 0.09 - deep),
        vec3(CAR_HALF - 0.1, 0.95, 0.09 - deep),
        0.022,
        6,
        STEEL,
    );
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            skin.block(
                vec3(x * (CAR_HALF - 0.015), CAR_HIGH / 2.0, z * (deep - 0.02)),
                vec3(0.03, CAR_HIGH / 2.0, 0.03),
                STEEL,
            );
        }
        skin.block(
            vec3(x * CAR_HALF, 0.12, 0.0),
            vec3(0.02, 0.12, deep),
            0x7a828a,
        );
        skin.rod(
            vec3(x * (CAR_HALF - 0.08), 0.95, 0.1 - deep),
            vec3(x * (CAR_HALF - 0.08), 0.95, deep - 0.25),
            0.022,
            6,
            STEEL,
        );
        // Beside the doors.
        let pier = (CAR_HALF - DOOR) / 2.0;
        skin.block(
            vec3(x * (DOOR + pier), CAR_HIGH / 2.0, deep - 0.02),
            vec3(pier, CAR_HIGH / 2.0, 0.018),
            0xa4acb4,
        );
        // Shoes that slide on the rails, and the safety gear below.
        for y in [-0.2, CAR_HIGH + 0.2] {
            skin.block(
                vec3(x * (CAR_HALF + 0.06), y, 0.0),
                vec3(0.05, 0.1, 0.09),
                DARK,
            );
        }
        skin.block(
            vec3(x * (CAR_HALF + 0.045), CAR_HIGH / 2.0, 0.0),
            vec3(0.02, CAR_HIGH / 2.0 + 0.25, 0.06),
            trim,
        );
    }
    skin.block(
        vec3(0.0, CAR_HIGH - 0.08, deep - 0.02),
        vec3(DOOR + 0.02, 0.08, 0.018),
        0xa4acb4,
    );
    // The beam that the ropes are tied to, and what opens the doors.
    skin.block(
        vec3(0.0, CAR_HIGH + 0.42, 0.0),
        vec3(CAR_HALF + 0.06, 0.07, 0.07),
        trim,
    );
    skin.block(
        vec3(0.0, CAR_HIGH + 0.17, deep - 0.1),
        vec3(0.5, 0.05, 0.07),
        0x2f7fa8,
    );
    // Its letter, beside the sign that each floor has over the doors.
    let sign = vec3(-0.65, CAR_HIGH + 0.27, deep + 0.02);
    skin.block(sign, vec3(0.25, 0.29, 0.015), 0x20262e);
    skin.number(
        &name(k).to_string(),
        sign + Vec3::Z * 0.02,
        0.42,
        0xffffff,
        1.0,
    );
    // The panel with the buttons.
    skin.block(
        vec3(DOOR + 0.2, 1.25, deep - 0.045),
        vec3(0.12, 0.36, 0.01),
        STEEL,
    );
    // The apron below the doors.
    skin.block(
        vec3(0.0, -0.42, deep),
        vec3(DOOR + 0.05, 0.28, 0.01),
        0x7a828a,
    );
}

pub fn weight(skin: &mut Skin) {
    let half = WEIGHT;
    skin.glow = 0.1;
    for x in [-1.0, 1.0] {
        skin.block(
            vec3(x * half.x, 0.0, 0.0),
            vec3(0.03, half.y, half.z),
            0xc84a3a,
        );
    }
    for y in [-1.0, 1.0] {
        skin.block(
            vec3(0.0, y * half.y, 0.0),
            vec3(half.x + 0.03, 0.05, half.z),
            0xc84a3a,
        );
    }
    for k in 0..11 {
        let y = (k as f32 - 5.6) * 0.235;
        let color = if k % 2 == 0 { 0x5a5e64 } else { 0x4a4e54 };
        skin.block(
            vec3(0.0, y, 0.0),
            vec3(half.x - 0.04, 0.11, half.z * 0.85),
            color,
        );
    }
}

pub fn plunger(skin: &mut Skin) {
    skin.glow = 0.1;
    // As much of it is in the cylinder as it needs.
    let high = 1.25;
    skin.rod(-Vec3::Y * high, -Vec3::Y * 0.06, 0.13, 10, STEEL);
    skin.rod(-Vec3::Y * 0.06, Vec3::ZERO, 0.22, 10, DARK);
}

/// A bundle of ropes, one meter long and hanging down.
pub fn ropes(skin: &mut Skin) {
    skin.glow = 0.15;
    for k in 0..4 {
        let x = (k as f32 - 1.5) * 0.06;
        let radii = [0.013; 2];
        skin.taper(vec3(x, -1.0, 0.0), vec3(x, 0.0, 0.0), radii, 5, 0x3a3e44);
    }
}

/// All glass that never moves: outer walls, the shafts' fronts and parapets.
pub fn glass(skin: &mut Skin, plan: &Plan) {
    const TINT: u32 = 0xa8d0e4;
    let half = plan.half();
    let mut pane = |at: Vec3, u: Vec3, v: Vec3| {
        skin.face(
            [at - u - v, at + u - v, at + u + v, at - u + v],
            u.cross(v),
            TINT,
        );
    };
    for floor in 0..plan.floors() {
        let y = plan.level(floor);
        let last = floor == plan.top();
        let high = if last {
            3.18
        } else {
            plan.storey(floor) - SLAB
        };
        for side in 0..2 {
            let x = Plan::out(side) * (half - 0.08);
            if last && plan.open(side) {
                let x = Plan::out(side) * half;
                pane(
                    vec3(x, y + 0.65, (FRONT + BACK) / 2.0),
                    Vec3::Z * (FRONT - BACK) / 2.0,
                    Vec3::Y * 0.5,
                );
                let wide = (half - plan.end(1)) / 2.0;
                let middle = Plan::out(side) * (half - wide);
                for z in [BACK + 0.05, FRONT] {
                    pane(vec3(middle, y + 0.65, z), Vec3::X * wide, Vec3::Y * 0.5);
                }
                continue;
            }
            if floor == 0 {
                let (a, b) = (AISLE - GATE - 0.15, AISLE + GATE + 0.15);
                for (from, to) in [(BACK, a), (b, FRONT)] {
                    pane(
                        vec3(x, high / 2.0 + 0.4, (from + to) / 2.0),
                        Vec3::Z * (to - from) / 2.0,
                        Vec3::Y * (high / 2.0 - 0.4),
                    );
                }
            } else {
                pane(
                    vec3(x, y + high / 2.0 + 0.4, (FRONT + BACK) / 2.0),
                    Vec3::Z * (FRONT - BACK) / 2.0,
                    Vec3::Y * (high / 2.0 - 0.4),
                );
            }
        }
        for k in 0..plan.shafts {
            let x = plan.shaft(k);
            let wide = PITCH / 2.0;
            let pier = (wide - DOOR - 0.08) / 2.0;
            for side in [-1.0, 1.0] {
                pane(
                    vec3(x + side * (DOOR + 0.08 + pier), y + 1.23, 0.0),
                    Vec3::X * pier,
                    Vec3::Y * 1.13,
                );
            }
            let over = (high - 2.36) / 2.0;
            pane(
                vec3(x, y + 2.36 + over, 0.0),
                Vec3::X * wide,
                Vec3::Y * over,
            );
        }
    }
}

/// The glass of a car: its two sides.
pub fn cab_glass(skin: &mut Skin, places: usize) {
    let deep = depth(places) / 2.0;
    for x in [-1.0, 1.0] {
        let at = vec3(x * CAR_HALF, CAR_HIGH / 2.0 + 0.1, 0.0);
        let (u, v) = (Vec3::Z * deep, Vec3::Y * (CAR_HIGH / 2.0 - 0.12));
        skin.face(
            [at - u - v, at + u - v, at + u + v, at - u + v],
            Vec3::X * x,
            0xa8d0e4,
        );
    }
}

/// A door panel that is shut by `gap`, at the front of a car or of a shaft: its edges in steel
/// go to `skin`, and its pane to `panes`.
pub fn doors(skin: &mut Skin, panes: &mut Skin, at: Vec3, gap: f32, thick: f32) {
    let high = 2.24;
    for side in [-1.0, 1.0] {
        let near = side * gap * DOOR;
        let far = side * (gap * DOOR + DOOR);
        let (a, b) = (at.x + near, at.x + far);
        let mut flat = |low: Vec3, up: Vec3, color: u32| {
            for (z, out) in [(thick, Vec3::Z), (-thick, -Vec3::Z)] {
                let corner = |x: f32, y: f32| vec3(x, at.y + y, at.z + z);
                skin.face(
                    [
                        corner(low.x, low.y),
                        corner(up.x, low.y),
                        corner(up.x, up.y),
                        corner(low.x, up.y),
                    ],
                    out,
                    color,
                );
            }
        };
        flat(vec3(a, 0.0, 0.0), vec3(b, 0.32, 0.0), STEEL);
        flat(vec3(a, high - 0.12, 0.0), vec3(b, high, 0.0), STEEL);
        flat(
            vec3(a, 0.32, 0.0),
            vec3(a + side * 0.06, high - 0.12, 0.0),
            STEEL,
        );
        flat(
            vec3(b - side * 0.05, 0.32, 0.0),
            vec3(b, high - 0.12, 0.0),
            STEEL,
        );
        panes.face(
            [
                vec3(a, at.y + 0.32, at.z),
                vec3(b, at.y + 0.32, at.z),
                vec3(b, at.y + high - 0.12, at.z),
                vec3(a, at.y + high - 0.12, at.z),
            ],
            Vec3::Z,
            0xa8d0e4,
        );
    }
}

/// Where the doors of a car and of its landing slide.
pub fn tracks(places: usize) -> [f32; 2] {
    [middle(places) + depth(places) / 2.0 + 0.02, -SILL * 0.3]
}

/// Streets, trees and other buildings.
pub fn city(skin: &mut Skin, plan: &Plan) {
    let half = plan.half();
    let mut dice = Dice(0x5eed);
    let edge = half + 0.3;
    // Grass, the pavement around the building, and streets with their lines.
    let ground = |skin: &mut Skin, from: [f32; 2], to: [f32; 2], y: f32, color: u32| {
        skin.face(
            [
                vec3(from[0], y, from[1]),
                vec3(to[0], y, from[1]),
                vec3(to[0], y, to[1]),
                vec3(from[0], y, to[1]),
            ],
            Vec3::Y,
            color,
        );
    };
    let far = 420.0;
    let walk = half + STREET + 3.0;
    let grass = 0x7fa062;
    // The pit is open to the viewer, so the ground leaves room for it.
    let low = -PIT - 0.4;
    ground(skin, [-far, FRONT + 9.0], [far, far], low, grass);
    ground(skin, [-far, FRONT], [far, FRONT + 9.0], low, 0xa8a49c);
    let mut x = -60.0;
    while x < 60.0 {
        ground(
            skin,
            [x, FRONT],
            [x + 0.06, FRONT + 9.0],
            low + 0.01,
            0x88847e,
        );
        x += 1.8;
    }
    // A street across from it, which one sees from the cars.
    for (from, to, color) in [
        (26.0, 40.0, 0xb4aea4),
        (28.0, 38.0, 0x4a4e54),
        (32.9, 33.1, 0xe8e4d8),
    ] {
        let up = if color == 0x4a4e54 { 0.02 } else { 0.01 } + f32::from(to - from < 1.0) * 0.02;
        ground(skin, [-far, from], [far, to], low + up, color);
    }
    for z in [2.2, 4.4, 6.6, 8.9] {
        let z = FRONT + z;
        ground(skin, [-far, z], [far, z + 0.06], low + 0.01, 0x88847e);
    }
    ground(skin, [-far, -far], [far, BACK - 0.2], -0.06, 0x9aa09c);
    for side in [-1.0, 1.0] {
        let (a, b) = (side * edge, side * far);
        ground(
            skin,
            [a.min(b), BACK - 0.2],
            [a.max(b), FRONT + 0.6],
            -0.06,
            grass,
        );
        let (a, b) = (side * edge, side * walk);
        ground(skin, [a.min(b), -0.6], [a.max(b), FRONT], -0.02, 0xd4ccbc);
        // The bank down to the lawn in front.
        let (a, b) = (side * edge, side * far);
        let (low, high) = (-PIT - 0.4, -0.06);
        let z = FRONT + 0.6;
        skin.face(
            [
                vec3(a, high, z),
                vec3(b, high, z),
                vec3(b, low, z + 4.0),
                vec3(a, low, z + 4.0),
            ],
            vec3(0.0, 1.0, 0.6),
            0x729458,
        );
        // Lamps and benches along the way to the metro, and its stairs.
        skin.lamps.clear();
        for k in 0..3 {
            let x = side * (edge + 2.4 + k as f32 * 4.2);
            let foot = vec3(x, 0.0, -0.3);
            skin.rod(foot, foot + Vec3::Y * 3.2, 0.045, 6, DARK);
            skin.rod(
                foot + Vec3::Y * 3.2,
                foot + vec3(0.0, 3.3, 0.8),
                0.03,
                5,
                DARK,
            );
            skin.lamp(foot + vec3(0.0, 3.26, 0.75), vec3(0.09, 0.03, 0.2), LAMP);
        }
        for k in 0..2 {
            let x = side * (edge + 4.5 + k as f32 * 4.2);
            skin.block(vec3(x, 0.42, 0.1), vec3(0.8, 0.03, 0.2), 0x9a6a42);
            for end in [-0.65, 0.65] {
                skin.block(vec3(x + end, 0.2, 0.1), vec3(0.04, 0.2, 0.18), DARK);
            }
        }
        let gate = side * (half + STREET);
        for z in [0.35, 3.25] {
            skin.block(vec3(gate + side, 0.5, z), vec3(1.6, 0.5, 0.05), 0x2f7fa8);
        }
        skin.block(
            vec3(gate + side * 0.6, 2.35, 1.8),
            vec3(1.2, 0.05, 1.6),
            0x2f7fa8,
        );
        for z in [0.35, 3.25] {
            skin.rod(
                vec3(gate - side * 0.5, 0.0, z),
                vec3(gate - side * 0.5, 2.3, z),
                0.04,
                6,
                STEEL,
            );
        }
        skin.lamp(
            vec3(gate - side * 0.55, 2.75, 1.8),
            vec3(0.05, 0.3, 0.3),
            0x4aa8ff,
        );
        for k in 0..7 {
            let x = side * (edge + 1.0 + k as f32 * 3.4 + dice.unit());
            tree(
                skin,
                vec3(x, -0.06, -2.2 - dice.unit() * 1.6),
                3.6 + dice.unit() * 2.0,
                k,
            );
        }
    }
    // A roof over both ways in.
    for side in [-1.0, 1.0] {
        let x = side * (half + 1.0);
        skin.block(vec3(x, 2.75, AISLE), vec3(1.2, 0.07, 1.5), STONE);
        skin.lamp(vec3(x, 2.67, AISLE), vec3(0.8, 0.015, 0.9), LAMP);
    }
    // The street behind.
    ground(skin, [-far, -26.0], [far, -15.0], -0.04, 0x5a5e64);
    for k in -26..=26 {
        let x = k as f32 * 7.0;
        ground(skin, [x, -20.6], [x + 3.0, -20.35], -0.03, 0xe8e4d8);
    }
    for k in 0..26 {
        let x = -92.0 + k as f32 * 7.4 + dice.unit() * 2.0;
        tree(
            skin,
            vec3(x, -0.06, -12.5 - dice.unit()),
            4.6 + dice.unit() * 2.4,
            k,
        );
    }
    // Trees and paths on the lawn in front, low and to the sides.
    for k in 0..70 {
        let x = (dice.unit() - 0.5) * 210.0;
        let z = 16.0 + dice.unit() * 80.0;
        if x.abs() < half + 6.0 && z < 150.0 {
            continue;
        }
        tree(skin, vec3(x, -PIT - 0.4, z), 4.5 + dice.unit() * 3.5, k);
    }
    // Buildings: high ones behind and at the sides, and a row far off in front.
    for ring in 0..4 {
        let z = -46.0 - ring as f32 * 34.0;
        let mut x = -230.0;
        while x < 230.0 {
            let wide = 9.0 + dice.unit() * 9.0;
            let high = 12.0 + dice.unit() * (18.0 + ring as f32 * 17.0);
            let at = vec3(x + wide, 0.0, z - dice.unit() * 10.0);
            let size = vec3(wide * 0.86, high, 7.0 + dice.unit() * 5.0);
            block(skin, &mut dice, at, size, ring);
            x += wide * 2.0 + 3.0;
        }
    }
    for side in [-1.0, 1.0] {
        for k in 0..4 {
            let x = side * (half + 46.0 + k as f32 * 30.0 + dice.unit() * 8.0);
            let size = vec3(9.0, 14.0 + dice.unit() * 26.0, 9.0);
            let at = vec3(x, 0.0, -6.0 - dice.unit() * 14.0);
            block(skin, &mut dice, at, size, 1);
        }
    }
    let mut x = -260.0;
    while x < 260.0 {
        let wide = 10.0 + dice.unit() * 10.0;
        let size = vec3(wide * 0.9, 14.0 + dice.unit() * 40.0, 9.0);
        let at = vec3(x + wide, 0.0, 215.0 + dice.unit() * 40.0);
        block(skin, &mut dice, at, size, 3);
        x += wide * 2.0 + 4.0;
    }
}

fn tree(skin: &mut Skin, at: Vec3, high: f32, k: usize) {
    skin.taper(at, at + Vec3::Y * high * 0.45, [0.13, 0.08], 6, 0x6e5540);
    let color = [LEAF, DEEP, 0x68984a][k % 3];
    let crown = at + Vec3::Y * high * 0.68;
    skin.blob(
        crown,
        vec3(high * 0.27, high * 0.34, high * 0.27),
        6,
        8,
        color,
        0.03,
    );
    let turn = k as f32 * 2.4;
    let aside = vec3(turn.cos(), -0.5, turn.sin()) * high * 0.15;
    skin.blob(crown + aside, Vec3::splat(high * 0.19), 5, 7, color, 0.02);
}

/// A house far away, whose windows light up at night.
fn block(skin: &mut Skin, dice: &mut Dice, at: Vec3, size: Vec3, ring: usize) {
    let walls: [[u32; 3]; 4] = [
        [0xb8a898, 0xc8bcac, 0x9a908a],
        [0xb0b0b0, 0xbfb4a8, 0xa0a8b0],
        [0xb4bcc4, 0xbcb8b4, 0xa8b0ba],
        [0xb8c2cc, 0xbec4ca, 0xb0bcc8],
    ];
    let color = walls[ring.min(3)][(dice.unit() * 2.99) as usize];
    let high = size.y / 2.0;
    skin.glow = 0.0;
    skin.block(at + Vec3::Y * high, vec3(size.x, high, size.z), color);
    // The side that faces the building.
    let front = if at.z > 0.0 { -1.0 } else { 1.0 };
    let (columns, rows) = ((size.x / 1.5) as usize, (size.y / 3.4) as usize);
    for row in 0..rows {
        for column in 0..columns {
            let x = at.x + ((column as f32 + 0.5) / columns as f32 * 2.0 - 1.0) * size.x * 0.94;
            let y = (row as f32 + 0.55) / rows as f32 * size.y;
            let lit = dice.unit();
            let light = if lit > 0.62 { 0.35 + lit * 0.5 } else { 0.0 };
            let (u, v) = (Vec3::X * 0.52, Vec3::Y * 0.95);
            let place = vec3(x, y, at.z + front * (size.z + 0.05));
            let color = if lit > 0.62 { 0xffdca0 } else { 0x6f8ca4 };
            skin.lit(
                [place - u - v, place + u - v, place + u + v, place - u + v],
                Vec3::Z * front,
                if light > 0.0 && lit < 0.75 {
                    0xd8e4f0
                } else {
                    color
                },
                Some(light),
            );
        }
    }
}

pub struct Dice(pub u32);

impl Dice {
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
}
