//! The machines that wreck cars, and the motor under the hood.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3, vec3};

use super::{
    super::{
        semi::shape::{hull, shade, turned},
        truck::mesh::Skin,
    },
    street,
};
use crate::{games::crash::Prop, scene::Shape};

const YELLOW: u32 = 0xe9_b4_1e;
const BLACK: u32 = 0x1b_1d_20;
const STEEL: u32 = 0x8a_92_9a;
const DARK: u32 = 0x3b_3f_45;
const RED: u32 = 0xb4_1c_18;

pub fn part(skin: &mut Skin, prop: Prop, shape: Shape) {
    match (prop, shape) {
        (Prop::Stand, _) => cart(skin),
        (Prop::Housing, _) => housing(skin),
        (Prop::Glove, Shape::Ball(r)) => glove(skin, r),
        (Prop::Mallet, Shape::Cuboid(half)) => mallet(skin, half),
        (Prop::Ball, Shape::Ball(r)) => ball(skin, r),
        (Prop::Shot, Shape::Ball(r)) => sphere(skin, Vec3::ZERO, Vec3::splat(r), 14, 0x34_37_3b),
        (Prop::Hook, _) => {
            skin.block(Vec3::Y * 0.12, vec3(0.13, 0.2, 0.09), YELLOW);
            turned(
                skin,
                Vec3::X * -0.07,
                Vec3::X,
                16,
                &[(0.0, 0.17, DARK), (0.14, 0.17, DARK)],
            );
        }
        (Prop::Cannon, _) => cannon(skin),
        (Prop::Magnet, Shape::Wheel(half, r)) => magnet(skin, half, r),
        (Prop::Bollard, Shape::Wheel(half, r)) => bollard(skin, half, r),
        (Prop::Winch, Shape::Cuboid(half)) => winch(skin, half),
        (Prop::Clamp, Shape::Cuboid(half)) => clamp(skin, half),
        (Prop::Weight, Shape::Cuboid(half)) => weight(skin, half),
        (Prop::Grenade, Shape::Ball(r)) => grenade(skin, r),
        _ => {}
    }
}

/// A ball, or what it becomes when it is `size` along each axis.
pub fn sphere(skin: &mut Skin, at: Vec3, size: Vec3, sides: usize, color: u32) {
    let rows = sides / 2;
    let point = |i: usize, k: usize| {
        let (up, out) = (std::f32::consts::PI * i as f32 / rows as f32).sin_cos();
        let way = Vec2::from_angle(TAU * k as f32 / sides as f32) * up;
        vec3(way.x, out, way.y)
    };
    for i in 0..rows {
        for k in 0..sides {
            let ways = [
                point(i, k),
                point(i, k + 1),
                point(i + 1, k + 1),
                point(i + 1, k),
            ];
            skin.patch(
                ways.map(|way| at + way * size),
                ways.map(|way| (way / size).normalize()),
                color,
            );
        }
    }
}

/// A steel ball with its fuse on top, the lever along its side, and the pin in it.
fn grenade(skin: &mut Skin, r: f32) {
    const OLIVE: u32 = 0x4c_54_30;
    const BAND: u32 = 0xc8_a4_2a;
    const GRAY: u32 = 0x8d_91_8c;
    sphere(skin, Vec3::ZERO, vec3(r, r * 1.04, r), 24, OLIVE);
    // A yellow band tells that it is a live one.
    turned(
        skin,
        Vec3::Y * r * 0.42,
        Vec3::Y,
        24,
        &[(0.0, r * 0.925, BAND), (r * 0.16, r * 0.845, BAND)],
    );
    let neck = [
        (0.0, r * 0.42, GRAY),
        (r * 0.2, r * 0.42, GRAY),
        (r * 0.22, r * 0.3, GRAY),
        (r * 0.62, r * 0.3, shade(GRAY, 0.8)),
        (r * 0.64, 0.0, GRAY),
    ];
    turned(skin, Vec3::Y * r * 0.93, Vec3::Y, 16, &neck);
    let lever = [
        vec3(-0.2, 1.62, 0.0),
        vec3(0.55, 1.64, 0.0),
        vec3(1.02, 1.2, 0.0),
        vec3(1.18, 0.4, 0.0),
        vec3(1.12, -0.5, 0.0),
    ];
    for pair in lever.windows(2) {
        let (a, b) = (pair[0] * r, pair[1] * r);
        let along = (b - a) / 2.0;
        let out = along.cross(Vec3::Z).normalize();
        skin.brick(
            (a + b) / 2.0,
            along,
            out * r * 0.05,
            Vec3::Z * r * 0.2,
            GRAY,
        );
    }
    // The ring of the pin hangs at the other side.
    let ring: Vec<Vec3> = (0..=16)
        .map(|k| {
            let (sin, cos) = (k as f32 / 16.0 * TAU).sin_cos();
            vec3(-0.75 - 0.36 * cos, 1.3 + 0.36 * sin, 0.0) * r
        })
        .collect();
    skin.tube(&ring, r * 0.05, STEEL);
}

/// A cart that a column stands on.
fn cart(skin: &mut Skin) {
    skin.block(vec3(0.0, 0.0, -0.1), vec3(0.5, 0.07, 0.62), DARK);
    for x in [-1.0, 1.0] {
        for z in [-0.58, 0.38] {
            let at = vec3(x * 0.52, -0.12, z);
            turned(
                skin,
                at - Vec3::X * 0.05,
                Vec3::X,
                14,
                &[
                    (0.0, 0.0, STEEL),
                    (0.0, 0.1, BLACK),
                    (0.0, 0.17, BLACK),
                    (0.1, 0.17, BLACK),
                    (0.1, 0.1, STEEL),
                    (0.1, 0.0, STEEL),
                ],
            );
        }
        // Stays for the column.
        for z in [-0.55, 0.35] {
            let foot = vec3(x * 0.4, 0.04, z);
            skin.rod(foot, vec3(x * 0.05, 0.2, -0.04), 0.04, YELLOW);
        }
    }
    skin.block(
        vec3(0.0, 0.14, -0.62),
        vec3(0.24, 0.13, 0.1),
        shade(STEEL, 0.7),
    );
}

/// What the arm leaves along z at its middle.
fn housing(skin: &mut Skin) {
    let profile = [
        (-0.5, -0.17),
        (0.3, -0.17),
        (0.36, -0.1),
        (0.36, 0.1),
        (0.3, 0.17),
        (-0.42, 0.17),
        (-0.5, 0.09),
    ];
    hull(skin, &profile, 0.23, 0.02, YELLOW);
    skin.block(vec3(0.0, 0.0, -0.1), vec3(0.234, 0.05, 0.3), BLACK);
}

/// A steel frame with a drum of cable, which leaves it along z at its middle.
fn winch(skin: &mut Skin, half: Vec3) {
    let low = -0.95 + 0.09;
    skin.block(
        vec3(0.0, low + 0.09, -0.1),
        vec3(half.x + 0.12, 0.09, 0.78),
        DARK,
    );
    // Spikes that dig into the ground in front, for it pulls itself that way.
    for x in [-1.0, 1.0] {
        let foot = vec3(x * 0.45, low - 0.06, 0.82);
        skin.rod(vec3(x * 0.45, -0.1, 0.1), foot, 0.05, YELLOW);
        skin.block(foot, vec3(0.13, 0.035, 0.12), BLACK);
        let side = [
            (-0.62, low + 0.1),
            (0.42, low + 0.1),
            (0.42, 0.05),
            (0.2, 0.36),
            (-0.3, 0.36),
            (-0.62, 0.0),
        ];
        let mut plate = Skin::default();
        hull(&mut plate, &side, 0.035, 0.008, YELLOW);
        skin.append(plate, |at| at + Vec3::X * (x * half.x));
        for z in [-0.62, 0.5] {
            let outline = [
                (0.0, 0.0, STEEL),
                (0.0, 0.08, BLACK),
                (0.0, 0.16, BLACK),
                (0.09, 0.16, BLACK),
                (0.09, 0.08, STEEL),
                (0.09, 0.0, STEEL),
            ];
            let at = vec3(x * (half.x + 0.17) - 0.045, low + 0.03, z);
            turned(skin, at, Vec3::X, 14, &outline);
        }
    }
    // The drum, wound with cable.
    let long = half.x - 0.05;
    let mut drum = vec![
        (-long, 0.0, DARK),
        (-long, 0.3, DARK),
        (-long + 0.03, 0.3, DARK),
    ];
    const TURNS: usize = 18;
    for k in 0..TURNS {
        let x = -long + 0.03 + (long * 2.0 - 0.06) * k as f32 / TURNS as f32;
        let wide = (long * 2.0 - 0.06) / TURNS as f32;
        drum.push((x, 0.19, shade(STEEL, 0.45)));
        drum.push((x + wide * 0.5, 0.205, shade(STEEL, 0.9)));
    }
    drum.extend([
        (long - 0.03, 0.3, DARK),
        (long, 0.3, DARK),
        (long, 0.0, DARK),
    ]);
    turned(skin, Vec3::ZERO, Vec3::X, 24, &drum);
    // The motor, and the rollers that the cable runs through.
    turned(
        skin,
        vec3(half.x + 0.03, 0.0, 0.0),
        Vec3::X,
        18,
        &[
            (0.0, 0.15, STEEL),
            (0.05, 0.15, STEEL),
            (0.05, 0.12, RED),
            (0.3, 0.12, RED),
            (0.33, 0.09, BLACK),
            (0.33, 0.0, BLACK),
        ],
    );
    for y in [-0.05, 0.05] {
        skin.rod(vec3(-half.x, y, 0.42), vec3(half.x, y, 0.42), 0.026, STEEL);
    }
    skin.block(
        vec3(0.0, low + 0.36, -0.4),
        vec3(half.x - 0.06, 0.2, 0.17),
        0x2a_2d_31,
    );
}

/// A jaw on a foot, bolted to the ground. The car is along z.
fn clamp(skin: &mut Skin, half: Vec3) {
    skin.block(
        Vec3::Y * (0.02 - half.y),
        vec3(half.x * 1.1, 0.02, half.z * 1.1),
        DARK,
    );
    for z in [-1.0, 1.0] {
        let foot = vec3(0.0, 0.03 - half.y, z * half.z * 0.8);
        skin.rod(foot, vec3(0.0, half.y * 0.6, z * 0.04), 0.03, YELLOW);
        for x in [-1.0, 1.0] {
            let bolt = vec3(x * half.x * 0.7, 0.05 - half.y, z * half.z * 0.85);
            skin.block(bolt, vec3(0.018, 0.018, 0.018), STEEL);
        }
    }
    skin.block(Vec3::Y * half.y * 0.72, vec3(0.06, 0.075, 0.1), YELLOW);
}

/// A block of cast iron with its mass on it.
fn weight(skin: &mut Skin, half: Vec3) {
    let iron = 0x7d_82_88;
    let edge = 0.06;
    let profile = [
        (-half.z + edge, -half.y),
        (half.z - edge, -half.y),
        (half.z, -half.y + edge),
        (half.z, half.y - edge),
        (half.z - edge, half.y),
        (-half.z + edge, half.y),
        (-half.z, half.y - edge),
        (-half.z, -half.y + edge),
    ];
    hull(skin, &profile, half.x, 0.04, iron);
    for x in [-0.6, 0.6] {
        for z in [-1.4, 1.4] {
            let at = vec3(x, half.y, z);
            skin.block(at, vec3(0.07, 0.05, 0.12), YELLOW);
        }
    }
    for side in [-1.0, 1.0] {
        let at = Vec3::X * (side * (half.x + 0.004));
        let right = Vec3::Z * -side;
        street::write(skin, "20 t", at, right, 0.46, 0xe8_e4_da);
        let at = Vec3::Z * (side * (half.z + 0.004));
        street::write(skin, "20 t", at, Vec3::X * side, 0.46, 0xe8_e4_da);
    }
}

/// A boxing glove that points along z.
fn glove(skin: &mut Skin, r: f32) {
    sphere(
        skin,
        vec3(0.0, 0.0, -r * 0.08),
        vec3(r * 0.98, r * 0.86, r * 1.05),
        22,
        RED,
    );
    // The fingers fold over in front, and the thumb lies at the side.
    sphere(
        skin,
        vec3(0.0, r * 0.2, r * 0.22),
        vec3(r * 0.9, r * 0.68, r * 0.78),
        20,
        shade(RED, 1.12),
    );
    sphere(
        skin,
        vec3(-r * 0.72, r * 0.18, r * 0.02),
        vec3(r * 0.36, r * 0.36, r * 0.66),
        16,
        shade(RED, 0.9),
    );
    let cuff = [
        (-r * 1.85, 0.0, BLACK),
        (-r * 1.85, r * 0.6, 0xe8_e4_da),
        (-r * 1.45, r * 0.63, 0xe8_e4_da),
        (-r * 1.45, r * 0.64, RED),
        (-r * 0.6, r * 0.8, RED),
    ];
    turned(skin, Vec3::ZERO, Vec3::Z, 22, &cuff);
}

fn mallet(skin: &mut Skin, half: Vec3) {
    // It hits with its ends, which lie along y.
    let r = half.x * 1.12;
    let steel = 0x55_5b_62;
    let edge = 0.03;
    let outline = [
        (-half.y, 0.0, STEEL),
        (-half.y, r - edge, STEEL),
        (-half.y + edge, r, steel),
        (-half.y * 0.42, r, shade(steel, 0.8)),
        (-half.y * 0.36, r * 0.86, YELLOW),
        (half.y * 0.36, r * 0.86, shade(steel, 0.8)),
        (half.y * 0.42, r, steel),
        (half.y - edge, r, STEEL),
        (half.y, r - edge, STEEL),
        (half.y, 0.0, STEEL),
    ];
    turned(skin, Vec3::ZERO, Vec3::Y, 22, &outline);
}

fn ball(skin: &mut Skin, r: f32) {
    let iron = 0x3e_41_45;
    sphere(skin, Vec3::ZERO, Vec3::splat(r), 28, iron);
    // A seam from the mold, and the eye that the rope goes through.
    turned(
        skin,
        Vec3::ZERO,
        Vec3::Y,
        30,
        &[
            (-0.02, r * 0.98, iron),
            (-0.012, r * 1.014, shade(iron, 1.2)),
            (0.012, r * 1.014, iron),
            (0.02, r * 0.98, iron),
        ],
    );
    turned(
        skin,
        Vec3::ZERO,
        Vec3::Y,
        14,
        &[
            (r * 0.93, 0.15, shade(iron, 1.3)),
            (r * 1.12, 0.12, shade(iron, 1.3)),
            (r * 1.12, 0.0, shade(iron, 1.3)),
        ],
    );
    let ring: Vec<Vec3> = (0..=12)
        .map(|k| {
            let way = Vec2::from_angle(TAU * k as f32 / 12.0) * 0.085;
            vec3(way.x, r * 1.12 + 0.07 + way.y, 0.0)
        })
        .collect();
    skin.tube(&ring, 0.022, STEEL);
}

/// A barrel along z on a carriage with two wheels.
fn cannon(skin: &mut Skin) {
    let iron = 0x36_39_3d;
    let wood = 0x7a_50_2c;
    let barrel = [
        (-0.98, 0.0, iron),
        (-0.98, 0.06, iron),
        (-0.88, 0.08, iron),
        (-0.84, 0.05, iron),
        (-0.8, 0.27, iron),
        (-0.72, 0.29, iron),
        (-0.7, 0.27, 0xa8_86_3a),
        (-0.62, 0.27, iron),
        (0.0, 0.24, 0xa8_86_3a),
        (0.07, 0.24, iron),
        (0.98, 0.2, iron),
        (1.02, 0.25, iron),
        (1.14, 0.25, iron),
        (1.16, 0.22, iron),
        (1.16, 0.165, BLACK),
        (0.6, 0.165, BLACK),
        (0.6, 0.0, BLACK),
    ];
    turned(skin, Vec3::ZERO, Vec3::Z, 24, &barrel);
    skin.rod(vec3(-0.5, -0.12, 0.0), vec3(0.5, -0.12, 0.0), 0.06, STEEL);
    for x in [-1.0, 1.0] {
        skin.brick(
            vec3(x * 0.3, -0.24, -0.35),
            Vec3::X * 0.05,
            vec3(0.0, 0.13, 0.03),
            vec3(0.0, 0.12, 0.75),
            wood,
        );
        let hub = vec3(x * 0.5, -0.2, 0.0);
        let r = 0.55;
        turned(
            skin,
            hub - Vec3::X * 0.045,
            Vec3::X,
            26,
            &[
                (0.0, r - 0.09, wood),
                (0.0, r - 0.015, wood),
                (0.0, r, iron),
                (0.09, r, iron),
                (0.09, r - 0.015, wood),
                (0.09, r - 0.09, wood),
                (0.0, r - 0.09, wood),
            ],
        );
        for k in 0..10 {
            let way = Vec2::from_angle(TAU * k as f32 / 10.0);
            let way = vec3(0.0, way.x, way.y);
            skin.rod(hub + way * 0.06, hub + way * (r - 0.05), 0.026, wood);
        }
        turned(
            skin,
            hub - Vec3::X * 0.09,
            Vec3::X,
            14,
            &[
                (0.0, 0.0, iron),
                (0.0, 0.08, iron),
                (0.18, 0.08, iron),
                (0.18, 0.0, iron),
            ],
        );
    }
}

/// A round lifting magnet, its axle along y in the world.
fn magnet(skin: &mut Skin, half: f32, r: f32) {
    turned(
        skin,
        Vec3::ZERO,
        Vec3::Y,
        30,
        &[
            (-half, 0.0, DARK),
            (-half, r * 0.5, STEEL),
            (-half, r * 0.94, YELLOW),
            (-half + 0.03, r, YELLOW),
            (half - 0.05, r, YELLOW),
            (half, r * 0.92, shade(YELLOW, 0.8)),
            (half + 0.03, 0.3, DARK),
            (half + 0.13, 0.26, DARK),
            (half + 0.13, 0.0, DARK),
        ],
    );
    let top = Vec3::Y * 1.05;
    for k in 0..3 {
        let way = Vec2::from_angle(TAU * k as f32 / 3.0) * r * 0.66;
        skin.rod(vec3(way.x, half, way.y), top, 0.02, STEEL);
    }
}

fn bollard(skin: &mut Skin, half: f32, r: f32) {
    // Its axle, x, points up.
    let outline = [
        (-half, r * 1.35, DARK),
        (-half + 0.03, r * 1.35, DARK),
        (-half + 0.03, r, YELLOW),
        (half * 0.1, r, BLACK),
        (half * 0.35, r, YELLOW),
        (half * 0.55, r, BLACK),
        (half * 0.75, r, YELLOW),
        (half - 0.04, r * 0.96, YELLOW),
        (half - 0.01, r * 0.7, YELLOW),
        (half, 0.0, YELLOW),
    ];
    turned(skin, Vec3::ZERO, Vec3::X, 22, &outline);
}

/// What a wheel turns on: the drum behind the disc, and the shaft and arm that hold it. The
/// outside is at positive x.
pub fn hub() -> Skin {
    let mut skin = Skin::default();
    let outline = [
        (0.0, 0.0, DARK),
        (0.0, 0.17, DARK),
        (0.03, 0.17, BLACK),
        (0.03, 0.0, BLACK),
    ];
    turned(&mut skin, Vec3::X * -0.035, Vec3::X, 20, &outline);
    skin.tube(&[Vec3::X * -0.4, Vec3::X * -0.03], 0.022, DARK);
    skin.tube(
        &[vec3(-0.38, -0.1, 0.12), vec3(-0.05, -0.1, 0.0)],
        0.02,
        BLACK,
    );
    skin.tube(
        &[vec3(-0.38, -0.1, -0.12), vec3(-0.05, -0.1, 0.0)],
        0.02,
        BLACK,
    );
    skin
}

/// Four cylinders in a row across the car, with the gearbox beside them, around the middle of
/// its nodes.
pub fn motor() -> Skin {
    const CAST: u32 = 0x8d_91_94;
    let mut skin = Skin::default();
    skin.block(vec3(0.1, -0.08, 0.0), vec3(0.25, 0.15, 0.15), 0x5c_60_63);
    skin.block(vec3(0.1, -0.27, 0.0), vec3(0.22, 0.05, 0.13), 0x33_35_38);
    skin.block(vec3(0.1, 0.12, 0.0), vec3(0.25, 0.06, 0.13), CAST);
    // The cover with its fins, coils and the cap for oil.
    skin.block(vec3(0.1, 0.205, 0.01), vec3(0.24, 0.028, 0.14), 0x26_28_2b);
    for k in 0..7 {
        let at = vec3(-0.08 + k as f32 * 0.06, 0.236, 0.02);
        skin.block(at, vec3(0.008, 0.006, 0.12), 0x1a_1b_1d);
    }
    turned(
        &mut skin,
        vec3(0.27, 0.23, 0.06),
        Vec3::Y,
        12,
        &[
            (0.0, 0.03, BLACK),
            (0.03, 0.03, YELLOW),
            (0.03, 0.0, YELLOW),
        ],
    );
    for k in 0..4 {
        let x = -0.08 + k as f32 * 0.12;
        // The intake in front, the exhaust behind.
        let from = vec3(x, 0.12, 0.13);
        skin.tube(
            &[from, vec3(x, 0.16, 0.22), vec3(x, 0.02, 0.27)],
            0.026,
            0x1f_21_24,
        );
        let from = vec3(x, 0.1, -0.13);
        skin.tube(
            &[from, vec3(x, 0.05, -0.2), vec3(0.1, -0.12, -0.23)],
            0.02,
            0x9a_7c_5c,
        );
    }
    skin.block(vec3(0.1, 0.0, 0.27), vec3(0.23, 0.05, 0.05), 0x1f_21_24);
    skin.tube(
        &[
            vec3(0.1, -0.12, -0.23),
            vec3(0.08, -0.3, -0.24),
            vec3(0.0, -0.34, -0.5),
        ],
        0.034,
        0x7d_6a_58,
    );
    // The gearbox.
    turned(
        &mut skin,
        vec3(-0.15, -0.1, 0.0),
        Vec3::NEG_X,
        18,
        &[
            (0.0, 0.19, CAST),
            (0.05, 0.19, CAST),
            (0.12, 0.16, CAST),
            (0.25, 0.13, 0x74_78_7b),
            (0.28, 0.09, 0x74_78_7b),
            (0.28, 0.0, 0x74_78_7b),
        ],
    );
    // Belts and pulleys at the other end.
    for (y, z, r) in [(-0.16, 0.0, 0.075), (0.02, 0.1, 0.045), (0.05, -0.08, 0.04)] {
        let outline = [
            (0.0, r, 0x33_36_39),
            (0.03, r, STEEL),
            (0.03, r * 0.4, CAST),
            (0.035, 0.0, CAST),
        ];
        turned(&mut skin, vec3(0.35, y, z), Vec3::X, 14, &outline);
    }
    // Battery, the box of the air filter, and a tank for the brakes.
    skin.block(vec3(-0.42, 0.08, 0.0), vec3(0.1, 0.09, 0.13), 0x1d_1f_22);
    skin.block(
        vec3(-0.42, 0.175, 0.0),
        vec3(0.095, 0.008, 0.12),
        0x2c_5e_a8,
    );
    skin.block(vec3(-0.25, 0.12, 0.16), vec3(0.1, 0.09, 0.08), 0x24_26_29);
    skin.block(vec3(0.42, 0.14, -0.14), vec3(0.06, 0.05, 0.08), 0xd9_d6_c4);
    skin
}
