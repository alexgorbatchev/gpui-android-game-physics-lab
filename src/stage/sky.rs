//! Meshes for the games in space: the stars behind them, their planets and their lights. All of them
//! carry their colors in their points, so none needs a texture.

use std::f32::consts::{PI, TAU};

use bevy::{
    asset::RenderAssetUsages,
    math::{Quat, Vec2, Vec3},
    mesh::{Indices, Mesh, PrimitiveTopology},
};

use crate::{games::Shine, scene::Dice, sim::Sim};

/// How far behind the plane that a game plays in the stars are.
const FAR: f32 = 24.0;
/// How far away the stars are that are all around.
const DOME: f32 = 480.0;
/// How much more light planets give back than they get, for they glow a little themselves.
const BRIGHT: f32 = 1.7;

#[derive(Default)]
struct Sheet {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    corners: Vec<u32>,
    /// How lights turn to face the eye, and where it is if it can be anywhere.
    turn: Quat,
    eye: Option<Vec3>,
}

impl Sheet {
    fn point(&mut self, at: Vec3, normal: Vec3, color: Vec3) -> u32 {
        self.points.push(at.to_array());
        self.normals.push(normal.to_array());
        self.colors.push(color.extend(1.0).to_array());
        self.points.len() as u32 - 1
    }

    /// Light of a color, which covers more of what is behind it the brighter it is. Were it
    /// added instead, yellow over violet would come out pink.
    fn glow(&mut self, at: Vec3, color: Vec3, light: f32) -> u32 {
        let most = color.max_element().max(0.001);
        let cover = most * light / (1.0 + most * light);
        let k = self.point(at, Vec3::Z, shown(color / most));
        self.colors[k as usize][3] = cover;
        k
    }

    fn quad(&mut self, [a, b, c, d]: [u32; 4]) {
        self.corners.extend([a, b, c, a, c, d]);
    }

    /// Light that fades from the middle out.
    fn halo(&mut self, at: Vec3, size: f32, color: Vec3) {
        // Small ones need fewer rings to look smooth.
        let count = if size < 1.0 { 4 } else { 7 };
        let mut rings = [(1.0, 0.0); 7];
        for (k, ring) in rings[..count].iter_mut().enumerate() {
            let out = (k + 1) as f32 / count as f32;
            *ring = (out, (1.0 - out).powi(3));
        }
        if size < 1.0 {
            self.rings::<12>(at, size, color, &rings[..count]);
        } else {
            self.rings::<24>(at, size, color, &rings);
        }
    }

    /// Light that fades from ring to ring.
    fn rings<const SIDES: usize>(
        &mut self,
        at: Vec3,
        size: f32,
        color: Vec3,
        rings: &[(f32, f32)],
    ) {
        let middle = self.glow(at, color, 1.0);
        let mut inner = [middle; SIDES];
        for (ring, &(out, light)) in rings.iter().enumerate() {
            let mut outer = inner;
            for (k, corner) in outer.iter_mut().enumerate() {
                let way = Vec2::from_angle(k as f32 / SIDES as f32 * TAU) * out * size;
                *corner = self.glow(at + self.turn * way.extend(0.0), color, light);
            }
            for k in 0..SIDES {
                let next = (k + 1) % SIDES;
                if ring == 0 {
                    self.corners.extend([middle, outer[k], outer[next]]);
                } else {
                    self.quad([inner[k], outer[k], outer[next], inner[next]]);
                }
            }
            inner = outer;
        }
    }

    /// A band of light, brightest along its middle.
    fn streak(&mut self, points: &[(Vec3, f32, f32)], color: Vec3) {
        let mut last: Option<[u32; 3]> = None;
        for (k, (at, wide, light)) in points.iter().enumerate() {
            let before = points[k.saturating_sub(1)].0;
            let after = points[(k + 1).min(points.len() - 1)].0;
            let side = match self.eye {
                Some(eye) => (after - before).cross(eye - at).normalize_or(Vec3::X),
                None => {
                    let along = (after - before).truncate().normalize_or(Vec2::Y);
                    along.perp().extend(0.0)
                }
            } * *wide;
            let now = [
                self.glow(at + side, color, 0.0),
                self.glow(*at, color, *light),
                self.glow(at - side, color, 0.0),
            ];
            if let Some(last) = last {
                self.quad([last[0], now[0], now[1], last[1]]);
                self.quad([last[1], now[1], now[2], last[2]]);
            }
            last = Some(now);
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.corners))
    }
}

/// Smooth noise from 0 to 1 with bumps about one apart.
pub fn noise(at: Vec3) -> f32 {
    let cell = at.floor();
    let part = at - cell;
    let part = part * part * (3.0 - 2.0 * part);
    let corner = |x: f32, y: f32, z: f32| {
        let at = (cell + Vec3::new(x, y, z)).as_ivec3();
        let mut hash = (at.x.wrapping_mul(374_761_393) as u32)
            .wrapping_add(at.y.wrapping_mul(668_265_263) as u32)
            .wrapping_add(at.z.wrapping_mul(1_274_126_177) as u32);
        hash = (hash ^ (hash >> 13)).wrapping_mul(1_274_126_177);
        ((hash ^ (hash >> 16)) & 0xffff) as f32 / 65535.0
    };
    let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
    let row = |y: f32, z: f32| mix(corner(0.0, y, z), corner(1.0, y, z), part.x);
    let sheet = |z: f32| mix(row(0.0, z), row(1.0, z), part.y);
    mix(sheet(0.0), sheet(1.0), part.z)
}

/// Noise with finer noise on top.
pub fn cloud(at: Vec3) -> f32 {
    noise(at) * 0.55 + noise(at * 2.1 + 7.0) * 0.28 + noise(at * 4.3 + 3.0) * 0.17
}

pub fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// A color as 0xRRGGBB, linear.
fn color(hex: u32) -> Vec3 {
    let [_, r, g, b] = hex.to_be_bytes();
    Vec3::new(f32::from(r), f32::from(g), f32::from(b)).map(|part| (part / 255.0).powf(2.2))
}

/// What a surface must shine with to look like `color` after Reinhard's curve.
fn shown(color: Vec3) -> Vec3 {
    color.map(|part| part / (1.0 - part.min(0.95)))
}

/// Violet haze and stars that fill the view of an eye `back` meters from z = 0, which sees
/// `half` of it to either side.
pub fn stars(half: Vec2, back: f32) -> Mesh {
    const GRID: [u32; 2] = [40, 60];
    let mut sheet = Sheet::default();
    // Some more, for when the view is wider than the game.
    let wide = half * (1.0 + FAR / back) * 1.7;
    let [columns, rows] = GRID;
    for row in 0..=rows {
        for column in 0..=columns {
            let share = Vec2::new(column as f32 / columns as f32, row as f32 / rows as f32);
            let at = (share * 2.0 - 1.0) * wide;
            // Where it is on the screen, from -1 to 1.
            let seen = (share * 2.0 - 1.0) * 1.7;
            let side = smooth(-0.9, 1.1, seen.x + seen.y * 0.15);
            let base = color(0x37_08_c4).lerp(color(0x8c_06_d6), side);
            let low = smooth(0.2, -1.1, seen.y);
            let base = base.lerp(color(0x86_3f_b4), low * 0.75);
            let haze = cloud((at * 0.075).extend(1.5));
            let base = base.lerp(color(0xc0_2a_b8), smooth(0.5, 0.8, haze) * 0.5);
            let dark = cloud((at * 0.05).extend(9.0));
            let base = base * (0.62 + 0.55 * dark);
            // The rim goes on far to the sides, where a low window shows more than the game.
            let rim = Vec2::new(
                if column == 0 || column == columns {
                    6.0
                } else {
                    1.0
                },
                if row == 0 || row == rows { 3.0 } else { 1.0 },
            );
            sheet.point((at * rim).extend(-FAR), Vec3::Z, shown(base));
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let k = row * (columns + 1) + column;
            sheet.quad([k, k + 1, k + columns + 2, k + columns + 1]);
        }
    }
    let mut dice = Dice(0x7E57_AB1E);
    let mut star = |z: f32, size: f32, light: Vec3| {
        let at = Vec2::new(dice.spread(1.0), dice.spread(1.0)) * wide;
        let [a, b, c, d] = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
            .map(|out| sheet.point((at + out * size).extend(z), Vec3::Z, light));
        sheet.quad([a, b, c, d]);
    };
    for k in 0..620 {
        let size = [0.05, 0.05, 0.06, 0.08, 0.11][k % 5];
        let light = [
            Vec3::splat(1.6),
            Vec3::new(1.0, 1.2, 2.4),
            Vec3::new(2.0, 1.4, 2.2),
        ][k % 3];
        star(-FAR + 0.05, size, light);
    }
    sheet.mesh()
}

/// Far stars that glow, to be added to those behind them.
fn beacons(sheet: &mut Sheet, half: Vec2, back: f32) {
    let mut dice = Dice(0x00C0_FFEE);
    let wide = half * (1.0 + FAR / back);
    for k in 0..26 {
        let at = Vec2::new(dice.spread(1.0), dice.spread(1.0)) * wide;
        let color = if k % 4 == 0 {
            Vec3::new(0.35, 0.3, 1.6)
        } else {
            Vec3::new(1.3, 0.12, 1.5)
        };
        let size = 0.45 + dice.unit() * 0.75;
        sheet.halo(at.extend(-FAR + 0.4), size, color);
    }
}

/// A direction, any as likely as another.
fn anywhere(dice: &mut Dice) -> Vec3 {
    let up = dice.spread(1.0);
    let side = Vec2::from_angle(dice.spread(PI)) * (1.0 - up * up).sqrt();
    Vec3::new(side.x, up, side.y)
}

/// The same haze and stars all around an eye in the middle.
pub fn dome() -> Mesh {
    const ACROSS: u32 = 96;
    const DOWN: u32 = 64;
    let mut sheet = Sheet::default();
    for row in 0..=DOWN {
        for column in 0..=ACROSS {
            let turn = column as f32 / ACROSS as f32 * TAU;
            let tilt = row as f32 / DOWN as f32 * PI;
            let at = Vec3::new(turn.cos() * tilt.sin(), tilt.cos(), turn.sin() * tilt.sin());
            let side = smooth(-0.8, 0.8, at.x + at.z * 0.3);
            let base = color(0x37_08_c4).lerp(color(0x8c_06_d6), side);
            let low = smooth(0.1, -0.9, at.y);
            let base = base.lerp(color(0x86_3f_b4), low * 0.75);
            let haze = cloud(at * 3.4 + 12.0);
            let base = base.lerp(color(0xc0_2a_b8), smooth(0.48, 0.75, haze) * 0.6);
            let dark = cloud(at * 2.3 + 31.0);
            sheet.point(at * DOME, -at, shown(base * (0.45 + 0.75 * dark)));
        }
    }
    for row in 0..DOWN {
        for column in 0..ACROSS {
            // Seen from inside.
            let k = row * (ACROSS + 1) + column;
            sheet.quad([k, k + ACROSS + 1, k + ACROSS + 2, k + 1]);
        }
    }
    let mut dice = Dice(0x7E57_AB1E);
    for k in 0..2400 {
        let at = anywhere(&mut dice);
        let size = [0.7, 0.7, 0.85, 1.1, 1.5][k % 5];
        let light = [
            Vec3::splat(1.6),
            Vec3::new(1.0, 1.2, 2.4),
            Vec3::new(2.0, 1.4, 2.2),
        ][k % 3];
        let (right, up) = at.any_orthonormal_pair();
        let corners = [right, up, -right, -up]
            .map(|out| sheet.point(at * (DOME - 6.0) + out * size, -at, light));
        let [a, b, c, d] = corners;
        sheet.quad([d, c, b, a]);
        sheet.quad([a, b, c, d]);
    }
    sheet.mesh()
}

/// All that shines now around an eye that can be anywhere, in one mesh.
pub fn lights_around(shine: &Shine, sim: &Sim, eye: Vec3, turn: Quat) -> Mesh {
    let mut sheet = Sheet {
        turn,
        eye: Some(eye),
        ..Sheet::default()
    };
    let ahead = turn * Vec3::NEG_Z;
    let mut dice = Dice(0x00C0_FFEE);
    for k in 0..130 {
        let at = anywhere(&mut dice);
        let color = if k % 4 == 0 {
            Vec3::new(0.35, 0.3, 1.6)
        } else {
            Vec3::new(1.3, 0.12, 1.5)
        };
        let size = 5.0 + dice.unit() * 7.0;
        if at.dot(ahead) > 0.6 {
            sheet.halo(eye + at * (DOME - 20.0), size, color);
        }
    }
    for body in &sim.bodies {
        if let crate::scene::Shape::Globe(kind, radius) = body.shape {
            let to = eye - body.at;
            let far = to.length().max(radius * 1.02);
            // From near by, less than half of it shows, and its edge is nearer than its middle.
            let edge = far / (far * far - radius * radius).sqrt();
            sheet.turn = Quat::from_rotation_arc(Vec3::Z, to.normalize_or(Vec3::Z));
            sheet.air(kind, body.at, radius * edge.min(3.0));
        }
    }
    sheet.turn = turn;
    let shows = |at: Vec3| (at - eye).dot(ahead) > 0.5;
    sheet.shine(shine, sim, shows);
    sheet.mesh()
}

impl Sheet {
    /// Air that catches the light around a planet.
    fn air(&mut self, kind: u8, at: Vec3, radius: f32) {
        let color = if kind == 0 {
            Vec3::new(1.5, 0.75, 0.75)
        } else {
            Vec3::new(0.45, 0.9, 1.9)
        };
        let rings: Vec<(f32, f32)> = (0..=10)
            .map(|k| {
                let far = k as f32 / 10.0;
                (0.98 + 0.5 * far, 1.1 * (1.0 - far).powi(3))
            })
            .collect();
        self.rings::<64>(at, radius, color, &rings);
    }

    /// The lights of a game, but for halos where nothing `shows`.
    fn shine(&mut self, shine: &Shine, sim: &Sim, shows: impl Fn(Vec3) -> bool) {
        for halo in shine.halos.iter().filter(|halo| shows(halo.at)) {
            self.halo(halo.at, halo.size, Vec3::from_array(halo.color));
        }
        for (body, size, color) in &shine.near {
            let at = sim.shown(*body).0 + self.turn * Vec3::Z * 0.4;
            if shows(at) {
                self.halo(at, *size, Vec3::from_array(*color));
            }
        }
        for streak in &shine.streaks {
            self.streak(&streak.points, Vec3::from_array(streak.color));
        }
        for (body, wide, color) in &shine.tails {
            let at = sim.shown(*body).0;
            let back = sim.velocity(*body) * -0.085;
            let points = [
                (at + back, 0.02, 0.0),
                (at + back * 0.4, wide * 0.8, 0.6),
                (at - back * 0.05, wide * 1.3, 1.4),
            ];
            self.streak(&points, Vec3::from_array(*color));
        }
    }
}

/// All that shines now, in one mesh.
pub fn lights(shine: &Shine, sim: &Sim, half: Vec2, back: f32) -> Mesh {
    let mut sheet = Sheet::default();
    beacons(&mut sheet, half, back);
    for body in &sim.bodies {
        if let crate::scene::Shape::Globe(kind, radius) = body.shape {
            sheet.air(kind, body.at, radius);
        }
    }
    sheet.shine(shine, sim, |_| true);
    sheet.mesh()
}

/// A planet of radius 1 with its poles on y.
pub fn globe(kind: u8) -> Mesh {
    const ACROSS: u32 = 120;
    const DOWN: u32 = 72;
    let mut sheet = Sheet::default();
    for row in 0..=DOWN {
        for column in 0..=ACROSS {
            let turn = column as f32 / ACROSS as f32 * TAU;
            let tilt = row as f32 / DOWN as f32 * PI;
            let at = Vec3::new(turn.cos() * tilt.sin(), tilt.cos(), turn.sin() * tilt.sin());
            let paint = if kind == 0 { bands(at) } else { ice(at) };
            sheet.point(at, at, paint);
        }
    }
    for row in 0..DOWN {
        for column in 0..ACROSS {
            let k = row * (ACROSS + 1) + column;
            sheet.quad([k, k + 1, k + ACROSS + 2, k + ACROSS + 1]);
        }
    }
    sheet.mesh()
}

/// Every climate in a band of its own, with clouds.
fn bands(at: Vec3) -> Vec3 {
    let waves = (cloud(at * 3.2) - 0.5) * 0.42;
    let height = at.y + waves;
    let steps = [
        (-1.0, 0xff_6a_2a),
        (-0.62, 0xff_8d_2e),
        (-0.36, 0xff_c2_3a),
        (-0.12, 0xb7_c8_3a),
        (0.12, 0x6f_c0_58),
        (0.34, 0x54_a8_ff),
        (0.56, 0x3f_6d_f0),
        (0.76, 0x6a_3a_d8),
        (0.95, 0xf4_e8_ff),
    ];
    let mut paint = color(steps[0].1);
    for pair in steps.windows(2) {
        let [(low, _), (high, next)] = [pair[0], pair[1]];
        // Steep between bands and flat within them.
        paint = paint.lerp(color(next), smooth(low + 0.05, high, height));
    }
    let grain = 0.86 + 0.28 * noise(at * 13.0);
    let clouds = smooth(0.6, 0.72, cloud(at * Vec3::new(2.6, 4.2, 2.6) + 20.0));
    (paint * grain).lerp(Vec3::splat(0.95), clouds * 0.9) * BRIGHT
}

/// Seas between ridges of ice.
fn ice(at: Vec3) -> Vec3 {
    let ridge = 1.0 - (cloud(at * 2.6 + 4.0) * 2.0 - 1.0).abs() * 5.0;
    let land = cloud(at * 1.7 + 11.0);
    let sea = color(0x3d_90_e0).lerp(color(0x8f_cf_ff), smooth(0.36, 0.62, land));
    let snow = smooth(0.35, 0.95, ridge).max(smooth(0.78, 0.95, at.y.abs()));
    sea.lerp(Vec3::splat(0.97), snow * 0.8) * BRIGHT
}
