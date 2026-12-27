//! Makes the panels of a car follow its nodes. Bent metal gets creases, and what is stretched
//! too far tears.

use std::{collections::HashMap, sync::OnceLock};

use bevy::{
    asset::RenderAssetUsages,
    math::{Affine3A, Mat3A, Quat, Vec3, Vec3A},
    mesh::{Indices, Mesh, PrimitiveTopology},
};

use super::{
    super::sky::{noise, smooth},
    glass::Screen,
};
use crate::crumple::{
    car::{Pose, Wear},
    lattice::{Bond, Lattice, lattice},
    make::Make,
    shell::{Finish, Piece, far, shell},
};

/// How far dents stand out of a panel that is bent all it can be, in meters.
const CREASE: f32 = 0.014;
/// How long the folds of a panel are before it is crushed, in meters. Pushed together, it keeps
/// its length by folding.
const FOLD: f32 = 0.32;
/// The highest that a fold gets.
const HIGHEST: f32 = 0.04;
/// A triangle whose edge gets this many times as long is torn.
const TORN: f32 = 1.8;

/// What does not change about a panel.
pub struct Panel {
    pub piece: &'static Piece,
    /// Which one it is, and whether it is only what is left of it far away.
    panel: usize,
    coarse: bool,
    bonds: &'static [Bond],
    /// Which of the car's panes it is.
    pane: Option<usize>,
    /// Computed lazily the first time a windshield actually cracks.
    screen: OnceLock<Screen>,
    /// How far each corner stands out once it is dented, from -1 to 1. Empty for non-metal panels.
    ridge: Vec<f32>,
    /// The same for folds across each axis. Empty for non-metal panels.
    folds: Vec<Vec3>,
    /// Which spot each corner is at. Corners of parts that meet share one.
    spots: Vec<u32>,
    /// The spots next to each spot, from `starts[spot]` to `starts[spot + 1]`. Empty for non-metal.
    starts: Vec<u32>,
    next: Vec<u32>,
    /// From 0 at the edge of a sheet to 1 well within it. Empty for non-metal.
    inner: Vec<f32>,
    /// Number of unique welded spots, and rest positions (rest empty for non-metal).
    spot_count: usize,
    rest: Vec<Vec3>,
    /// The longest edge of each triangle, squared.
    long: Vec<f32>,
    /// All nodes that it follows.
    nodes: Vec<u16>,
}

impl Panel {
    fn new(
        make: Make,
        (panel, coarse): (usize, bool),
        piece: &'static Piece,
        bonds: &'static [Bond],
    ) -> Self {
        let metal = matches!(piece.finish, Finish::Paint | Finish::Trim);
        let pane = lattice(make)
            .panes
            .iter()
            .position(|pane| pane.panel == panel);
        let (spots, spot_count, rest, ridge, folds, starts, next, inner) = if pane.is_some() {
            (
                Vec::new(),
                0,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            )
        } else {
            let (spots, rest_vec) = welded(&piece.points);
            let spot_count = rest_vec.len();
            if metal {
                let ridge = piece
                    .points
                    .iter()
                    .map(|&at| {
                        let crease = noise(at * Vec3::new(5.1, 6.3, 4.7) + 3.1) * 2.0 - 1.0;
                        1.0 - crease.abs() * 2.0
                    })
                    .collect();
                // No fold is quite straight, or as wide as the next.
                let folds = piece
                    .points
                    .iter()
                    .map(|&at| {
                        let astray = |k: f32| (noise(at * 2.7 + k) * 2.0 - 1.0) * 0.16;
                        let at = at + Vec3::new(astray(5.0), astray(21.0), astray(43.0));
                        (at * (std::f32::consts::TAU / FOLD)).map(f32::sin)
                    })
                    .collect();
                let mut pairs: Vec<(u32, u32)> = piece
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|t| {
                        let [a, b, c] = t.map(|k| spots[k as usize]);
                        [(a, b), (b, c), (c, a), (b, a), (c, b), (a, c)]
                    })
                    .filter(|(a, b)| a != b)
                    .collect();
                pairs.sort_unstable();
                pairs.dedup();
                // An edge of the sheet has a triangle on one side only.
                let mut inner = vec![3.0_f32; spot_count];
                let mut sides: HashMap<(u32, u32), u32> = HashMap::new();
                for t in piece.indices.as_chunks::<3>().0 {
                    let [a, b, c] = t.map(|k| spots[k as usize]);
                    for (a, b) in [(a, b), (b, c), (c, a)] {
                        *sides.entry((a.min(b), a.max(b))).or_default() += 1;
                    }
                }
                for ((a, b), _) in sides.into_iter().filter(|(_, count)| *count == 1) {
                    (inner[a as usize], inner[b as usize]) = (0.0, 0.0);
                }
                for _ in 0..3 {
                    for &(a, b) in &pairs {
                        inner[b as usize] = inner[b as usize].min(inner[a as usize] + 1.0);
                    }
                }
                let inner = inner
                    .into_iter()
                    .map(|rings| (rings / 3.0).powf(1.5))
                    .collect();
                let starts = (0..=spot_count as u32)
                    .map(|spot| pairs.partition_point(|&(a, _)| a < spot) as u32)
                    .collect();
                let next = pairs.into_iter().map(|(_, b)| b).collect();
                (
                    spots, spot_count, rest_vec, ridge, folds, starts, next, inner,
                )
            } else {
                (
                    spots,
                    spot_count,
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                )
            }
        };
        let long = if pane.is_some() {
            Vec::new()
        } else {
            piece
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| {
                    let [a, b, c] = [0, 1, 2].map(|k| piece.points[t[k] as usize]);
                    let long = a.distance_squared(b).max(b.distance_squared(c));
                    long.max(c.distance_squared(a))
                })
                .collect()
        };
        let mut nodes: Vec<u16> = bonds.iter().flat_map(|bond| bond.nodes).collect();
        nodes.sort_unstable();
        nodes.dedup();
        Self {
            piece,
            panel,
            coarse,
            bonds,
            pane,
            screen: OnceLock::new(),
            ridge,
            folds,
            inner,
            starts,
            next,
            spots,
            spot_count,
            rest,
            long,
            nodes,
        }
    }

    pub fn metal(&self) -> bool {
        matches!(self.piece.finish, Finish::Paint | Finish::Trim)
    }
}

/// Which corners are at the same spot, and where the spots are.
fn welded(points: &[Vec3]) -> (Vec<u32>, Vec<Vec3>) {
    let mut known = HashMap::new();
    let mut rest = Vec::new();
    let spots = points.iter().map(|at| {
        let key = (*at * 2_000.0).round().as_ivec3();
        *known.entry(key).or_insert_with(|| {
            rest.push(*at);
            rest.len() as u32 - 1
        })
    });
    (spots.collect(), rest)
}

/// All panels that crumple, in the order of `Lattice::bonds`, or what is left of them for a car
/// that is far away.
pub fn panels(make: Make, coarse: bool) -> &'static [Panel] {
    static WHOLE: [OnceLock<Vec<Panel>>; 3] = [const { OnceLock::new() }; 3];
    static COARSE: [OnceLock<Vec<Panel>>; 3] = [const { OnceLock::new() }; 3];
    let all = || {
        shell(make)
            .iter()
            .enumerate()
            .filter(|(_, piece)| !piece.rolls())
    };
    let bonds = &lattice(make).bonds;
    if coarse {
        return COARSE[make as usize].get_or_init(|| {
            all()
                .zip(bonds)
                .enumerate()
                .map(|(k, ((which, _), bonds))| {
                    let far = &far(make)[which];
                    let bonds = far.corners.iter().map(|&k| bonds[k as usize]).collect();
                    Panel::new(make, (k, true), &far.piece, Vec::leak(bonds))
                })
                .collect()
        });
    }
    WHOLE[make as usize].get_or_init(|| {
        all()
            .zip(bonds)
            .enumerate()
            .map(|(k, ((_, piece), bonds))| Panel::new(make, (k, false), piece, bonds))
            .collect()
    })
}

/// How the nodes of a car were when a panel was last fitted to them.
#[derive(Clone, Default)]
pub struct Fit {
    nodes: Vec<Vec3>,
    bent: Vec<u8>,
    cracked: Vec<u8>,
    burnt: Vec<u8>,
    gone: bool,
    strain: bool,
    holes: usize,
}

/// What every node of a car adds to the panels.
pub struct Frame<'a> {
    pub lattice: &'static Lattice,
    pub wear: &'a Wear,
    pub pose: &'a Pose,
    /// What moves a point of the car when it was new along with each node.
    moves: Vec<Affine3A>,
    /// The wheels that are still on, with the turn that takes a point into their axes.
    wheels: Vec<(Vec3, Quat)>,
    /// Of the paint, linear.
    pub color: Vec3,
    /// Shows how far everything is bent instead of its own colors.
    pub strain: bool,
}

/// What soot and fire leave of a color.
fn sooty(color: Vec3, burnt: f32) -> Vec3 {
    // Ash and rust show where all paint is gone.
    const ASH: Vec3 = Vec3::new(0.034, 0.027, 0.023);
    color.lerp(ASH, (burnt * 1.08).min(1.0))
}

impl<'a> Frame<'a> {
    pub fn new(make: Make, wear: &'a Wear, pose: &'a Pose, color: Vec3, strain: bool) -> Self {
        let lattice = lattice(make);
        let nodes = lattice.nodes.iter().zip(&pose.nodes).zip(&pose.turns);
        Self {
            lattice,
            wear,
            pose,
            moves: nodes
                .map(|((node, &at), &turn)| {
                    let turn = Mat3A::from_quat(turn);
                    let translation = Vec3A::from(at) - turn * Vec3A::from(node.at);
                    Affine3A {
                        matrix3: turn,
                        translation,
                    }
                })
                .collect(),
            wheels: pose
                .wheels
                .iter()
                .zip(&wear.lost)
                .filter(|(_, lost)| !**lost)
                .map(|(&(at, turn, _), _)| (at, turn.inverse()))
                .collect(),
            color,
            strain,
        }
    }

    /// Where bent metal lies that the lattice would leave inside a wheel, or hanging over its
    /// rim: around the tire.
    fn clear(&self, at: Vec3) -> Vec3 {
        let figures = self.lattice.make.figures();
        let (room, tread) = (figures.tire + 0.015, figures.tread);
        for &(hub, turn) in &self.wheels {
            let off = at - hub;
            if off.length_squared() > 0.25 {
                continue;
            }
            // The axle, x, points away from the car.
            let off = turn * off;
            let far = off.y.hypot(off.z);
            if off.x < -tread || off.x > tread + 0.24 || far >= room {
                continue;
            }
            let scale = room / far.max(0.001);
            let off = Vec3::new(off.x, off.y * scale, off.z * scale);
            return hub + turn.inverse() * off;
        }
        at
    }
}

impl Panel {
    /// Whether it must be fitted again, and if so, remembers that it was.
    pub fn moved(&self, frame: &Frame, fit: &mut Fit) -> bool {
        // Nobody sees less, and panels tremble as a car drives.
        let seen = if self.coarse { 0.014 } else { 0.006 };
        let bent_step: u8 = if self.coarse { 14 } else { 6 };
        let nodes = || self.nodes.iter().map(|&k| usize::from(k));
        let gone = self.pane.is_some_and(|pane| frame.wear.gone[pane]);
        let glass = self.pane.is_some();
        let bent_bytes = frame.wear.bent_bytes();
        let cracked_bytes = frame.wear.cracked_bytes();
        let same_wear = if glass {
            fit.cracked.len() == self.nodes.len()
                && nodes()
                    .zip(&fit.cracked)
                    .all(|(k, &was)| cracked_bytes[k] == was)
        } else {
            fit.bent.len() == self.nodes.len()
                && fit.burnt.len() == self.nodes.len()
                && nodes()
                    .zip(&fit.bent)
                    .all(|(k, &was)| bent_bytes[k].abs_diff(was) < bent_step)
                && nodes().zip(&fit.burnt).all(|(k, &was)| {
                    let now = (frame.wear.burnt(k) * 255.0 + 0.5) as u8;
                    now.abs_diff(was) < 6
                })
        };
        let same = fit.nodes.len() == self.nodes.len()
            && same_wear
            && (gone, frame.strain) == (fit.gone, fit.strain)
            && fit.holes == frame.wear.holes.len()
            && nodes()
                .zip(&fit.nodes)
                .all(|(k, was)| frame.pose.nodes[k].distance_squared(*was) < seen * seen);
        if same {
            return false;
        }
        (fit.gone, fit.strain) = (gone, frame.strain);
        fit.holes = frame.wear.holes.len();
        fit.nodes.clear();
        fit.nodes.extend(nodes().map(|k| frame.pose.nodes[k]));
        if glass {
            fit.cracked.clear();
            fit.cracked.extend(nodes().map(|k| cracked_bytes[k]));
        } else {
            fit.bent.clear();
            fit.bent.extend(nodes().map(|k| bent_bytes[k]));
            fit.burnt.clear();
            fit.burnt
                .extend(nodes().map(|k| (frame.wear.burnt(k) * 255.0 + 0.5) as u8));
        }
        true
    }

    /// The panel as it is now, in the axes of the car.
    pub fn fitted(&self, frame: &Frame) -> Mesh {
        if let Some(pane) = self.pane {
            return self.glazed(frame, pane);
        }
        let (hurt, piece) = (frame.wear, self.piece);
        let count = piece.points.len();
        let mut points = Vec::with_capacity(count);
        let mut normals = Vec::with_capacity(count);
        let mut wear = Vec::with_capacity(count);
        // Of what is behind the plastic of a rear lamp, nothing is left either.
        let back = piece.finish == Finish::Headlight;
        let (metal, lamp) = (self.metal(), piece.lamp());
        let mut worst = 0.0_f32;
        for k in 0..count {
            let (rest, normal, bond) = (piece.points[k], piece.normals[k], &self.bonds[k]);
            let (mut turn, mut from) = (Mat3A::ZERO, Vec3A::ZERO);
            let mut worn = 0.0;
            for (&node, &share) in bond.nodes.iter().zip(&bond.shares) {
                if share <= 0.0 {
                    continue;
                }
                let k = usize::from(node);
                let node = &frame.moves[k];
                turn += node.matrix3 * share;
                from += node.translation * share;
                worn += hurt.bent(k) * share;
            }
            let out = (turn * Vec3A::from(normal)).normalize_or(Vec3A::Y);
            worst = worst.max(worn);
            points.push(Vec3::from(from + turn * Vec3A::from(rest)));
            normals.push(Vec3::from(out));
            wear.push(worn);
        }
        let fold_thresh = if self.coarse { 0.1 } else { 0.05 };
        if metal && worst > fold_thresh {
            self.fold(&mut points, &normals, &wear);
        }
        for (at, &worn) in points.iter_mut().zip(&wear) {
            let bent = smooth(0.03, 0.12, worn);
            if bent > 0.0 {
                *at = at.lerp(frame.clear(*at), bent);
            }
        }
        let mut indices = Vec::with_capacity(piece.indices.len());
        let bends = worst > 0.02;
        let mut smoothed = if bends {
            vec![Vec3::ZERO; self.spot_count]
        } else {
            Vec::new()
        };
        for (t, &long) in piece.indices.as_chunks::<3>().0.iter().zip(&self.long) {
            if !bends {
                indices.extend_from_slice(t);
                continue;
            }
            let [i, j, k] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let [a, b, c] = [i, j, k].map(|k| points[k]);
            let now = a.distance_squared(b).max(b.distance_squared(c));
            let now = now.max(c.distance_squared(a));
            if now > (long.sqrt() * TORN + 0.02).powi(2) {
                continue;
            }
            if (lamp || back && piece.points[i].z < 0.0)
                && wear[i].max(wear[j]).max(wear[k]) > Lattice::LAMPS
            {
                continue;
            }
            // As long as the triangle is large, so that large ones count for more.
            let normal = (b - a).cross(c - a);
            // Between corners on either side of a wheel, it would run through the rim.
            if metal && wear[i] + wear[j] + wear[k] > 0.3 {
                let middle = (a + b + c) / 3.0;
                if middle.distance_squared(frame.clear(middle)) > 0.06 * 0.06 {
                    continue;
                }
            }
            for k in [i, j, k] {
                let way = &mut smoothed[self.spots[k] as usize];
                *way += normal;
            }
            indices.extend_from_slice(t);
        }
        let mut normals: Vec<[f32; 3]> = (0..count)
            .map(|k| {
                let share = if bends {
                    smooth(0.02, 0.25, wear[k])
                } else {
                    0.0
                };
                if share <= 0.0 {
                    return normals[k].to_array();
                }
                let bent = smoothed[self.spots[k] as usize].normalize_or(normals[k]);
                normals[k]
                    .lerp(bent, share)
                    .normalize_or(Vec3::Y)
                    .to_array()
            })
            .collect();
        let mut colors: Vec<[f32; 4]> = (0..count).map(|k| self.color(k, wear[k], frame)).collect();
        if !self.coarse {
            self.drill(frame, &mut points, &mut normals, &mut colors, &mut indices);
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            points.iter().map(Vec3::to_array).collect::<Vec<_>>(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
    }

    /// Draws the holes that splinters left: a dark spot with an edge of bare metal.
    fn drill(
        &self,
        frame: &Frame,
        points: &mut Vec<Vec3>,
        normals: &mut Vec<[f32; 3]>,
        colors: &mut Vec<[f32; 4]>,
        indices: &mut Vec<u32>,
    ) {
        const SIDES: u32 = 7;
        let paint = self.piece.finish == Finish::Paint;
        let own = frame
            .wear
            .holes
            .iter()
            .filter(|hole| usize::from(hole.panel) == self.panel);
        for hole in own {
            let t = hole.triangle as usize;
            let corners = self.piece.indices.as_chunks::<3>().0[t].map(|k| k as usize);
            let [a, b, c] = corners.map(|k| points[k]);
            let long = a.distance_squared(b).max(b.distance_squared(c));
            if long.max(c.distance_squared(a)) > (self.long[t].sqrt() * TORN + 0.02).powi(2) {
                // It went with what tore off around it.
                continue;
            }
            let [u, v] = hole.share;
            let at = a + (b - a) * u + (c - a) * v;
            let out = Vec3::from_array(normals[corners[0]]);
            let side = out.any_orthonormal_vector();
            let up = out.cross(side);
            let bare = if frame.strain || !paint {
                Vec3::splat(0.05)
            } else {
                Vec3::splat(0.34)
            };
            // One on each face of the sheet.
            for face in [1.0, -1.0] {
                let at = at + out * (face * 0.0012);
                let first = points.len() as u32;
                points.push(at);
                for ring in 0..2 {
                    for k in 0..SIDES {
                        // No two are alike, nor quite round.
                        let luck = ((k * 5 + hole.triangle * 3) % 7) as f32 / 7.0;
                        let angle = (k as f32 + 0.5 * luck) / SIDES as f32 * std::f32::consts::TAU;
                        let r = hole.size * [0.74, 1.12][ring] * (0.82 + 0.4 * luck);
                        points.push(at + (side * angle.cos() + up * angle.sin()) * r);
                    }
                }
                normals.extend(vec![(out * face).to_array(); 1 + 2 * SIDES as usize]);
                colors.extend(vec![[0.001, 0.001, 0.001, 1.0]; 1 + SIDES as usize]);
                colors.extend(vec![bare.extend(1.0).to_array(); SIDES as usize]);
                for k in 0..SIDES {
                    let next = (k + 1) % SIDES;
                    let [i, j] = [first + 1 + k, first + 1 + next];
                    let [o, p] = [i + SIDES, j + SIDES];
                    indices.extend([first, i, j, i, o, p, i, p, j]);
                }
            }
        }
    }

    /// Makes sheet metal of what the lattice left of a panel: evens it out, for a sheet does not
    /// bend as sharply as its few nodes do, and folds it where it was pushed together.
    fn fold(&self, points: &mut [Vec3], normals: &[Vec3], wear: &[f32]) {
        let count = self.rest.len();
        let mut spots = vec![Vec3A::ZERO; count];
        let mut soft = vec![0.0_f32; count];
        for (k, &spot) in self.spots.iter().enumerate() {
            spots[spot as usize] = points[k].into();
            soft[spot as usize] = smooth(0.05, 0.35, wear[k]) * 0.8;
        }
        let around =
            |spot: usize| &self.next[self.starts[spot] as usize..self.starts[spot + 1] as usize];
        let bends = |spot: &usize| soft[*spot] > 0.0 && !around(*spot).is_empty();
        let bent: Vec<usize> = (0..count).filter(bends).collect();
        let mut was = spots.clone();
        let smooth_rounds = if self.coarse { 1 } else { 7 };
        for round in 0..smooth_rounds {
            if round > 0 {
                was.clone_from(&spots);
            }
            for &spot in &bent {
                let next = around(spot);
                let (mut sum, mut whole) = (Vec3A::ZERO, 0.0);
                for &other in next {
                    let other = other as usize;
                    // What tore off elsewhere does not pull.
                    let far = was[other].distance_squared(was[spot]);
                    let weight = 1.0 / (1.0 + far * 12.0);
                    sum += was[other] * weight;
                    whole += weight;
                }
                spots[spot] = was[spot].lerp(sum / whole, soft[spot]);
            }
        }
        // How much shorter the sheet got along each axis of the car, around every spot.
        let mut short: Vec<Vec3> = (0..count)
            .map(|spot| {
                if soft[spot] <= 0.0 {
                    return Vec3::ZERO;
                }
                let (mut lost, mut whole) = (Vec3::ZERO, Vec3::splat(1e-6));
                for &other in around(spot) {
                    let along = self.rest[other as usize] - self.rest[spot];
                    let was = along.length();
                    let now = spots[other as usize].distance(spots[spot]);
                    let share = along * along / was.max(1e-4);
                    lost += share * (1.0 - now / was.max(1e-4));
                    whole += share;
                }
                (lost / whole).clamp(Vec3::ZERO, Vec3::splat(0.8))
            })
            .collect();
        let short_rounds = if self.coarse { 1 } else { 2 };
        for _ in 0..short_rounds {
            let was = short.clone();
            for (spot, short) in short.iter_mut().enumerate() {
                let next = around(spot);
                let sum: Vec3 = next.iter().map(|&k| was[k as usize]).sum();
                *short = (*short + sum) / (next.len() + 1) as f32;
            }
        }
        // Every corner of a spot goes the same way, or the sheet would split there.
        let mut out = vec![Vec3::ZERO; count];
        for (normal, &spot) in normals.iter().zip(&self.spots) {
            out[spot as usize] += *normal;
        }
        for (k, at) in points.iter_mut().enumerate() {
            let spot = self.spots[k] as usize;
            if soft[spot] <= 0.0 {
                continue;
            }
            let high =
                short[spot].map(|short| (FOLD / std::f32::consts::PI * short.sqrt()).min(HIGHEST));
            let far = self.folds[k].dot(high) + self.ridge[k] * CREASE * smooth(0.05, 0.8, wear[k]);
            *at = Vec3::from(spots[spot])
                + out[spot].normalize_or(Vec3::Y) * (far * self.inner[spot]);
        }
    }

    /// A pane, which is as flat as ever until it breaks.
    fn glazed(&self, frame: &Frame, pane: usize) -> Mesh {
        let (piece, place) = (self.piece, frame.pose.panes[pane]);
        let middle = frame.lattice.panes[pane].middle;
        let cracked = |k: &u16| frame.wear.cracked(usize::from(*k)) > 0.0;
        if piece.finish == Finish::Windshield && self.nodes.iter().any(cracked) {
            let screen = self
                .screen
                .get_or_init(|| Screen::cut(piece, self.bonds, self.coarse));
            return screen.fitted(frame, place, middle);
        }
        let put = |at: &Vec3| (place.0 + place.1 * (*at - middle)).to_array();
        let indices = if frame.wear.gone[pane] {
            // An empty mesh cannot be drawn.
            vec![0; 3]
        } else {
            piece.indices.clone()
        };
        let normals = piece.normals.iter().map(|out| (place.1 * *out).to_array());
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            piece.points.iter().map(put).collect::<Vec<_>>(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals.collect::<Vec<_>>())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_COLOR,
            vec![[0.05, 0.075, 0.08, 0.3]; piece.points.len()],
        )
        .with_inserted_indices(Indices::U32(indices))
    }

    fn color(&self, k: usize, worn: f32, frame: &Frame) -> [f32; 4] {
        let shade = self.piece.shade[k];
        if frame.strain {
            return (strain(worn) * (0.35 + 0.65 * shade))
                .extend(1.0)
                .to_array();
        }
        let color = match self.piece.finish {
            Finish::Paint => frame.color,
            Finish::Trim => Vec3::splat(0.022),
            Finish::Plastic => Vec3::splat(0.03),
            Finish::Mechanical => Vec3::splat(0.07),
            Finish::Radiator => Vec3::splat(0.16),
            Finish::Metal => Vec3::splat(0.62),
            Finish::Cabin => Vec3::splat(0.045),
            Finish::Leather => Vec3::new(0.07, 0.066, 0.062),
            Finish::Headlight => Vec3::splat(0.8),
            Finish::Lens => return [0.5, 0.55, 0.58, 0.22],
            Finish::Brakelight => Vec3::new(0.3, 0.006, 0.006),
            Finish::Signal => Vec3::new(0.7, 0.25, 0.02),
            _ => Vec3::splat(0.3),
        };
        let bond = &self.bonds[k];
        let burnt = bond.nodes.iter().zip(&bond.shares);
        let burnt: f32 = burnt
            .map(|(&node, &share)| frame.wear.burnt(usize::from(node)) * share)
            .sum();
        (sooty(color, burnt) * shade).extend(1.0).to_array()
    }
}

/// The color for how far something is bent, from 0 to 1.
pub fn strain(worn: f32) -> Vec3 {
    const STOPS: [(f32, Vec3); 6] = [
        (0.0, Vec3::new(0.16, 0.19, 0.24)),
        (0.02, Vec3::new(0.05, 0.16, 0.42)),
        (0.12, Vec3::new(0.02, 0.42, 0.4)),
        (0.3, Vec3::new(0.25, 0.55, 0.04)),
        (0.55, Vec3::new(0.9, 0.5, 0.01)),
        (1.0, Vec3::new(0.75, 0.02, 0.01)),
    ];
    let k = STOPS.partition_point(|&(at, _)| at <= worn).clamp(1, 5);
    let ((a, low), (b, high)) = (STOPS[k - 1], STOPS[k]);
    low.lerp(high, ((worn - a) / (b - a)).clamp(0.0, 1.0))
}
