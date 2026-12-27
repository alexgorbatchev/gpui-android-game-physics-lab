//! A windshield that cracks. Its glass is cut into shards once, along straight lines, and each
//! shard stays flat and stiff while the film that holds them bends.

use bevy::{
    asset::RenderAssetUsages,
    math::{Quat, Vec2, Vec3, Vec4},
    mesh::{Indices, Mesh, PrimitiveTopology},
};

use super::super::sky::smooth;
use super::skin::Frame;
use crate::{
    crumple::{lattice::Bond, shell::Piece},
    scene::Dice,
};

/// How far apart the middles of shards are at least and at most, in meters: full and coarse.
const APART: (f32, f32) = (0.042, 0.088);
const COARSE_APART: (f32, f32) = (0.08, 0.145);
/// Half the width of a crack.
const CRACK: f32 = 0.0018;

struct Shard {
    middle: Vec3,
    normal: Vec3,
    points: Vec<Vec3>,
    /// Which edges `(k, (k + 1) % points.len())` are cracks.
    cracks: Vec<bool>,
    /// The nodes that it hangs on.
    bond: Bond,
    /// Which way it tips, and anything from 0 to 1.
    tip: Vec3,
    luck: f32,
}

pub struct Screen {
    shards: Vec<Shard>,
    /// Precomputed upper bounds for output buffer capacity.
    verts: usize,
    indices: usize,
}

/// 2D surface height and outline envelope of a windshield in its mean plane `(u, v)`.
struct Sheet {
    origin: Vec3,
    u_ax: Vec3,
    v_ax: Vec3,
    out: Vec3,
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    v_min: [f32; Self::COLS],
    v_max: [f32; Self::COLS],
    u_min: [f32; Self::ROWS],
    u_max: [f32; Self::ROWS],
    height: [[f32; Self::COLS]; Self::ROWS],
}

impl Sheet {
    const COLS: usize = 32;
    const ROWS: usize = 24;

    fn fit(piece: &Piece) -> Option<(Self, Vec<(Vec2, usize)>)> {
        let mut avg = Vec3::ZERO;
        for t in piece.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|k| piece.points[k as usize]);
            let gn = (b - a).cross(c - a);
            if gn.z > 0.0 {
                avg += gn;
            }
        }
        let out = avg.normalize_or(Vec3::Z);
        let u_ax = (Vec3::X - out * out.x).normalize_or(Vec3::X);
        let v_ax = out.cross(u_ax).normalize_or(Vec3::Y);

        // Keep only front-facing vertices so double-sided panes (like the van) yield one layer.
        let mut front = vec![false; piece.points.len()];
        for t in piece.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|k| piece.points[k as usize]);
            let gn = (b - a).cross(c - a);
            if gn.dot(out) > 1e-8 {
                for &k in t {
                    front[k as usize] = true;
                }
            }
        }
        let mut sum = Vec3::ZERO;
        let mut front_count = 0usize;
        for (k, &is_front) in front.iter().enumerate() {
            if is_front {
                sum += piece.points[k];
                front_count += 1;
            }
        }
        if front_count < 3 {
            return None;
        }
        let origin = sum / front_count as f32;

        let mut samples: Vec<(Vec2, f32, usize)> = Vec::with_capacity(front_count);
        let (mut u0, mut u1) = (f32::MAX, f32::MIN);
        let (mut v0, mut v1) = (f32::MAX, f32::MIN);
        for (k, &is_front) in front.iter().enumerate() {
            if !is_front {
                continue;
            }
            let d = piece.points[k] - origin;
            let u = d.dot(u_ax);
            let v = d.dot(v_ax);
            let w = d.dot(out);
            u0 = u0.min(u);
            u1 = u1.max(u);
            v0 = v0.min(v);
            v1 = v1.max(v);
            samples.push((Vec2::new(u, v), w, k));
        }
        let du = (u1 - u0).max(1e-4);
        let dv = (v1 - v0).max(1e-4);

        let mut v_min = [f32::MAX; Self::COLS];
        let mut v_max = [f32::MIN; Self::COLS];
        let mut u_min = [f32::MAX; Self::ROWS];
        let mut u_max = [f32::MIN; Self::ROWS];
        let mut h_sum = [[0.0_f32; Self::COLS]; Self::ROWS];
        let mut h_cnt = [[0_u32; Self::COLS]; Self::ROWS];

        for &(uv, w, _) in &samples {
            let col = (((uv.x - u0) / du) * (Self::COLS - 1) as f32)
                .round()
                .clamp(0.0, (Self::COLS - 1) as f32) as usize;
            let row = (((uv.y - v0) / dv) * (Self::ROWS - 1) as f32)
                .round()
                .clamp(0.0, (Self::ROWS - 1) as f32) as usize;
            v_min[col] = v_min[col].min(uv.y);
            v_max[col] = v_max[col].max(uv.y);
            u_min[row] = u_min[row].min(uv.x);
            u_max[row] = u_max[row].max(uv.x);
            h_sum[row][col] += w;
            h_cnt[row][col] += 1;
        }

        // Fill any empty envelope bins from neighbors.
        fill_1d(&mut v_min, &mut v_max, v0, v1);
        fill_1d(&mut u_min, &mut u_max, u0, u1);

        let mut height = [[0.0_f32; Self::COLS]; Self::ROWS];
        let mut valid = [[false; Self::COLS]; Self::ROWS];
        for r in 0..Self::ROWS {
            for c in 0..Self::COLS {
                if h_cnt[r][c] > 0 {
                    height[r][c] = h_sum[r][c] / h_cnt[r][c] as f32;
                    valid[r][c] = true;
                }
            }
        }
        // Dilate valid heights to cover boundary corners cleanly.
        for _ in 0..8 {
            let prev_h = height;
            let prev_v = valid;
            let mut any_missing = false;
            for r in 0..Self::ROWS {
                for c in 0..Self::COLS {
                    if prev_v[r][c] {
                        continue;
                    }
                    let (mut sum, mut cnt) = (0.0_f32, 0_u32);
                    for dr in -1_isize..=1 {
                        for dc in -1_isize..=1 {
                            let nr = r as isize + dr;
                            let nc = c as isize + dc;
                            if (0..Self::ROWS as isize).contains(&nr)
                                && (0..Self::COLS as isize).contains(&nc)
                                && prev_v[nr as usize][nc as usize]
                            {
                                sum += prev_h[nr as usize][nc as usize];
                                cnt += 1;
                            }
                        }
                    }
                    if cnt > 0 {
                        height[r][c] = sum / cnt as f32;
                        valid[r][c] = true;
                    } else {
                        any_missing = true;
                    }
                }
            }
            if !any_missing {
                break;
            }
        }

        let uv_samples = samples.into_iter().map(|(uv, _, k)| (uv, k)).collect();
        Some((
            Self {
                origin,
                u_ax,
                v_ax,
                out,
                u0,
                u1,
                v0,
                v1,
                v_min,
                v_max,
                u_min,
                u_max,
                height,
            },
            uv_samples,
        ))
    }

    fn v_bounds(&self, u: f32) -> (f32, f32) {
        let t = ((u - self.u0) / (self.u1 - self.u0).max(1e-4)).clamp(0.0, 1.0)
            * (Self::COLS - 1) as f32;
        let i = (t.floor() as usize).min(Self::COLS - 2);
        let f = t - i as f32;
        (
            self.v_min[i] + (self.v_min[i + 1] - self.v_min[i]) * f,
            self.v_max[i] + (self.v_max[i + 1] - self.v_max[i]) * f,
        )
    }

    fn u_bounds(&self, v: f32) -> (f32, f32) {
        let t = ((v - self.v0) / (self.v1 - self.v0).max(1e-4)).clamp(0.0, 1.0)
            * (Self::ROWS - 1) as f32;
        let i = (t.floor() as usize).min(Self::ROWS - 2);
        let f = t - i as f32;
        (
            self.u_min[i] + (self.u_min[i + 1] - self.u_min[i]) * f,
            self.u_max[i] + (self.u_max[i + 1] - self.u_max[i]) * f,
        )
    }

    fn lift(&self, uv: Vec2) -> Vec3 {
        let fu = ((uv.x - self.u0) / (self.u1 - self.u0).max(1e-4)).clamp(0.0, 1.0)
            * (Self::COLS - 1) as f32;
        let fv = ((uv.y - self.v0) / (self.v1 - self.v0).max(1e-4)).clamp(0.0, 1.0)
            * (Self::ROWS - 1) as f32;
        let c = (fu.floor() as usize).min(Self::COLS - 2);
        let r = (fv.floor() as usize).min(Self::ROWS - 2);
        let tx = fu - c as f32;
        let ty = fv - r as f32;
        let h0 = self.height[r][c] * (1.0 - tx) + self.height[r][c + 1] * tx;
        let h1 = self.height[r + 1][c] * (1.0 - tx) + self.height[r + 1][c + 1] * tx;
        let w = h0 * (1.0 - ty) + h1 * ty;
        self.origin + self.u_ax * uv.x + self.v_ax * uv.y + self.out * w
    }
}

fn fill_1d<const N: usize>(
    lo: &mut [f32; N],
    hi: &mut [f32; N],
    fallback_lo: f32,
    fallback_hi: f32,
) {
    let mut last = None;
    for i in 0..N {
        if lo[i] <= hi[i] {
            last = Some((lo[i], hi[i]));
        } else if let Some((a, b)) = last {
            (lo[i], hi[i]) = (a, b);
        }
    }
    let mut next = None;
    for i in (0..N).rev() {
        if lo[i] <= hi[i] {
            next = Some((lo[i], hi[i]));
        } else if let Some((a, b)) = next {
            (lo[i], hi[i]) = (a, b);
        } else {
            (lo[i], hi[i]) = (fallback_lo, fallback_hi);
        }
    }
}

impl Screen {
    pub fn cut(piece: &Piece, bonds: &[Bond], coarse: bool) -> Self {
        let Some((sheet, samples)) = Sheet::fit(piece) else {
            return Self {
                shards: Vec::new(),
                verts: 0,
                indices: 0,
            };
        };
        let apart = if coarse { COARSE_APART } else { APART };
        let mut dice = Dice(0x51_1CE5);

        // 2D spatial grid for fast seed placement and neighbor lookup.
        let cell = apart.1;
        let nx = (((sheet.u1 - sheet.u0) / cell).ceil() as usize).max(1) + 1;
        let ny = (((sheet.v1 - sheet.v0) / cell).ceil() as usize).max(1) + 1;
        let mut grid: Vec<Vec<usize>> = vec![Vec::new(); nx * ny];
        let to_cell = |uv: Vec2| -> (usize, usize) {
            let cx = (((uv.x - sheet.u0) / cell).floor() as isize).clamp(0, nx as isize - 1);
            let cy = (((uv.y - sheet.v0) / cell).floor() as isize).clamp(0, ny as isize - 1);
            (cx as usize, cy as usize)
        };

        let mut seeds: Vec<(Vec2, usize)> = Vec::new();
        let count = samples.len();
        let attempts = if coarse { count * 3 } else { count * 6 }.clamp(1200, 12_000);
        for _ in 0..attempts {
            let idx = ((dice.spread(0.5) + 0.5) * count as f32) as usize % count;
            let (base_uv, orig_k) = samples[idx];
            let least = apart.0 + (apart.1 - apart.0) * (dice.spread(0.5) + 0.5);
            let least_sq = least * least;
            let uv = base_uv + Vec2::new(dice.spread(0.015), dice.spread(0.015));
            let (cx, cy) = to_cell(uv);
            let mut ok = true;
            'check: for dy in -1_isize..=1 {
                let ny_i = cy as isize + dy;
                if !(0..ny as isize).contains(&ny_i) {
                    continue;
                }
                for dx in -1_isize..=1 {
                    let nx_i = cx as isize + dx;
                    if !(0..nx as isize).contains(&nx_i) {
                        continue;
                    }
                    for &s in &grid[ny_i as usize * nx + nx_i as usize] {
                        if seeds[s].0.distance_squared(uv) <= least_sq {
                            ok = false;
                            break 'check;
                        }
                    }
                }
            }
            if ok {
                let id = seeds.len();
                seeds.push((uv, orig_k));
                grid[cy * nx + cx].push(id);
            }
        }

        let mut shards = Vec::with_capacity(seeds.len());
        let reach = apart.1 * 1.45;
        let near_sq = (apart.1 * 3.0).powi(2);
        for (i, &(seed, orig_k)) in seeds.iter().enumerate() {
            // Start with a local CCW square in `(u, v)` around the seed.
            let mut ring: Vec<(Vec2, bool)> = vec![
                (seed + Vec2::new(-reach, -reach), false),
                (seed + Vec2::new(reach, -reach), false),
                (seed + Vec2::new(reach, reach), false),
                (seed + Vec2::new(-reach, reach), false),
            ];
            let (cx, cy) = to_cell(seed);
            for dy in -3_isize..=3 {
                let ny_i = cy as isize + dy;
                if !(0..ny as isize).contains(&ny_i) {
                    continue;
                }
                for dx in -3_isize..=3 {
                    let nx_i = cx as isize + dx;
                    if !(0..nx as isize).contains(&nx_i) {
                        continue;
                    }
                    for &j in &grid[ny_i as usize * nx + nx_i as usize] {
                        if j == i {
                            continue;
                        }
                        let other = seeds[j].0;
                        if seed.distance_squared(other) > near_sq {
                            continue;
                        }
                        ring = clip_2d(&ring, (seed + other) * 0.5, seed - other, true);
                        if ring.len() < 3 {
                            break;
                        }
                    }
                }
            }
            if ring.len() < 3 {
                continue;
            }
            // Clip the shard polygon against the windshield's local outer silhouette.
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for &(p, _) in &ring {
                lo = lo.min(p);
                hi = hi.max(p);
            }
            let (u_lo, u_hi) = (
                lo.x.clamp(sheet.u0, sheet.u1),
                hi.x.clamp(sheet.u0, sheet.u1),
            );
            let (v_lo, v_hi) = (
                lo.y.clamp(sheet.v0, sheet.v1),
                hi.y.clamp(sheet.v0, sheet.v1),
            );
            let (vb0, vt0) = sheet.v_bounds(u_lo);
            let (vb1, vt1) = sheet.v_bounds(u_hi);
            let (ul0, ur0) = sheet.u_bounds(v_lo);
            let (ul1, ur1) = sheet.u_bounds(v_hi);
            // Bottom edge (keep above), top edge (keep below), left edge (keep right), right edge (keep left).
            let b0 = Vec2::new(u_lo, vb0);
            let b1 = Vec2::new(u_hi.max(u_lo + 1e-4), vb1);
            let b_in = Vec2::new(-(b1.y - b0.y), b1.x - b0.x);
            ring = clip_2d(&ring, b0, b_in, false);
            if ring.len() < 3 {
                continue;
            }
            let t0 = Vec2::new(u_lo, vt0);
            let t1 = Vec2::new(u_hi.max(u_lo + 1e-4), vt1);
            let t_in = Vec2::new(t1.y - t0.y, -(t1.x - t0.x));
            ring = clip_2d(&ring, t0, t_in, false);
            if ring.len() < 3 {
                continue;
            }
            let l0 = Vec2::new(ul0, v_lo);
            let l1 = Vec2::new(ul1, v_hi.max(v_lo + 1e-4));
            let l_in = Vec2::new(l1.y - l0.y, -(l1.x - l0.x));
            ring = clip_2d(&ring, l0, l_in, false);
            if ring.len() < 3 {
                continue;
            }
            let r0 = Vec2::new(ur0, v_lo);
            let r1 = Vec2::new(ur1, v_hi.max(v_lo + 1e-4));
            let r_in = Vec2::new(-(r1.y - r0.y), r1.x - r0.x);
            ring = clip_2d(&ring, r0, r_in, false);
            if ring.len() < 3 {
                continue;
            }

            let points: Vec<Vec3> = ring.iter().map(|&(uv, _)| sheet.lift(uv)).collect();
            let cracks: Vec<bool> = ring.iter().map(|&(_, crack)| crack).collect();
            let middle = points.iter().copied().sum::<Vec3>() / points.len() as f32;
            let mut normal = piece.normals[orig_k];
            if normal.dot(sheet.out) < 0.0 {
                normal = -normal;
            }
            shards.push(Shard {
                middle,
                normal: normal.normalize_or(sheet.out),
                points,
                cracks,
                bond: bonds[orig_k],
                tip: Vec3::new(dice.spread(1.0), dice.spread(1.0), dice.spread(1.0)),
                luck: dice.spread(0.5) + 0.5,
            });
        }

        let mut verts = 0usize;
        let mut indices = 0usize;
        for s in &shards {
            let m = s.points.len();
            let crack_edges = s.cracks.iter().filter(|&&c| c).count();
            verts += m + if crack_edges > 0 { 2 * m } else { 0 };
            indices += (m - 2) * 3 + crack_edges * 6;
        }
        Self {
            shards,
            verts,
            indices,
        }
    }

    /// The windshield as it is now. `whole` is where it would be if it were in one piece.
    pub fn fitted(&self, frame: &Frame, whole: (Vec3, Quat), middle: Vec3) -> Mesh {
        let lattice = frame.lattice;
        let (wear, pose) = (frame.wear, frame.pose);
        let mut points: Vec<[f32; 3]> = Vec::with_capacity(self.verts);
        let mut normals: Vec<[f32; 3]> = Vec::with_capacity(self.verts);
        let mut colors: Vec<[f32; 4]> = Vec::with_capacity(self.verts);
        let mut indices: Vec<u32> = Vec::with_capacity(self.indices);
        for shard in &self.shards {
            let (mut at, mut turn, mut cracked) = (Vec3::ZERO, Vec4::ZERO, 0.0);
            for (&node, &share) in shard.bond.nodes.iter().zip(&shard.bond.shares) {
                let node = usize::from(node);
                let own = pose.turns[node];
                at += (pose.nodes[node] + own * (shard.middle - lattice.nodes[node].at)) * share;
                let own = Vec4::from(own);
                turn += if own.dot(turn) < 0.0 { -own } else { own } * share;
                cracked += wear.cracked(node) * share;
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
            let out_v = turn * shard.normal;
            let out = out_v.to_array();
            let color = Vec4::new(0.05, 0.075, 0.08, 0.3);
            let milk = craze * (0.1 + 0.25 * shard.luck) + smooth(3.0, 14.0, cracked) * 0.4;
            let color = color
                .lerp(Vec4::new(0.62, 0.68, 0.68, 0.8), milk)
                .to_array();
            let base = points.len() as u32;
            let sides = shard.points.len() as u32;
            let put = |point: Vec3| at + turn * (point - shard.middle);
            for &point in &shard.points {
                points.push(put(point).to_array());
                normals.push(out);
                colors.push(color);
            }
            for k in 1..sides - 1 {
                indices.extend([base, base + k, base + k + 1]);
            }
            if craze < 0.05 || !shard.cracks.iter().any(|&c| c) {
                continue;
            }
            let white = Vec4::new(0.85, 0.9, 0.9, 0.85 * craze).to_array();
            let lift = out_v * 0.001;
            let wide = CRACK * (0.6 + 1.2 * shard.luck);
            // Shared outer and inner rings along the shard perimeter.
            let outer_base = points.len() as u32;
            for &point in &shard.points {
                points.push((put(point) + lift).to_array());
                normals.push(out);
                colors.push(white);
            }
            let inner_base = points.len() as u32;
            for &point in &shard.points {
                let inner = point.move_towards(shard.middle, wide);
                points.push((put(inner) + lift).to_array());
                normals.push(out);
                colors.push(white);
            }
            for (k, &is_crack) in shard.cracks.iter().enumerate() {
                if !is_crack {
                    continue;
                }
                let k = k as u32;
                let next = (k + 1) % sides;
                let (oa, ob) = (outer_base + k, outer_base + next);
                let (ia, ib) = (inner_base + k, inner_base + next);
                indices.extend([oa, ob, ib, oa, ib, ia]);
            }
        }
        if points.is_empty() {
            points.extend([[0.0; 3]; 3]);
            normals.extend([[0.0, 1.0, 0.0]; 3]);
            colors.extend([[0.0; 4]; 3]);
            indices.extend([0, 1, 2]);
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

/// Keeps what of a 2D polygon is on the side of `at` that `way` points to. Edges along a crack
/// cut are marked as cracks; outer silhouette clips leave `crack` false.
fn clip_2d(ring: &[(Vec2, bool)], at: Vec2, way: Vec2, mark_crack: bool) -> Vec<(Vec2, bool)> {
    let mut out = Vec::with_capacity(ring.len() + 1);
    for (k, &(a, crack)) in ring.iter().enumerate() {
        let (b, _) = ring[(k + 1) % ring.len()];
        let (from, to) = ((a - at).dot(way), (b - at).dot(way));
        if from >= 0.0 {
            out.push((a, crack));
            if to < 0.0 {
                out.push((a.lerp(b, from / (from - to)), mark_crack));
            }
        } else if to >= 0.0 {
            out.push((a.lerp(b, from / (from - to)), crack));
        }
    }
    out
}
