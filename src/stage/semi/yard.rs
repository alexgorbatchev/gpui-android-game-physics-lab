//! The ground, its paint, and what stands still on it, all in two meshes.

use bevy::math::{Vec2, Vec3, vec3};

use super::{
    Skin,
    shape::{cloud, noise, shade, turned},
};
use crate::scene::semi::{House, Yard};

const ASPHALT: u32 = 0x55_59_5e;
const GRASS: u32 = 0x5c_7d_45;
const CONCRETE: u32 = 0xa9_a8_a2;
const WALL: u32 = 0xb8_bf_c6;
const TRIM: u32 = 0x2f_5d_8c;
const BLACK: u32 = 0x1c_1e_22;
const YELLOW: u32 = 0xe8_b8_30;
const LEAF: u32 = 0x3f_6b_38;
const TAR: u32 = 0x3c_40_45;
/// How large a patch of ground is, in meters.
const PATCH: f32 = 2.5;
/// How far grass goes on around the yard.
const AROUND: f32 = 90.0;
/// How high a lamp hangs.
pub const LAMP: f32 = 8.0;

/// A flat square, its corners shaded a little differently.
fn ground(skin: &mut Skin, low: Vec2, high: Vec2, y: f32, color: u32) {
    skin.panel(
        vec3((low.x + high.x) / 2.0, y, (low.y + high.y) / 2.0),
        Vec3::X * (high.x - low.x) / 2.0,
        Vec3::Z * (high.y - low.y) / 2.0,
        Vec3::Y,
        color,
    );
}

/// The same with a color that is different at each corner.
fn patch(skin: &mut Skin, low: Vec2, high: Vec2, y: f32, color: impl Fn(Vec2) -> u32) {
    ground(skin, low, high, y, 0);
    skin.blend([
        color(low),
        color(Vec2::new(high.x, low.y)),
        color(high),
        color(Vec2::new(low.x, high.y)),
    ]);
}

/// The ground and everything else, and then what shines.
pub fn yard(yard: &Yard) -> [Skin; 2] {
    let (mut skin, mut lamps) = (Skin::default(), Skin::default());
    let (low, high) = (yard.low, yard.high);
    let cells = ((high - low) / PATCH).ceil();
    for i in 0..cells.x as i32 {
        for k in 0..cells.y as i32 {
            let from = low + Vec2::new(i as f32, k as f32) * PATCH;
            let to = (from + PATCH).min(high);
            // Large blotches, and small ones on them.
            patch(&mut skin, from, to, 0.0, |at| {
                shade(
                    ASPHALT,
                    0.87 + 0.16 * cloud(at, 11.0) + 0.08 * cloud(at, 2.5),
                )
            });
        }
    }
    // Cracks, filled with tar.
    for k in 0..(cells.x * cells.y / 42.0) as i32 {
        let mut at = low + (high - low) * Vec2::new(noise(k, 11), noise(k, 23));
        let mut way = Vec2::from_angle(noise(k, 31) * 6.3);
        for step in 0..5 {
            way = Vec2::from_angle((noise(k, 40 + step) - 0.5) * 1.3).rotate(way);
            let to = (at + way * 1.7).clamp(low + 0.4, high - 0.4);
            let (middle, half) = ((at + to) / 2.0, (to - at) / 2.0);
            let side = half.perp().normalize_or_zero() * 0.016;
            let up = |at: Vec2| vec3(at.x, 0.0, at.y);
            skin.panel(
                up(middle) + Vec3::Y * 0.006,
                up(half),
                up(side),
                Vec3::Y,
                TAR,
            );
            at = to;
        }
    }
    grass(&mut skin, low, high, yard.clear_side);
    for stripe in &yard.stripes {
        let along = stripe.to - stripe.from;
        let way = along.normalize_or(Vec2::X);
        let middle = (stripe.from + stripe.to) / 2.0;
        skin.panel(
            vec3(middle.x, 0.012, middle.y),
            vec3(way.x, 0.0, way.y) * along.length() / 2.0,
            vec3(-way.y, 0.0, way.x) * stripe.wide / 2.0,
            Vec3::Y,
            stripe.color,
        );
    }
    for &(at, half) in &yard.walls {
        barrier(&mut skin, at, half);
    }
    for house in &yard.houses {
        warehouse(&mut skin, &mut lamps, house);
    }
    for &at in &yard.poles {
        // Leaning in over the yard.
        let inward = if at.x > (low.x + high.x) / 2.0 {
            -1.0
        } else {
            1.0
        };
        let foot = vec3(at.x, 0.0, at.y);
        skin.block(foot + Vec3::Y * 0.35, vec3(0.3, 0.35, 0.3), YELLOW);
        skin.rod(foot, foot + Vec3::Y * LAMP, 0.09, 0x7d_84_8b);
        let end = foot + vec3(inward * 1.3, LAMP + 0.12, 0.0);
        skin.rod(foot + Vec3::Y * LAMP, end, 0.05, 0x7d_84_8b);
        skin.block(end, vec3(0.42, 0.06, 0.18), 0x5a_60_67);
        lamps.block(end - Vec3::Y * 0.07, vec3(0.36, 0.015, 0.14), 0xff_f0_cc);
    }
    [skin, lamps]
}

/// What is above it all, which only the views from low down show.
pub fn dome(night: bool) -> Skin {
    const FAR: f32 = 400.0;
    const SIDES: usize = 24;
    let bands: [(f32, u32); 5] = if night {
        [
            (-0.1, 0x3a_30_30),
            (0.04, 0x3a_34_3c),
            (0.2, 0x16_1c_30),
            (0.6, 0x0a_10_20),
            (1.5, 0x07_0b_18),
        ]
    } else {
        [
            (-0.1, 0xd4_e4_f0),
            (0.04, 0xcc_e0_f0),
            (0.2, 0x9c_c4_ea),
            (0.6, 0x5c_98_da),
            (1.5, 0x3c_78_c4),
        ]
    };
    let mut skin = Skin::default();
    for k in 0..SIDES {
        let spoke = |k: usize| Vec2::from_angle(std::f32::consts::TAU * k as f32 / SIDES as f32);
        let (a, b) = (spoke(k), spoke(k + 1));
        for pair in bands.windows(2) {
            let ((low, under), (high, over)) = (pair[0], pair[1]);
            let at = |way: Vec2, up: f32| {
                let way = way * up.cos();
                vec3(way.x, up.sin(), way.y) * FAR
            };
            let corners = [at(a, low), at(b, low), at(b, high), at(a, high)];
            skin.patch(corners, corners.map(|at| -at / FAR), under);
            skin.blend([under, under, over, over]);
        }
    }
    skin
}

fn grass(skin: &mut Skin, low: Vec2, high: Vec2, clear_side: bool) {
    const CELL: f32 = 7.5;
    let cells = ((high - low + 2.0 * AROUND) / CELL).ceil();
    for i in 0..cells.x as i32 {
        for k in 0..cells.y as i32 {
            let from = low - AROUND + Vec2::new(i as f32, k as f32) * CELL;
            let to = from + CELL;
            if from.cmpge(low).all() && to.cmple(high).all() {
                continue;
            }
            // Below the paved ground, whose edge covers it.
            patch(skin, from, to, -0.04, |at| {
                shade(GRASS, 0.8 + 0.3 * cloud(at, 19.0) + 0.1 * cloud(at, 7.5))
            });
            let middle = (from + to) / 2.0;
            let outside = (low - 3.0 - middle).max(middle - high - 3.0).max_element();
            // Nothing stands between the eye and the yard.
            let clear = middle.y < high.y + 4.0 && (!clear_side || middle.x > low.x - 1.0);
            if outside > 0.0 && clear && noise(i * 3, k * 5) > 0.72 {
                let size = 1.3 + 1.2 * noise(k, i);
                let off = Vec2::new(noise(i, k + 9), noise(i + 9, k)) * 3.0;
                tree(skin, middle + off, size);
            }
        }
    }
}

fn tree(skin: &mut Skin, at: Vec2, size: f32) {
    let foot = vec3(at.x, 0.0, at.y);
    skin.rod(foot, foot + Vec3::Y * size, 0.14, 0x6b_53_3c);
    let tone = 0.9 + 0.25 * noise(at.x as i32, at.y as i32);
    let green = |by: f32| shade(LEAF, tone * by);
    turned(
        skin,
        foot + Vec3::Y * size * 0.7,
        Vec3::Y,
        9,
        &[
            (0.0, 0.0, green(0.6)),
            (0.25 * size, 0.9 * size, green(0.8)),
            (0.9 * size, size, green(1.0)),
            (1.6 * size, 0.62 * size, green(1.12)),
            (1.95 * size, 0.0, green(1.12)),
        ],
    );
}

/// Concrete, with yellow on top so that it shows from above.
fn barrier(skin: &mut Skin, at: Vec2, half: Vec2) {
    skin.block(vec3(at.x, 0.42, at.y), vec3(half.x, 0.42, half.y), CONCRETE);
    let along = half.x > half.y;
    let long = half.max_element();
    let count = (long / 1.5).round().max(1.0) as i32;
    for k in 0..count {
        let off = -long + (k as f32 + 0.25) * 2.0 * long / count as f32;
        let (off, half) = if along {
            (
                Vec2::X * off,
                Vec2::new(0.5 * long / count as f32, half.y * 0.9),
            )
        } else {
            (
                Vec2::Y * off,
                Vec2::new(half.x * 0.9, 0.5 * long / count as f32),
            )
        };
        ground(
            skin,
            at + off - half,
            at + off + half,
            0.845,
            if k % 2 == 0 { YELLOW } else { BLACK },
        );
    }
}

fn warehouse(skin: &mut Skin, lamps: &mut Skin, house: &House) {
    const DEEP: f32 = 16.0;
    const HIGH: f32 = 6.2;
    let half = (house.to - house.from) / 2.0;
    let x = (house.from + house.to) / 2.0;
    let z = house.wall;
    skin.block(
        vec3(x, HIGH / 2.0, z - DEEP / 2.0),
        vec3(half, HIGH / 2.0, DEEP / 2.0 - 0.02),
        WALL,
    );
    // A band of color, a parapet and what is on the roof.
    skin.block(vec3(x, HIGH - 0.7, z), vec3(half + 0.02, 0.3, 0.04), TRIM);
    skin.block(
        vec3(x, HIGH + 0.15, z - 0.2),
        vec3(half, 0.2, 0.2),
        0xd4_d9_dd,
    );
    for side in [-1.0, 1.0] {
        skin.block(
            vec3(x + side * (half - 0.2), HIGH + 0.15, z - DEEP / 2.0),
            vec3(0.2, 0.2, DEEP / 2.0),
            0xd4_d9_dd,
        );
    }
    ground(
        skin,
        Vec2::new(house.from, z - DEEP),
        Vec2::new(house.to, z - 0.4),
        HIGH + 0.01,
        0x9a_a1_a7,
    );
    let count = (half / 4.5) as i32;
    for k in 0..count {
        let x = house.from + (k as f32 + 0.5) * 2.0 * half / count as f32;
        let at = vec3(
            x + noise(k, 3) * 2.0,
            HIGH + 0.55,
            z - 5.0 - 5.0 * noise(k, 8),
        );
        skin.block(at, vec3(1.1, 0.55, 0.8), 0xc3_c9_ce);
        turned(
            skin,
            at + Vec3::Y * 0.55,
            Vec3::Y,
            12,
            &[
                (0.0, 0.5, 0x55_5b_61),
                (0.08, 0.5, 0x33_37_3c),
                (0.08, 0.0, BLACK),
            ],
        );
    }
    for &x in &house.doors {
        // Seals, the door between them, bumpers, and a lamp over it.
        for side in [-1.0, 1.0] {
            skin.block(
                vec3(x + side * 1.42, 2.65, z + 0.05),
                vec3(0.17, 1.5, 0.07),
                BLACK,
            );
            skin.block(
                vec3(x + side * 0.95, 1.0, z + 0.07),
                vec3(0.16, 0.22, 0.07),
                BLACK,
            );
            skin.block(
                vec3(x + side * 1.7, 0.55, z + 0.5),
                vec3(0.09, 0.55, 0.09),
                YELLOW,
            );
        }
        skin.block(vec3(x, 4.2, z + 0.05), vec3(1.6, 0.2, 0.08), BLACK);
        skin.block(vec3(x, 2.6, z), vec3(1.26, 1.4, 0.03), 0xe4_e6_e4);
        for k in 0..4 {
            skin.block(
                vec3(x, 1.75 + k as f32 * 0.6, z + 0.032),
                vec3(1.26, 0.012, 0.004),
                0xa7_ac_ae,
            );
        }
        skin.block(vec3(x, 4.72, z + 0.18), vec3(0.18, 0.06, 0.16), 0x5a_60_67);
        lamps.block(vec3(x, 4.65, z + 0.2), vec3(0.14, 0.015, 0.12), 0xff_e6_b4);
    }
}
