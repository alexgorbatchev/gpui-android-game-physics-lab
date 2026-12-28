//! What there is to run into, and the ground of the test track.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3, vec3};

use super::{
    super::{
        semi::{
            shape::{hull, noise, shade, turned},
            yard,
        },
        truck::mesh::Skin,
    },
    machine, street,
};
use crate::{
    games::crash::{BACK, FAR, Prop, SIDE},
    scene::{
        Shape,
        semi::{Stripe, Yard},
    },
};

const CONCRETE: u32 = 0xa4_a3_9d;
const YELLOW: u32 = 0xe9_b4_1e;
const BLACK: u32 = 0x1b_1d_20;
const STEEL: u32 = 0x8a_92_9a;
const RUBBER: u32 = 0x1d_1e_20;

/// The test track: pavement with a lane down its middle and a mark every ten meters.
pub fn ground(side_view: bool) -> [Skin; 2] {
    let mut yard = Yard {
        clear_side: side_view,
        low: Vec2::new(-SIDE, BACK),
        high: Vec2::new(SIDE, FAR),
        ..Yard::default()
    };
    let mut line = |from: (f32, f32), to: (f32, f32), wide: f32, color: u32| {
        yard.stripes.push(Stripe {
            from: from.into(),
            to: to.into(),
            wide,
            color,
        });
    };
    for side in [-3.2, 3.2] {
        line((side, BACK + 6.0), (side, FAR - 6.0), 0.12, 0xdc_dc_d6);
    }
    for k in 0..14 {
        let z = k as f32 * 10.0;
        let long = if k % 5 == 0 { 1.5 } else { 0.7 };
        for side in [-1.0, 1.0] {
            line((side * 3.2, z), (side * (3.2 + long), z), 0.12, 0xdc_dc_d6);
        }
    }
    for k in 0..26 {
        let z = BACK + 8.0 + k as f32 * 6.0;
        line((0.0, z), (0.0, z + 2.4), 0.1, YELLOW);
    }
    // Lamps far enough out that nothing hits them. Keep the -x side clear for side-view cameras.
    for z in [10.0, 60.0, 110.0] {
        if !side_view {
            yard.poles.push(Vec2::new(-SIDE + 1.0, z));
        }
        yard.poles.push(Vec2::new(SIDE - 1.0, z));
    }
    yard::yard(&yard)
}

/// A model around the middle of the body.
pub fn prop(prop: Prop, shape: Shape, at: Vec3, seed: usize) -> Skin {
    let mut skin = Skin::default();
    let half = shape.half_extents();
    match (prop, shape) {
        (Prop::Target, _) => target(&mut skin, half),
        (Prop::Concrete, _) => barrier(&mut skin, half),
        (Prop::Pole, Shape::Wheel(long, r)) => {
            let outline = [
                (-long, r * 1.0, STEEL),
                (-long + 0.02, r, shade(STEEL, 1.1)),
                (long, r, shade(STEEL, 0.7)),
                (long, 0.0, STEEL),
            ];
            turned(&mut skin, Vec3::ZERO, Vec3::X, 24, &outline);
            for k in 0..4 {
                // Stripes at the height of a bumper. Its axle, x, points up.
                let x = -long + 0.35 + k as f32 * 0.34;
                let band = [(0.0, r + 0.004, YELLOW), (0.17, r + 0.004, YELLOW)];
                turned(&mut skin, Vec3::X * x, Vec3::X, 24, &band);
            }
        }
        (Prop::Ramp, _) => ramp(&mut skin, half),
        (Prop::Deck, _) => deck(&mut skin, half),
        (Prop::Cliff, _) => cliff(&mut skin, half),
        (Prop::Container, _) => container(&mut skin, half, seed),
        (Prop::Barrel, Shape::Wheel(long, r)) => barrel(&mut skin, long, r, seed),
        (Prop::Tire, Shape::Wheel(long, r)) => tire(&mut skin, long, r),
        (Prop::Crate, _) => crate_(&mut skin, half),
        (Prop::Plate, _) => plate(&mut skin, half),
        (Prop::Stand | Prop::Hook | Prop::Cannon | Prop::Magnet, _)
        | (Prop::Glove | Prop::Mallet | Prop::Ball | Prop::Shot | Prop::Bollard, _)
        | (Prop::Winch | Prop::Clamp | Prop::Weight | Prop::Housing | Prop::Grenade, _) => {
            machine::part(&mut skin, prop, shape);
        }
        (Prop::Street(thing), _) => street::thing(&mut skin, thing, shape, at, seed),
        (Prop::Crown, _) => {
            skin.block(Vec3::ZERO, half, shade(YELLOW, 0.92));
            skin.block(Vec3::ZERO, half * vec3(1.003, 0.4, 1.003), BLACK);
        }
        (Prop::Post, _) => {
            skin.block(Vec3::ZERO, half, shade(YELLOW, 0.92));
            for k in 0..((half.y * 2.0 - 0.3) / 0.7) as usize {
                let y = -half.y + 0.4 + k as f32 * 0.7;
                skin.block(
                    Vec3::Y * y,
                    half.with_y(0.08) + vec3(0.004, 0.0, 0.004),
                    BLACK,
                );
            }
        }
        _ => {}
    }
    skin
}

/// Blocks of concrete with a painted face, as in a crash hall.
fn target(skin: &mut Skin, half: Vec3) {
    let (columns, rows) = (4, 2);
    let size = Vec2::new(half.x / columns as f32, half.y / rows as f32);
    for i in 0..columns {
        for k in 0..rows {
            let at = vec3(
                -half.x + size.x * (2 * i + 1) as f32,
                -half.y + size.y * (2 * k + 1) as f32,
                0.0,
            );
            let tone = 0.93 + 0.12 * noise(i, k);
            let half = vec3(size.x - 0.008, size.y - 0.008, half.z);
            skin.block(at, half, shade(CONCRETE, tone));
        }
    }
    // Stripes along the top of the face, leaning.
    let z = -half.z - 0.004;
    let count = 13;
    let wide = half.x * 2.0 / count as f32;
    let (low, high) = (half.y - 0.36, half.y - 0.04);
    for k in 0..count {
        let x = -half.x + wide * k as f32;
        let lean = 0.16;
        let at = |x: f32, y: f32| vec3(x.clamp(-half.x, half.x), y, z);
        let corners = [
            at(x, low),
            at(x + wide, low),
            at(x + wide + lean, high),
            at(x + lean, high),
        ];
        let color = if k % 2 == 0 { YELLOW } else { BLACK };
        skin.face(corners, Vec3::NEG_Z, color);
    }
    // The mark that cameras in a crash hall look for: quarters of a disk.
    for (r, turned) in [(0.42, false), (0.2, true)] {
        for k in 0..32 {
            let quarter = (k / 8 + usize::from(turned)) % 2;
            let color = if quarter == 0 { 0xe8_e8_e2 } else { BLACK };
            let spoke = |k: usize| {
                let way = Vec2::from_angle(TAU * k as f32 / 32.0) * r;
                vec3(way.x, way.y - 0.25, z - (0.5 - r) * 0.01)
            };
            let middle = vec3(0.0, -0.25, z - (0.5 - r) * 0.01);
            let corners = [middle, spoke(k), spoke(k + 1), middle];
            skin.face(corners, Vec3::NEG_Z, color);
        }
    }
}

/// A barrier as along a motorway, wide at its foot.
fn barrier(skin: &mut Skin, half: Vec3) {
    let y = half.y;
    let profile = [
        (-half.x, -y),
        (half.x, -y),
        (half.x, -y + 0.1),
        (half.x * 0.5, -y + 0.34),
        (half.x * 0.36, y),
        (-half.x * 0.36, y),
        (-half.x * 0.5, -y + 0.34),
        (-half.x, -y + 0.1),
    ];
    // Drawn out along x and then turned to lie along z.
    let mut along = Skin::default();
    hull(&mut along, &profile, half.z, 0.03, CONCRETE);
    skin.append(along, |at| vec3(-at.z, at.y, at.x));
}

fn ramp(skin: &mut Skin, half: Vec3) {
    // Steel plate over beams.
    skin.block(Vec3::Y * (half.y - 0.03), half.with_y(0.03), 0x6c_72_78);
    let count = (half.z / 0.4) as i32;
    for k in 0..count {
        let z = -half.z + (k as f32 + 0.5) * 2.0 * half.z / count as f32;
        let at = vec3(0.0, half.y + 0.002, z);
        let color = if k % 4 == 0 { YELLOW } else { 0x5d_63_69 };
        skin.panel(
            at,
            Vec3::X * (half.x - 0.1),
            Vec3::Z * 0.035,
            Vec3::Y,
            color,
        );
    }
    for side in [-1.0, 1.0] {
        let x = side * (half.x - 0.06);
        skin.block(
            vec3(x, half.y - 0.2, 0.0),
            vec3(0.06, 0.16, half.z),
            0xb8_3a_1e,
        );
        skin.panel(
            vec3(side * (half.x - 0.09), half.y + 0.004, 0.0),
            Vec3::X * 0.05,
            Vec3::Z * half.z,
            Vec3::Y,
            0xe6_e4_dc,
        );
    }
    // What holds it up: posts from the ground, whose feet the ground hides.
    for side in [-1.0, 1.0] {
        let top = vec3(side * (half.x - 0.2), half.y - 0.3, 0.0);
        skin.rod(top, top - Vec3::Y * 3.4, 0.06, 0xb8_3a_1e);
    }
}

fn deck(skin: &mut Skin, half: Vec3) {
    skin.block(
        Vec3::Y * (half.y - 0.2),
        vec3(half.x, 0.2, half.z),
        CONCRETE,
    );
    // Asphalt on top, with lines at its edges.
    let y = half.y + 0.003;
    let count = (half.z / 2.0) as i32;
    for k in 0..count {
        let long = half.z / count as f32;
        let z = -half.z + (2 * k + 1) as f32 * long;
        let color = shade(0x50_54_59, 0.92 + 0.14 * noise(k, 5));
        let across = Vec3::X * half.x;
        skin.panel(vec3(0.0, y, z), across, Vec3::Z * long, Vec3::Y, color);
        if k % 2 == 0 {
            let at = vec3(0.0, y + 0.004, z);
            skin.panel(at, Vec3::X * 0.06, Vec3::Z * long * 0.7, Vec3::Y, YELLOW);
        }
    }
    for k in 0..12 {
        // The end of the road says so.
        let x = -half.x + (k as f32 + 0.5) * half.x / 6.0;
        let at = vec3(x, y + 0.004, half.z - 0.35);
        let color = if k % 2 == 0 { YELLOW } else { BLACK };
        skin.panel(at, Vec3::X * half.x / 12.0, Vec3::Z * 0.35, Vec3::Y, color);
        let at = vec3(x, half.y - 0.2, half.z + 0.004);
        skin.panel(at, Vec3::X * half.x / 12.0, Vec3::Y * 0.2, Vec3::Z, color);
    }
    // Columns, beams between them, and a wall behind.
    let bays = 6;
    for k in 0..=bays {
        let z = half.z - 0.6 - k as f32 * (2.0 * half.z - 1.2) / bays as f32;
        for side in [-1.0, 1.0] {
            let at = vec3(side * (half.x - 0.5), -0.2, z);
            skin.block(at, vec3(0.32, half.y - 0.2, 0.32), shade(CONCRETE, 0.94));
        }
        let at = vec3(0.0, half.y - 0.65, z);
        skin.block(at, vec3(half.x - 0.2, 0.28, 0.24), shade(CONCRETE, 0.9));
    }
    for side in [-1.0, 1.0] {
        for k in 0..18 {
            let z = -half.z + 0.6 + k as f32 * (half.z * 2.0 - 3.4) / 17.0;
            let foot = vec3(side * (half.x - 0.12), half.y, z);
            skin.rod(foot, foot + Vec3::Y * 0.75, 0.035, STEEL);
        }
        let long = half.z - 1.6;
        let at = vec3(side * (half.x - 0.12), half.y + 0.68, -1.4);
        skin.block(at, vec3(0.03, 0.14, long), shade(STEEL, 1.15));
    }
}

/// Weathered industrial concrete quarry terrace with poured strata, asphalt top, and hazard lip.
fn cliff(skin: &mut Skin, half: Vec3) {
    // Layered concrete/quarry-rock retaining courses from ground up to the top cap.
    let cap_h = 0.28;
    let body_h = (half.y * 2.0 - cap_h).max(0.4);
    let courses = ((body_h / 1.4).ceil() as usize).clamp(1, 9);
    let step_y = body_h / courses as f32;
    for r in 0..courses {
        let y_mid = -half.y + (r as f32 + 0.5) * step_y;
        let tone = 0.78 + 0.14 * noise(r as i32, 13);
        skin.block(
            vec3(0.0, y_mid, 0.0),
            vec3(half.x - 0.04, step_y * 0.5 - 0.015, half.z - 0.04),
            shade(CONCRETE, tone),
        );
        // Dark poured-concrete form seam between courses.
        if r > 0 {
            skin.block(
                vec3(0.0, -half.y + r as f32 * step_y, 0.0),
                vec3(half.x - 0.02, 0.025, half.z - 0.02),
                shade(0x46_4a_4e, 0.9),
            );
        }
    }
    // Vertical concrete buttress pilasters along both sides so the cliff reads architecturally.
    let ribs = ((half.z * 2.0 / 3.2).round() as usize).clamp(2, 6);
    for k in 0..ribs {
        let z = -half.z + 0.65 + k as f32 * (half.z * 2.0 - 1.3) / (ribs - 1).max(1) as f32;
        for side in [-1.0, 1.0] {
            skin.block(
                vec3(side * (half.x - 0.02), -cap_h * 0.5, z),
                vec3(0.08, body_h * 0.5, 0.22),
                shade(CONCRETE, 0.88),
            );
        }
    }
    // Heavy concrete top cap slab + weathered asphalt top surface.
    skin.block(
        vec3(0.0, half.y - cap_h * 0.5, 0.0),
        vec3(half.x, cap_h * 0.5, half.z),
        shade(CONCRETE, 1.02),
    );
    skin.panel(
        vec3(0.0, half.y + 0.004, 0.0),
        Vec3::X * (half.x - 0.18),
        Vec3::Z * (half.z - 0.22),
        Vec3::Y,
        0x52_56_5b,
    );
    // Yellow/black industrial safety hazard edge along the +z drop lip and camera-facing (-x) cap.
    let stripes = 10;
    for k in 0..stripes {
        let color = if k % 2 == 0 { YELLOW } else { BLACK };
        let x = -half.x + (k as f32 + 0.5) * (half.x * 2.0 / stripes as f32);
        skin.panel(
            vec3(x, half.y - cap_h * 0.5, half.z + 0.005),
            Vec3::X * (half.x / stripes as f32),
            Vec3::Y * (cap_h * 0.45),
            Vec3::Z,
            color,
        );
    }
    let side_stripes = ((half.z * 2.0 / 0.85).round() as usize).clamp(4, 16);
    for k in 0..side_stripes {
        let color = if k % 2 == 0 { YELLOW } else { BLACK };
        let z = -half.z + (k as f32 + 0.5) * (half.z * 2.0 / side_stripes as f32);
        skin.panel(
            vec3(-half.x - 0.005, half.y - cap_h * 0.5, z),
            Vec3::Z * (half.z / side_stripes as f32),
            Vec3::Y * (cap_h * 0.45),
            Vec3::NEG_X,
            color,
        );
    }
}

fn container(skin: &mut Skin, half: Vec3, seed: usize) {
    let color = [0x2b_5f_8c, 0x8c_38_2b][seed % 2];
    let ribs = |skin: &mut Skin, at: Vec3, along: Vec3, up: Vec3, out: Vec3, long: f32| {
        let count = (long / 0.14) as i32;
        for k in 0..count {
            let x = -long + (k as f32 + 0.5) * 2.0 * long / count as f32;
            let deep = if k % 2 == 0 { 0.0 } else { -0.035 };
            let wide = along * (long / count as f32);
            let tone = if k % 2 == 0 { 1.0 } else { 0.82 };
            skin.panel(
                at + along * x + out * deep,
                wide,
                up,
                out,
                shade(color, tone),
            );
        }
    };
    // What shows between the ribs, which lie at two depths.
    let inside = half - vec3(0.04, 0.035, 0.04);
    skin.block(Vec3::ZERO, inside, shade(color, 0.62));
    let up = Vec3::Y * (half.y - 0.12);
    for side in [-1.0, 1.0] {
        let out = Vec3::X * side;
        ribs(skin, out * half.x, Vec3::Z, up, out, half.z - 0.1);
        let out = Vec3::Z * side;
        ribs(skin, out * half.z, Vec3::X, up, out, half.x - 0.1);
        for x in [-1.0, 1.0] {
            let at = vec3(x * (half.x - 0.08), 0.0, side * (half.z - 0.08));
            skin.block(at, vec3(0.085, half.y, 0.085), shade(color, 0.75));
            let at = vec3(x * (half.x - 0.06), side * (half.y - 0.07), 0.0);
            skin.block(at, vec3(0.065, 0.07, half.z), shade(color, 0.75));
        }
    }
    let at = Vec3::Y * (half.y - 0.03);
    skin.panel(
        at,
        Vec3::X * half.x,
        Vec3::Z * half.z,
        Vec3::Y,
        shade(color, 1.1),
    );
}

fn barrel(skin: &mut Skin, long: f32, r: f32, seed: usize) {
    let color = [0xb8_2c_1c, 0x24_5c_9c, 0xd8_86_18][seed % 3];
    let dark = shade(color, 0.8);
    let outline = [
        (-long, 0.0, dark),
        (-long, r * 0.97, dark),
        (-long + 0.015, r, color),
        (-long * 0.36, r, color),
        (-long * 0.33, r * 1.035, color),
        (-long * 0.3, r, color),
        (long * 0.3, r, color),
        (long * 0.33, r * 1.035, color),
        (long * 0.36, r, color),
        (long - 0.015, r, color),
        (long, r * 0.97, dark),
        (long - 0.02, r * 0.93, dark),
        (long - 0.02, 0.0, dark),
    ];
    turned(skin, Vec3::ZERO, Vec3::X, 20, &outline);
    let cap = [
        (0.0, 0.035, STEEL),
        (0.014, 0.035, STEEL),
        (0.014, 0.0, STEEL),
    ];
    turned(skin, vec3(long - 0.02, r * 0.6, 0.0), Vec3::X, 8, &cap);
}

fn tire(skin: &mut Skin, long: f32, r: f32) {
    let outline = [
        (-long * 0.7, r * 0.6, RUBBER),
        (-long, r * 0.72, 0x2a_2b_2e),
        (-long * 0.92, r * 0.93, RUBBER),
        (-long * 0.6, r, RUBBER),
        (long * 0.6, r, RUBBER),
        (long * 0.92, r * 0.93, 0x2a_2b_2e),
        (long, r * 0.72, RUBBER),
        (long * 0.7, r * 0.6, 0x12_12_14),
        (-long * 0.7, r * 0.6, 0x12_12_14),
    ];
    turned(skin, Vec3::ZERO, Vec3::X, 20, &outline);
}

fn crate_(skin: &mut Skin, half: Vec3) {
    const WOOD: u32 = 0xb1_84_50;
    let inner = half - Vec3::splat(0.03);
    for (axis, u, v) in [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
    ] {
        let size = |way: Vec3| way.dot(inner);
        for side in [-1.0, 1.0] {
            let out = axis * side;
            for k in 0..4 {
                let off = (k as f32 - 1.5) * size(v) / 2.0;
                let at = out * size(axis) + v * off;
                let color = shade(WOOD, 0.85 + 0.25 * noise(k, (side * 3.0) as i32 + 7));
                skin.panel(at, u * size(u), v * (size(v) / 4.0 - 0.006), out, color);
            }
            for edge in [-1.0, 1.0] {
                let at = out * (size(axis) + 0.015) + u * edge * (size(u) - 0.05);
                let color = shade(WOOD, 0.75);
                skin.brick(at, u * 0.065, v * size(v), axis * 0.016, color);
            }
        }
    }
}

/// The plate of the press, with its ram.
fn plate(skin: &mut Skin, half: Vec3) {
    skin.block(Vec3::Y * (0.12 - half.y), half.with_y(0.12), 0x5e_65_6c);
    skin.block(
        Vec3::Y * 0.1,
        half * vec3(0.8, 0.0, 0.8) + Vec3::Y * 0.2,
        0xc2_40_20,
    );
    for z in [-1.0, 0.0, 1.0] {
        let at = vec3(0.0, 0.12, z * half.z * 0.55);
        skin.block(at, vec3(half.x * 0.98, 0.17, 0.12), 0x9c_32_18);
    }
    let count = 14;
    for k in 0..count {
        let z = -half.z + (k as f32 + 0.5) * 2.0 * half.z / count as f32;
        let color = if k % 2 == 0 { YELLOW } else { BLACK };
        for side in [-1.0, 1.0] {
            let at = vec3(side * (half.x + 0.003), 0.12 - half.y, z);
            let out = Vec3::X * side;
            skin.panel(
                at,
                Vec3::Z * half.z / count as f32,
                Vec3::Y * 0.12,
                out,
                color,
            );
        }
    }
    for x in [-0.5, 0.5] {
        let foot = vec3(x * half.x, 0.2, 0.0);
        skin.rod(foot, foot + Vec3::Y * 4.4, 0.13, 0xc9_ce_d2);
    }
}
