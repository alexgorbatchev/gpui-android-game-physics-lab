//! Ground, tracks and props with colors of their own, made of triangles. Fixed, bodies meet
//! every triangle of it. Loose, they meet the hull around it.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3};

#[derive(Debug, Default)]
pub struct Land {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// One for each point, as 0xRRGGBB.
    pub colors: Vec<u32>,
    /// Counterclockwise from outside.
    pub triangles: Vec<[u32; 3]>,
}

/// There is one of each, which many bodies may share.
impl PartialEq for Land {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Land {
    /// Half the size of the box around the origin that holds it.
    pub fn half_extents(&self) -> Vec3 {
        let far = self.points.iter().map(|at| at.abs());
        far.fold(Vec3::ZERO, Vec3::max)
    }

    pub fn point(&mut self, at: Vec3, normal: Vec3, color: u32) -> u32 {
        self.points.push(at);
        self.normals.push(normal);
        self.colors.push(color);
        self.points.len() as u32 - 1
    }

    /// A flat face by its corners, counterclockwise from outside.
    pub fn face(&mut self, corners: &[Vec3], color: u32) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or(Vec3::Y);
        let first = self.points.len() as u32;
        for &at in corners {
            self.point(at, normal, color);
        }
        for k in 1..corners.len() as u32 - 1 {
            self.triangles.push([first, first + k, first + k + 1]);
        }
    }

    /// A box by its middle and half its edges, which are a right-handed set.
    pub fn block(&mut self, at: Vec3, [x, y, z]: [Vec3; 3], color: u32) {
        for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
            self.face(
                &[
                    at + c - a - b,
                    at + c + a - b,
                    at + c + a + b,
                    at + c - a + b,
                ],
                color,
            );
            self.face(
                &[
                    at - c - a - b,
                    at - c - a + b,
                    at - c + a + b,
                    at - c + a - b,
                ],
                color,
            );
        }
    }

    /// A round part from `a` to `b` that may get thinner or thicker, closed at both ends.
    pub fn rod(&mut self, a: Vec3, b: Vec3, [from, to]: [f32; 2], sides: u32, color: u32) {
        let axis = (b - a).normalize_or(Vec3::Y);
        let (u, v) = axis.any_orthonormal_pair();
        let spoke = |k: u32| {
            let at = Vec2::from_angle(TAU * k as f32 / sides as f32);
            u * at.x + v * at.y
        };
        let first = self.points.len() as u32;
        for k in 0..sides {
            let out = spoke(k);
            self.point(a + out * from, out, color);
            self.point(b + out * to, out, color);
        }
        for k in 0..sides {
            let [p, q] = [k, (k + 1) % sides].map(|k| first + 2 * k);
            if from > 0.0 {
                self.triangles.push([p, q, q + 1]);
            }
            if to > 0.0 {
                self.triangles.push([p, q + 1, p + 1]);
            }
        }
        if to > 0.0 {
            let ring: Vec<Vec3> = (0..sides).map(|k| b + spoke(k) * to).collect();
            self.face(&ring, color);
        }
        if from > 0.0 {
            let ring: Vec<Vec3> = (0..sides).rev().map(|k| a + spoke(k) * from).collect();
            self.face(&ring, color);
        }
    }
}
