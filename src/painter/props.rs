//! What a machine shows besides its bodies: wires, fuses, sparks and the looks of its parts.

use bevy::math::Vec2;
use gpui::{Pixels, Point, Window, rgba};

use super::{Batch, Painter};
use crate::{
    palette,
    scene::{Layer, Shape},
    works::{Look, Prop, Works},
};

/// Paints by color, so that each color costs one pass.
#[derive(Default)]
struct Paints(Vec<(u32, Batch)>);

impl Paints {
    fn of(&mut self, color: u32) -> &mut Batch {
        let k = self.0.iter().position(|(known, _)| *known == color);
        let k = k.unwrap_or_else(|| {
            self.0.push((color, Batch(None)));
            self.0.len() - 1
        });
        &mut self.0[k].1
    }

    /// In the order the colors were first used.
    fn paint(self, window: &mut Window) {
        for (color, batch) in self.0 {
            batch.paint(rgba(color), window);
        }
    }
}

const INK: u32 = 0x10_14_1c_ff;
const SHADE: u32 = 0x00_00_00_50;
const SHINE: u32 = 0xff_ff_ff_90;
const PALE: u32 = 0xe3_e8_ef_ff;
const STEEL: u32 = 0x8a_97_a8_ff;
const DARK: u32 = 0x4a_55_66_ff;
const IRON: u32 = 0x5a_66_7a_ff;
const BRASS: u32 = 0xc9_9a_3f_ff;
const RED: u32 = 0xe8_4a_3a_ff;
const GLOW: u32 = 0xff_e2_7a_ff;

impl Painter<'_> {
    /// Fuses and wires on the wall behind everything.
    pub(super) fn lines(&self, works: &Works, window: &mut Window) {
        let mut paints = Paints::default();
        for line in &works.lines {
            let (done, left) = line.split(line.burnt.unwrap_or(0.0));
            let mut draw = |points: &[Vec2], color: u32, width: f32| {
                for pair in points.windows(2) {
                    let (a, b) = (self.flat(pair[0]), self.flat(pair[1]));
                    paints.of(color).line(a, b, width);
                    // Rounds the corners.
                    paints.of(color).disk(b, width / 2.0);
                }
            };
            if line.wire {
                draw(&left, DARK, 2.5);
                draw(&done, 0xff_c8_57_60, 6.0);
                draw(&done, GLOW, 2.5);
            } else {
                draw(&left, 0xb8_a0_80_ff, 3.0);
                draw(&done, 0x2a_30_3a_ff, 2.0);
            }
        }
        paints.paint(window);
    }

    /// The looks of the parts, in front of the bodies or behind them.
    pub(super) fn props(&self, works: &Works, front: bool, window: &mut Window) {
        let mut paints = Paints::default();
        for prop in &works.props {
            if prop.body.is_some_and(|body| !self.sim.shown(body)) {
                continue;
            }
            if front
                == matches!(
                    prop.look,
                    Look::Handle(..) | Look::Rocket | Look::Springs(_)
                )
            {
                continue;
            }
            self.prop(prop, works, &mut paints);
        }
        if !front {
            self.hubs(&mut paints);
        }
        paints.paint(window);
    }

    /// Axles, and holes that show how gears turn.
    fn hubs(&self, paints: &mut Paints) {
        let scale = self.camera.scale();
        for (k, body) in self.sim.bodies.iter().enumerate() {
            let r = match body.shape {
                Shape::Gear(teeth, ..) => Shape::pitch(teeth) - 0.14,
                Shape::Ball(r) if body.layer == Layer::Back => r,
                _ => continue,
            };
            let (at, turn) = self.sim.pose(k);
            for hole in 0..5 {
                let out = Vec2::from_angle(hole as f32 / 5.0 * std::f32::consts::TAU) * r * 0.6;
                let hole = self.flat((at + turn * out.extend(0.0)).truncate());
                paints.of(SHADE).disk(hole, r * 0.2 * scale);
            }
            let middle = self.flat(at.truncate());
            paints.of(INK).disk(middle, 0.09 * scale);
            paints.of(PALE).disk(middle, 0.05 * scale);
        }
    }

    fn prop(&self, prop: &Prop, works: &Works, paints: &mut Paints) {
        let scale = self.camera.scale();
        let (at, turn) = match prop.body {
            Some(body) => {
                let (at, turn) = self.sim.pose(body);
                let turn = Vec2::from_angle(2.0 * turn.z.atan2(turn.w));
                (at.truncate() + turn.rotate(prop.at), turn)
            }
            None => (prop.at, Vec2::X),
        };
        let turn = turn.rotate(Vec2::from_angle(prop.angle));
        let spot = |x: f32, y: f32| self.flat(at + turn.rotate(Vec2::new(x, y)));
        let ring = |points: &[(f32, f32)]| -> Vec<Point<Pixels>> {
            points.iter().map(|&(x, y)| spot(x, y)).collect()
        };
        let slab =
            |x0: f32, y0: f32, x1: f32, y1: f32| ring(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
        // From 0 to 1 over the first `seconds` after it was switched on.
        let since = |seconds: f32| prop.on.map_or(0.0, |on| (on / seconds).min(1.0));
        match prop.look {
            Look::Lamp => {
                if prop.on.is_some() {
                    for (r, color) in [(0.55, 0xff_e2_7a_18), (0.36, 0xff_e2_7a_38)] {
                        paints.of(color).disk(spot(0.0, -0.2), r * scale);
                    }
                }
                let glass = if prop.on.is_some() { GLOW } else { DARK };
                paints.of(glass).disk(spot(0.0, -0.22), 0.13 * scale);
                paints.of(STEEL).convex(&slab(-0.06, -0.13, 0.06, 0.02));
            }
            Look::Scissors => {
                // Open until they are switched on.
                let open = 0.55 * (1.0 - since(0.15));
                for side in [-1.0, 1.0] {
                    let way = Vec2::from_angle(std::f32::consts::PI + open * side);
                    let place = |along: f32, off: f32| {
                        let at = way * along + way.perp() * off;
                        spot(at.x + 0.14, at.y)
                    };
                    paints.of(PALE).convex(&[
                        place(-0.03, -0.035),
                        place(0.42, 0.0),
                        place(-0.03, 0.035),
                    ]);
                    paints
                        .of(RED)
                        .line(place(0.0, 0.0), place(-0.14, 0.0), 0.05 * scale);
                    paints.of(RED).disk(place(-0.2, 0.0), 0.085 * scale);
                    paints.of(INK).disk(place(-0.2, 0.0), 0.045 * scale);
                }
            }
            Look::Button => {
                let down = 0.07 * since(0.1);
                paints.of(RED).convex(&slab(-0.2, 0.0, 0.2, 0.11 - down));
                paints.of(DARK).convex(&slab(-0.27, 0.0, 0.27, 0.035));
            }
            Look::Cannon => {
                // It jumps back and rolls forward again.
                let back = prop
                    .on
                    .map_or(0.0, |on| 0.3 * (-on * 4.0).exp() * (on * 40.0).min(1.0));
                let x = -back;
                paints.of(IRON).convex(&ring(&[
                    (x - 0.55, -0.24),
                    (x + 0.75, -0.19),
                    (x + 0.75, 0.19),
                    (x - 0.55, 0.24),
                ]));
                paints.of(IRON).disk(spot(x - 0.55, 0.0), 0.24 * scale);
                paints.of(IRON).disk(spot(x - 0.82, 0.0), 0.08 * scale);
                paints
                    .of(BRASS)
                    .convex(&slab(x + 0.66, -0.23, x + 0.78, 0.23));
                paints
                    .of(BRASS)
                    .convex(&slab(x - 0.2, -0.235, x - 0.1, 0.235));
                let wheel = spot(x - 0.1, -0.3);
                paints.of(0xa9_7c_50_ff).disk(wheel, 0.3 * scale);
                paints.of(0x5d_42_2a_ff).disk(wheel, 0.2 * scale);
                paints.of(BRASS).disk(wheel, 0.07 * scale);
            }
            Look::Bell => {
                // It rings for a second and a half.
                let sway = prop
                    .on
                    .map_or(0.0, |on| (on * 32.0).sin() * 0.35 * (-on * 2.2).exp());
                let lean = Vec2::from_angle(sway);
                let place = |x: f32, y: f32| {
                    let at = lean.rotate(Vec2::new(x, y));
                    spot(at.x - 0.42, at.y + 0.05)
                };
                paints.of(BRASS).convex(&[
                    place(-0.26, -0.34),
                    place(0.26, -0.34),
                    place(0.17, -0.2),
                    place(0.13, 0.0),
                    place(-0.13, 0.0),
                    place(-0.17, -0.2),
                ]);
                paints.of(BRASS).disk(place(0.0, 0.0), 0.13 * scale);
                paints.of(PALE).disk(place(0.0, -0.37), 0.06 * scale);
                if let Some(on) = prop.on.filter(|on| *on < 1.5) {
                    let light = ((1.0 - on / 1.5) * 200.0) as u32;
                    for k in 0..7 {
                        let way = Vec2::from_angle(k as f32 / 7.0 * std::f32::consts::TAU);
                        let near = 0.42 + (on * 3.0) % 0.25;
                        let (a, b) = (way * near, way * (near + 0.14));
                        let color = 0xff_e2_7a_00 | light;
                        paints
                            .of(color)
                            .line(place(a.x, a.y - 0.15), place(b.x, b.y - 0.15), 2.0);
                    }
                }
            }
            Look::Spikes => {
                for k in 0..5 {
                    let x = (k as f32 - 2.0) * 0.15;
                    paints.of(PALE).convex(&ring(&[
                        (x - 0.07, 0.15),
                        (x, -0.16),
                        (x + 0.07, 0.15),
                    ]));
                }
            }
            Look::Belt(half, r) => {
                let run = works
                    .belts
                    .iter()
                    .find(|(body, ..)| Some(*body) == prop.body)
                    .map_or(0.0, |(_, speed, run)| speed * run);
                // Cleats, which go round with it.
                let round = half * 4.0 + std::f32::consts::TAU * r;
                for k in 0..22 {
                    let along = (k as f32 / 22.0 * round + run).rem_euclid(round);
                    let (at, out) = belt(along, half, r);
                    let (a, b) = (at - out * 0.05, at + out * 0.005);
                    paints.of(STEEL).line(spot(a.x, a.y), spot(b.x, b.y), 3.0);
                }
                for x in [-half, 0.0, half] {
                    let middle = spot(x, 0.0);
                    paints.of(BRASS).disk(middle, 0.11 * scale);
                    let way = Vec2::from_angle(-run / r) * 0.09;
                    paints.of(INK).line(middle, spot(x + way.x, way.y), 2.0);
                }
            }
            Look::Handle(half, up) => {
                for x in [-half, half] {
                    paints
                        .of(PALE)
                        .line(spot(x * 0.95, 0.3), spot(0.0, up), 2.0);
                }
            }
            Look::Dynamite => {
                for k in 0..3 {
                    let x = (k as f32 - 1.0) * 0.2;
                    paints
                        .of(RED)
                        .convex(&slab(x - 0.095, -0.2, x + 0.095, 0.24));
                }
                paints.of(PALE).convex(&slab(-0.3, -0.07, 0.3, 0.07));
                paints.of(INK).line(spot(-0.2, 0.0), spot(0.2, 0.0), 2.0);
            }
            Look::Anvil => {
                let iron = 0x6b_77_88_ff;
                paints
                    .of(iron)
                    .convex(&ring(&[(-0.24, 0.13), (-0.42, 0.11), (-0.24, 0.0)]));
                paints.of(DARK).convex(&slab(-0.24, -0.06, 0.24, -0.02));
            }
            Look::Plunger => {
                let up = 0.26 * (1.0 - since(0.06));
                paints.of(PALE).convex(&slab(-0.03, 0.0, 0.03, up + 0.04));
                paints.of(RED).convex(&slab(-0.17, up, 0.17, up + 0.07));
            }
            Look::Balloon(r) => {
                // Over the strings of those above it.
                if let Some(body) = prop.body {
                    let slot = palette::slot(self.sim, body, self.tweaks);
                    let color = palette::color(slot) << 8 | 0xff;
                    paints.of(color).disk(spot(0.0, 0.0), r * scale);
                }
            }
            Look::Glint(r) => {
                paints
                    .of(SHINE)
                    .disk(spot(-r * 0.35, r * 0.4), r * 0.2 * scale);
            }
            Look::Rocket => {
                let fin = 0x5f_d4_f0_ff;
                for side in [-1.0, 1.0] {
                    paints.of(fin).convex(&ring(&[
                        (side * 0.08, -0.05),
                        (side * 0.24, -0.43),
                        (side * 0.08, -0.32),
                    ]));
                }
                paints
                    .of(PALE)
                    .convex(&ring(&[(-0.14, 0.24), (0.14, 0.24), (0.0, 0.55)]));
                paints.of(DARK).convex(&slab(-0.07, -0.46, 0.07, -0.33));
            }
            Look::Crate(half) => {
                let (h, w) = (half - 0.04, 0.05 * scale);
                paints.of(0x7d_58_35_ff).line(spot(-h, -h), spot(h, h), w);
                for (a, b) in [
                    ((-h, -h), (h, -h)),
                    ((h, -h), (h, h)),
                    ((h, h), (-h, h)),
                    ((-h, h), (-h, -h)),
                ] {
                    paints
                        .of(0x7d_58_35_ff)
                        .line(spot(a.0, a.1), spot(b.0, b.1), w);
                }
            }
            Look::Dots(count) => {
                for k in 0..count {
                    let y = if k < count.div_ceil(2) { 0.1 } else { -0.3 } + f32::from(k % 3) * 0.1;
                    paints.of(INK).disk(spot(0.0, y), 0.026 * scale);
                }
            }
            Look::Springs(half) => {
                for side in [-1.0, 1.0] {
                    let mut last = spot(side * half * 0.75, -0.05);
                    for k in 1..=6 {
                        let x = side * half * 0.75 + if k % 2 == 0 { 0.06 } else { -0.06 };
                        let next = spot(x, -0.05 - k as f32 * 0.06);
                        paints.of(STEEL).line(last, next, 2.0);
                        last = next;
                    }
                }
                paints.of(IRON).convex(&slab(-half, -0.48, half, -0.4));
            }
        }
    }

    pub(super) fn sparks(&self, works: &Works, window: &mut Window) {
        let scale = self.camera.scale();
        // One layer saves GPUI from working out how hundreds of them overlap.
        window.paint_layer(self.bounds, |window| {
            for spark in &works.sparks {
                let left = 1.0 - spark.age / spark.life;
                let light = (left.sqrt() * 255.0) as u32;
                let color = rgba(spark.color << 8 | light);
                let size = spark.size * (0.4 + 0.6 * left) * scale;
                self.dot(self.flat(spark.at), size, color, window);
            }
        });
    }
}

/// A place on the outside of a belt, by how far round it is, and which way is out.
fn belt(along: f32, half: f32, r: f32) -> (Vec2, Vec2) {
    let (side, cap) = (half * 2.0, std::f32::consts::PI * r);
    if along < side {
        return (Vec2::new(along - half, r), Vec2::Y);
    }
    if along < side + cap {
        let out = Vec2::from_angle(std::f32::consts::FRAC_PI_2 - (along - side) / r);
        return (Vec2::X * half + out * r, out);
    }
    if along < side * 2.0 + cap {
        return (Vec2::new(half - (along - side - cap), -r), Vec2::NEG_Y);
    }
    let out = Vec2::from_angle(-std::f32::consts::FRAC_PI_2 - (along - side * 2.0 - cap) / r);
    (Vec2::NEG_X * half + out * r, out)
}
