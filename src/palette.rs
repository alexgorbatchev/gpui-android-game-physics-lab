//! Colors shared by the 2D painter and the 3D materials.

use crate::{
    scene::{Body, COLORS, STONE},
    settings::{Paint, Tweaks},
    sim::Sim,
};

/// Behind both kinds of scene.
pub const BACKDROP: u32 = 0x10_14_1c;
pub const FIXED: u32 = 0x3a_44_55;
const ASLEEP: u32 = 0x5b_64_75;
const AWAKE: u32 = 0xff_b4_54;
const BODIES: [u32; COLORS as usize] = [
    0x5b_9d_ff, 0xff_7a_6b, 0xff_c8_57, 0x4f_d1_a5, 0xb9_8c_ff, 0x5f_d4_f0,
];
const HEAT: [u32; 8] = [
    0x2b_4a_9b, 0x2f_74_c0, 0x2f_a4_b8, 0x43_c0_8a, 0x9f_cf_4f, 0xf2_c1_3d, 0xf5_88_3a, 0xef_48_44,
];
/// In the order of `scene::RUBBER` and those after it.
const PARTS: [u32; 20] = [
    0x23_29_33, 0xe3_e8_ef, 0x62_72_8f, 0xa9_7c_50, 0xc9_9a_3f, 0x8a_97_a8, 0xe5_48_3a, 0xff_e2_7a,
    0xcf_e6_f5, 0x4d_a3_62, 0xe0_c0_7c, 0x2f_7f_c8, 0xf0_8a_2c, 0xe0_9a_1c, 0x6d_66_74, 0x46_40_52,
    0xc8_ff_3a, 0x4a_5c_60, 0xff_b0_f4, 0x00_00_00,
];
/// The speed that reads as hottest, in m/s.
const FASTEST: f32 = 12.0;

/// How many colors a body can take.
pub const COUNT: usize = BODIES.len() + HEAT.len() + 3 + PARTS.len();

/// The color numbered `slot`, as 0xRRGGBB.
pub fn color(slot: usize) -> u32 {
    let heat = BODIES.len();
    let rest = heat + HEAT.len();
    match slot {
        k if k < heat => BODIES[k],
        k if k < rest => HEAT[k - heat],
        k if k == rest => FIXED,
        k if k == rest + 1 => ASLEEP,
        k if k == rest + 2 => AWAKE,
        k => PARTS[k - rest - 3],
    }
}

/// A color seen from further away: about two thirds of it over the backdrop.
pub fn dim(color: u32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |all, shift| {
        let part = |color: u32| color >> shift & 0xff;
        all | ((part(color) * 2 + part(BACKDROP)) / 3) << shift
    })
}

/// Which color `body` wears now.
pub fn slot(sim: &Sim, body: usize, tweaks: &Tweaks) -> usize {
    let Body { fixed, color, .. } = sim.bodies[body];
    if fixed {
        return if color >= STONE {
            color as usize
        } else {
            BODIES.len() + HEAT.len()
        };
    }
    moving(
        tweaks.paint,
        color,
        || sim.velocity(body).length(),
        || sim.asleep(body),
    )
}

/// The same for anything that moves.
pub fn moving(
    paint: Paint,
    color: u8,
    speed: impl FnOnce() -> f32,
    asleep: impl FnOnce() -> bool,
) -> usize {
    match paint {
        Paint::Palette => color as usize,
        Paint::Speed => {
            let share = speed() / FASTEST;
            BODIES.len() + ((share * HEAT.len() as f32) as usize).min(HEAT.len() - 1)
        }
        Paint::Sleep => BODIES.len() + HEAT.len() + if asleep() { 1 } else { 2 },
    }
}
