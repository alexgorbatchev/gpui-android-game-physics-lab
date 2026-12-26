//! Makes the panels of a car follow its nodes. Bent metal gets creases, its paint comes off,
//! and what is stretched too far tears.

use std::sync::OnceLock;

use bevy::{
    asset::RenderAssetUsages,
    math::{Mat3, Quat, Vec3},
    mesh::{Indices, Mesh, PrimitiveTopology},
};

use super::super::sky::{noise, smooth};
use crate::crumple::{
    car::{Car, Pose},
    lattice::{Bond, TIRE, TREAD, lattice},
    shell::{Finish, Piece, shell},
};

/// How far creases stand out of a panel that is bent all it can be, in meters.
const CREASE: f32 = 0.026;
/// A triangle whose edge gets this many times as long is torn.
const TORN: f32 = 2.1;
/// How much of a node's glass must break before a window falls out, and a windshield does.
const FALLS: f32 = 1.5;
const GIVES: f32 = 26.0;

/// What does not change about a panel.
pub struct Panel {
    pub piece: &'static Piece,
    bonds: &'static [Bond],
    /// How far each corner stands out once it is creased, from -1 to 1, and what decides where
    /// its paint goes first, from 0 to 1.
    ridge: Vec<f32>,
    grain: Vec<f32>,
    /// The longest edge of each triangle, squared.
    long: Vec<f32>,
    /// All nodes that it follows.
    nodes: Vec<u16>,
}

impl Panel {
    fn new(piece: &'static Piece, bonds: &'static [Bond]) -> Self {
        // Creases run along lines, in two sizes.
        let fold = |at: Vec3| 1.0 - (noise(at) * 2.0 - 1.0).abs() * 2.0;
        let ridge = piece.points.iter().map(|&at| {
            0.68 * fold(at * Vec3::new(5.1, 6.3, 4.7) + 3.1)
                + 0.42 * fold(at * Vec3::new(12.7, 9.1, 11.3) + 17.3)
        });
        let grain = piece
            .points
            .iter()
            .map(|&at| 0.6 * noise(at * 9.0 + 5.0) + 0.4 * noise(at * 31.0 + 9.0));
        let long = piece.indices.as_chunks::<3>().0.iter().map(|t| {
            let [a, b, c] = [0, 1, 2].map(|k| piece.points[t[k] as usize]);
            let long = a.distance_squared(b).max(b.distance_squared(c));
            long.max(c.distance_squared(a))
        });
        let mut nodes: Vec<u16> = bonds.iter().flat_map(|bond| bond.nodes).collect();
        nodes.sort_unstable();
        nodes.dedup();
        Self {
            piece,
            bonds,
            ridge: ridge.collect(),
            grain: grain.collect(),
            long: long.collect(),
            nodes,
        }
    }

    pub fn metal(&self) -> bool {
        matches!(self.piece.finish, Finish::Paint | Finish::Trim)
    }

    pub fn glass(&self) -> bool {
        matches!(self.piece.finish, Finish::Windshield | Finish::Glass)
    }
}

/// All panels that crumple, in the order of `Lattice::bonds`.
pub fn panels() -> &'static [Panel] {
    static PANELS: OnceLock<Vec<Panel>> = OnceLock::new();
    PANELS.get_or_init(|| {
        let bonds = &lattice().bonds;
        shell()
            .iter()
            .filter(|piece| !piece.rolls())
            .zip(bonds)
            .map(|(piece, bonds)| Panel::new(piece, bonds))
            .collect()
    })
}

/// How the nodes of a car were when a panel was last fitted to them.
#[derive(Clone, Default)]
pub struct Fit {
    nodes: Vec<Vec3>,
    wear: f32,
}

/// What every node of a car adds to the panels.
pub struct Frame<'a> {
    pub car: &'a Car,
    pub pose: &'a Pose,
    pub turns: Vec<Mat3>,
    /// The wheels that are still on, with the turn that takes a point into their axes.
    wheels: Vec<(Vec3, Quat)>,
    /// Of the paint, linear.
    pub color: Vec3,
}

impl<'a> Frame<'a> {
    pub fn new(car: &'a Car, pose: &'a Pose, color: Vec3) -> Self {
        Self {
            car,
            pose,
            turns: pose
                .turns
                .iter()
                .map(|&turn| Mat3::from_quat(turn))
                .collect(),
            wheels: pose
                .wheels
                .iter()
                .zip(&car.wheels)
                .filter(|(_, wheel)| !wheel.lost)
                .map(|(&(at, turn, _), _)| (at, turn.inverse()))
                .collect(),
            color,
        }
    }

    /// Where bent metal lies that the lattice would leave inside a wheel, or hanging over its
    /// rim: around the tire.
    fn clear(&self, at: Vec3) -> Vec3 {
        const ROOM: f32 = TIRE + 0.015;
        for &(hub, turn) in &self.wheels {
            let off = at - hub;
            if off.length_squared() > 0.25 {
                continue;
            }
            // The axle, x, points away from the car.
            let off = turn * off;
            let far = off.y.hypot(off.z);
            if off.x < -TREAD || off.x > TREAD + 0.24 || far >= ROOM {
                continue;
            }
            let scale = ROOM / far.max(0.001);
            let off = Vec3::new(off.x, off.y * scale, off.z * scale);
            return hub + turn.inverse() * off;
        }
        at
    }
}

impl Panel {
    /// Whether it must be fitted again, and if so, remembers that it was.
    pub fn moved(&self, frame: &Frame, fit: &mut Fit) -> bool {
        /// Nobody sees less, and panels tremble as a car drives.
        const SEEN: f32 = 0.006;
        let car = frame.car;
        let nodes = || self.nodes.iter().map(|&k| usize::from(k));
        let wear = nodes().map(|k| car.worn[k] + car.scratched[k] + car.cracked[k]);
        let wear: f32 = wear.sum();
        let same = fit.nodes.len() == self.nodes.len()
            && (wear - fit.wear).abs() < 0.02
            && nodes()
                .zip(&fit.nodes)
                .all(|(k, was)| frame.pose.nodes[k].distance_squared(*was) < SEEN * SEEN);
        if same {
            return false;
        }
        fit.wear = wear;
        fit.nodes.clear();
        fit.nodes.extend(nodes().map(|k| frame.pose.nodes[k]));
        true
    }

    /// The panel as it is now, in the axes of the car.
    pub fn fitted(&self, frame: &Frame) -> Mesh {
        let lattice = lattice();
        let (car, pose, piece) = (frame.car, frame.pose, self.piece);
        let count = piece.points.len();
        let mut points = Vec::with_capacity(count);
        let mut normals = Vec::with_capacity(count);
        let mut wear = Vec::with_capacity(count);
        let (metal, glass) = (self.metal(), self.glass());
        let mut worst = 0.0_f32;
        for k in 0..count {
            let (rest, normal, bond) = (piece.points[k], piece.normals[k], &self.bonds[k]);
            let (mut at, mut out) = (Vec3::ZERO, Vec3::ZERO);
            let (mut worn, mut scratched, mut cracked) = (0.0, 0.0, 0.0);
            for (&node, &share) in bond.nodes.iter().zip(&bond.shares) {
                if share <= 0.0 {
                    continue;
                }
                let node = usize::from(node);
                let turn = &frame.turns[node];
                at += (pose.nodes[node] + *turn * (rest - lattice.nodes[node].at)) * share;
                out += *turn * normal * share;
                worn += car.worn[node] * share;
                scratched += car.scratched[node] * share;
                cracked += car.cracked[node] * share;
            }
            let out = out.normalize_or(Vec3::Y);
            if metal {
                at += out * (self.ridge[k] * CREASE * smooth(0.03, 0.8, worn));
            }
            let bent = smooth(0.03, 0.12, worn);
            if bent > 0.0 {
                at = at.lerp(frame.clear(at), bent);
            }
            worst = worst.max(worn).max(cracked);
            points.push(at.to_array());
            normals.push(out);
            wear.push([worn, scratched, cracked]);
        }
        let mut indices = Vec::with_capacity(piece.indices.len());
        let bends = worst > 0.02;
        let mut smoothed = if bends {
            vec![Vec3::ZERO; count]
        } else {
            Vec::new()
        };
        for (t, &long) in piece.indices.as_chunks::<3>().0.iter().zip(&self.long) {
            if !bends {
                indices.extend_from_slice(t);
                continue;
            }
            let [i, j, k] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let [a, b, c] = [i, j, k].map(|k| Vec3::from_array(points[k]));
            let now = a.distance_squared(b).max(b.distance_squared(c));
            let now = now.max(c.distance_squared(a));
            if now > (long.sqrt() * TORN + 0.02).powi(2) {
                continue;
            }
            if glass {
                let cracked = (wear[i][2] + wear[j][2] + wear[k][2]) / 3.0;
                let most = if piece.finish == Finish::Glass {
                    FALLS
                } else {
                    GIVES
                };
                // Not all of it at once: jagged bits stay in the frame.
                if cracked > most * (0.5 + self.grain[i]) {
                    continue;
                }
            }
            // As long as the triangle is large, so that large ones count for more.
            let normal = (b - a).cross(c - a);
            // Between corners on either side of a wheel, it would run through the rim.
            if metal && wear[i][0] + wear[j][0] + wear[k][0] > 0.3 {
                let middle = (a + b + c) / 3.0;
                if middle.distance_squared(frame.clear(middle)) > 0.06 * 0.06 {
                    continue;
                }
            }
            for k in [i, j, k] {
                smoothed[k] += normal;
            }
            indices.extend_from_slice(t);
        }
        let normals: Vec<[f32; 3]> = (0..count)
            .map(|k| {
                let share = if bends {
                    smooth(0.02, 0.25, wear[k][0])
                } else {
                    0.0
                };
                if share <= 0.0 {
                    return normals[k].to_array();
                }
                let bent = smoothed[k].normalize_or(normals[k]);
                normals[k]
                    .lerp(bent, share)
                    .normalize_or(Vec3::Y)
                    .to_array()
            })
            .collect();
        let colors: Vec<[f32; 4]> = (0..count)
            .map(|k| self.color(k, wear[k], frame.color))
            .collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
    }

    fn color(&self, k: usize, [worn, scratched, cracked]: [f32; 3], paint: Vec3) -> [f32; 4] {
        let shade = self.piece.shade[k];
        let grain = self.grain[k];
        let finish = self.piece.finish;
        if self.glass() {
            // Crazed glass turns white.
            let craze = smooth(0.0, 2.0, cracked) * (0.45 + 0.55 * grain);
            let clear = Vec3::new(0.05, 0.075, 0.08);
            let alpha = 0.34 + 0.4 * craze;
            return clear
                .lerp(Vec3::new(0.72, 0.78, 0.78), craze)
                .extend(alpha)
                .to_array();
        }
        let base = match finish {
            Finish::Paint => paint,
            Finish::Trim => Vec3::splat(0.022),
            Finish::Plastic => Vec3::splat(0.03),
            Finish::Mechanical => Vec3::splat(0.07),
            Finish::Metal => Vec3::splat(0.62),
            Finish::Cabin => Vec3::splat(0.035),
            Finish::Leather => Vec3::new(0.16, 0.07, 0.035),
            Finish::Headlight => Vec3::splat(0.8),
            Finish::Brakelight => Vec3::new(0.5, 0.012, 0.01),
            Finish::Signal => Vec3::new(0.7, 0.25, 0.02),
            _ => Vec3::splat(0.3),
        };
        let mut color = base;
        if finish == Finish::Paint {
            // The coat cracks where metal folds, down to the primer and the metal itself.
            let bare = smooth(0.62, 0.95, worn * 0.72 + grain * 0.62);
            let scrape = smooth(0.35, 0.75, scratched * (0.35 + grain));
            color = color.lerp(Vec3::splat(0.2), bare.max(scrape * 0.8));
            color = color.lerp(Vec3::splat(0.42), scrape * smooth(0.45, 0.8, grain));
            color *= 1.0 - 0.25 * smooth(0.1, 0.9, worn);
        } else if matches!(
            finish,
            Finish::Headlight | Finish::Brakelight | Finish::Signal
        ) {
            color *= 1.0 - 0.8 * smooth(0.1, 0.6, worn);
        }
        (color * shade).extend(1.0).to_array()
    }
}
