//! A street in a suburb: its ground, its houses, and what stands along it.

use std::f32::consts::{FRAC_PI_4, TAU};

use bevy::math::{Vec2, Vec3, vec3};

use super::{
    super::{
        semi::shape::{cloud, hull, noise, shade, turned},
        truck::mesh::Skin,
    },
    machine::sphere,
};
use crate::{
    games::crash::{BACK, CROSS, CROSSING, FAR, HOMES, ROAD, Thing, WALK, YARD},
    scene::Shape,
};

const GRASS: u32 = 0x4c_62_35;
const ASPHALT: u32 = 0x4c_50_55;
const WALKWAY: u32 = 0xb4_b0_a6;
const KERB: u32 = 0x9c_9a_93;
const LINE: u32 = 0xdc_dc_d6;
const YELLOW: u32 = 0xe2_ae_22;
const STEEL: u32 = 0x9a_a2_a9;
const WHITE: u32 = 0xe8_e8_e4;
const ORANGE: u32 = 0xea_5a_12;
const BLACK: u32 = 0x1b_1d_20;
const RED: u32 = 0xb8_1a_1c;
const WOOD: u32 = 0x94_6c_42;
const LEAF: u32 = 0x3a_52_2a;

fn flat(skin: &mut Skin, low: (f32, f32), high: (f32, f32), y: f32, color: u32) {
    let (low, high) = (Vec2::from(low), Vec2::from(high));
    let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
    skin.panel(
        vec3(middle.x, y, middle.y),
        Vec3::X * half.x,
        Vec3::Z * half.y,
        Vec3::Y,
        color,
    );
}

/// Tiles a rectangle, each corner of a tile in a shade of its own.
fn blotch(
    skin: &mut Skin,
    low: (f32, f32),
    high: (f32, f32),
    y: f32,
    cell: f32,
    tone: impl Fn(Vec2) -> u32,
) {
    let (low, high) = (Vec2::from(low), Vec2::from(high));
    let cells = ((high - low) / cell).ceil();
    for i in 0..cells.x as i32 {
        for k in 0..cells.y as i32 {
            let from = low + Vec2::new(i as f32, k as f32) * cell;
            let to = (from + cell).min(high);
            flat(skin, from.into(), to.into(), y, 0);
            skin.blend([
                tone(from),
                tone(Vec2::new(to.x, from.y)),
                tone(to),
                tone(Vec2::new(from.x, to.y)),
            ]);
        }
    }
}

pub fn ground() -> Skin {
    let mut skin = Skin::default();
    let (start, end) = (BACK - 40.0, FAR + 60.0);
    let grass = |at: Vec2| {
        // Mown in stripes.
        let mown = if (at.x / 1.6).floor() as i32 % 2 == 0 {
            1.05
        } else {
            0.96
        };
        shade(
            GRASS,
            mown * (0.8 + 0.22 * cloud(at, 14.0) + 0.14 * cloud(at, 2.7)),
        )
    };
    for side in [-1.0, 1.0] {
        let (a, b) = if side < 0.0 {
            (-90.0, -ROAD)
        } else {
            (ROAD, 90.0)
        };
        for (from, to) in [(start, CROSSING - CROSS), (CROSSING + CROSS, end)] {
            blotch(&mut skin, (a, from), (b, to), 0.0, 3.2, grass);
        }
    }
    let tar = |at: Vec2| shade(ASPHALT, 0.88 + 0.16 * cloud(at, 9.0) + 0.1 * cloud(at, 1.9));
    blotch(&mut skin, (-ROAD, start), (ROAD, end), 0.0, 2.1, tar);
    for (a, b) in [(-90.0, -ROAD), (ROAD, 90.0)] {
        let (from, to) = (CROSSING - CROSS, CROSSING + CROSS);
        blotch(&mut skin, (a, from), (b, to), 0.0, 2.1, tar);
    }
    // Patches where somebody dug.
    for k in 0..14 {
        let at = Vec2::new((noise(k, 3) - 0.5) * 6.4, BACK + noise(k, 9) * (FAR - BACK));
        let half = Vec2::new(0.4 + noise(k, 4), 0.5 + 1.6 * noise(k, 5));
        let (low, high) = (at - half, at + half);
        let color = shade(ASPHALT, 0.72 + 0.1 * noise(k, 6));
        flat(&mut skin, low.into(), high.into(), 0.003, color);
    }
    for (from, to) in [(start, CROSSING - CROSS), (CROSSING + CROSS, end)] {
        for side in [-1.0_f32, 1.0] {
            let edge = |a: f32, b: f32| ((side * a).min(side * b), (side * a).max(side * b));
            // A line, the kerb with its gutter, and a sidewalk in slabs.
            let (a, b) = edge(ROAD - 0.42, ROAD - 0.32);
            flat(&mut skin, (a, from), (b, to), 0.006, shade(LINE, 0.92));
            let (a, b) = edge(ROAD - 0.2, ROAD + 0.12);
            flat(&mut skin, (a, from), (b, to), 0.01, KERB);
            let (a, b) = edge(WALK - 1.4, WALK);
            let count = ((to - from) / 1.4) as i32;
            for k in 0..count {
                let z = from + k as f32 * 1.4;
                let color = shade(WALKWAY, 0.92 + 0.12 * noise(k, side as i32 + 40));
                flat(&mut skin, (a, z + 0.02), (b, z + 1.38), 0.012, color);
            }
        }
        // Dashes down the middle.
        let count = ((to - from) / 6.0) as i32;
        for k in 0..count {
            let z = from + 1.2 + k as f32 * 6.0;
            flat(&mut skin, (-0.06, z), (0.06, z + 2.8), 0.006, YELLOW);
        }
    }
    for side in [-1.0, 1.0] {
        // Lines to stop at, and stripes to walk on.
        let z = CROSSING + side * (CROSS + 1.0);
        let lane = -side * ROAD / 2.0;
        let half = ROAD / 2.0 - 0.35;
        for k in 0..11 {
            let x = -ROAD + 0.55 + k as f32 * 0.73;
            let (low, high) = (z - 0.75, z + 0.75);
            flat(&mut skin, (x, low), (x + 0.4, high), 0.007, LINE);
        }
        let z = z + side * 1.6;
        let (low, high) = ((lane - half, z - 0.15), (lane + half, z + 0.15));
        flat(&mut skin, low, high, 0.007, LINE);
    }
    for (k, z) in HOMES.into_iter().enumerate() {
        for side in [-1.0_f32, 1.0] {
            // A drive up to the garage, and a path to the door.
            let (a, b) = (side * (ROAD - 0.1), side * (YARD + 0.3));
            let (a, b) = (a.min(b), a.max(b));
            let color = shade(0xa6_a2_9a, 0.95 + 0.1 * noise(k as i32, side as i32 + 5));
            flat(&mut skin, (a, z + 1.2), (b, z + 4.4), 0.016, color);
            let (a, b) = (side * WALK, side * YARD);
            let (a, b) = (a.min(b), a.max(b));
            for j in 0..8 {
                let x = a + (j as f32 + 0.5) * (b - a) / 8.0;
                let half = (b - a) / 16.0 - 0.05;
                flat(
                    &mut skin,
                    (x - half, z - 1.95),
                    (x + half, z - 1.05),
                    0.014,
                    shade(0x9a_72_5c, 0.9 + 0.2 * noise(j, k as i32)),
                );
            }
        }
    }
    // Big trees behind the houses and between them, out of the way of cars.
    for k in 0..64 {
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let z = start + 6.0 + (end - start - 12.0) * k as f32 / 64.0 + noise(k, 71) * 2.0;
        if (z - CROSSING).abs() < CROSS + 4.0 {
            continue;
        }
        let x = side * (29.0 + 11.0 * noise(k, 12));
        tree(&mut skin, vec3(x, 0.0, z), 4.2 + 2.6 * noise(k, 33), k);
    }
    for (k, z) in [17.0_f32, 35.0, 54.5, 73.0, 91.0, 109.0]
        .into_iter()
        .enumerate()
    {
        for side in [-1.0, 1.0] {
            let k = k as i32 * 2 + side as i32;
            let x = side * (18.0 + 2.5 * noise(k, 6));
            tree(&mut skin, vec3(x, 0.0, z), 3.4 + 1.6 * noise(k, 7), k + 90);
        }
    }
    skin
}

/// Leaves in clumps around `at`.
fn crown(skin: &mut Skin, at: Vec3, size: f32, clumps: i32, seed: i32) {
    for k in 0..clumps {
        let way = vec3(
            noise(seed + k, 1) - 0.5,
            noise(seed + k, 2) - 0.4,
            noise(seed + k, 3) - 0.5,
        );
        let off = way * size * vec3(1.35, 0.95, 1.35);
        let r = size * (0.42 + 0.22 * noise(seed + k, 4));
        let tone = 0.72 + 0.5 * noise(seed + k, 5) + way.y * 0.4;
        sphere(skin, at + off, vec3(r, r * 0.84, r), 8, shade(LEAF, tone));
    }
}

fn tree(skin: &mut Skin, foot: Vec3, size: f32, seed: i32) {
    let bark = 0x5e_4a_36;
    let top = foot + Vec3::Y * size * 0.8;
    skin.rod(foot - Vec3::Y * 0.1, top, size * 0.055, bark);
    for k in 0..3 {
        let way = Vec2::from_angle(TAU * (k as f32 / 3.0 + noise(seed, k)));
        let to = foot + vec3(way.x * 0.36, 1.1, way.y * 0.36) * size;
        skin.rod(foot + Vec3::Y * size * 0.55, to, size * 0.026, bark);
    }
    crown(
        skin,
        foot + Vec3::Y * size * 1.25,
        size * 0.85,
        15,
        seed * 31,
    );
}

/// Letters of straight strokes, on a grid of four by six.
fn letter(which: char) -> &'static [&'static [(f32, f32)]] {
    match which {
        'S' => &[&[
            (4.0, 5.0),
            (3.0, 6.0),
            (1.0, 6.0),
            (0.0, 5.0),
            (0.0, 4.0),
            (4.0, 2.0),
            (4.0, 1.0),
            (3.0, 0.0),
            (1.0, 0.0),
            (0.0, 1.0),
        ]],
        'T' => &[&[(0.0, 6.0), (4.0, 6.0)], &[(2.0, 6.0), (2.0, 0.0)]],
        'O' | '0' => &[&[
            (1.0, 0.0),
            (0.0, 1.0),
            (0.0, 5.0),
            (1.0, 6.0),
            (3.0, 6.0),
            (4.0, 5.0),
            (4.0, 1.0),
            (3.0, 0.0),
            (1.0, 0.0),
        ]],
        'P' => &[&[
            (0.0, 0.0),
            (0.0, 6.0),
            (3.0, 6.0),
            (4.0, 5.0),
            (4.0, 4.0),
            (3.0, 3.0),
            (0.0, 3.0),
        ]],
        'E' => &[
            &[(4.0, 6.0), (0.0, 6.0), (0.0, 0.0), (4.0, 0.0)],
            &[(0.0, 3.0), (3.0, 3.0)],
        ],
        'D' => &[&[
            (0.0, 0.0),
            (0.0, 6.0),
            (2.6, 6.0),
            (4.0, 4.6),
            (4.0, 1.4),
            (2.6, 0.0),
            (0.0, 0.0),
        ]],
        'L' => &[&[(0.0, 6.0), (0.0, 0.0), (4.0, 0.0)]],
        'I' => &[&[(2.0, 6.0), (2.0, 0.0)]],
        'M' => &[&[(0.0, 0.0), (0.0, 6.0), (2.0, 2.6), (4.0, 6.0), (4.0, 0.0)]],
        'B' => &[
            &[
                (0.0, 0.0),
                (0.0, 6.0),
                (3.0, 6.0),
                (4.0, 5.0),
                (4.0, 4.0),
                (3.0, 3.2),
                (0.0, 3.2),
            ],
            &[(3.0, 3.2), (4.0, 2.2), (4.0, 1.0), (3.0, 0.0), (0.0, 0.0)],
        ],
        'A' => &[
            &[(0.0, 0.0), (2.0, 6.0), (4.0, 0.0)],
            &[(0.7, 2.0), (3.3, 2.0)],
        ],
        'G' => &[&[
            (4.0, 5.0),
            (3.0, 6.0),
            (1.0, 6.0),
            (0.0, 5.0),
            (0.0, 1.0),
            (1.0, 0.0),
            (3.0, 0.0),
            (4.0, 1.0),
            (4.0, 2.8),
            (2.3, 2.8),
        ]],
        '3' => &[&[
            (0.0, 6.0),
            (4.0, 6.0),
            (2.0, 3.6),
            (4.0, 2.4),
            (4.0, 1.0),
            (3.0, 0.0),
            (1.0, 0.0),
            (0.0, 1.0),
        ]],
        '2' => &[&[
            (0.0, 5.0),
            (1.0, 6.0),
            (3.0, 6.0),
            (4.0, 5.0),
            (4.0, 4.0),
            (0.0, 0.0),
            (4.0, 0.0),
        ]],
        't' => &[
            &[(1.5, 5.6), (1.5, 1.0), (2.3, 0.0), (3.4, 0.0)],
            &[(0.4, 4.0), (3.2, 4.0)],
        ],
        'N' => &[&[(0.0, 0.0), (0.0, 6.0), (4.0, 0.0), (4.0, 6.0)]],
        'W' => &[&[(0.0, 6.0), (1.0, 0.0), (2.0, 4.0), (3.0, 0.0), (4.0, 6.0)]],
        _ => &[],
    }
}

/// Writes on a face around `at`, whose text runs along `right`, `high` meters tall.
pub fn write(skin: &mut Skin, text: &str, at: Vec3, right: Vec3, high: f32, color: u32) {
    let grain = high / 6.0;
    let step = grain * 5.6;
    let long = step * text.len() as f32 - grain * 1.6;
    let out = right.cross(Vec3::Y);
    for (k, which) in text.chars().enumerate() {
        let from = at - right * (long / 2.0 - step * k as f32) - Vec3::Y * high / 2.0;
        let spot = |(x, y): (f32, f32)| from + (right * x + Vec3::Y * y) * grain;
        for line in letter(which) {
            for pair in line.windows(2) {
                let (a, b) = (spot(pair[0]), spot(pair[1]));
                let half = (b - a) / 2.0;
                let way = half.normalize_or_zero();
                let wide = out.cross(way) * grain * 0.42;
                let long = half + way * grain * 0.4;
                skin.panel((a + b) / 2.0, long, wide, out, color);
            }
        }
    }
}

/// A flat plate with `count` corners, seen from both sides along z.
fn plate(skin: &mut Skin, r: f32, z: f32, out: f32, count: usize, color: u32) {
    let corner = |k: usize| {
        let way = Vec2::from_angle(TAU * k as f32 / count as f32 + FRAC_PI_4 / 2.0) * r;
        vec3(way.x, way.y, z)
    };
    let middle = Vec3::Z * z;
    for k in 0..count {
        let corners = [middle, corner(k), corner(k + 1), middle];
        skin.face(corners, Vec3::Z * out, color);
    }
}

pub fn thing(skin: &mut Skin, thing: Thing, shape: Shape, at: Vec3, seed: usize) {
    let half = shape.half_extents();
    let k = seed as i32;
    match thing {
        Thing::Post => {
            // A channel of galvanized steel, with holes all the way up.
            skin.block(
                Vec3::Z * -0.012,
                vec3(0.026, half.y, 0.004),
                shade(STEEL, 0.86),
            );
            for side in [-1.0, 1.0] {
                let at = vec3(side * 0.03, 0.0, 0.006);
                skin.block(at, vec3(0.005, half.y, 0.02), STEEL);
            }
            let count = (half.y * 2.0 / 0.075) as i32;
            for k in 0..count {
                let y = -half.y + (k as f32 + 0.5) * 0.075;
                for z in [-0.0165, -0.0075] {
                    let out = Vec3::Z * if z < -0.01 { -1.0 } else { 1.0 };
                    let (u, v) = (Vec3::X * 0.007, Vec3::Y * 0.007);
                    skin.panel(vec3(0.0, y, z), u, v, out, BLACK);
                }
            }
        }
        Thing::Stop => {
            let r = half.x / (FRAC_PI_4 / 2.0).cos();
            let z = half.z * 0.5;
            plate(skin, r, z, 1.0, 8, WHITE);
            plate(skin, r * 0.94, z + 0.002, 1.0, 8, RED);
            plate(skin, r, -z, -1.0, 8, shade(STEEL, 0.9));
            let at = Vec3::Z * (z + 0.004);
            write(skin, "STOP", at, Vec3::X, half.x * 0.62, WHITE);
        }
        Thing::Limit => {
            let z = half.z * 0.5;
            skin.block(Vec3::ZERO, half.with_z(z), WHITE);
            let frame = Vec2::new(half.x - 0.022, half.y - 0.022);
            for side in [-1.0, 1.0] {
                let (up, out) = (vec3(0.0, side * frame.y, z + 0.002), Vec3::Z);
                skin.panel(up, Vec3::X * frame.x, Vec3::Y * 0.006, out, BLACK);
                let at = vec3(side * frame.x, 0.0, z + 0.002);
                skin.panel(at, Vec3::X * 0.006, Vec3::Y * frame.y, out, BLACK);
            }
            let line = |y: f32| vec3(0.0, y, z + 0.003);
            write(skin, "SPEED", line(0.25), Vec3::X, 0.095, BLACK);
            write(skin, "LIMIT", line(0.12), Vec3::X, 0.095, BLACK);
            write(skin, "30", line(-0.14), Vec3::X, 0.27, BLACK);
        }
        Thing::Plate => skin.block(Vec3::ZERO, half, 0x1c_6a_3a),
        Thing::MailPost => {
            let color = shade(WHITE, 0.94);
            skin.block(Vec3::ZERO, half, color);
            let top = vec3(0.0, half.y, 0.0);
            skin.block(top + Vec3::Z * 0.06, vec3(0.05, 0.02, 0.2), color);
            skin.rod(
                vec3(0.0, half.y - 0.26, 0.04),
                top + Vec3::Z * 0.2,
                0.022,
                color,
            );
        }
        Thing::Mailbox => mailbox(skin, half, k),
        Thing::Bin => bin(skin, half, k),
        Thing::Drum => {
            // Its axle, x, points up.
            let (h, r) = match shape {
                Shape::Wheel(half, r) => (half, r),
                _ => return,
            };
            let outline = [
                (-h, r * 1.28, BLACK),
                (-h + 0.06, r * 1.28, BLACK),
                (-h + 0.07, r, ORANGE),
                (-h * 0.55, r * 0.97, WHITE),
                (-h * 0.25, r * 0.95, ORANGE),
                (h * 0.02, r * 0.93, WHITE),
                (h * 0.32, r * 0.91, ORANGE),
                (h * 0.55, r * 0.89, WHITE),
                (h * 0.8, r * 0.87, ORANGE),
                (h * 0.94, r * 0.84, ORANGE),
                (h, r * 0.7, ORANGE),
                (h, 0.0, ORANGE),
            ];
            turned(skin, Vec3::ZERO, Vec3::X, 22, &outline);
            skin.brick(
                vec3(h + 0.05, 0.0, 0.0),
                Vec3::X * 0.05,
                Vec3::Y * 0.09,
                Vec3::Z * 0.02,
                ORANGE,
            );
        }
        Thing::Cone => {
            let h = half.x.max(0.35);
            let outline = [
                (-h + 0.03, 0.15, ORANGE),
                (-h + 0.05, 0.14, ORANGE),
                (h * 0.05, 0.085, WHITE),
                (h * 0.4, 0.062, ORANGE),
                (h * 0.55, 0.052, WHITE),
                (h * 0.75, 0.04, ORANGE),
                (h, 0.026, ORANGE),
                (h, 0.0, BLACK),
            ];
            turned(skin, Vec3::ZERO, Vec3::X, 18, &outline);
            skin.block(
                Vec3::X * (-h + 0.015),
                vec3(0.015, 0.19, 0.19),
                shade(ORANGE, 0.8),
            );
        }
        Thing::Barricade => barricade(skin, half),
        Thing::Hydrant => hydrant(skin, half.x.max(0.36)),
        Thing::LampPost => {
            let color = 0x5b_62_68;
            let y = half.y;
            turned(
                skin,
                Vec3::ZERO,
                Vec3::Y,
                14,
                &[
                    (-y, 0.14, color),
                    (-y + 0.08, 0.14, color),
                    (-y + 0.12, 0.1, color),
                    (-y + 0.7, 0.085, color),
                    (y, 0.05, color),
                    (y, 0.0, color),
                ],
            );
        }
        Thing::Lamp => {
            // The arm comes from the post at one end, which side the street is on tells.
            let side = -at.x.signum();
            let color = 0x5b_62_68;
            let foot = vec3(-side * 0.5, -0.1, 0.0);
            skin.tube(
                &[
                    foot,
                    vec3(-side * 0.42, 0.02, 0.0),
                    vec3(side * 0.12, 0.045, 0.0),
                ],
                0.032,
                color,
            );
            skin.block(vec3(side * 0.38, 0.03, 0.0), vec3(0.27, 0.045, 0.12), color);
            skin.block(
                vec3(side * 0.4, -0.022, 0.0),
                vec3(0.2, 0.012, 0.09),
                0xf4_ee_d8,
            );
        }
        Thing::Fence => {
            let color = shade(WHITE, 0.97);
            for y in [-0.2, 0.2] {
                skin.block(vec3(0.0, y, -0.012), vec3(half.x, 0.035, 0.012), color);
            }
            let count = 11;
            for k in 0..count {
                let x = -half.x + (k as f32 + 0.5) * 2.0 * half.x / count as f32;
                let at = vec3(x, -0.03, 0.01);
                let (wide, high) = (0.036, half.y - 0.04);
                skin.block(at, vec3(wide, high, 0.009), color);
                let top = at + Vec3::Y * high;
                for out in [-1.0, 1.0] {
                    let z = Vec3::Z * 0.009 * out;
                    let peak = top + Vec3::Y * 0.05 + z;
                    let corners = [
                        top - Vec3::X * wide + z,
                        top + Vec3::X * wide + z,
                        peak,
                        peak,
                    ];
                    skin.face(corners, Vec3::Z * out, color);
                }
            }
            for side in [-1.0, 1.0] {
                let at = vec3(side * (half.x - 0.04), 0.0, -0.05);
                skin.block(at, vec3(0.04, half.y, 0.035), color);
            }
        }
        Thing::Cart => cart(skin, half),
        Thing::Bagel => {
            let (h, r) = match shape {
                Shape::Wheel(half, r) => (half, r),
                _ => return,
            };
            let crust = shade([0xc0_7a_30, 0xb0_66_22, 0xd0_94_48][seed % 3], 1.0);
            let ring: Vec<_> = (0..=10)
                .map(|k| {
                    let way = Vec2::from_angle(TAU * k as f32 / 10.0);
                    (way.x * h, r * 0.62 + way.y * r * 0.38, crust)
                })
                .collect();
            turned(skin, Vec3::ZERO, Vec3::X, 16, &ring);
            for j in 0..14 {
                // Seeds.
                let way = Vec2::from_angle(TAU * noise(j, 2)) * r * (0.45 + 0.35 * noise(j, 4));
                let at = vec3(h * 0.97, way.x, way.y);
                skin.brick(
                    at,
                    Vec3::X * 0.002,
                    Vec3::Y * 0.004,
                    Vec3::Z * 0.0022,
                    0xf0_e2_b8,
                );
            }
        }
        Thing::News => {
            let blue = 0x1c_4f_9a;
            skin.block(Vec3::Y * 0.12, half - vec3(0.0, 0.14, 0.0), blue);
            skin.block(
                vec3(0.0, 0.3, half.z),
                vec3(half.x * 0.8, 0.2, 0.012),
                0x9f_c0_d4,
            );
            skin.block(vec3(0.0, 0.27, half.z), vec3(0.14, 0.14, 0.015), WHITE);
            let at = vec3(0.0, -0.05, half.z + 0.004);
            write(skin, "NEWS", at, Vec3::X, 0.09, WHITE);
            for x in [-1.0, 1.0] {
                let at = vec3(x * half.x * 0.8, -half.y + 0.13, 0.0);
                skin.block(at, vec3(0.025, 0.13, half.z * 0.8), BLACK);
            }
        }
        Thing::Bench => bench(skin, half),
        Thing::Sapling => sapling(skin, half.x.max(1.3), k),
        Thing::Gnome => gnome(skin),
        Thing::Pumpkin => {
            let (h, r) = match shape {
                Shape::Wheel(half, r) => (half, r),
                _ => return,
            };
            for k in 0..9 {
                let way = Vec2::from_angle(TAU * k as f32 / 9.0) * r * 0.42;
                sphere(
                    skin,
                    vec3(0.0, way.x, way.y),
                    vec3(h * 0.94, r * 0.56, r * 0.56),
                    10,
                    shade(0xe0_72_12, 0.92 + 0.08 * (k % 2) as f32),
                );
            }
            skin.rod(
                Vec3::X * h * 0.7,
                vec3(h * 1.4, 0.03, 0.02),
                0.018,
                0x5c_70_2c,
            );
        }
        Thing::House => house(skin, half, -at.x.signum(), k),
    }
}

fn mailbox(skin: &mut Skin, half: Vec3, k: i32) {
    let color = [0x1e_22_26, 0x8a_92_98, 0x24_3f_6e][(k % 3) as usize];
    // An arch, drawn along z.
    let arch: Vec<Vec2> = (0..=8)
        .map(|k| {
            let way = Vec2::from_angle(std::f32::consts::PI * k as f32 / 8.0);
            Vec2::new(way.x * half.x, half.y - half.x + way.y * half.x)
        })
        .chain([Vec2::new(-half.x, -half.y), Vec2::new(half.x, -half.y)])
        .collect();
    let count = arch.len();
    for k in 0..count {
        let (a, b) = (arch[k], arch[(k + 1) % count]);
        let out = ((a + b) / 2.0).extend(0.0);
        let at = |p: Vec2, z: f32| p.extend(z);
        let corners = [at(a, -half.z), at(b, -half.z), at(b, half.z), at(a, half.z)];
        skin.face(corners, out, color);
        for side in [-1.0, 1.0] {
            let z = side * half.z;
            let corners = [Vec3::Z * z, at(a, z), at(b, z), Vec3::Z * z];
            skin.face(corners, Vec3::Z * side, shade(color, 1.25));
        }
    }
    let front = half.z + 0.008;
    skin.block(
        vec3(0.0, half.y * 0.55, front),
        vec3(0.02, 0.012, 0.01),
        STEEL,
    );
    skin.block(
        vec3(half.x + 0.006, 0.06, 0.05),
        vec3(0.004, 0.1, 0.012),
        RED,
    );
    skin.block(
        vec3(half.x + 0.006, 0.14, 0.08),
        vec3(0.005, 0.028, 0.045),
        RED,
    );
}

fn bin(skin: &mut Skin, half: Vec3, k: i32) {
    let color = [0x2c_4a_34, 0x2a_3d_5c, 0x3a_3d_40][(k % 3) as usize];
    let (low, high) = (-half.y + 0.06, half.y - 0.1);
    // Narrower at its foot.
    let foot = vec3(half.x * 0.78, low, half.z * 0.76);
    let rim = vec3(half.x * 0.96, high, half.z * 0.94);
    let corner = |at: Vec3, x: f32, z: f32| vec3(at.x * x, at.y, at.z * z);
    for (a, b) in [
        ((-1.0, 1.0), (1.0, 1.0)),
        ((1.0, 1.0), (1.0, -1.0)),
        ((1.0, -1.0), (-1.0, -1.0)),
        ((-1.0, -1.0), (-1.0, 1.0)),
    ] {
        let corners = [
            corner(foot, a.0, a.1),
            corner(foot, b.0, b.1),
            corner(rim, b.0, b.1),
            corner(rim, a.0, a.1),
        ];
        let out = vec3(a.0 + b.0, 0.0, a.1 + b.1);
        skin.face(corners, out, color);
    }
    skin.block(
        Vec3::Y * high,
        vec3(half.x, 0.02, half.z),
        shade(color, 0.8),
    );
    let lid = [
        (-half.z, high + 0.02),
        (half.z + 0.02, high + 0.02),
        (half.z, high + 0.06),
        (-half.z * 0.4, half.y),
        (-half.z, half.y - 0.02),
    ];
    hull(skin, &lid, half.x * 1.02, 0.012, shade(color, 1.2));
    skin.rod(
        vec3(-half.x * 0.8, high + 0.02, -half.z - 0.05),
        vec3(half.x * 0.8, high + 0.02, -half.z - 0.05),
        0.016,
        BLACK,
    );
    for side in [-1.0, 1.0] {
        let hub = vec3(side * half.x * 0.86, -half.y + 0.1, -half.z * 0.8);
        turned(
            skin,
            hub - Vec3::X * 0.025,
            Vec3::X,
            14,
            &[
                (0.0, 0.0, STEEL),
                (0.0, 0.1, BLACK),
                (0.05, 0.1, BLACK),
                (0.05, 0.0, STEEL),
            ],
        );
    }
    // The town's arrows, more or less.
    skin.panel(
        vec3(0.0, 0.08, half.z * 0.88),
        Vec3::X * 0.09,
        vec3(0.0, 0.09, 0.01),
        Vec3::Z,
        shade(WHITE, 0.85),
    );
}

fn barricade(skin: &mut Skin, half: Vec3) {
    for (y, high) in [(half.y - 0.11, 0.11), (0.02, 0.09)] {
        skin.block(vec3(0.0, y, 0.0), vec3(half.x, high, 0.014), WHITE);
        // Stripes that lean.
        let count = 9;
        let wide = 2.0 * half.x / count as f32;
        for k in (0..count).step_by(2) {
            let x = -half.x + k as f32 * wide;
            for out in [-1.0, 1.0] {
                let z = 0.0155 * out;
                let at = |x: f32, y: f32| vec3(x.clamp(-half.x, half.x), y, z);
                let corners = [
                    at(x, y - high),
                    at(x + wide, y - high),
                    at(x + wide + high, y + high),
                    at(x + high, y + high),
                ];
                skin.face(corners, Vec3::Z * out, ORANGE);
            }
        }
    }
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            let top = vec3(x * half.x * 0.82, half.y - 0.04, z * 0.02);
            let foot = vec3(x * half.x * 0.82, -half.y, z * half.z);
            skin.rod(top, foot, 0.022, STEEL);
        }
        let at = vec3(x * half.x * 0.82, half.y, 0.0);
        skin.block(at + Vec3::Y * 0.04, vec3(0.05, 0.04, 0.03), YELLOW);
        sphere(
            skin,
            at + Vec3::Y * 0.13,
            vec3(0.06, 0.06, 0.03),
            10,
            0xf0_8a_12,
        );
    }
}

fn hydrant(skin: &mut Skin, h: f32) {
    // Its axle, x, points up.
    let outline = [
        (-h, 0.15, RED),
        (-h + 0.05, 0.15, RED),
        (-h + 0.05, 0.1, RED),
        (h * 0.2, 0.1, RED),
        (h * 0.22, 0.13, RED),
        (h * 0.36, 0.13, RED),
        (h * 0.38, 0.115, shade(WHITE, 0.95)),
        (h * 0.62, 0.095, shade(WHITE, 0.95)),
        (h * 0.8, 0.05, shade(WHITE, 0.95)),
        (h * 0.82, 0.028, STEEL),
        (h * 0.95, 0.028, STEEL),
        (h * 0.95, 0.0, STEEL),
    ];
    turned(skin, Vec3::ZERO, Vec3::X, 20, &outline);
    for (way, r, long) in [
        (Vec3::Y, 0.05, 0.17),
        (Vec3::NEG_Y, 0.05, 0.17),
        (Vec3::Z, 0.068, 0.18),
        (Vec3::NEG_Z, 0.068, 0.13),
    ] {
        let cap = [
            (0.05, r, RED),
            (long - 0.05, r, shade(WHITE, 0.95)),
            (long - 0.05, r * 1.25, shade(WHITE, 0.95)),
            (long, r * 1.25, shade(WHITE, 0.95)),
            (long, 0.02, STEEL),
            (long + 0.025, 0.02, STEEL),
            (long + 0.025, 0.0, STEEL),
        ];
        turned(skin, Vec3::X * h * 0.02, way, 14, &cap);
    }
}

fn cart(skin: &mut Skin, half: Vec3) {
    let teal = 0x1f_6f_78;
    skin.block(
        Vec3::Y * 0.06,
        vec3(half.x - 0.02, half.y - 0.2, half.z - 0.02),
        teal,
    );
    skin.block(
        Vec3::Y * (half.y - 0.02),
        vec3(half.x + 0.02, 0.02, half.z + 0.04),
        WOOD,
    );
    // Panels, and what it sells.
    for side in [-1.0, 1.0] {
        let x = side * (half.x - 0.016);
        skin.block(
            vec3(x, 0.06, 0.0),
            vec3(0.006, 0.19, half.z - 0.1),
            shade(WHITE, 0.95),
        );
        let at = vec3(side * (half.x - 0.006), 0.06, 0.0);
        let right = Vec3::NEG_Z * side;
        write(skin, "BAGELS", at, right, 0.2, 0x008c_3a16);
        for z in [-1.0, 1.0] {
            let hub = vec3(side * (half.x - 0.05), -half.y + 0.19, z * half.z * 0.62);
            turned(
                skin,
                hub - Vec3::X * 0.03,
                Vec3::X,
                18,
                &[
                    (0.0, 0.0, STEEL),
                    (0.0, 0.15, BLACK),
                    (0.0, 0.19, BLACK),
                    (0.06, 0.19, BLACK),
                    (0.06, 0.15, STEEL),
                    (0.06, 0.0, STEEL),
                ],
            );
        }
    }
    // An umbrella over it.
    let foot = vec3(0.0, half.y, 0.62);
    skin.rod(foot, foot + Vec3::Y * 1.4, 0.022, STEEL);
    let top = foot + vec3(0.0, 1.45, -0.4);
    let count = 12;
    for k in 0..count {
        let spoke = |k: usize| {
            let way = Vec2::from_angle(TAU * k as f32 / count as f32) * 1.05;
            top + vec3(way.x, -0.34, way.y)
        };
        let color = if k % 2 == 0 { 0xd8_4a_2a } else { WHITE };
        for out in [-1.0, 1.0] {
            let lift = Vec3::Y * 0.006 * out;
            let corners = [top + lift, spoke(k) + lift, spoke(k + 1) + lift, top + lift];
            skin.face(corners, Vec3::Y * out, color);
        }
    }
}

fn bench(skin: &mut Skin, half: Vec3) {
    for k in 0..4 {
        let at = vec3(0.0, 0.05, -0.1 + k as f32 * 0.105);
        skin.block(at, vec3(half.x, 0.016, 0.044), WOOD);
        let k = k as f32;
        let at = vec3(0.0, 0.16 + k * 0.085, -0.16 - k * 0.02);
        if k < 3.0 {
            skin.block(at, vec3(half.x, 0.036, 0.014), WOOD);
        }
    }
    for side in [-1.0, 1.0] {
        let x = side * half.x * 0.82;
        skin.block(vec3(x, 0.02, 0.05), vec3(0.025, 0.018, 0.2), BLACK);
        for (z, to) in [(0.22, 0.24), (-0.16, -0.22)] {
            skin.rod(vec3(x, 0.02, z), vec3(x, -half.y, to), 0.02, BLACK);
        }
        skin.rod(vec3(x, 0.02, -0.15), vec3(x, half.y, -0.24), 0.02, BLACK);
    }
}

fn sapling(skin: &mut Skin, h: f32, k: i32) {
    // Its axle, x, points up.
    let bark = 0x6a_55_40;
    skin.rod(Vec3::X * -h, Vec3::X * h, 0.032, bark);
    for side in [-1.0, 1.0] {
        let z = Vec3::Z * side * 0.2;
        let (foot, top) = (z - Vec3::X * h, z - Vec3::X * h * 0.15);
        skin.rod(foot, top, 0.022, WOOD);
        skin.rod(
            top - Vec3::X * 0.06,
            -Vec3::X * (h * 0.15 + 0.06),
            0.009,
            BLACK,
        );
    }
    let mut leaves = Skin::default();
    crown(&mut leaves, Vec3::Y * h * 1.02, 0.72, 13, k * 17);
    skin.append(leaves, |at| vec3(at.y, -at.x, at.z));
}

fn gnome(skin: &mut Skin) {
    // Its axle, x, points up.
    let coat = 0x24_52_a0;
    turned(
        skin,
        Vec3::X * -0.27,
        Vec3::X,
        16,
        &[
            (0.0, 0.0, BLACK),
            (0.0, 0.1, 0x3c_2c_20),
            (0.05, 0.11, 0x3c_2c_20),
            (0.06, 0.12, coat),
            (0.16, 0.125, BLACK),
            (0.185, 0.122, coat),
            (0.28, 0.09, 0xd8_a0_80),
            (0.29, 0.075, 0xd8_a0_80),
            (0.36, 0.08, RED),
            (0.365, 0.1, RED),
            (0.45, 0.055, RED),
            (0.56, 0.0, RED),
        ],
    );
    let front = Vec3::Z;
    sphere(
        skin,
        Vec3::X * -0.01 + front * 0.075,
        vec3(0.09, 0.07, 0.045),
        10,
        WHITE,
    );
    sphere(
        skin,
        Vec3::X * 0.06 + front * 0.09,
        Vec3::splat(0.018),
        8,
        0xe0_90_78,
    );
}

/// A house whose front looks along x to `side`, around the middle of its walls.
fn house(skin: &mut Skin, half: Vec3, side: f32, k: i32) {
    const WALLS: [u32; 6] = [
        0xd9_cf_b8, 0x9f_b2_bf, 0xe4_e2_da, 0xc2_a5_84, 0xa9_b8_9c, 0xb8_6a_50,
    ];
    let color = WALLS[(k * 5 + 1).rem_euclid(6) as usize];
    let trim = 0xee_ec_e6;
    skin.block(Vec3::ZERO, half, color);
    // Boards along the walls.
    let count = (half.y * 2.0 / 0.19) as i32;
    for j in 0..count {
        let y = -half.y + j as f32 * 0.19;
        let line = shade(color, 0.86);
        let front = vec3(side * (half.x + 0.004), y, 0.0);
        skin.panel(
            front,
            Vec3::Z * half.z,
            Vec3::Y * 0.012,
            Vec3::X * side,
            line,
        );
        for z in [-1.0, 1.0] {
            let at = vec3(0.0, y, z * (half.z + 0.004));
            skin.panel(at, Vec3::X * half.x, Vec3::Y * 0.012, Vec3::Z * z, line);
        }
    }
    for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let at = vec3(x * half.x, 0.0, z * half.z);
        skin.block(at, vec3(0.08, half.y, 0.08), trim);
    }
    // The roof runs along the street, with a gable at each end.
    let (eaves, peak) = (half.y, half.y + 2.3);
    let over = 0.55;
    let shingle = [0x4a_46_44, 0x5c_48_3e, 0x3e_46_50][(k % 3) as usize];
    let slope = (peak - eaves) / half.x;
    let rows = 9;
    for x in [-1.0, 1.0] {
        for j in 0..rows {
            let edge = |j: i32| {
                let far = (half.x + over) * (1.0 - j as f32 / rows as f32);
                vec3(x * far, peak - far * slope, 0.0)
            };
            let (low, high) = (edge(j), edge(j + 1));
            let long = Vec3::Z * (half.z + 0.4);
            let tone = shade(shingle, 0.9 + 0.2 * noise(j, k));
            let lift = Vec3::Y * 0.03;
            let corners = [
                low - long + lift,
                low + long + lift,
                high + long,
                high - long,
            ];
            skin.face(corners, vec3(x * slope, 1.0, 0.0), tone);
            let under = Vec3::Y * -0.1;
            let corners = corners.map(|at| at + under);
            skin.face(corners, vec3(-x * slope, -1.0, 0.0), trim);
        }
        let edge = vec3(x * (half.x + over), eaves - over * slope - 0.02, 0.0);
        skin.block(edge, vec3(0.05, 0.09, half.z + 0.4), trim);
    }
    for z in [-1.0, 1.0] {
        let at = z * half.z;
        let corners = [
            vec3(-half.x, eaves, at),
            vec3(half.x, eaves, at),
            vec3(0.0, peak, at),
            vec3(0.0, peak, at),
        ];
        skin.face(corners, Vec3::Z * z, shade(color, 0.96));
    }
    let chimney = vec3(-side * 1.2, peak + 0.1, half.z * 0.5);
    skin.block(chimney, vec3(0.35, 0.9, 0.35), 0x8e_4a_38);
    skin.block(chimney + Vec3::Y * 0.92, vec3(0.42, 0.06, 0.42), 0xa8_a4_9c);
    // The front: a garage door over its drive, the front door, and windows.
    let x = side * (half.x + 0.01);
    let out = Vec3::X * side;
    let garage = vec3(x, -half.y + 1.1, 2.8);
    skin.block(garage, vec3(0.05, 1.18, 1.52), trim);
    for j in 0..4 {
        let at = garage + vec3(side * 0.05, -0.8 + j as f32 * 0.53, 0.0);
        skin.block(at, vec3(0.012, 0.25, 1.4), shade(trim, 0.93));
    }
    let door = vec3(x, -half.y + 1.05, -1.5);
    skin.block(door, vec3(0.06, 1.12, 0.62), trim);
    let paint = [0x8e_24_1e, 0x1e_4a_5c, 0x2c_5c_3a][(k * 7 % 3) as usize];
    skin.block(door + out * 0.03, vec3(0.05, 1.02, 0.48), paint);
    skin.block(
        door + vec3(side * 0.09, -0.05, 0.36),
        vec3(0.02, 0.04, 0.02),
        YELLOW,
    );
    skin.block(
        vec3(side * (half.x + 0.75), -half.y + 0.09, -1.5),
        vec3(0.75, 0.09, 1.1),
        0xa8_a4_9c,
    );
    let roof = vec3(side * (half.x + 0.7), 0.95, -1.5);
    skin.brick(
        roof,
        vec3(side * 0.85, -0.18, 0.0),
        Vec3::Y * 0.05,
        Vec3::Z * 1.25,
        shingle,
    );
    for z in [-1.0, 1.0] {
        let at = vec3(side * (half.x + 1.35), -0.38, -1.5 + z);
        skin.block(at, vec3(0.06, 1.16, 0.06), trim);
    }
    let window = |skin: &mut Skin, at: Vec3, out: Vec3, wide: f32| {
        let along = out.cross(Vec3::Y);
        let size = |u: f32, v: f32, w: f32| (along * u, Vec3::Y * v, out * w);
        let (u, v, w) = size(wide + 0.09, 0.69, 0.05);
        skin.brick(at, u, v, w, trim);
        let (u, v, _) = size(wide, 0.6, 0.0);
        skin.panel(at + out * 0.053, u, v, out, 0x35_45_54);
        skin.panel(
            at + out * 0.054 + Vec3::Y * 0.3,
            u,
            Vec3::Y * 0.3,
            out,
            0x5a_74_8a,
        );
        for (u, v) in [(wide, 0.02), (0.02, 0.6)] {
            let (u, v, _) = size(u, v, 0.0);
            skin.panel(at + out * 0.058, u, v, out, trim);
        }
        for s in [-1.0, 1.0] {
            let (u, v, w) = size(0.16, 0.66, 0.03);
            skin.brick(at + along * s * (wide + 0.27), u, v, w, paint);
        }
    };
    window(skin, vec3(x, 0.15, -3.9), out, 0.75);
    for z in [-1.0, 1.0] {
        for x in [-0.5, 0.5] {
            let at = vec3(x * half.x, 0.15, z * (half.z + 0.01));
            window(skin, at, Vec3::Z * z, 0.6);
        }
    }
    // Bushes under the window.
    for j in 0..3 {
        let at = vec3(side * (half.x + 0.5), -half.y + 0.28, -4.7 + j as f32 * 0.8);
        crown(skin, at, 0.5, 5, k * 13 + j);
    }
}
