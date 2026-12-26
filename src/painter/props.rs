//! What a machine shows besides its bodies: wires and the looks of its parts.

use bevy::math::Vec2;
use gpui::{Pixels, Point, Window, rgba};

use super::{Batch, Painter};
use crate::{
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
const PALE: u32 = 0xe3_e8_ef_ff;
const STEEL: u32 = 0x8a_97_a8_ff;
const DARK: u32 = 0x4a_55_66_ff;
const IRON: u32 = 0x5a_66_7a_ff;
const BRASS: u32 = 0xc9_9a_3f_ff;
const RED: u32 = 0xe8_4a_3a_ff;
const GLOW: u32 = 0xff_e2_7a_ff;

impl Painter<'_> {
    /// Wires on the wall behind everything.
    pub(super) fn wires(&self, works: &Works, window: &mut Window) {
        let mut paints = Paints::default();
        for wire in &works.wires {
            let lit = works.gadgets[wire.from].on;
            let thin = if lit { GLOW } else { DARK };
            let looks = [(0xff_c8_57_60, 6.0), (thin, 2.5)];
            for (color, width) in looks.into_iter().skip(usize::from(!lit)) {
                for pair in wire.points.windows(2) {
                    let (a, b) = (self.flat(pair[0]), self.flat(pair[1]));
                    paints.of(color).line(a, b, width);
                    // Rounds the corners.
                    paints.of(color).disk(b, width / 2.0);
                }
            }
        }
        paints.paint(window);
    }

    /// The looks of the parts, in front of the bodies or behind them.
    pub(super) fn props(&self, works: &Works, front: bool, window: &mut Window) {
        let mut paints = Paints::default();
        for prop in &works.props {
            let behind = matches!(
                prop.look,
                Look::Handle(..) | Look::Strap(..) | Look::Bulb(_)
            );
            if front == behind {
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
            let (at, turn) = self.sim.shown(k);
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
                let (at, turn) = self.sim.shown(body);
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
        let gadget = prop.gadget.map(|gadget| &works.gadgets[gadget]);
        let on = gadget.is_some_and(|gadget| gadget.on);
        match prop.look {
            Look::Bulb(r) => {
                if on {
                    for (wide, color) in [
                        (3.4, 0xff_e2_7a_14),
                        (2.4, 0xff_e2_7a_20),
                        (1.6, 0xff_e2_7a_38),
                    ] {
                        paints.of(color).round(spot(0.0, 0.0), r * wide * scale, 40);
                    }
                }
                let glass = if on { GLOW } else { DARK };
                paints.of(glass).round(spot(0.0, 0.0), r * scale, 32);
                paints.of(glass).convex(&ring(&[
                    (-r * 0.8, -r * 0.6),
                    (-r * 0.42, -r * 1.25),
                    (r * 0.42, -r * 1.25),
                    (r * 0.8, -r * 0.6),
                ]));
                let thread = if on { RED } else { STEEL };
                let points = [
                    (-0.35, -1.2),
                    (-0.35, 0.1),
                    (-0.12, -0.2),
                    (0.12, 0.1),
                    (0.35, -0.2),
                    (0.35, -1.2),
                ];
                for pair in points.windows(2) {
                    let [a, b] = [pair[0], pair[1]].map(|(x, y)| spot(x * r, y * r));
                    paints.of(thread).line(a, b, 2.0);
                }
                paints
                    .of(BRASS)
                    .convex(&slab(-r * 0.45, -r * 1.75, r * 0.45, -r * 1.25));
                paints
                    .of(IRON)
                    .convex(&slab(-r * 0.7, -at.y, r * 0.7, -r * 1.75));
            }
            Look::Strap(to, from, end) => {
                let way = (to - at).normalize().perp();
                for side in [-1.0, 1.0] {
                    let (a, b) = (at + way * from * side, to + way * end * side);
                    paints.of(IRON).line(self.flat(a), self.flat(b), 3.0);
                }
                paints.of(IRON).disk(self.flat(at), from * scale);
            }
            Look::Spring(home, back) => {
                let out = (at - home).length();
                let (start, end) = (-out - back, -0.1);
                let mut last = spot(start, 0.0);
                for k in 1..=8 {
                    let side = [0.0, 0.16, 0.0, -0.16][k % 4];
                    let next = spot(start + (end - start) * k as f32 / 8.0, side);
                    paints.of(PALE).line(last, next, 2.0);
                    last = next;
                }
            }
            Look::Target(x, y) => {
                // Colors of their own, because colors paint in the order they first appear.
                let (edge, face, eye) = if on {
                    (0xff_ff_f0_ff, 0xff_c2_30_ff, 0xff_ff_f1_ff)
                } else {
                    (0xf4_f4_f5_ff, 0xe5_48_3a_ff, 0xf4_f4_f6_ff)
                };
                let line = x.min(y) * 0.2;
                paints.of(edge).convex(&slab(-x, -y, x, y));
                paints
                    .of(face)
                    .convex(&slab(-x + line, -y + line, x - line, y - line));
                let r = x.min(y) * 0.5;
                let count = (y / x / 3.0).floor().max(1.0);
                for k in 0..count as u8 {
                    let at = ((f32::from(k) + 0.5) / count * 2.0 - 1.0) * y;
                    paints.of(eye).disk(spot(0.0, at), r * scale);
                }
            }
            Look::Belt(half, r) => {
                let run = gadget.map_or(0.0, |gadget| gadget.run);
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
                let size = match prop.body.map(|body| self.sim.bodies[body].shape) {
                    Some(Shape::Cuboid(half)) => half.y / 0.4,
                    _ => 1.0,
                };
                for k in 0..count {
                    let y = if k < count.div_ceil(2) { 0.1 } else { -0.3 } + f32::from(k % 3) * 0.1;
                    paints
                        .of(INK)
                        .disk(spot(0.0, y * size), 0.026 * size * scale);
                }
            }
        }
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
