//! The two halves meet at the crown. With the same rim on both faces a single wheel
//! does for either side, and for the spare strapped to the bed.

use std::f32::consts::TAU;

use bevy::math::{Vec3, vec3};

use super::{ALLOY, DARK, STEEL, WHITE, mesh::Skin};

const GOLD: u32 = 0xe8a24b;
const BRONZE: u32 = 0xb66b2a;

/// A spoke at an angle around the axle, and a tangent to the tread there.
fn radial(angle: f32) -> (Vec3, Vec3) {
    let (s, c) = angle.sin_cos();
    (vec3(0.0, c, s), vec3(0.0, -s, c))
}

/// Sweep the cross-section around x. Each station gives the distance out along the axle,
/// the radius, and the finish up to the next station. The rings share the light around the
/// circumference, but have a crease where one meets another.
fn turn(skin: &mut Skin, axle: Vec3, profile: &[(f32, f32, u32)]) {
    const SIDES: usize = 40;
    for i in 0..SIDES {
        let [p, q] = [i, i + 1].map(|i| radial(TAU * i as f32 / SIDES as f32).0);
        for edge in profile.windows(2) {
            let (x, r, color) = edge[0];
            let (y, s, _) = edge[1];
            let corner = |u: Vec3| (axle * (s - r) + u * (x - y)).normalize();
            let (a, b) = (corner(p), corner(q));
            skin.patch(
                [
                    axle * x + p * r,
                    axle * x + q * r,
                    axle * y + q * s,
                    axle * y + p * s,
                ],
                [a, b, b, a],
                color,
            );
        }
    }
}

pub(super) fn wheel() -> (Skin, Skin) {
    let (mut rubber, mut rim) = (Skin::default(), Skin::default());
    rim.rod(Vec3::NEG_X * 0.107, Vec3::X * 0.107, 0.079, STEEL);
    for x in [Vec3::X, Vec3::NEG_X] {
        turn(
            &mut rubber,
            x,
            &[
                (0.118, 0.190, 0xb5b5b5),
                (0.141, 0.240, WHITE),
                (0.154, 0.275, 0xdadada),
                (0.155, 0.289, WHITE),
                (0.158, 0.295, 0xe8e8e8),
                (0.153, 0.350, WHITE),
                (0.141, 0.380, 0xc7c7c7),
                (0.124, 0.402, 0xaaaaaa),
                (0.098, 0.418, 0x999999),
                (0.0, 0.419, WHITE),
            ],
        );
        // Four staggered rows. The outer blocks wrap onto the shoulders and the inner
        // ones form chevrons, with deep channels between them.
        for i in 0..26 {
            let offset = if x.x > 0.0 { 0.0 } else { 0.5 };
            let angle = TAU * (i as f32 + offset) / 26.0;
            let (out, along) = radial(angle);
            let long = if i % 2 == 0 { 0.048 } else { 0.038 };
            rubber.brick(
                x * 0.101 + out * 0.421,
                x * long + along * 0.011 - out * 0.009,
                along * 0.032,
                (out + x * 0.2) * 0.020,
                WHITE,
            );
            rubber.brick(
                x * 0.146 + out * 0.371,
                x * 0.012 - out * 0.004,
                along * 0.028,
                out * 0.033 - x * 0.010,
                0xeaeaea,
            );
            let (out, along) = radial(angle + 0.068);
            rubber.brick(
                x * 0.036 + out * 0.430,
                x * 0.034 - along * 0.016,
                along * 0.032,
                out * 0.019,
                0xfafafa,
            );
        }
        // Black barrel, machined lip and a stepped beadlock.
        turn(
            &mut rim,
            x,
            &[
                (0.019, 0.000, DARK),
                (0.019, 0.178, STEEL),
                (0.117, 0.178, BRONZE),
                (0.137, 0.190, GOLD),
                (0.146, 0.196, BRONZE),
                (0.144, 0.221, GOLD),
                (0.136, 0.230, STEEL),
                (0.119, 0.232, DARK),
            ],
        );
        for i in 0..8 {
            let (out, along) = radial(TAU * i as f32 / 8.0);
            let root = x * 0.107 + out * 0.067;
            for side in [-1.0, 1.0] {
                let tip = x * 0.125 + out * 0.181 + along * (side * 0.041);
                rim.brick(
                    (root + tip) * 0.5,
                    (tip - root) * 0.5,
                    along * 0.012,
                    x * 0.016,
                    BRONZE,
                );
            }
            let lug = out * 0.056;
            rim.rod(lug + x * 0.106, lug + x * 0.126, 0.010, ALLOY);
        }
        rim.rod(x * 0.099, x * 0.127, 0.040, DARK);
        rim.rod(x * 0.125, x * 0.136, 0.028, GOLD);
        for i in 0..16 {
            let (out, _) = radial(TAU * i as f32 / 16.0);
            let at = out * 0.208;
            rim.rod(at + x * 0.141, at + x * 0.150, 0.008, ALLOY);
        }
        // A paint mark across the bead makes the wheel's rotation easy to follow.
        let (out, along) = radial(0.19);
        rim.panel(
            x * 0.151 + out * 0.220,
            out * 0.026,
            along * 0.014,
            x,
            WHITE,
        );
        rim.panel(
            x * 0.160 + out * 0.280,
            out * 0.034,
            along * 0.014,
            x,
            WHITE,
        );
    }
    (rubber, rim)
}
