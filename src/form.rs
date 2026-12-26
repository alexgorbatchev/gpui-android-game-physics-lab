//! Models put together in code from boxes, balls and turned pieces, each in its own color.

use std::sync::Arc;

use bevy::{
    color::{Color, ColorToComponents},
    math::{Quat, Vec2, Vec3},
};

/// One mesh with a color for each corner. Three corners make a triangle.
#[derive(Clone, Debug, Default)]
pub struct Form {
    pub points: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Linear.
    pub colors: Vec<[f32; 4]>,
}

/// What a model is covered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Plain,
    /// Chosen by the player.
    Lit,
    /// Where it must not be.
    Bad,
    /// Shines by itself.
    Glow,
}

/// A form that rides on a body for show, or stands in the scene.
#[derive(Clone, Debug)]
pub struct Model {
    pub form: Arc<Form>,
    pub body: Option<usize>,
    /// From the middle of the body, if it is on one.
    pub at: Vec3,
    pub turn: Quat,
    pub scale: f32,
    pub paint: Paint,
    pub hidden: bool,
}

impl Model {
    pub fn new(form: impl Into<Arc<Form>>, body: Option<usize>, at: Vec3) -> Self {
        Self {
            form: form.into(),
            body,
            at,
            turn: Quat::IDENTITY,
            scale: 1.0,
            paint: Paint::Plain,
            hidden: false,
        }
    }
}

/// How much of a box's edges is cut off, in meters.
const CHAMFER: f32 = 0.028;

fn linear(color: u32) -> [f32; 4] {
    let [_, r, g, b] = color.to_be_bytes();
    Color::srgb_u8(r, g, b).to_linear().to_f32_array()
}

impl Form {
    fn corner(&mut self, at: Vec3, normal: Vec3, color: [f32; 4]) {
        self.points.push(at.to_array());
        self.normals.push(normal.to_array());
        self.colors.push(color);
    }

    /// A flat piece by its corners in order, whose front is on the side of `out`.
    pub fn face(&mut self, corners: &[Vec3], out: Vec3, color: u32) {
        let color = linear(color);
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let front = normal.dot(out) > 0.0;
        let normal = normal.normalize_or(Vec3::Y) * if front { 1.0 } else { -1.0 };
        for k in 1..corners.len() - 1 {
            let (b, c) = if front { (k, k + 1) } else { (k + 1, k) };
            for at in [corners[0], corners[b], corners[c]] {
                self.corner(at, normal, color);
            }
        }
    }

    /// A box with its edges cut off.
    pub fn block(&mut self, at: Vec3, half: Vec3, turn: Quat, color: u32) {
        let cut = CHAMFER.min(half.min_element() * 0.35);
        let inner = half - Vec3::splat(cut);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        // The corner on the side of `signs`, as far as the face across `axis` reaches.
        let point = |signs: Vec3, axis: usize| at + turn * (signs * (inner + axes[axis] * cut));
        for axis in 0..3 {
            let (u, w) = (axes[(axis + 1) % 3], axes[(axis + 2) % 3]);
            for side in [-1.0, 1.0] {
                let out = axes[axis] * side;
                let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                    .map(|(a, b)| point(out + u * a + w * b, axis));
                self.face(&ring, turn * out, color);
                // The edge between this face and the next one.
                for other in [-1.0, 1.0] {
                    let edge = out + u * other;
                    let ring = [
                        point(edge - w, axis),
                        point(edge + w, axis),
                        point(edge + w, (axis + 1) % 3),
                        point(edge - w, (axis + 1) % 3),
                    ];
                    self.face(&ring, turn * edge, color);
                }
            }
        }
        for k in 0..8 {
            let side = |bit: usize| if k >> bit & 1 == 1 { 1.0 } else { -1.0 };
            let signs = Vec3::new(side(0), side(1), side(2));
            let corners = [0, 1, 2].map(|axis| point(signs, axis));
            self.face(&corners, turn * signs, color);
        }
    }

    /// Turns an outline, given by radius and height, about y. It is smooth around and has
    /// edges along its height.
    pub fn lathe(&mut self, at: Vec3, turn: Quat, outline: &[(f32, f32)], sides: u8, color: u32) {
        let color = linear(color);
        let around: Vec<Vec2> = (0..=sides)
            .map(|k| Vec2::from_angle(f32::from(k) / f32::from(sides) * std::f32::consts::TAU))
            .collect();
        for pair in outline.windows(2) {
            let [(r, y), (s, z)] = [pair[0], pair[1]];
            // Outlines go up along the outside.
            let slope = Vec2::new(z - y, r - s).normalize_or(Vec2::X);
            for sides in around.windows(2) {
                let on = |way: Vec2, r: f32, y: f32| at + turn * Vec3::new(way.x * r, y, way.y * r);
                let out = |way: Vec2| turn * Vec3::new(way.x * slope.x, slope.y, way.y * slope.x);
                let [a, b] = [sides[0], sides[1]];
                let ring = [
                    (on(a, r, y), out(a)),
                    (on(a, s, z), out(a)),
                    (on(b, s, z), out(b)),
                    (on(b, r, y), out(b)),
                ];
                for k in [0, 1, 2, 0, 2, 3] {
                    // Where the outline meets the axis, one of the two has no size.
                    let flat = (k == 1 || k == 2) && s == 0.0 || (k == 0 || k == 3) && r == 0.0;
                    let normal = if flat {
                        (out(a) + out(b)) / 2.0
                    } else {
                        ring[k].1
                    };
                    self.corner(ring[k].0, normal.normalize_or(Vec3::Y), color);
                }
            }
        }
    }

    /// A round bar from `a` to `b`.
    pub fn bar(&mut self, a: Vec3, b: Vec3, radius: f32, color: u32) {
        let (along, length) = (b - a).normalize_and_length();
        let turn = Quat::from_rotation_arc(Vec3::Y, along);
        let cut = CHAMFER.min(radius * 0.3).min(length * 0.3);
        let outline = [
            (0.0, 0.0),
            (radius - cut, 0.0),
            (radius, cut),
            (radius, length - cut),
            (radius - cut, length),
            (0.0, length),
        ];
        self.lathe(a, turn, &outline, 16, color);
    }

    /// A ball, or an egg if its radii differ.
    pub fn ball(&mut self, at: Vec3, half: Vec3, color: u32) {
        const RINGS: u8 = 10;
        const SIDES: u8 = 20;
        let color = linear(color);
        let on = |ring: u8, side: u8| {
            let (r, y) = (f32::from(ring) / f32::from(RINGS) * std::f32::consts::PI).sin_cos();
            let way = Vec2::from_angle(f32::from(side) / f32::from(SIDES) * std::f32::consts::TAU);
            Vec3::new(way.x * r, y, way.y * r)
        };
        for ring in 0..RINGS {
            for side in 0..SIDES {
                let corners = [
                    on(ring, side),
                    on(ring, side + 1),
                    on(ring + 1, side + 1),
                    on(ring + 1, side),
                ];
                for k in [0, 1, 2, 0, 2, 3] {
                    let out = corners[k];
                    self.corner(at + out * half, (out / half).normalize_or(Vec3::Y), color);
                }
            }
        }
    }

    /// A flat outline, counterclockwise, from depth `back` to `front`.
    pub fn slab(&mut self, outline: &[Vec2], back: f32, front: f32, color: u32) {
        let count = outline.len();
        let middle = outline.iter().sum::<Vec2>() / count as f32;
        for k in 0..count {
            let (a, b) = (outline[k], outline[(k + 1) % count]);
            let ring = [
                a.extend(back),
                b.extend(back),
                b.extend(front),
                a.extend(front),
            ];
            self.face(&ring, ((a + b) / 2.0 - middle).extend(0.0), color);
        }
        for (z, out) in [(back, Vec3::NEG_Z), (front, Vec3::Z)] {
            let ring: Vec<Vec3> = outline.iter().map(|at| at.extend(z)).collect();
            self.face(&ring, out, color);
        }
    }

    /// A round spot that faces z.
    pub fn dot(&mut self, at: Vec3, radius: f32, color: u32) {
        let ring: Vec<Vec3> = (0..8)
            .map(|k| Vec2::from_angle(k as f32 / 8.0 * std::f32::consts::TAU) * radius)
            .map(|out| at + out.extend(0.0))
            .collect();
        self.face(&ring, Vec3::Z, color);
    }

    /// Takes in a copy of another form.
    pub fn take(&mut self, other: &Self, at: Vec3, turn: Quat, scale: f32) {
        let points = other.points.iter();
        self.points
            .extend(points.map(|&point| (at + turn * (Vec3::from(point) * scale)).to_array()));
        let normals = other.normals.iter();
        self.normals
            .extend(normals.map(|&normal| (turn * Vec3::from(normal)).to_array()));
        self.colors.extend_from_slice(&other.colors);
    }

    /// The least and greatest corner of the box around it.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let points = self.points.iter().map(|&at| Vec3::from(at));
        points.fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(low, high), at| (low.min(at), high.max(at)),
        )
    }
}
