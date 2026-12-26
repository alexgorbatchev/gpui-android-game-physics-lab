//! A windshield that cracks. Its glass is cut into shards once, along straight lines, and each
//! shard stays flat and stiff while the film that holds them bends.

use bevy::{
    asset::RenderAssetUsages,
    math::{Quat, Vec3, Vec4},
    mesh::{Indices, Mesh, PrimitiveTopology},
};

use super::super::sky::smooth;
use super::skin::Frame;
use crate::{
    crumple::{
        lattice::{Bond, lattice},
        shell::Piece,
    },
    scene::Dice,
};

/// How far apart the middles of shards are at least and at most, in meters.
const APART: (f32, f32) = (0.038, 0.085);
/// Half the width of a crack.
const CRACK: f32 = 0.0016;

struct Shard {
    middle: Vec3,
    normal: Vec3,
    points: Vec<Vec3>,
    indices: Vec<u32>,
    /// Its edges, which are cracks.
    edges: Vec<[u32; 2]>,
    /// The nodes that it hangs on.
    bond: Bond,
    /// Which way it tips, and anything from 0 to 1.
    tip: Vec3,
    luck: f32,
}

pub struct Screen(Vec<Shard>);

impl Screen {
    pub fn cut(piece: &Piece, bonds: &[Bond]) -> Self {
        let mut dice = Dice(0x51_1CE5);
        let mut seeds: Vec<(Vec3, usize)> = Vec::new();
        let count = piece.points.len();
        for _ in 0..count * 12 {
            let k = ((dice.spread(0.5) + 0.5) * count as f32) as usize % count;
            let least = APART.0 + (APART.1 - APART.0) * (dice.spread(0.5) + 0.5);
            let jitter = Vec3::new(dice.spread(0.02), dice.spread(0.02), dice.spread(0.02));
            let at = piece.points[k] + jitter;
            if seeds.iter().all(|(seed, _)| seed.distance(at) > least) {
                seeds.push((at, k));
            }
        }
        let shards = seeds.iter().map(|&(seed, k)| {
            let mut shard = Shard {
                middle: Vec3::ZERO,
                normal: piece.normals[k],
                points: Vec::new(),
                indices: Vec::new(),
                edges: Vec::new(),
                bond: bonds[k],
                tip: Vec3::new(dice.spread(1.0), dice.spread(1.0), dice.spread(1.0)),
                luck: dice.spread(0.5) + 0.5,
            };
            let near: Vec<Vec3> = seeds
                .iter()
                .map(|(other, _)| *other)
                .filter(|other| *other != seed && other.distance(seed) < APART.1 * 4.0)
                .collect();
            for t in piece.indices.as_chunks::<3>().0 {
                let corners = t.map(|k| piece.points[k as usize]);
                if corners.iter().all(|at| at.distance(seed) > APART.1 * 2.5) {
                    continue;
                }
                // Each edge with whether it is a crack.
                let mut ring: Vec<(Vec3, bool)> = corners.map(|at| (at, false)).to_vec();
                for other in &near {
                    ring = clip(&ring, (seed + *other) / 2.0, seed - *other);
                    if ring.len() < 3 {
                        break;
                    }
                }
                if ring.len() < 3 {
                    continue;
                }
                let base = shard.points.len() as u32;
                let sides = ring.len() as u32;
                for k in 1..sides - 1 {
                    shard.indices.extend([base, base + k, base + k + 1]);
                }
                for (k, (at, crack)) in ring.into_iter().enumerate() {
                    shard.points.push(at);
                    if crack {
                        let k = k as u32;
                        shard.edges.push([base + k, base + (k + 1) % sides]);
                    }
                }
            }
            shard.middle = shard.points.iter().sum::<Vec3>() / shard.points.len().max(1) as f32;
            shard
        });
        Self(shards.filter(|shard| !shard.points.is_empty()).collect())
    }

    /// The windshield as it is now. `whole` is where it would be if it were in one piece.
    pub fn fitted(&self, frame: &Frame, whole: (Vec3, Quat), middle: Vec3) -> Mesh {
        let lattice = lattice();
        let (wear, pose) = (frame.wear, frame.pose);
        let mut points: Vec<[f32; 3]> = Vec::new();
        let mut normals: Vec<[f32; 3]> = Vec::new();
        let mut colors: Vec<[f32; 4]> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        for shard in &self.0 {
            let (mut at, mut turn, mut cracked) = (Vec3::ZERO, Vec4::ZERO, 0.0);
            for (&node, &share) in shard.bond.nodes.iter().zip(&shard.bond.shares) {
                let node = usize::from(node);
                let own = pose.turns[node];
                at += (pose.nodes[node] + own * (shard.middle - lattice.nodes[node].at)) * share;
                let own = Vec4::from(own);
                turn += if own.dot(turn) < 0.0 { -own } else { own } * share;
                cracked += wear.cracked[node] * share;
            }
            // What is not cracked yet stays where the whole of it is.
            let craze = smooth(0.0, 1.2, cracked);
            let flat = whole.0 + whole.1 * (shard.middle - middle);
            let at = flat.lerp(at, craze);
            let tips = craze * 0.03 + smooth(2.0, 14.0, cracked) * 0.16;
            let turn = whole
                .1
                .slerp(Quat::from_vec4(turn.normalize_or(Vec4::W)), craze)
                * Quat::from_scaled_axis(shard.tip * tips);
            let out = (turn * shard.normal).to_array();
            let color = Vec4::new(0.05, 0.075, 0.08, 0.3);
            let milk = craze * (0.1 + 0.25 * shard.luck) + smooth(3.0, 14.0, cracked) * 0.4;
            let color = color
                .lerp(Vec4::new(0.62, 0.68, 0.68, 0.8), milk)
                .to_array();
            let base = points.len() as u32;
            let put = |point: Vec3| at + turn * (point - shard.middle);
            for &point in &shard.points {
                points.push(put(point).to_array());
                normals.push(out);
                colors.push(color);
            }
            indices.extend(shard.indices.iter().map(|k| k + base));
            if craze < 0.05 {
                continue;
            }
            let white = Vec4::new(0.85, 0.9, 0.9, 0.85 * craze).to_array();
            let lift = Vec3::from_array(out) * 0.001;
            for &[a, b] in &shard.edges {
                let [a, b] = [a, b].map(|k| shard.points[k as usize]);
                let wide = CRACK * (0.6 + 1.2 * shard.luck);
                let inner = |at: Vec3| at.move_towards(shard.middle, wide);
                let k = points.len() as u32;
                for point in [a, b, inner(b), inner(a)] {
                    points.push((put(point) + lift).to_array());
                    normals.push(out);
                    colors.push(white);
                }
                indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
    }
}

/// Keeps what of a polygon is on the side of `at` that `way` points to. Edges along the cut are
/// cracks.
fn clip(ring: &[(Vec3, bool)], at: Vec3, way: Vec3) -> Vec<(Vec3, bool)> {
    let mut out = Vec::with_capacity(ring.len() + 1);
    for (k, &(a, crack)) in ring.iter().enumerate() {
        let (b, _) = ring[(k + 1) % ring.len()];
        let (from, to) = ((a - at).dot(way), (b - at).dot(way));
        if from >= 0.0 {
            // Up to where the edge goes out, it is what it was.
            out.push((a, crack));
            if to < 0.0 {
                out.push((a.lerp(b, from / (from - to)), true));
            }
        } else if to >= 0.0 {
            out.push((a.lerp(b, from / (from - to)), crack));
        }
    }
    out
}
