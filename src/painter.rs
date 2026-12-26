//! Draws flat scenes, and the marks laid over scenes of either kind, with GPUI alone.

mod cab;
mod props;

use bevy::math::{Vec2, Vec3};
use gpui::{
    Background, BorderStyle, Bounds, Path, Pixels, Point, Window, fill, hsla, point, px, quad, rgb,
    rgba, size,
};

use crate::{
    camera::Camera,
    palette,
    scene::{Layer, Piece, STEEL, Shape, WOOD},
    settings::{Space, Tweaks},
    sim::Sim,
};

/// Paths of one color, drawn together: each one GPUI paints costs a pass of its own.
struct Batch(Option<Path<Pixels>>);

impl Batch {
    /// A convex shape, by its corners in order.
    fn convex(&mut self, corners: &[Point<Pixels>]) {
        let [first, rest @ ..] = corners else { return };
        let path = self.0.get_or_insert_with(|| Path::new(*first));
        path.move_to(*first);
        for corner in rest {
            path.line_to(*corner);
        }
    }

    fn disk(&mut self, at: Point<Pixels>, radius: f32) {
        self.round(at, radius, 12);
    }

    fn round(&mut self, at: Point<Pixels>, radius: f32, corners: u8) {
        let mut buf = [Point::default(); 40];
        let count = usize::from(corners);
        if count <= buf.len() {
            for (k, slot) in buf[..count].iter_mut().enumerate() {
                let turn = k as f32 / count as f32 * std::f32::consts::TAU;
                let (y, x) = turn.sin_cos();
                *slot = at + point(px(x * radius), px(y * radius));
            }
            self.convex(&buf[..count]);
        } else {
            let ring: Vec<_> = (0..count)
                .map(|k| {
                    let turn = k as f32 / count as f32 * std::f32::consts::TAU;
                    let (y, x) = turn.sin_cos();
                    at + point(px(x * radius), px(y * radius))
                })
                .collect();
            self.convex(&ring);
        }
    }

    fn line(&mut self, a: Point<Pixels>, b: Point<Pixels>, width: f32) {
        let along = Vec2::new(f32::from(b.x - a.x), f32::from(b.y - a.y));
        let side = along.normalize_or_zero().perp() * width / 2.0;
        let side = point(px(side.x), px(side.y));
        self.convex(&[a + side, b + side, b - side, a - side]);
    }

    fn paint(self, color: impl Into<Background>, window: &mut Window) {
        if let Some(path) = self.0 {
            window.paint_path(path, color);
        }
    }
}

/// The circle a blast covers, while it builds up and as it goes off.
pub struct Shock {
    pub center: Vec3,
    /// In meters.
    pub radius: f32,
    /// How bright it is, up to 1.
    pub light: f32,
}

pub struct Painter<'a> {
    pub sim: &'a Sim,
    pub tweaks: &'a Tweaks,
    pub camera: &'a Camera,
    pub bounds: Bounds<Pixels>,
}

/// A ball no bigger than this is drawn without the line that shows how it turns, in meters.
const SPECK: f32 = 0.14;

impl Painter<'_> {
    fn place(&self, at: Vec3) -> Option<Point<Pixels>> {
        let at = self.camera.project(at)?;
        Some(self.bounds.origin + point(px(at.x), px(at.y)))
    }

    /// A place in a flat scene, where nothing is ever behind the eye.
    fn flat(&self, at: Vec2) -> Point<Pixels> {
        self.place(at.extend(0.0)).unwrap_or(self.bounds.origin)
    }

    fn dot(
        &self,
        at: Point<Pixels>,
        radius: f32,
        color: impl Into<Background>,
        window: &mut Window,
    ) {
        let corner = point(at.x - px(radius), at.y - px(radius));
        let square = Bounds::new(corner, size(px(radius * 2.0), px(radius * 2.0)));
        window.paint_quad(fill(square, color).corner_radii(px(radius)));
    }

    pub fn scene(&self, window: &mut Window) {
        window.paint_quad(fill(self.bounds, rgb(palette::BACKDROP)));
        match &self.sim.works {
            Some(works) => {
                self.bodies(&[Layer::Back], window);
                self.wires(works, window);
                self.props(works, false, window);
                self.bodies(&[Layer::Ghost, Layer::Front], window);
                self.props(works, true, window);
            }
            None => {
                self.bodies(&[Layer::Ghost], window);
                self.bodies(&[Layer::Front], window);
            }
        }
        if let Some(water) = self.sim.water() {
            let (top, bottom) = (
                self.flat(water.high.truncate()),
                self.flat(water.low.truncate()),
            );
            let left = bottom.x.min(top.x);
            let area = size((top.x - bottom.x).abs(), bottom.y - top.y);
            let at = Bounds::new(point(left, top.y), area);
            window.paint_quad(fill(at, rgba(0x3f_a0_f0_50)));
            let surface = Bounds::new(at.origin, size(area.width, px(2.0)));
            window.paint_quad(fill(surface, rgba(0xb8_e2_ff_c0)));
        }
    }

    /// The bodies in these layers. Some have parts in several.
    fn bodies(&self, layers: &[Layer], window: &mut Window) {
        let scale = self.camera.scale();
        let mut batches: Vec<Batch> = (0..palette::COUNT).map(|_| Batch(None)).collect();
        let mut spokes = Batch(None);
        for (k, body) in self.sim.bodies.iter().enumerate() {
            let own = layers.contains(&body.layer);
            let built = matches!(body.shape, Shape::Gear(..) | Shape::Cup(..));
            if !(own || built) {
                continue;
            }
            let (at, turn) = self.sim.shown(k);
            let slot = palette::slot(self.sim, k, self.tweaks);
            let corner = |x: f32, y: f32| self.flat((at + turn * Vec3::new(x, y, 0.0)).truncate());
            match body.shape {
                Shape::Ball(r)
                | Shape::Wheel(_, r)
                | Shape::Rock(_, r)
                | Shape::Globe(_, r)
                | Shape::Tile(_, r)
                | Shape::Drum(_, r)
                | Shape::Bin(_, r)
                | Shape::Die(r)
                | Shape::Cab(Vec3 { x: r, .. }) => {
                    let center = self.flat(at.truncate());
                    if self.sim.works.is_some() {
                        // Dots between shapes would cost the GPU another pass over the screen.
                        batches[slot].round(center, r * scale, 24);
                    } else {
                        self.dot(center, r * scale, rgb(palette::color(slot)), window);
                    }
                    // It would hide a grain of sand, and stain a polished ball.
                    if !body.fixed && r > SPECK && !self.sim.scene.toy() {
                        spokes.line(center, corner(r * 0.9, 0.0), 1.5);
                    }
                }
                Shape::Land(_) => {}
                Shape::Cuboid(half) | Shape::Wedge(half) => batches[slot].convex(&[
                    corner(-half.x, -half.y),
                    corner(half.x, -half.y),
                    corner(half.x, half.y),
                    corner(-half.x, half.y),
                ]),
                Shape::Capsule(half, r) => {
                    let ring: [Point<Pixels>; 16] = std::array::from_fn(|k| {
                        let end = if k < 8 { half } else { -half };
                        // Eight points on each cap, both ends of it included.
                        let step = (k % 8) as f32 / 7.0 + (k / 8) as f32;
                        let out = Vec2::from_angle(step * std::f32::consts::PI) * r;
                        corner(out.x, out.y + end)
                    });
                    batches[slot].convex(&ring);
                }
                Shape::Polygon(sides, r) => {
                    let mut buf = [Point::default(); 16];
                    let pts = Shape::corners(sides, r);
                    if pts.len() <= buf.len() {
                        for (dst, at) in buf.iter_mut().zip(&pts) {
                            *dst = corner(at.x, at.y);
                        }
                        batches[slot].convex(&buf[..pts.len()]);
                    } else {
                        let ring: Vec<_> = pts.iter().map(|at| corner(at.x, at.y)).collect();
                        batches[slot].convex(&ring);
                    }
                }
                Shape::Gear(..) | Shape::Cup(..) | Shape::Semi(_) => {
                    for (piece, layer) in body.shape.pieces() {
                        if !layers.contains(&layer) {
                            continue;
                        }
                        // Paddles of wood stand out from a wheel of steel.
                        let bar = layer == Layer::Front && slot == STEEL as usize;
                        let target = &mut batches[if bar { WOOD as usize } else { slot }];
                        match piece {
                            Piece::Disk(r) => {
                                let ring: [Point<Pixels>; 32] = std::array::from_fn(|k| {
                                    let out =
                                        Vec2::from_angle(k as f32 / 32.0 * std::f32::consts::TAU);
                                    corner(out.x * r, out.y * r)
                                });
                                target.convex(&ring);
                            }
                            Piece::Hull(corners) => {
                                let ring: Vec<_> =
                                    corners.iter().map(|at| corner(at.x, at.y)).collect();
                                target.convex(&ring);
                            }
                        }
                    }
                }
            }
        }
        for outline in self.sim.outlines() {
            let count = outline.edges.len().max(1) as f32;
            let middle = outline.edges.iter().map(|[a, _]| *a).sum::<Vec2>() / count;
            for [a, b] in &outline.edges {
                batches[outline.color as usize].convex(&[
                    self.flat(middle),
                    self.flat(*a),
                    self.flat(*b),
                ]);
                let skin = outline.skin * scale;
                batches[outline.color as usize].line(self.flat(*a), self.flat(*b), skin * 2.0);
                batches[outline.color as usize].disk(self.flat(*a), skin);
            }
        }
        for (slot, batch) in batches.into_iter().enumerate() {
            let color = palette::color(slot);
            // Darker, so that what passes in front of a gear looks like it does.
            let far = layers == [Layer::Back];
            batch.paint(rgb(if far { palette::dim(color) } else { color }), window);
        }
        spokes.paint(hsla(0.0, 0.0, 0.0, 0.45), window);
    }

    /// Something to steer with, where a thumb rests. `lean` is how far the knob is pushed, up
    /// to 1 either way.
    pub fn stick(&self, center: Vec2, radius: f32, lean: Vec2, window: &mut Window) {
        let at = self.bounds.origin + point(px(center.x), px(center.y));
        let corner = at - point(px(radius), px(radius));
        window.paint_quad(quad(
            Bounds::new(corner, size(px(radius * 2.0), px(radius * 2.0))),
            px(radius),
            rgba(0x0b_10_18_90),
            px(1.5),
            rgba(0xff_ff_ff_90),
            BorderStyle::Solid,
        ));
        let lean = lean * radius * 0.62;
        let knob = at + point(px(lean.x), px(lean.y));
        self.dot(knob, radius * 0.38, rgba(0xff_ff_ff_d8), window);
    }

    /// The finger's pull and what the debug switches ask for.
    pub fn marks(&self, shocks: &[Shock], window: &mut Window) {
        if self.tweaks.bounds {
            let mut boxes = Batch(None);
            for (k, body) in self.sim.bodies.iter().enumerate() {
                if !body.fixed {
                    self.frame(k, body.shape.half_extents(), &mut boxes);
                }
            }
            boxes.paint(rgba(0x7f_e0_a8_b0), window);
        }
        if self.tweaks.velocities {
            let mut arrows = Batch(None);
            for (k, body) in self.sim.bodies.iter().enumerate() {
                let velocity = self.sim.velocity(k);
                if body.fixed || velocity.length_squared() < 0.02 {
                    continue;
                }
                let at = self.sim.shown(k).0;
                let tip = self.place(at + velocity * 0.12);
                if let (Some(at), Some(tip)) = (self.place(at), tip) {
                    arrows.line(at, tip, 1.5);
                }
            }
            arrows.paint(rgb(0xf5_f7_fa), window);
        }
        if self.tweaks.contacts {
            for at in self.sim.contacts() {
                if let Some(at) = self.place(at) {
                    self.dot(at, 2.0, rgb(0xff_4d_6d), window);
                }
            }
        }
        if let Some([body, finger]) = self.sim.grabbed()
            && let (Some(body), Some(finger)) = (self.place(body), self.place(finger))
        {
            let mut pull = Batch(None);
            pull.line(body, finger, 2.0);
            pull.paint(rgba(0xff_ff_ff_c0), window);
            self.dot(finger, 6.0, rgba(0xff_ff_ff_c0), window);
        }
        if let Some(game) = &self.sim.game {
            let dots = game.trace(self.tweaks.gravity);
            let count = dots.len().max(1) as f32;
            for (k, at) in dots.into_iter().enumerate() {
                if let Some(at) = self.place(at) {
                    let far = k as f32 / count;
                    let color = hsla(0.0, 0.0, 1.0, 0.95 - 0.6 * far);
                    self.dot(at, 3.6 - 1.6 * far, color, window);
                }
            }
        }
        for shock in shocks {
            let (Some(at), Some(radius)) = (
                self.place(shock.center),
                self.camera.span(shock.center, shock.radius),
            ) else {
                continue;
            };
            let color = |share: f32| hsla(0.09, 1.0, 0.65, share * shock.light);
            let corner = at - point(px(radius), px(radius));
            window.paint_quad(quad(
                Bounds::new(corner, size(px(radius * 2.0), px(radius * 2.0))),
                px(radius),
                color(0.18),
                px(2.0),
                color(1.0),
                BorderStyle::Solid,
            ));
        }
    }

    /// Rings what a game wants found, and points at it from the edge when it is off the screen.
    pub fn signs(&self, window: &mut Window) {
        let Some(game) = &self.sim.game else { return };
        let area = self.camera.size;
        // Clear of the figures at the top and the hint at the bottom.
        let (low, high) = (Vec2::new(24.0, 58.0), area - Vec2::new(24.0, 74.0));
        let mut arrows: Vec<Vec2> = Vec::new();
        for sign in game.signs() {
            let seen = self.camera.project(sign.at);
            if let Some(at) = seen.filter(|at| at.cmpge(Vec2::ZERO).all() && at.cmple(area).all()) {
                let span = self.camera.span(sign.at, sign.size).unwrap_or(0.0);
                let radius = span.max(13.0);
                let corner = self.bounds.origin + point(px(at.x - radius), px(at.y - radius));
                window.paint_quad(quad(
                    Bounds::new(corner, size(px(radius * 2.0), px(radius * 2.0))),
                    px(radius),
                    rgba(0),
                    px(1.5),
                    rgba(sign.color << 8 | 0xc0),
                    BorderStyle::Solid,
                ));
                continue;
            }
            let way = self.camera.bearing(sign.at);
            let middle = (low + high) / 2.0;
            let reach = ((high - low) / 2.0 / way.abs().max(Vec2::splat(0.001))).min_element();
            let mut at = middle + way * reach;
            // Those that would cover each other line up along the edge.
            let along = if at.x > low.x + 1.0 && at.x < high.x - 1.0 {
                Vec2::X
            } else {
                Vec2::Y
            };
            let step = if (at - middle).dot(along) > 0.0 {
                -along
            } else {
                along
            };
            while arrows.iter().any(|other| other.distance(at) < 36.0) {
                at += step * 6.0;
            }
            arrows.push(at);
            let corner = |ahead: f32, side: f32| {
                let at = at + way * ahead + way.perp() * side;
                self.bounds.origin + point(px(at.x), px(at.y))
            };
            self.dot(corner(0.0, 0.0), 17.0, rgba(0x0b_10_18_b0), window);
            let mut arrow = Batch(None);
            arrow.convex(&[corner(12.0, 0.0), corner(-7.0, 9.0), corner(-3.0, 0.0)]);
            arrow.convex(&[corner(12.0, 0.0), corner(-3.0, 0.0), corner(-7.0, -9.0)]);
            arrow.paint(rgb(sign.color), window);
        }
    }

    /// The box around a body before it turned, drawn as it lies now.
    fn frame(&self, body: usize, half: Vec3, batch: &mut Batch) {
        let (at, turn) = self.sim.shown(body);
        let corner = |k: usize| {
            let side = |bit: usize| if k >> bit & 1 == 1 { 1.0 } else { -1.0 };
            let depth = if self.sim.engine.space() == Space::Flat {
                0.0
            } else {
                side(2)
            };
            self.place(at + turn * (Vec3::new(side(0), side(1), depth) * half))
        };
        let (corners, axes) = match self.sim.engine.space() {
            Space::Flat => (4, 2),
            Space::Solid => (8, 3),
        };
        for k in 0..corners {
            for axis in 0..axes {
                // Each edge once, from its lower corner.
                if k >> axis & 1 == 0
                    && let (Some(a), Some(b)) = (corner(k), corner(k | 1 << axis))
                {
                    batch.line(a, b, 1.0);
                }
            }
        }
    }
}
