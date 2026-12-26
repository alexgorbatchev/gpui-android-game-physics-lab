//! Shapes that the truck and its yard are made of, beyond boxes and rods.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3, vec3};

use super::Skin;

/// Draws `profile`, a convex outline by z and y, out to both sides, with its long edges cut
/// by `bevel`.
pub fn hull(skin: &mut Skin, profile: &[(f32, f32)], half: f32, bevel: f32, color: u32) {
    let count = profile.len();
    let middle = profile.iter().map(|&at| Vec2::from(at)).sum::<Vec2>() / count as f32;
    let small: Vec<Vec2> = profile
        .iter()
        .map(|&at| {
            let from = Vec2::from(at) - middle;
            middle + from - from.normalize_or_zero() * bevel
        })
        .collect();
    let at = |x: f32, point: Vec2| vec3(x, point.y, point.x);
    for k in 0..count {
        let n = (k + 1) % count;
        let (a, b) = (Vec2::from(profile[k]), Vec2::from(profile[n]));
        let out = at(0.0, (a + b) / 2.0 - middle);
        let wide = half - bevel;
        skin.face(
            [at(-wide, a), at(wide, a), at(wide, b), at(-wide, b)],
            out,
            color,
        );
        for side in [-1.0, 1.0] {
            skin.face(
                [
                    at(side * wide, a),
                    at(side * half, small[k]),
                    at(side * half, small[n]),
                    at(side * wide, b),
                ],
                out.normalize_or_zero() + Vec3::X * side,
                color,
            );
        }
    }
    for side in [-1.0, 1.0] {
        let corner = |k: usize| at(side * half, small[k % count]);
        // Four corners at a time, all from the first one.
        for k in (1..count - 1).step_by(2) {
            let last = (k + 2).min(count - 1);
            let corners = [corner(0), corner(k), corner(k + 1), corner(last)];
            skin.face(corners, Vec3::X * side, color);
        }
    }
}

/// Turns an outline around an axis. Each station is how far along it, the radius there, and
/// the color up to the next one.
pub fn turned(skin: &mut Skin, at: Vec3, axis: Vec3, sides: usize, outline: &[(f32, f32, u32)]) {
    let (u, v) = axis.any_orthonormal_pair();
    let spoke = |k: usize| {
        let way = Vec2::from_angle(TAU * k as f32 / sides as f32);
        u * way.x + v * way.y
    };
    for k in 0..sides {
        let (p, q) = (spoke(k), spoke(k + 1));
        for pair in outline.windows(2) {
            let ((x, r, color), (y, s, _)) = (pair[0], pair[1]);
            let lean = |out: Vec3| (out * (y - x) - axis * (s - r)).normalize_or(axis);
            let flip = if y < x { -1.0 } else { 1.0 };
            let (a, b) = (lean(p) * flip, lean(q) * flip);
            let ring = |way: Vec3, along: f32, far: f32| at + axis * along + way * far;
            skin.patch(
                [ring(p, x, r), ring(q, x, r), ring(q, y, s), ring(p, y, s)],
                [a, b, b, a],
                color,
            );
        }
    }
}

/// A tire with its rim, around x. `out` is the side the rim shows its face to.
pub fn wheel(skin: &mut Skin, at: Vec3, out: f32, deep: bool) {
    use crate::scene::semi::{RADIUS, TREAD};
    const RUBBER: u32 = 0x26_27_2a;
    const WALL: u32 = 0x33_35_39;
    const ALLOY: u32 = 0xc4_cb_d1;
    const DARK: u32 = 0x4a_50_57;
    let axis = Vec3::X * out;
    let r = RADIUS;
    turned(
        skin,
        at,
        axis,
        22,
        &[
            (-TREAD * 0.9, r * 0.58, WALL),
            (-TREAD, r * 0.8, WALL),
            (-TREAD * 0.86, r * 0.97, RUBBER),
            (-TREAD * 0.3, r, 0x1a_1b_1d),
            (-TREAD * 0.24, r * 0.98, RUBBER),
            (TREAD * 0.24, r * 0.98, 0x1a_1b_1d),
            (TREAD * 0.3, r, RUBBER),
            (TREAD * 0.86, r * 0.97, WALL),
            (TREAD, r * 0.8, WALL),
            (TREAD * 0.9, r * 0.58, ALLOY),
        ],
    );
    // The rims of outer duals are dished, and those of front wheels stand out.
    let face = if deep { -0.03 } else { 0.1 };
    turned(
        skin,
        at,
        axis,
        22,
        &[
            (TREAD * 0.9, r * 0.58, ALLOY),
            (TREAD * 0.75, r * 0.53, DARK),
            (face, r * 0.46, ALLOY),
            (face + 0.02, r * 0.24, DARK),
            (face + 0.1, r * 0.2, ALLOY),
            (face + 0.1, 0.0, ALLOY),
        ],
    );
    let (u, v) = axis.any_orthonormal_pair();
    for k in 0..10 {
        let way = Vec2::from_angle(TAU * k as f32 / 10.0);
        let way = u * way.x + v * way.y;
        // Holes between hub and rim, by which one sees it turn.
        let spot = at + axis * (face + 0.014) + way * r * 0.38;
        let across = axis.cross(way);
        skin.panel(spot, way * 0.03, across * 0.028, axis, 0x17_19_1c);
    }
}

/// Numbers that seem random and are the same every time.
pub fn noise(x: i32, y: i32) -> f32 {
    let mut k = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
    k = (k ^ (k >> 13)).wrapping_mul(1_274_126_177);
    (k >> 16 & 0xff) as f32 / 255.0
}

/// The same without steps, over places `size` apart.
pub fn cloud(at: Vec2, size: f32) -> f32 {
    let at = at / size;
    let (low, share) = (at.floor(), at.fract_gl());
    let share = share * share * (3.0 - 2.0 * share);
    let (x, y) = (low.x as i32, low.y as i32);
    let row = |y: i32| noise(x, y) + (noise(x + 1, y) - noise(x, y)) * share.x;
    row(y) + (row(y + 1) - row(y)) * share.y
}

/// A color made lighter or darker.
pub fn shade(color: u32, by: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |all, shift| {
        let part = (color >> shift & 0xff) as f32 * by;
        all | (part.clamp(0.0, 255.0) as u32) << shift
    })
}
