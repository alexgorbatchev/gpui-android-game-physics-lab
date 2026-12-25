//! The shell is open over each wheel and behind the cab. Everything here moves with
//! the chassis, even the spare. The suspension and the four road wheels move separately.

use bevy::math::{Vec3, vec3};

use super::{ALLOY, DARK, ORANGE, STEEL, WHITE, mesh::Skin, spare, tower};

const INK: u32 = 0x161e29;
const IVORY: u32 = 0xfff5da;
const GOLD: u32 = 0xffb315;
const GLASS: u32 = 0x173552;
const RED: u32 = 0xff1808;
const LED: u32 = 0xfffbd9;

#[derive(Default)]
pub(super) struct Bodywork {
    pub paint: Skin,
    pub trim: Skin,
    pub glass: Skin,
    pub lamps: Skin,
}

pub(super) fn body() -> Bodywork {
    let mut shell = Bodywork::default();
    let frame = &mut shell.trim;
    frame.block(vec3(0.0, -0.12, 0.0), vec3(0.5, 0.145, 1.38), DARK);
    frame.block(vec3(0.0, 0.106, 0.0), vec3(0.75, 0.282, 0.436), INK);
    frame.block(vec3(0.0, 0.163, 1.01), vec3(0.56, 0.172, 0.58), DARK);
    for side in [-1.0, 1.0] {
        fender(&mut shell, side, 1.0);
        fender(&mut shell, side, -1.0);
        door(&mut shell, side);
    }
    cab(&mut shell);
    cockpit(&mut shell.trim);
    front(&mut shell);
    bed(&mut shell);
    shell
}

/// A section through the fiberglass from the inner rail, across the shoulder, down to
/// the lip of the wheel arch. The flares taper back in at the bumpers and at the doors.
fn fender(shell: &mut Bodywork, side: f32, end: f32) {
    let x = Vec3::X * side;
    let y = Vec3::Y;
    let nose = end > 0.0;
    let mount = tower(side, end);
    shell
        .trim
        .rod(mount - x * 0.087, mount + x * 0.079, 0.043, STEEL);
    for brace in [-0.18, 0.18] {
        shell
            .trim
            .rod(mount, vec3(0.495 * side, 0.032, end + brace), 0.029, STEEL);
    }
    // Along the body, height of the opening, half-width and height of the shoulder.
    let sections = [
        (0.425, -0.153, 0.82, 0.444),
        (0.476, -0.086, 0.87, 0.461),
        (0.493, 0.065, 0.921, 0.474),
        (0.550, 0.207, 0.977, 0.491),
        (0.636, 0.320, 1.012, 0.520),
        (0.738, 0.399, 1.037, 0.548),
        (0.860, 0.449, 1.052, 0.565),
        (1.000, 0.464, 1.057, 0.570),
        (1.140, 0.449, 1.053, 0.556),
        (1.262, 0.399, 1.040, 0.524),
        (1.364, 0.320, 1.025, 0.493),
        (1.450, 0.207, 1.005, 0.466),
        (1.510, 0.065, 0.972, 0.429),
        (1.545, 0.022, 0.938, 0.408),
        (1.653, 0.055, 0.851, 0.361),
    ];
    let section = |(z, arch, width, top): (f32, f32, f32, f32)| {
        let at = |w, h| vec3(w * side, h, z * end);
        let rail = if nose { 0.58 } else { 0.50 };
        let height = if nose { hood(z) } else { top - 0.048 };
        [
            at(rail, height),
            at(width - 0.139, top - 0.009),
            at(width - 0.088, top),
            at(width - 0.032, top - 0.019),
            at(width, top - 0.063),
            at(width, arch + 0.023),
            at(width + 0.007, arch),
            at(0.61, (arch - 0.014).min(height - 0.014)),
        ]
    };
    let rows = sections.map(section);
    if nose {
        // Follow the curve of the shoulder all the way around the headlight.
        let lip = &rows[rows.len() - 1];
        for pair in lip[..5].windows(2) {
            let (a, b) = (pair[0], pair[1]);
            shell
                .paint
                .face([a, b, b.with_y(0.164), a.with_y(0.164)], Vec3::Z, WHITE);
        }
    }
    // Keep the highlight continuous around each arch, but let the lip break it.
    let normal = |row: usize, i: usize| {
        let prev = &rows[row.saturating_sub(1)];
        let next = &rows[(row + 1).min(rows.len() - 1)];
        let along = next[i] - prev[i];
        let line = &rows[row];
        let across = line[(i + 1).min(5)] - line[i.saturating_sub(1)];
        along.cross(across).normalize() * (end * side)
    };
    for (row, pair) in rows.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        for (i, out) in [y, y, y + x, y + x, x, x, -y].into_iter().enumerate() {
            let quad = [a[i], b[i], b[i + 1], a[i + 1]];
            if i < 5 {
                shell.paint.patch(
                    quad,
                    [
                        normal(row, i),
                        normal(row + 1, i),
                        normal(row + 1, i + 1),
                        normal(row, i + 1),
                    ],
                    WHITE,
                );
            } else {
                shell
                    .trim
                    .face(quad, out, if i == 5 { STEEL } else { DARK });
            }
        }
        // The front rail closes off the engine bay, the rear one faces the spare.
        shell.trim.face(
            [a[0], b[0], b[0].with_y(0.0), a[0].with_y(0.0)],
            if nose { x } else { -x },
            INK,
        );
    }
}

fn door(shell: &mut Bodywork, side: f32) {
    let (x, y, z) = (Vec3::X * side, Vec3::Y, Vec3::Z);
    let trim = &mut shell.trim;
    shell
        .paint
        .panel(x * 0.820 + y * 0.114, z * 0.425, y * 0.267, x, WHITE);
    shell.paint.panel(
        x * 0.779 + y * 0.4125,
        z * 0.425,
        y * 0.0315 - x * 0.041,
        x + y,
        WHITE,
    );
    shell
        .paint
        .panel(x * 0.369 + y * 0.444, z * 0.425, x * 0.369, y, WHITE);
    trim.block(x * 0.774 - y * 0.155, vec3(0.048, 0.035, 0.426), DARK);
    trim.rod(
        x * 0.816 - y * 0.186 - z * 0.48,
        x * 0.816 - y * 0.186 + z * 0.48,
        0.029,
        STEEL,
    );

    // Slanted number board and the two stripes that run down to the sill.
    let at = |front, height| x * 0.824 + z * front + y * height;
    let stripe = |a, b| {
        [
            at(a, -0.143),
            at(b, -0.143),
            at(b + 0.135, 0.362),
            at(a + 0.135, 0.362),
        ]
    };
    trim.face(stripe(-0.424, -0.362), x, IVORY);
    trim.face(stripe(-0.35, 0.169), x, INK);
    trim.face(stripe(0.18, 0.217), x, GOLD);
    number(
        trim,
        x * 0.832 - z * 0.025 + y * 0.102,
        -z * side * 0.201,
        y * 0.144,
        x,
    );
    trim.block(
        x * 0.835 - z * 0.324 + y * 0.312,
        vec3(0.012, 0.018, 0.064),
        DARK,
    );
    for sign in [-1.0, 1.0] {
        trim.panel(
            x * 0.822 + y * 0.128 + z * sign * 0.416,
            z * 0.005,
            y * 0.237,
            x,
            STEEL,
        );
    }
}

/// A pair of raked, solid racing numerals, with u to the viewer's right and v up.
fn number(trim: &mut Skin, center: Vec3, u: Vec3, v: Vec3, out: Vec3) {
    let at = |x: f32, y: f32| center + u * (x + 0.129 * y) + v * y;
    let mut stroke = |a, b, c, d, lo, hi| {
        trim.face([at(a, lo), at(b, lo), at(d, hi), at(c, hi)], out, IVORY);
    };
    stroke(-0.93, -0.066, -0.87, -0.125, 0.65, 1.0);
    stroke(-0.408, -0.066, -0.408, -0.066, 0.16, 0.65);
    stroke(-0.93, -0.122, -0.87, -0.066, -0.18, 0.16);
    stroke(-0.93, -0.585, -0.93, -0.585, -0.65, -0.18);
    stroke(-0.93, -0.066, -0.93, -0.066, -1.0, -0.65);
    stroke(0.064, 0.93, 0.064, 0.93, 0.65, 1.0);
    stroke(0.102, 0.474, 0.56, 0.93, -1.0, 0.65);
}

fn hood(z: f32) -> f32 {
    0.47 - (z - 0.44) * 0.094
}

fn cab(shell: &mut Bodywork) {
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    let trim = &mut shell.trim;
    let base = |s: f32, front| vec3(s * 0.735, 0.432, if front { 0.612 } else { -0.653 });
    let top = |s: f32, front| vec3(s * 0.611, 0.916, if front { 0.198 } else { -0.526 });
    for front in [true, false] {
        let out = if front { z } else { -z };
        let crown = if front { 0.067 } else { 0.029 };
        let panel = |s: f32, h: f32| {
            base(s, front).lerp(top(s, front), h)
                + out * (crown * (1.0 - s * s - (s.abs() - s * s) * h))
        };
        // A shallow bow in both screens catches a moving reflection.
        for pair in [-1.0, -0.93, -0.62, -0.31, 0.0, 0.31, 0.62, 0.93, 1.0].windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let band = |lo, hi| [panel(a, lo), panel(b, lo), panel(b, hi), panel(a, hi)];
            trim.face(band(0.0, 0.107), out, DARK);
            trim.face(band(0.86, 1.0), out, DARK);
            if a == -1.0 || b == 1.0 {
                trim.face(band(0.107, 0.86), out, DARK);
            } else {
                let normal = |s: f32| {
                    (out + y * if front { 0.855 } else { 0.26 } + x * (s * crown * 3.0)).normalize()
                };
                let (l, r) = (normal(a), normal(b));
                shell.glass.patch(band(0.107, 0.86), [l, r, r, l], GLASS);
            }
        }
    }
    for s in [-1.0, 1.0] {
        let out = x * s;
        let pane = |u: f32, v: f32| {
            base(s, false)
                .lerp(top(s, false), v)
                .lerp(base(s, true).lerp(top(s, true), v), u)
        };
        let band = |a, b, lo, hi| [pane(a, lo), pane(b, lo), pane(b, hi), pane(a, hi)];
        trim.face(band(0.0, 1.0, 0.0, 0.11), out, INK);
        trim.face(band(0.0, 1.0, 0.895, 1.0), out, INK);
        for (a, b) in [(0.0, 0.062), (0.24, 0.316), (0.927, 1.0)] {
            trim.face(band(a, b, 0.11, 0.895), out, INK);
        }
        shell.glass.face(band(0.062, 0.24, 0.11, 0.895), out, GLASS);
        // Woven safety net in the open window.
        for i in 0..9 {
            let u = 0.357 + i as f32 * 0.066;
            trim.face(band(u - 0.009, u + 0.009, 0.11, 0.895), out, INK);
        }
        for i in 0..4 {
            let h = 0.265 + i as f32 * 0.16;
            trim.face(
                band(0.316, 0.927, h - 0.015, h + 0.015).map(|p| p + out * 0.003),
                out,
                INK,
            );
        }
        // A-pillars, sill and mirror stalks.
        shell.paint.rod(base(s, true), top(s, true), 0.034, WHITE);
        shell.paint.rod(base(s, false), top(s, false), 0.041, WHITE);
        shell.paint.rod(base(s, false), base(s, true), 0.032, WHITE);
        let hinge = pane(0.85, 0.22);
        let mirror = vec3(s * 0.892, 0.586, 0.396);
        trim.rod(hinge, mirror, 0.021, STEEL);
        trim.block(mirror, vec3(0.09, 0.051, 0.043), INK);
        trim.panel(mirror - z * 0.044, x * 0.078, y * 0.039, -z, ALLOY);
        // Wrap the roof over the top of the side glass.
        let lip = |s: f32, front| top(s, front) + y * 0.029 + out * 0.011;
        let rim = |front| vec3(0.552 * s, 0.985, if front { 0.197 } else { -0.490 });
        shell.paint.face(
            [top(s, false), top(s, true), lip(s, true), lip(s, false)],
            out,
            WHITE,
        );
        shell.paint.face(
            [lip(s, false), lip(s, true), rim(true), rim(false)],
            out + y,
            WHITE,
        );
        for front in [false, true] {
            let edge = if front { z } else { -z };
            let peak = top(0.0, front) + edge * if front { 0.067 } else { 0.029 };
            shell.paint.face(
                [top(s, front), peak, peak + y * 0.029, lip(s, front)],
                edge,
                WHITE,
            );
            shell.paint.face(
                [
                    lip(s, front),
                    peak + y * 0.029,
                    rim(front).with_x(0.0),
                    rim(front),
                ],
                edge + y,
                WHITE,
            );
        }
    }
    let roof = vec3(0.0, 0.985, -0.1465);
    shell.paint.panel(roof, x * 0.552, z * 0.3435, y, WHITE);
    trim.panel(roof + y * 0.004, x * 0.405, z * 0.3435, y, INK);
    number(trim, roof + y * 0.010, -x * 0.321, z * 0.258, y);
    for s in [-1.0, 1.0] {
        trim.panel(
            roof + y * 0.004 + x * (s * 0.456),
            x * 0.017,
            z * 0.3435,
            y,
            GOLD,
        );
    }

    // Roof bar with individual optics, end brackets and rear-facing amber markers.
    let bar = vec3(0.0, 1.034, 0.175);
    trim.block(bar, vec3(0.567, 0.051, 0.047), DARK);
    for s in [-1.0, 1.0] {
        trim.block(
            bar + x * s * 0.556 - y * 0.037,
            vec3(0.022, 0.069, 0.064),
            STEEL,
        );
    }
    for i in 0..14 {
        let at = bar + x * (i as f32 - 6.5) * 0.075;
        shell.lamps.panel(
            at + z * 0.049,
            x * 0.030,
            y * 0.029,
            z,
            if i == 0 || i == 13 { GOLD } else { LED },
        );
    }
    for i in -2..=2 {
        shell.lamps.block(
            vec3(i as f32 * 0.226, 0.936, -0.567),
            vec3(0.069, 0.017, 0.023),
            GOLD,
        );
    }
}

fn front(shell: &mut Bodywork) {
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    let trim = &mut shell.trim;
    let ridge = |w: f32, front| {
        let at = if front { 1.653 } else { 0.425 };
        vec3(w, hood(at), at)
    };
    shell.paint.face(
        [
            ridge(-0.58, false),
            ridge(0.58, false),
            ridge(0.58, true),
            ridge(-0.58, true),
        ],
        y,
        WHITE,
    );
    for s in [-1.0, 1.0] {
        let inner = |front| {
            ridge(s * if front { 0.307 } else { 0.427 }, front)
                + y * if front { 0.038 } else { 0.070 }
        };
        let outer = |front| ridge(s * if front { 0.384 } else { 0.518 }, front);
        shell.paint.face(
            [inner(false), outer(false), outer(true), inner(true)],
            y,
            WHITE,
        );
        trim.face(
            [
                inner(false),
                inner(true),
                inner(true).with_x(0.0),
                inner(false).with_x(0.0),
            ],
            y,
            INK,
        );
        trim.face(
            [
                inner(true),
                inner(true).with_x(0.0),
                ridge(0.0, true),
                ridge(0.307 * s, true),
            ],
            z,
            DARK,
        );
        for i in 0..4 {
            let at = inner(false).lerp(inner(true), 0.325 + i as f32 * 0.088);
            trim.brick(
                at - x * s * 0.162 + y * 0.008,
                x * 0.118,
                y * 0.015,
                z * 0.026 - y * 0.003,
                STEEL,
            );
        }
        // Flush catches on the two outer edges of the hood.
        let pin = vec3(s * 0.507, hood(1.41), 1.41);
        let up = y + z * 0.094;
        trim.rod(pin, pin + up * 0.009, 0.044, INK);
        trim.rod(pin + up * 0.009, pin + up * 0.016, 0.026, ALLOY);
        trim.panel(
            pin + up * 0.017,
            x * 0.006,
            (z - y * 0.094) * 0.020,
            up,
            DARK,
        );
    }

    grille(trim, &mut shell.lamps);
    // Bumper corners and running lights hugging each headlight cluster.
    for s in [-1.0, 1.0] {
        let corner = |w, h| vec3(w * s, h, 1.653);
        shell.paint.face(
            [
                corner(0.39, 0.014),
                corner(0.455, 0.164),
                corner(0.851, 0.164),
                corner(0.851, 0.055),
            ],
            z,
            WHITE,
        );
        shell.paint.face(
            [
                corner(0.455, 0.164),
                corner(0.44, hood(1.653)),
                corner(0.58, hood(1.653)),
                corner(0.58, 0.164),
            ],
            z,
            WHITE,
        );
        let lens = corner(0.642, 0.264) + z * 0.028;
        trim.block(lens, vec3(0.171, 0.083, 0.026), INK);
        for i in [-1.0, 1.0] {
            let lamp = lens + x * i * 0.071 + z * 0.026;
            trim.rod(lamp, lamp + z * 0.012, 0.048, ALLOY);
            shell
                .lamps
                .rod(lamp + z * 0.010, lamp + z * 0.017, 0.035, LED);
        }
        let bar = lens + z * 0.030;
        shell
            .lamps
            .panel(bar + y * 0.063, x * 0.156, y * 0.011, z, LED);
        shell
            .lamps
            .panel(bar + x * s * 0.148, x * 0.010, y * 0.06, z, GOLD);
        trim.tube(
            &[
                vec3(0.30 * s, -0.105, 1.69),
                vec3(0.762 * s, 0.026, 1.69),
                vec3(0.91 * s, 0.038, 1.525),
            ],
            0.042,
            INK,
        );
        trim.rod(
            vec3(0.33 * s, -0.112, 1.690),
            vec3(0.37 * s, 0.036, 1.690),
            0.033,
            STEEL,
        );
        let hook = vec3(0.342 * s, -0.084, 1.722);
        trim.tube(
            &[
                hook - x * 0.040,
                hook - x * 0.035 - y * 0.061,
                hook - y * 0.079,
                hook + x * 0.035 - y * 0.061,
                hook + x * 0.040,
            ],
            0.013,
            0xdb2812,
        );
    }
    // Front bash plate curls under the nose.
    trim.panel(
        vec3(0.0, -0.175, 1.497),
        x * 0.404,
        y * 0.121 + z * 0.199,
        z - y,
        ALLOY,
    );
    for i in -2..=2 {
        trim.panel(
            vec3(0.116 * i as f32, -0.17, 1.525),
            x * 0.016,
            y * 0.069 + z * 0.113,
            z - y,
            STEEL,
        );
    }
    trim.rod(
        vec3(-0.41, -0.055, 1.711),
        vec3(0.41, -0.055, 1.711),
        0.048,
        DARK,
    );
    trim.block(vec3(0.0, 0.005, 1.686), vec3(0.269, 0.045, 0.043), INK);
    for i in -3..=3 {
        shell.lamps.panel(
            vec3(i as f32 * 0.069, 0.005, 1.731),
            x * 0.028,
            y * 0.025,
            z,
            GOLD,
        );
    }
}

/// Slats in front of the radiator, with a bevelled surround and three clearance lights.
fn grille(trim: &mut Skin, lamps: &mut Skin) {
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    trim.block(vec3(0.0, 0.18, 1.585), vec3(0.817, 0.176, 0.045), DARK);
    for i in -9..=9 {
        trim.panel(
            vec3(i as f32 * 0.041, 0.18, 1.634),
            x * 0.005,
            y * 0.145,
            z,
            0x2c3440,
        );
    }
    for i in 0..4 {
        let at = vec3(0.0, 0.083 + i as f32 * 0.063, 1.652);
        let width = if i == 0 { 0.40 } else { 0.435 };
        trim.brick(at, x * width, y * 0.009, z * 0.021 - y * 0.008, 0x3d4857);
    }
    let center = vec3(0.0, 0.18, 1.65);
    for side in [-1.0, 1.0] {
        let line = [
            (0.0, 0.373),
            (0.425, 0.373),
            (0.468, 0.327),
            (0.468, 0.149),
            (0.408, 0.013),
            (0.0, 0.013),
        ];
        for pair in line.windows(2) {
            let edge = |(w, h): (f32, f32)| vec3(w * side, h, 1.653);
            let (a, b) = (edge(pair[0]), edge(pair[1]));
            let lip = |p: Vec3| center + (p - center) * vec3(0.92, 0.81, 1.0) + z * 0.029;
            trim.face([a, b, lip(b), lip(a)], z, STEEL);
            trim.face(
                [lip(a), lip(b), lip(b) - z * 0.052, lip(a) - z * 0.052],
                center - a,
                INK,
            );
        }
    }
    for i in -1..=1 {
        let at = vec3(i as f32 * 0.123, 0.336, 1.683);
        trim.block(at, vec3(0.049, 0.023, 0.009), INK);
        lamps.panel(at + z * 0.010, x * 0.030, y * 0.010, z, GOLD);
    }
}

fn bed(shell: &mut Bodywork) {
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    let trim = &mut shell.trim;
    trim.block(vec3(0.0, 0.04, -1.03), vec3(0.548, 0.049, 0.599), INK);
    trim.block(vec3(0.0, 0.227, -0.536), vec3(0.683, 0.221, 0.099), DARK);
    let tail = vec3(0.0, 0.022, -1.651);
    trim.block(tail, vec3(0.781, 0.087, 0.044), INK);
    trim.rod(
        tail - x * 0.791 - z * 0.065,
        tail + x * 0.791 - z * 0.065,
        0.040,
        STEEL,
    );
    trim.rod(
        tail - x * 0.437 - y * 0.205,
        tail + x * 0.437 - y * 0.205,
        0.036,
        STEEL,
    );
    for s in [-1.0, 1.0] {
        // Triangulated bed cage and the frame behind the cab.
        let top = vec3(s * 0.536, 0.917, -0.582);
        let rail = vec3(s * 0.533, 0.319, -1.62);
        trim.rod(top, rail, 0.035, STEEL);
        trim.rod(top, vec3(-s * 0.474, 0.141, -0.737), 0.023, STEEL);
        trim.rod(
            top.lerp(rail, 0.41),
            vec3(s * 0.464, 0.165, -0.92),
            0.029,
            ORANGE,
        );
        trim.rod(rail, tail + x * s * 0.534, 0.037, STEEL);
        trim.rod(
            tail + x * s * 0.777 - z * 0.065,
            tail + x * s * 0.437 - y * 0.205,
            0.037,
            STEEL,
        );
        trim.rod(
            tail + x * s * 0.172,
            tail + x * s * 0.391 - y * 0.205,
            0.028,
            STEEL,
        );

        let rear = vec3(s * 0.677, 0.199, -1.636);
        shell.paint.block(rear, vec3(0.174, 0.147, 0.029), WHITE);
        trim.block(rear - z * 0.032, vec3(0.146, 0.124, 0.020), DARK);
        for v in [-1.0, 0.0, 1.0] {
            let lamp = rear - z * 0.054 + y * v * 0.071;
            shell.lamps.panel(lamp, x * 0.119, y * 0.023, -z, RED);
        }
        let pipe = vec3(s * 0.466, -0.106, -1.716);
        trim.rod(pipe + z * 0.38, pipe, 0.059, ALLOY);
        trim.rod(pipe, pipe - z * 0.003, 0.044, DARK);

        // The straps run over the tire shoulders and meet at a buckle in the center.
        let mount = spare();
        let path = [(0.0, 0.18), (0.291, 0.18), (0.421, 0.147), (0.477, -0.158)];
        for pair in path.windows(2) {
            for angle in [0.84_f32, -0.84] {
                let (sin, cos) = angle.sin_cos();
                let point = |(w, h)| mount.transform_point(vec3(h, w * sin, s * w * cos));
                let width = mount.rotation * vec3(0.0, cos, -s * sin) * 0.022;
                let p = point(pair[0]);
                let q = point(pair[1]);
                trim.brick(
                    (p + q) * 0.5,
                    width,
                    (q - p) * 0.5,
                    width.cross(q - p).normalize() * 0.006,
                    GOLD,
                );
            }
        }
    }
    let mount = spare();
    let buckle = mount.transform_point(Vec3::X * 0.192);
    trim.brick(
        buckle,
        x * 0.071,
        mount.rotation * Vec3::X * 0.018,
        mount.rotation * Vec3::Z * 0.052,
        ALLOY,
    );
    let board = tail - z * 0.113 - y * 0.044;
    trim.block(board, vec3(0.175, 0.105, 0.012), DARK);
    number(trim, board - z * 0.016, -x * 0.125, y * 0.081, -z);
}

/// The two bucket seats, harnesses, roll cage and wheel are visible through the glazing.
fn cockpit(trim: &mut Skin) {
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    trim.block(vec3(0.0, 0.907, -0.158), vec3(0.61, 0.012, 0.359), DARK);
    trim.block(vec3(0.0, 0.478, 0.351), vec3(0.660, 0.049, 0.115), DARK);
    trim.block(vec3(0.0, 0.457, 0.0), vec3(0.692, 0.014, 0.36), INK);
    for s in [-1.0, 1.0] {
        let seat = vec3(s * 0.331, 0.550, -0.24);
        trim.brick(seat, x * 0.193, y * 0.157 - z * 0.03, z * 0.051, DARK);
        trim.block(seat + y * 0.202 - z * 0.043, vec3(0.116, 0.080, 0.059), INK);
        for hand in [-1.0, 1.0] {
            let bolster = seat + x * (hand * 0.165) + z * 0.057;
            trim.brick(bolster, x * 0.034, y * 0.152 - z * 0.04, z * 0.068, STEEL);
            trim.brick(
                seat + x * (hand * 0.081) + y * 0.037 + z * 0.051,
                x * 0.019,
                y * 0.120 - z * 0.025,
                z * 0.008,
                GOLD,
            );
        }
        let post = vec3(0.573 * s, 0.869, -0.443);
        trim.tube(
            &[
                vec3(0.66 * s, 0.432, -0.49),
                post,
                vec3(0.566 * s, 0.871, 0.175),
                vec3(0.672 * s, 0.432, 0.526),
            ],
            0.026,
            ORANGE,
        );
        trim.rod(post, vec3(-0.594 * s, 0.450, -0.464), 0.018, STEEL);
    }
    let hub = vec3(0.33, 0.548, 0.149);
    trim.rod(hub, hub + z * 0.14 - y * 0.065, 0.038, STEEL);
    let wheel: Vec<_> = (0..=16)
        .map(|i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
            hub + vec3(0.137 * c, 0.116 * s, 0.067 * s)
        })
        .collect();
    trim.tube(&wheel, 0.014, DARK);
    for k in [0, 8, 12] {
        trim.rod(hub, wheel[k], 0.015, ALLOY);
    }
}
