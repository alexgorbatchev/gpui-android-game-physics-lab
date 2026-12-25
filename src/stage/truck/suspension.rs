//! Each rotating part is modeled in its own body's local axes. Only the spring and
//! telescoping shaft change length as the axle moves.

use std::f32::consts::TAU;

use bevy::math::{Vec3, vec3};

use super::{ALLOY, ORANGE, STEEL, mesh::Skin};
use crate::scene::truck::{four_link, seat, wishbones};

const GOLD: u32 = 0xf4a91e;
const BLACK: u32 = 0x202634;

/// A welded axle truss, differential housing, input yoke and link brackets.
pub(super) fn axle() -> Skin {
    let mut axle = Skin::default();
    let center = seat(2).with_x(0.0);
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    axle.rod(-x * 0.94, x * 0.94, 0.068, BLACK);
    axle.rod(-z * 0.086, z * 0.11, 0.159, STEEL);
    axle.rod(-z * 0.101, -z * 0.086, 0.166, ALLOY);
    axle.rod(-z * 0.136, -z * 0.1, 0.135, BLACK);
    axle.rod(z * 0.11, z * 0.216, 0.074, BLACK);
    for i in 0..8 {
        let (s, c) = (TAU * i as f32 / 8.0).sin_cos();
        let bolt = vec3(s * 0.11, c * 0.11, -0.137);
        axle.rod(bolt, bolt - z * 0.011, 0.013, ALLOY);
    }
    for side in [-1.0, 1.0] {
        let out = x * side;
        axle.rod(out * 0.14 + y * 0.10, out * 0.74, 0.036, STEEL);
        axle.rod(out * 0.755, out * 0.81, 0.098, STEEL);
        axle.rod(out * 0.788, out * 0.83, 0.153, BLACK);
        for [_, end] in four_link(side) {
            let pin = end - center;
            for d in [-0.055, 0.055] {
                let lug = pin + x * d;
                axle.rod(lug.with_y(0.0), lug, 0.027, STEEL);
            }
            axle.rod(pin - x * 0.086, pin + x * 0.086, 0.018, GOLD);
        }
    }
    axle
}

/// Fore and aft wishbone pivots share a hinge axis through the middle of the bushings.
pub(super) fn wishbone(level: usize) -> Skin {
    let mut arm = Skin::default();
    let [a, b] = wishbones(1.0)[level];
    let tip = Vec3::Z * (a.distance(b) * 0.5);
    let half = [0.23, 0.18][level];
    let radius = [0.039, 0.029][level];
    for side in [-1.0, 1.0] {
        let x = Vec3::X * side;
        let bush = x * half - tip;
        arm.rod(bush, tip, radius, STEEL);
        arm.rod(bush - x * 0.045, bush + x * 0.045, 0.048, BLACK);
        arm.rod(bush + x * 0.045, bush + x * 0.056, 0.026, ALLOY);
    }
    let cross = Vec3::X * half * 0.44;
    arm.rod(-cross + tip * 0.12, cross + tip * 0.12, 0.024, ALLOY);
    if level == 0 {
        arm.block(tip * 0.46, vec3(0.087, 0.027, 0.058), ORANGE);
    }
    arm.rod(tip - Vec3::Y * 0.043, tip + Vec3::Y * 0.043, 0.052, BLACK);
    arm
}

pub(super) fn upright() -> Skin {
    let mut part = Skin::default();
    part.rod(-Vec3::Y * 0.154, Vec3::Y * 0.154, 0.049, STEEL);
    part.block(Vec3::ZERO, vec3(0.038, 0.095, 0.059), ALLOY);
    part
}

pub(super) fn knuckle() -> Skin {
    let mut part = Skin::default();
    part.rod(-Vec3::X * 0.049, Vec3::X * 0.049, 0.12, BLACK);
    part.rod(-Vec3::X * 0.091, Vec3::X * 0.091, 0.065, ALLOY);
    part.block(vec3(0.0, 0.0, -0.102), vec3(0.036, 0.07, 0.031), ORANGE);
    part
}

pub(super) fn rear_link(level: usize) -> Skin {
    let mut arm = Skin::default();
    let [a, b] = four_link(1.0)[level];
    let tip = Vec3::Z * (a.distance(b) * 0.5);
    if level == 0 {
        // Boxed trailing arm with a saddle for the shock and plated side rails.
        arm.block(Vec3::ZERO, vec3(0.045, 0.05, tip.z - 0.06), BLACK);
        for side in [-1.0, 1.0] {
            let out = Vec3::X * side;
            arm.block(out * 0.046, vec3(0.007, 0.052, tip.z - 0.082), ORANGE);
            arm.block(out * 0.054, vec3(0.003, 0.018, tip.z - 0.18), STEEL);
            for t in [-0.65, 0.0, 0.65] {
                arm.rod(tip * t + out * 0.056, tip * t + out * 0.065, 0.014, ALLOY);
            }
        }
    } else {
        arm.rod(-tip, tip, 0.029, ALLOY);
        arm.rod(-tip * 0.82, tip * 0.82, 0.034, STEEL);
    }
    for sign in [-1.0, 1.0] {
        let end = tip * sign;
        arm.rod(end * 0.8, end, 0.026, ALLOY);
        arm.rod(end - Vec3::X * 0.04, end + Vec3::X * 0.04, 0.045, BLACK);
    }
    arm
}

/// Runs from the sliding yoke at the transmission to the pinion on the axle.
pub(super) fn shaft() -> Skin {
    let mut shaft = Skin::default();
    shaft.rod(Vec3::ZERO, Vec3::Y, 0.043, ALLOY);
    shaft.rod(Vec3::Y * 0.1, Vec3::Y * 0.85, 0.052, BLACK);
    for t in [0.0, 0.92] {
        shaft.rod(Vec3::Y * t, Vec3::Y * (t + 0.08), 0.068, STEEL);
    }
    shaft
}

pub(super) fn coilover() -> Skin {
    let mut shock = Skin::default();
    shock.rod(Vec3::ZERO, Vec3::Y, 0.022, ALLOY);
    shock.rod(Vec3::Y * 0.39, Vec3::Y, 0.041, STEEL);
    for end in [0.12, 0.88] {
        shock.rod(
            Vec3::Y * (end - 0.03),
            Vec3::Y * (end + 0.03),
            0.078,
            ORANGE,
        );
    }
    let coil: Vec<_> = (0..=56)
        .map(|k| {
            let t = k as f32 / 56.0;
            let (s, c) = (TAU * 7.0 * t).sin_cos();
            vec3(0.064 * c, 0.15 + 0.7 * t, 0.064 * s)
        })
        .collect();
    shock.tube(&coil, 0.013, GOLD);
    shock
}
