//! Panels, bent tubes and turned parts. Each finish gets one indexed mesh, including all of
//! its small fittings. The truck is built just once, in meters, facing positive z.

use bevy::{
    asset::RenderAssetUsages,
    color::ColorToComponents,
    math::{Vec2, Vec3},
    mesh::{Indices, Mesh, PrimitiveTopology},
};

use super::super::rgb;

#[derive(Default)]
pub(in crate::stage) struct Skin {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Skin {
    /// A soft footprint for the light blocked right under a tire.
    pub fn shade() -> Self {
        let mut skin = Self::default();
        let rings = [
            (0.0, 0.93),
            (0.28, 0.81),
            (0.5, 0.43),
            (0.75, 0.12),
            (1.0, 0.0),
        ];
        for i in 0..24 {
            let [a, b] = [i, i + 1].map(|k| {
                let v = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 24.0);
                Vec3::new(v.x, 0.0, v.y)
            });
            for pair in rings.windows(2) {
                let ((r, inner), (s, outer)) = (pair[0], pair[1]);
                let start = skin.colors.len();
                skin.patch([a * r, b * r, b * s, a * s], [Vec3::Y; 4], 0x03060a);
                for (color, alpha) in skin.colors[start..]
                    .iter_mut()
                    .zip([inner, inner, outer, outer])
                {
                    color[3] = alpha;
                }
            }
        }
        skin
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }

    /// Uses the normals to wind both sides of a mirrored part the right way.
    pub fn patch(&mut self, corners: [Vec3; 4], normals: [Vec3; 4], color: u32) {
        let k = self.points.len() as u32;
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b);
        let order = if normal.dot(normals[0] + normals[2]) < 0.0 {
            [0, 2, 1, 0, 3, 2]
        } else {
            [0, 1, 2, 0, 2, 3]
        };
        self.indices.extend(order.map(|i| k + i));
        self.points.extend(corners.map(|at| at.to_array()));
        self.normals.extend(normals.map(|n| n.to_array()));
        self.colors
            .extend([rgb(color).to_linear().to_f32_array(); 4]);
    }

    /// Adds all of `other`, with each point and normal moved by `turn`, which must not mirror it.
    pub fn append(&mut self, other: Self, turn: impl Fn(Vec3) -> Vec3) {
        let from = self.points.len() as u32;
        let turned = |all: Vec<[f32; 3]>| {
            let all = all.into_iter().map(Vec3::from_array);
            all.map(|at| turn(at).to_array()).collect::<Vec<_>>()
        };
        self.points.extend(turned(other.points));
        self.normals.extend(turned(other.normals));
        self.colors.extend(other.colors);
        self.indices.extend(other.indices.iter().map(|k| from + k));
    }

    /// Gives each corner of the last patch a color of its own.
    pub fn blend(&mut self, colors: [u32; 4]) {
        let from = self.colors.len() - 4;
        for (old, color) in self.colors[from..].iter_mut().zip(colors) {
            *old = rgb(color).to_linear().to_f32_array();
        }
    }

    pub fn face(&mut self, corners: [Vec3; 4], out: Vec3, color: u32) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b).normalize_or_zero();
        let normal = if normal.dot(out) < 0.0 {
            -normal
        } else {
            normal
        };
        self.patch(corners, [normal; 4], color);
    }

    /// A rectangle with the given half edges.
    pub fn panel(&mut self, at: Vec3, u: Vec3, v: Vec3, out: Vec3, color: u32) {
        self.face([at - u - v, at + u - v, at + u + v, at - u + v], out, color);
    }

    pub fn block(&mut self, at: Vec3, half: Vec3, color: u32) {
        self.brick(
            at,
            Vec3::X * half.x,
            Vec3::Y * half.y,
            Vec3::Z * half.z,
            color,
        );
    }

    pub fn brick(&mut self, at: Vec3, x: Vec3, y: Vec3, z: Vec3, color: u32) {
        for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
            self.panel(at + c, a, b, c, color);
            self.panel(at - c, a, b, -c, color);
        }
    }

    /// The axle of the metalwork runs from a to b. Caps are useful for fasteners.
    pub fn rod(&mut self, a: Vec3, b: Vec3, radius: f32, color: u32) {
        let axis = (b - a).normalize();
        let (u, v) = axis.any_orthonormal_pair();
        let spoke = |i: usize| {
            let p = Vec2::from_angle(std::f32::consts::TAU * i as f32 / 8.0);
            u * p.x + v * p.y
        };
        for i in 0..8 {
            let (m, n) = (spoke(i), spoke(i + 1));
            let (p, q) = (m * radius, n * radius);
            self.patch([a + p, a + q, b + q, b + p], [m, n, n, m], color);
        }
        for (at, out) in [(a, -axis), (b, axis)] {
            for i in 0..3 {
                let cap = [0, 1 + i * 2, 2 + i * 2, 3 + i * 2].map(|j| at + radius * spoke(j));
                self.face(cap, out, color);
            }
        }
    }

    pub fn tube(&mut self, points: &[Vec3], radius: f32, color: u32) {
        for pair in points.windows(2) {
            self.rod(pair[0], pair[1], radius, color);
        }
    }
}
