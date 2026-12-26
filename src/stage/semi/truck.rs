//! The tractor, a conventional with a sleeper, and a dry van. Both face +z and have their
//! origin on the ground under the kingpin.

use bevy::math::{Quat, Vec3, vec3};

use super::{
    Skin,
    shape::{hull, turned, wheel},
};
use crate::scene::semi::{
    BUMPER, DRIVES_Z, DUAL_X, FLOOR, FRAME_END, HALF_WIDTH, NOSE, RADIUS, ROOF, STEER_X, STEER_Z,
    TAIL, TANDEM, TANDEM_Z,
};

const WHITE: u32 = 0xff_ff_ff;
const CHROME: u32 = 0xe6_ec_f0;
const ALLOY: u32 = 0xb4_bc_c3;
const BLACK: u32 = 0x1b_1d_21;
const DARK: u32 = 0x2b_2f_35;
const GLASS: u32 = 0x1d_2a_36;
const AMBER: u32 = 0xff_a0_2a;
const RED: u32 = 0xc0_2a_22;

/// One skin for each finish.
#[derive(Default)]
pub struct Model {
    /// White where the paint's own color shows.
    pub paint: Skin,
    pub metal: Skin,
    pub dull: Skin,
    pub lamps: Skin,
}

/// Half an arch over a wheel, as a bent sheet.
fn fender(skin: &mut Skin, z: f32, x: [f32; 2], radius: f32, turn: [f32; 2], color: u32) {
    const STEPS: usize = 9;
    let at = |k: usize, r: f32| {
        let angle = turn[0] + (turn[1] - turn[0]) * k as f32 / STEPS as f32;
        let (sin, cos) = angle.sin_cos();
        vec3(0.0, RADIUS + sin * r, z + cos * r)
    };
    let (thin, out) = (radius + 0.045, x[1].signum());
    for k in 0..STEPS {
        let (a, b) = (at(k, thin), at(k + 1, thin));
        let up = (a + b) / 2.0 - vec3(0.0, RADIUS, z);
        let side = |at: Vec3, x: f32| at.with_x(x);
        skin.face(
            [side(a, x[0]), side(a, x[1]), side(b, x[1]), side(b, x[0])],
            up,
            color,
        );
        let (c, d) = (at(k, radius), at(k + 1, radius));
        skin.face(
            [side(c, x[0]), side(c, x[1]), side(d, x[1]), side(d, x[0])],
            -up,
            BLACK,
        );
        skin.face(
            [side(a, x[1]), side(b, x[1]), side(d, x[1]), side(c, x[1])],
            Vec3::X * out,
            color,
        );
    }
}

pub fn tractor() -> Model {
    let mut model = Model::default();
    let Model {
        paint,
        metal,
        dull,
        lamps,
    } = &mut model;
    // The frame, with the plate the trailer rides on.
    for side in [-1.0, 1.0] {
        dull.block(
            vec3(side * 0.42, 0.86, (FRAME_END + 6.7) / 2.0),
            vec3(0.045, 0.13, (6.7 - FRAME_END) / 2.0),
            DARK,
        );
    }
    for z in [FRAME_END + 0.05, -0.25, 1.2, 2.6, 4.4] {
        dull.block(vec3(0.0, 0.86, z), vec3(0.42, 0.09, 0.06), DARK);
    }
    dull.block(vec3(0.0, 1.09, -0.02), vec3(0.46, 0.04, 0.42), 0x3a_3e_44);
    for side in [-1.0, 1.0] {
        dull.brick(
            vec3(side * 0.27, 1.05, -0.62),
            Vec3::X * 0.16,
            vec3(0.0, 0.03, 0.0),
            vec3(0.0, 0.06, 0.26),
            0x3a_3e_44,
        );
    }
    metal.block(vec3(0.0, 1.02, 1.12), vec3(0.6, 0.02, 0.5), ALLOY);

    // The hood narrows toward the grille.
    let hood = [
        (4.8, 0.95),
        (6.88, 0.9),
        (6.95, 1.2),
        (6.86, 1.66),
        (6.5, 1.84),
        (4.8, 2.12),
    ];
    hull(paint, &hood, 0.86, 0.16, WHITE);
    paint.block(vec3(0.0, 2.06, 5.6), vec3(0.2, 0.05, 0.75), WHITE);
    // Cab and sleeper are one body with a roof that rises toward the trailer.
    let cab = [
        (1.78, 1.0),
        (4.92, 1.0),
        (4.98, 2.02),
        (4.38, 2.86),
        (3.5, 3.52),
        (2.7, 3.86),
        (1.78, 3.9),
    ];
    hull(paint, &cab, 1.2, 0.1, WHITE);
    // The skirt under it hides the tanks' upper half.
    for side in [-1.0, 1.0] {
        let x = side * 1.205;
        let out = Vec3::X * side;
        // Door, its window with a sloping front, the sleeper's own window, and a stripe.
        let mut pane = |corners: [(f32, f32); 4], color| {
            dull.face(corners.map(|(z, y)| vec3(x, y, z)), out, color);
        };
        pane(
            [(3.62, 2.05), (4.74, 2.05), (4.3, 2.74), (3.62, 2.74)],
            GLASS,
        );
        pane([(2.35, 2.2), (2.95, 2.2), (2.95, 2.7), (2.35, 2.7)], GLASS);
        for (z, low, high) in [(3.52, 1.1, 2.85), (4.84, 1.1, 2.0)] {
            pane(
                [(z, low), (z + 0.018, low), (z + 0.018, high), (z, high)],
                BLACK,
            );
        }
        metal.rod(vec3(x, 1.86, 3.66), vec3(x, 1.86, 3.86), 0.024, CHROME);
        metal.panel(
            vec3(x, 1.42, 3.35),
            Vec3::Z * 1.5,
            Vec3::Y * 0.05,
            out,
            CHROME,
        );
        // The back of the sleeper reaches back toward the trailer.
        dull.block(vec3(side * 1.17, 2.4, 1.56), vec3(0.025, 1.38, 0.24), DARK);

        // A stack with its guard.
        let stack = side * 1.02;
        metal.rod(vec3(stack, 1.0, 1.52), vec3(stack, 3.2, 1.52), 0.1, CHROME);
        metal.rod(
            vec3(stack, 3.2, 1.52),
            vec3(stack, 4.1, 1.52),
            0.066,
            CHROME,
        );
        metal.rod(
            vec3(stack, 4.1, 1.52),
            vec3(stack, 4.3, 1.42),
            0.066,
            CHROME,
        );
        dull.rod(
            vec3(stack, 4.29, 1.425),
            vec3(stack, 4.31, 1.415),
            0.055,
            BLACK,
        );

        // Tank, straps and steps.
        let tank = side * 0.9;
        turned(
            metal,
            vec3(tank, 0.7, 1.95),
            Vec3::Z,
            16,
            &[
                (0.0, 0.0, CHROME),
                (0.02, 0.26, CHROME),
                (0.06, 0.31, CHROME),
                (1.5, 0.31, CHROME),
                (1.54, 0.26, CHROME),
                (1.56, 0.0, CHROME),
            ],
        );
        for z in [2.3, 3.15] {
            turned(
                dull,
                vec3(tank, 0.7, z),
                Vec3::Z,
                16,
                &[(0.0, 0.32, DARK), (0.06, 0.32, DARK)],
            );
        }
        for y in [0.5, 0.86] {
            metal.block(vec3(side * 1.05, y, 4.2), vec3(0.16, 0.025, 0.42), ALLOY);
        }
        dull.block(vec3(side * 0.95, 0.68, 4.2), vec3(0.08, 0.24, 0.42), DARK);

        // Fenders, and flaps behind the drive axles.
        fender(
            paint,
            STEER_Z,
            [side * 0.72, side * 1.2],
            0.6,
            [0.22, 2.95],
            WHITE,
        );
        dull.block(vec3(side * 0.8, 1.3, STEER_Z), vec3(0.06, 0.2, 0.6), BLACK);
        for z in [DRIVES_Z[0], DRIVES_Z[1]] {
            // Quarter fenders, short of where the trailer swings.
            fender(
                metal,
                z,
                [side * 0.66, side * 1.25],
                0.565,
                [1.05, 2.1],
                ALLOY,
            );
        }
        dull.block(
            vec3(side * 0.96, 0.55, FRAME_END + 0.04),
            vec3(0.3, 0.34, 0.012),
            BLACK,
        );
        metal.block(
            vec3(side * 0.96, 0.27, FRAME_END + 0.03),
            vec3(0.3, 0.05, 0.014),
            CHROME,
        );

        // Mirrors on their arms, and the small round one on the fender.
        let arm = |y: f32| [vec3(side * 1.2, y, 4.62), vec3(side * 1.56, y + 0.02, 4.7)];
        for y in [2.1, 2.72] {
            let [a, b] = arm(y);
            metal.rod(a, b, 0.02, CHROME);
        }
        dull.block(vec3(side * 1.56, 2.42, 4.72), vec3(0.11, 0.36, 0.06), DARK);
        metal.block(
            vec3(side * 1.56, 2.42, 4.655),
            vec3(0.09, 0.32, 0.012),
            CHROME,
        );
        metal.rod(
            vec3(side * 0.9, 1.5, 6.4),
            vec3(side * 1.0, 1.98, 6.5),
            0.014,
            CHROME,
        );
        dull.block(vec3(side * 1.0, 2.02, 6.5), vec3(0.08, 0.08, 0.03), DARK);

        // Headlights.
        dull.block(vec3(side * 0.78, 1.24, 6.82), vec3(0.17, 0.13, 0.11), BLACK);
        lamps.block(
            vec3(side * 0.74, 1.25, 6.93),
            vec3(0.09, 0.085, 0.012),
            0xff_f6_dd,
        );
        lamps.block(
            vec3(side * 0.89, 1.25, 6.92),
            vec3(0.04, 0.085, 0.012),
            AMBER,
        );
        lamps.block(
            vec3(side * 0.75, 0.62, BUMPER + 0.002),
            vec3(0.1, 0.05, 0.012),
            0xff_f0_c8,
        );
        lamps.block(
            vec3(side * 0.62, 0.92, FRAME_END),
            vec3(0.1, 0.05, 0.02),
            RED,
        );
        // Air horns.
        metal.rod(
            vec3(side * 0.5, 3.36, 3.9),
            vec3(side * 0.5, 3.4, 4.35),
            0.035,
            CHROME,
        );
    }
    for k in -2..=2 {
        let x = k as f32 * 0.42;
        lamps.block(vec3(x, 3.05, 4.2), vec3(0.06, 0.03, 0.05), AMBER);
    }
    // The windshield is two panes that lie on its slope, with a visor over them.
    let slope = vec3(0.0, 2.86 - 2.02, 4.38 - 4.98);
    let normal = vec3(0.0, 0.6, 0.84).normalize();
    let from = vec3(0.0, 2.02, 4.98) + normal * 0.012;
    for side in [-1.0, 1.0] {
        let pane = |x: f32, up: f32| from + slope * up + Vec3::X * side * x;
        dull.face(
            [
                pane(0.03, 0.08),
                pane(1.02, 0.08),
                pane(0.96, 0.9),
                pane(0.03, 0.9),
            ],
            normal,
            GLASS,
        );
        metal.rod(
            from + slope * 0.06 + vec3(side * 0.15, 0.0, 0.02),
            from + slope * 0.4 + vec3(side * 0.62, 0.0, 0.02),
            0.012,
            BLACK,
        );
    }
    paint.brick(
        vec3(0.0, 2.9, 4.56),
        Vec3::X * 1.1,
        vec3(0.0, 0.02, 0.012),
        vec3(0.0, -0.09, 0.2),
        WHITE,
    );
    // The grille, its bars and the bumper.
    metal.block(vec3(0.0, 1.32, 6.94), vec3(0.54, 0.42, 0.05), CHROME);
    dull.block(vec3(0.0, 1.32, 6.96), vec3(0.47, 0.36, 0.045), BLACK);
    for k in -6..=6 {
        metal.block(
            vec3(k as f32 * 0.07, 1.32, 7.0),
            vec3(0.013, 0.35, 0.02),
            CHROME,
        );
    }
    let bumper = [
        (6.86, 0.36),
        (7.14, 0.36),
        (BUMPER, 0.44),
        (BUMPER, 0.78),
        (7.1, 0.88),
        (6.86, 0.88),
    ];
    hull(metal, &bumper, 1.19, 0.05, CHROME);
    dull.block(vec3(0.0, 0.6, BUMPER), vec3(0.26, 0.08, 0.008), 0xe8_e4_d2);
    // Air lines hang from a pole behind the cab.
    dull.rod(vec3(0.0, 1.0, 1.55), vec3(0.0, 2.5, 1.55), 0.02, DARK);
    for (x, color) in [(-0.1, 0xb0_2e_26), (0.0, 0x20_2226), (0.1, 0x2a_5d_a8)] {
        let points = [
            vec3(x, 2.4, 1.56),
            vec3(x * 1.5, 1.9, 1.38),
            vec3(x * 1.5, 1.6, 1.3),
            vec3(x, 1.3, 1.4),
        ];
        dull.tube(&points, 0.018, color);
    }
    // Axles.
    for z in [STEER_Z, DRIVES_Z[0], DRIVES_Z[1]] {
        dull.rod(vec3(-0.9, RADIUS, z), vec3(0.9, RADIUS, z), 0.08, DARK);
    }
    model
}

/// The van. `down` is how far its legs are let down, up to the ground at 1.
pub fn trailer(down: f32) -> Model {
    let mut model = Model::default();
    let Model {
        paint,
        metal,
        dull,
        lamps,
    } = &mut model;
    let (long, middle) = ((NOSE - TAIL) / 2.0, (NOSE + TAIL) / 2.0);
    let high = (ROOF - FLOOR) / 2.0;
    // The box, in the trailer's own white, and its rails.
    let shell = 0xe9_ec_ee;
    dull.block(
        vec3(0.0, FLOOR + high, middle),
        vec3(HALF_WIDTH - 0.02, high - 0.02, long - 0.02),
        shell,
    );
    for side in [-1.0, 1.0] {
        let x = side * (HALF_WIDTH - 0.03);
        for y in [FLOOR + 0.09, ROOF - 0.05] {
            metal.block(
                vec3(x, y, middle),
                vec3(0.035, if y < 2.0 { 0.1 } else { 0.05 }, long),
                ALLOY,
            );
        }
        let out = Vec3::X * side;
        for k in 0..26 {
            let z = TAIL + 0.35 + k as f32 * (2.0 * long - 0.7) / 25.0;
            dull.panel(
                vec3(side * (HALF_WIDTH - 0.017), FLOOR + high, z),
                Vec3::Z * 0.02,
                Vec3::Y * (high - 0.12),
                out,
                0xc9_ce_d2,
            );
        }
        // Two stripes in the tractor's color.
        for (y, wide) in [(2.15, 0.17), (1.82, 0.06)] {
            paint.panel(
                vec3(side * (HALF_WIDTH - 0.012), y, middle),
                Vec3::Z * (long - 0.1),
                Vec3::Y * wide,
                out,
                WHITE,
            );
        }
        // Tape along the lower rail, and lamps.
        for k in 0..14 {
            let z = TAIL + 0.6 + k as f32 * 1.14;
            let color = if k % 2 == 0 { RED } else { 0xf0_f0_f0 };
            dull.panel(
                vec3(side * (HALF_WIDTH + 0.007), FLOOR + 0.1, z),
                Vec3::Z * 0.28,
                Vec3::Y * 0.03,
                out,
                color,
            );
        }
        for (z, color) in [(NOSE - 0.15, AMBER), (middle, AMBER), (TAIL + 0.15, RED)] {
            lamps.block(
                vec3(side * (HALF_WIDTH + 0.005), FLOOR + 0.2, z),
                vec3(0.012, 0.03, 0.06),
                color,
            );
        }
        // A skirt between the legs and the wheels.
        dull.block(
            vec3(side * 1.24, 0.82, -6.9),
            vec3(0.012, 0.36, 3.7),
            0xd4_d8_db,
        );
        // Legs.
        let foot = 0.45 * (1.0 - down);
        dull.block(vec3(side * 0.8, 0.95, -2.52), vec3(0.07, 0.25, 0.07), DARK);
        metal.block(
            vec3(side * 0.8, (foot + 1.0) / 2.0, -2.52),
            vec3(0.05, (1.0 - foot) / 2.0, 0.05),
            ALLOY,
        );
        dull.block(
            vec3(side * 0.8, foot + 0.025, -2.52),
            vec3(0.14, 0.025, 0.14),
            DARK,
        );
        // Flaps behind the wheels.
        dull.block(
            vec3(side * 0.96, 0.62, -13.72),
            vec3(0.3, 0.42, 0.012),
            BLACK,
        );
    }
    dull.rod(vec3(-0.8, 0.8, -2.52), vec3(0.8, 0.8, -2.52), 0.03, DARK);
    // The roof, which one sees most of, with the bows under its skin.
    for k in 0..27 {
        let z = TAIL + 0.3 + k as f32 * (2.0 * long - 0.6) / 26.0;
        dull.block(
            vec3(0.0, ROOF - 0.013, z),
            vec3(HALF_WIDTH - 0.1, 0.012, 0.025),
            0xd3_d8_db,
        );
    }
    for z in [TAIL + 0.7, NOSE - 0.7] {
        paint.block(
            vec3(0.0, ROOF - 0.01, z),
            vec3(HALF_WIDTH - 0.1, 0.016, 0.22),
            WHITE,
        );
    }
    // The nose, with its corner posts.
    for side in [-1.0, 1.0] {
        metal.block(
            vec3(side * (HALF_WIDTH - 0.05), FLOOR + high, NOSE - 0.04),
            vec3(0.05, high, 0.045),
            ALLOY,
        );
    }
    dull.block(vec3(0.0, 2.0, NOSE - 0.005), vec3(0.3, 0.18, 0.02), DARK);
    // The doors, with four locking bars, hinges and a frame.
    let back = TAIL + 0.012;
    let out = Vec3::NEG_Z;
    for (x, y, half) in [
        (0.0, ROOF - 0.06, vec3(HALF_WIDTH, 0.07, 0.03)),
        (0.0, FLOOR + 0.06, vec3(HALF_WIDTH, 0.07, 0.03)),
        (-1.25, FLOOR + high, vec3(0.055, high, 0.03)),
        (1.25, FLOOR + high, vec3(0.055, high, 0.03)),
    ] {
        metal.block(vec3(x, y, TAIL + 0.03), half, ALLOY);
    }
    dull.panel(
        vec3(0.0, FLOOR + high, back - 0.004),
        Vec3::X * 0.012,
        Vec3::Y * (high - 0.12),
        out,
        BLACK,
    );
    for x in [-0.95, -0.35, 0.35, 0.95] {
        metal.rod(
            vec3(x, FLOOR + 0.16, back - 0.04),
            vec3(x, ROOF - 0.16, back - 0.04),
            0.022,
            CHROME,
        );
        metal.block(
            vec3(x + 0.12, 2.1, back - 0.05),
            vec3(0.14, 0.025, 0.02),
            ALLOY,
        );
    }
    for side in [-1.0, 1.0] {
        for k in 0..4 {
            let y = FLOOR + 0.35 + k as f32 * 0.72;
            metal.block(
                vec3(side * 1.15, y, back - 0.012),
                vec3(0.09, 0.03, 0.02),
                ALLOY,
            );
        }
        for k in 0..3 {
            let color = if k % 2 == 0 { RED } else { 0xf0_f0_f0 };
            dull.panel(
                vec3(side * (0.25 + k as f32 * 0.4), 0.58, TAIL - 0.004),
                Vec3::X * 0.19,
                Vec3::Y * 0.045,
                out,
                color,
            );
        }
        metal.block(
            vec3(side * 0.6, 0.85, TAIL + 0.09),
            vec3(0.05, 0.3, 0.05),
            ALLOY,
        );
        lamps.block(
            vec3(side * 1.16, ROOF - 0.06, TAIL - 0.005),
            vec3(0.06, 0.03, 0.012),
            RED,
        );
    }
    for x in [-0.16, 0.0, 0.16] {
        lamps.block(
            vec3(x, ROOF - 0.06, TAIL - 0.005),
            vec3(0.05, 0.025, 0.012),
            RED,
        );
    }
    // What keeps cars from going under.
    metal.block(vec3(0.0, 0.58, TAIL + 0.05), vec3(1.2, 0.06, 0.05), ALLOY);
    // The slider with the axles.
    for side in [-1.0, 1.0] {
        dull.block(vec3(side * 0.5, 1.08, TANDEM), vec3(0.05, 0.09, 1.7), DARK);
    }
    for z in TANDEM_Z {
        dull.rod(vec3(-0.9, RADIUS, z), vec3(0.9, RADIUS, z), 0.08, DARK);
        for side in [-1.0, 1.0] {
            dull.rod(
                vec3(side * 0.5, 1.0, z + 0.45),
                vec3(side * 0.5, RADIUS, z),
                0.05,
                DARK,
            );
        }
    }
    model
}

/// The wheels of a part that never moves, in place.
pub fn wheels(trailer: bool) -> Skin {
    let mut skin = Skin::default();
    let axles: &[f32] = if trailer { &TANDEM_Z } else { &DRIVES_Z };
    for side in [-1.0, 1.0] {
        for &z in axles {
            for (k, x) in DUAL_X.into_iter().enumerate() {
                wheel(&mut skin, vec3(side * x, RADIUS, z), side, k == 1);
            }
        }
        if !trailer {
            wheel(
                &mut skin,
                vec3(side * STEER_X, RADIUS, STEER_Z),
                side,
                false,
            );
        }
    }
    skin
}

/// Lamps at the back of the trailer that light up: when it brakes, and when it backs up.
pub fn lights() -> [Skin; 2] {
    let mut all = [Skin::default(), Skin::default()];
    for side in [-1.0, 1.0] {
        all[0].block(
            vec3(side * 0.95, 0.98, TAIL - 0.01),
            vec3(0.2, 0.06, 0.02),
            WHITE,
        );
        all[1].block(
            vec3(side * 0.62, 0.98, TAIL - 0.01),
            vec3(0.08, 0.055, 0.02),
            WHITE,
        );
    }
    all
}

pub fn car() -> Model {
    let mut model = Model::default();
    let Model {
        paint, dull, lamps, ..
    } = &mut model;
    let body = [
        (-2.22, 0.36),
        (2.2, 0.32),
        (2.25, 0.62),
        (1.95, 0.8),
        (0.9, 0.93),
        (-1.7, 0.95),
        (-2.2, 0.84),
    ];
    hull(paint, &body, 0.9, 0.08, WHITE);
    let cabin = [
        (-1.85, 0.9),
        (1.05, 0.9),
        (0.2, 1.36),
        (-0.2, 1.42),
        (-1.05, 1.42),
        (-1.4, 1.32),
    ];
    hull(dull, &cabin, 0.76, 0.1, GLASS);
    hull(
        paint,
        &[(-1.12, 1.4), (0.08, 1.4), (-0.1, 1.45), (-1.0, 1.45)],
        0.66,
        0.02,
        WHITE,
    );
    for side in [-1.0, 1.0] {
        for z in [-1.35, 1.4] {
            let at = vec3(side * 0.8, 0.33, z);
            turned(
                dull,
                at,
                Vec3::X * side,
                14,
                &[
                    (-0.1, 0.33, BLACK),
                    (0.1, 0.33, BLACK),
                    (0.115, 0.22, ALLOY),
                    (0.09, 0.0, ALLOY),
                ],
            );
        }
        lamps.block(
            vec3(side * 0.66, 0.66, 2.2),
            vec3(0.16, 0.05, 0.03),
            0xfb_f4_e2,
        );
        lamps.block(vec3(side * 0.66, 0.74, -2.2), vec3(0.17, 0.05, 0.03), RED);
        dull.block(vec3(side * 0.98, 0.98, 0.62), vec3(0.09, 0.06, 0.05), DARK);
    }
    model
}

pub fn cone() -> Skin {
    let mut skin = Skin::default();
    const ORANGE: u32 = 0xf2_61_18;
    const BAND: u32 = 0xf4_f4_f0;
    skin.block(Vec3::Y * 0.025, vec3(0.25, 0.025, 0.25), 0x22_24_28);
    let out = |y: f32| 0.19 - 0.15 * y;
    let stations = [
        (0.05, ORANGE),
        (0.42, BAND),
        (0.58, ORANGE),
        (0.7, BAND),
        (0.8, ORANGE),
        (1.0, ORANGE),
    ];
    let mut outline: Vec<_> = stations.map(|(y, color)| (y, out(y), color)).to_vec();
    outline.push((1.0, 0.0, ORANGE));
    turned(&mut skin, Vec3::ZERO, Vec3::Y, 14, &outline);
    skin
}

/// How far a wheel is turned around its axle, after how it is steered.
pub fn rolled(steer: f32, roll: f32) -> Quat {
    Quat::from_rotation_y(steer) * Quat::from_rotation_x(roll)
}
