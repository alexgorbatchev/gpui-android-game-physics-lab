//! What a charge that goes off does to a car: the blast pushes its sheets, breaks its panes and
//! blackens it, and the splinters of the casing go through whatever is in their way.
//!
//! How hard a blast pushes follows the scaled distance of Hopkinson and Cranz, with a curve
//! through the figures of Kingery and Bulmash for a wall that faces it. Splinters start as fast
//! as Gurney's formula tells for a grenade: 2 km/s.

use std::{collections::HashSet, sync::OnceLock};

use bevy::math::{IVec3, Vec3, ivec3, vec3};

use super::{
    car::{Car, Hole},
    health::Held,
    lattice::{Class, lattice},
    make::Make,
    shell::{Finish, Owner, shell},
};
use crate::scene::Dice;

/// How far the front of the blast gets ahead of sound, in meters, and for how long, in seconds.
const AHEAD: f32 = 1.1;
const EARLY: f32 = 9.0e-4;
const SOUND: f32 = 340.0;
/// How much gets past each layer of sheet, and how close to one it is behind that.
const PAST: f32 = 0.22;
const BEHIND: f32 = 0.12;
const BESIDE: f32 = 0.11;
/// The most of the shell that hangs on one node, in square meters along each axis.
const SHARE: f32 = 0.036;
/// How close a charge is that all but touches, in meters.
const CLOSE: f32 = 0.32;
/// How much more the sheet of a door takes than the whole door.
const SHEET: f32 = 3.0;
/// What breaks a pane, and what cracks a windshield, in pascal seconds.
const BREAKS: f32 = 52.0;
const CRACKS: f32 = 70.0;
/// How large the cells are in which one looks for what a splinter hits.
const CELL: f32 = 0.12;

/// Something that goes off.
#[derive(Clone, Copy, Debug)]
pub struct Charge {
    pub at: Vec3,
    /// How much TNT does the same, in kilograms.
    pub mass: f32,
    /// How many splinters fly, all around.
    pub splinters: usize,
}

/// How far the front of a blast got after `t` seconds.
pub fn front(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    SOUND * t + AHEAD * (1.0 - (-t / EARLY).exp())
}

/// When it gets as far as `far` meters.
pub fn arrival(far: f32) -> f32 {
    ((far - AHEAD * (1.0 - (-far / AHEAD).exp())) / SOUND).max(0.0)
}

impl Charge {
    /// How hard it pushes a wall that faces it `far` meters away, in pascal seconds.
    pub fn push(&self, far: f32) -> f32 {
        let size = self.mass.cbrt();
        let scaled = (far / size).max(0.12);
        500.0 * size * scaled.powf(-1.2) * (1.0 + 0.04 * scaled.powf(-1.2))
    }
}

/// What of the shell each node carries, and where to look for its triangles.
struct Skin {
    /// In square meters, as seen along each axis.
    areas: Vec<Vec3>,
    /// What there is in each cell: the panel and the triangle.
    low: Vec3,
    count: IVec3,
    starts: Vec<u32>,
    within: Vec<(u16, u32)>,
}

fn stops(finish: Finish) -> bool {
    !matches!(
        finish,
        Finish::Rubber | Finish::Rim | Finish::Disc | Finish::Caliper
    )
}

fn skin(make: Make) -> &'static Skin {
    static ALL: [OnceLock<Skin>; 3] = [const { OnceLock::new() }; 3];
    ALL[make as usize].get_or_init(|| {
        let lattice = lattice(make);
        let panels = || shell(make).iter().filter(|piece| !piece.rolls());
        let mut areas = vec![Vec3::ZERO; lattice.nodes.len()];
        let size = make.figures().size;
        let low = vec3(-size.x - 0.2, -0.1, -size.z - 0.2);
        let high = vec3(size.x + 0.2, size.y + 0.2, size.z + 0.2);
        let count = ((high - low) / CELL).ceil().as_ivec3();
        let mut found: Vec<(u32, (u16, u32))> = Vec::new();
        for (panel, (piece, bonds)) in panels().zip(&lattice.bonds).enumerate() {
            let sheet = matches!(
                piece.finish,
                Finish::Paint | Finish::Mechanical | Finish::Windshield | Finish::Glass
            );
            for (k, t) in piece.indices.as_chunks::<3>().0.iter().enumerate() {
                let [a, b, c] = t.map(|k| piece.points[k as usize]);
                if sheet {
                    let area = ((b - a).cross(c - a) / 2.0).abs();
                    for corner in t {
                        areas[usize::from(bonds[*corner as usize].nodes[0])] += area / 3.0;
                    }
                }
                if !stops(piece.finish) {
                    continue;
                }
                let cell = |at: Vec3| {
                    let cell = ((at - low) / CELL).floor().as_ivec3();
                    cell.clamp(IVec3::ZERO, count - 1)
                };
                let (from, to) = (cell(a.min(b).min(c)), cell(a.max(b).max(c)));
                for z in from.z..=to.z {
                    for y in from.y..=to.y {
                        for x in from.x..=to.x {
                            let at = slot(ivec3(x, y, z), count);
                            found.push((at as u32, (panel as u16, k as u32)));
                        }
                    }
                }
            }
        }
        found.sort_unstable();
        let cells = count.element_product() as u32;
        let starts = (0..=cells)
            .map(|cell| found.partition_point(|&(k, _)| k < cell) as u32)
            .collect();
        let most = SHARE * make.figures().coarse.powi(2);
        Skin {
            areas: areas
                .into_iter()
                .map(|area| area.min(Vec3::splat(most)))
                .collect(),
            low,
            count,
            starts,
            within: found.into_iter().map(|(_, at)| at).collect(),
        }
    })
}

fn slot(cell: IVec3, count: IVec3) -> usize {
    (cell.x + count.x * (cell.y + count.y * cell.z)) as usize
}

/// Works out what a blast needs to know, so that the first one does not wait for it.
pub fn prepare(make: Make) {
    skin(make);
}

/// How far along a line a triangle is, and how near to its second and third corner.
fn meets(from: Vec3, along: Vec3, [a, b, c]: [Vec3; 3]) -> Option<(f32, [f32; 2])> {
    let (ab, ac) = (b - a, c - a);
    let across = along.cross(ac);
    let whole = ab.dot(across);
    if whole.abs() < 1e-9 {
        return None;
    }
    let off = from - a;
    let u = off.dot(across) / whole;
    let up = off.cross(ab);
    let v = along.dot(up) / whole;
    let far = ac.dot(up) / whole;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.01).then_some((far, [u, v]))
}

/// Where a line enters a box and where it leaves it.
fn spans(from: Vec3, along: Vec3, low: Vec3, high: Vec3) -> Option<(f32, f32)> {
    let sides = [(low - from) / along, (high - from) / along];
    let enters = sides[0].min(sides[1]).max_element().max(0.0);
    let leaves = sides[0].max(sides[1]).min_element();
    (enters < leaves).then_some((enters, leaves))
}

/// Ways that go about evenly in all directions.
pub fn ways(count: usize, dice: &mut Dice) -> Vec<Vec3> {
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    (0..count)
        .map(|k| {
            let y = 1.0 - 2.0 * (k as f32 + 0.5) / count as f32;
            let (sin, cos) = (k as f32 * golden).sin_cos();
            let r = (1.0 - y * y).sqrt();
            let off = vec3(dice.spread(0.08), dice.spread(0.08), dice.spread(0.08));
            (vec3(cos * r, y, sin * r) + off).normalize()
        })
        .collect()
}

/// Works something out for each of `all`: too much for one core of a phone.
fn shared<T: Sync, R: Send>(all: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let each = &each;
    std::thread::scope(|scope| {
        let parts: Vec<_> = all
            .chunks(all.len().div_ceil(4).max(1))
            .map(|part| scope.spawn(move || part.iter().map(each).collect::<Vec<R>>()))
            .collect();
        let parts = parts.into_iter();
        parts
            .flat_map(|part| part.join().expect("nothing in it panics"))
            .collect()
    })
}

impl Car {
    /// How much of a blast at `from` gets to each node past the others.
    fn lee(&self, from: Vec3) -> Vec<f32> {
        let lattice = lattice(self.make);
        let nodes: Vec<(Vec3, f32)> = (0..lattice.nodes.len())
            .map(|k| {
                let off = self.node(k) - from;
                (off, off.length().max(1e-3))
            })
            .collect();
        let behind = |&(off, far): &(Vec3, f32)| {
            let way = off / far;
            let mut layers = 0.0_f32;
            for (j, &(other, near)) in nodes.iter().enumerate() {
                if near > far - BEHIND {
                    continue;
                }
                let along = other.dot(way);
                if along < 0.03 || other.distance_squared(way * along) > BESIDE * BESIDE {
                    continue;
                }
                let node = &lattice.nodes[j];
                let gone = self.soft.radius[j] <= 0.0 || self.wear.bent(j) > 0.98;
                layers += match node.class {
                    _ if gone => 0.0,
                    Class::Motor => 1.0,
                    // Glass does not stand in its way for long.
                    Class::Glass | Class::Screen => 0.25,
                    Class::Upright | Class::Pivot => 0.0,
                    _ => 0.6,
                };
            }
            PAST.powf(layers.min(3.0))
        };
        shared(&nodes, behind)
    }

    /// Whether a spot is among the seats.
    fn holds(&self, at: Vec3) -> bool {
        let figures = self.make.figures();
        let own = figures.shrink(self.turn.inverse() * (at - self.at));
        own.x.abs() < 0.72 && (0.3..1.55).contains(&own.y) && (-1.6..0.85).contains(&own.z)
    }

    /// Takes the blast of a charge, and gives how hard the whole car was pushed, in newton
    /// seconds.
    pub fn blast(&mut self, charge: &Charge) -> Vec3 {
        let lattice = lattice(self.make);
        let skin = skin(self.make);
        let lee = self.lee(charge.at);
        let inside = self.holds(charge.at);
        let middle = self.at + self.turn * lattice.middle;
        // Gas that cannot get out at once pushes all walls of the cabin alike: 0.4 of the energy
        // over its room, for some three milliseconds until the windows are out.
        let room = self.make.figures().size;
        let room = (room.x * 1.5) * (room.y * 0.65) * (room.z * 1.2);
        let gas = if inside {
            charge.mass * 4.2e6 * 0.4 / room * 0.003
        } else {
            0.0
        };
        let back = self.turn.inverse();
        let mut whole = Vec3::ZERO;
        let mut felt = vec![0.0_f32; lattice.nodes.len()];
        for (k, node) in lattice.nodes.iter().enumerate() {
            if self.soft.light(k) <= 0.0 {
                continue;
            }
            let off = self.node(k) - charge.at;
            let far = off.length().max(0.05);
            felt[k] = charge.push(far) * lee[k];
            // What faces along an axis is pushed along it, as far as the blast goes that way.
            let way = back * (off / far);
            // The sheet of a door goes in between its frame, so it takes more than the whole door
            // would.
            let thin = if node.owner.door() { SHEET } else { 1.0 };
            let mut push = way * skin.areas[k] * way.abs() * felt[k] * thin;
            // Right at the charge, a node also stands for the sheet beside it, which the blast
            // meets straight on.
            let near = (-(far / CLOSE).powi(2)).exp();
            let areas = skin.areas[k];
            let faces = Vec3::from(areas.cmpge(Vec3::splat(areas.max_element())));
            push += way.signum() * faces * areas * felt[k] * near * 0.5;
            let cabin = node.owner.door()
                || node.owner == Owner::Hatch
                || node.owner == Owner::Frame && (-1.6..1.0).contains(&node.like.z);
            if gas > 0.0 && cabin && self.soft.radius[k] > 0.0 {
                felt[k] = felt[k].max(gas);
                let out = back * (self.node(k) - middle);
                let out = out / self.make.figures().size.with_y(0.9);
                push += out.signum() * skin.areas[k] * out.abs().min(Vec3::ONE).powf(2.0) * gas;
            }
            let push = self.turn * push;
            self.soft.push(k, push);
            whole += push;
        }
        self.wake();
        self.char_near(charge);
        self.rattle(&felt);
        whole
    }

    /// Breaks the panes that were pushed too hard.
    fn rattle(&mut self, felt: &[f32]) {
        let lattice = lattice(self.make);
        for (k, pane) in lattice.panes.iter().enumerate() {
            if self.wear.gone[k] {
                continue;
            }
            let nodes = || pane.nodes.iter().map(|&k| usize::from(k));
            if pane.laminated {
                let hit: Vec<usize> = nodes().filter(|&k| felt[k] > CRACKS).collect();
                for k in hit {
                    self.crack(k);
                }
                continue;
            }
            let push = nodes().map(|k| felt[k]).sum::<f32>() / pane.nodes.len() as f32;
            if push > BREAKS {
                self.crumble(k);
            }
        }
    }

    /// Leaves soot on what is close to a charge.
    fn char_near(&mut self, charge: &Charge) {
        let reach = 1.9 * charge.mass.cbrt();
        for k in 0..lattice(self.make).nodes.len() {
            let far = self.node(k).distance(charge.at);
            let soot = (1.0 - far / reach).clamp(0.0, 1.0);
            self.singe(k, soot.sqrt() * 0.75);
        }
    }

    /// Sends the splinters of a charge at the car. Gives where they hit steel, and which way
    /// they went. What misses is left in `ways`.
    pub fn pierce(&mut self, charge: &Charge, ways: &mut Vec<Vec3>, dice: &mut Dice) -> Vec<Vec3> {
        let skin = skin(self.make);
        let lattice = lattice(self.make);
        let figures = self.make.figures();
        let panels: Vec<_> = shell(self.make)
            .iter()
            .filter(|piece| !piece.rolls())
            .collect();
        let back = self.turn.inverse();
        let from = back * (charge.at - self.at);
        let high = skin.low + skin.count.as_vec3() * CELL;
        let hubs: Vec<_> = (0..4).map(|k| (k, self.hub(k).0, self.hub(k).1)).collect();
        let mut struck = Vec::new();
        let mut broken: HashSet<usize> = HashSet::new();
        let mut holes: Vec<Hole> = Vec::new();
        // Which triangles a splinter meets, the nearest first.
        let meet = |way: &Vec3| {
            let along = back * *way;
            let mut hits: Vec<(f32, usize, usize, [f32; 2])> = Vec::new();
            if let Some((enters, leaves)) = spans(from, along, skin.low, high) {
                let mut last = None;
                let mut far = enters;
                while far < leaves {
                    let cell = ((from + along * far - skin.low) / CELL).floor().as_ivec3();
                    let cell = cell.clamp(IVec3::ZERO, skin.count - 1);
                    far += CELL * 0.35;
                    if last == Some(cell) {
                        continue;
                    }
                    last = Some(cell);
                    let at = slot(cell, skin.count);
                    let own = skin.starts[at] as usize..skin.starts[at + 1] as usize;
                    for &(panel, t) in &skin.within[own] {
                        let (panel, t) = (usize::from(panel), t as usize);
                        let piece = panels[panel];
                        let corners = piece.indices.as_chunks::<3>().0[t];
                        let corners = corners.map(|k| piece.points[k as usize]);
                        if let Some((far, share)) = meets(from, along, corners)
                            && !hits.iter().any(|hit| (hit.1, hit.2) == (panel, t))
                        {
                            hits.push((far, panel, t, share));
                        }
                    }
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            hits
        };
        let mut hits = shared(ways, meet).into_iter();
        ways.retain(|&way| {
            let along = back * way;
            let tire = hubs.iter().find_map(|&(k, hub, turn)| {
                if self.wheels[k].lost {
                    return None;
                }
                let off = turn.inverse() * (hub - charge.at);
                let own = turn.inverse() * way;
                // Where it crosses the middle of the wheel, seen from the side or from its tread.
                let far = off.dot(own);
                let miss = own * far - off;
                let hits = far > 0.0
                    && miss.y.hypot(miss.z) < figures.tire
                    && miss.x.abs() < figures.tread;
                hits.then_some((far, k))
            });
            let size = 0.0045 + 0.0085 * dice.unit().powi(2);
            // How many sheets it gets through.
            let mut left = 1.0 + 2.2 * dice.unit();
            let mut hit = false;
            for (far, panel, t, share) in hits.next().unwrap_or_default() {
                if let Some((near, wheel)) = tire
                    && near < far
                {
                    self.health.burst(wheel);
                    return false;
                }
                let piece = panels[panel];
                let corner = piece.indices.as_chunks::<3>().0[t][0] as usize;
                let node = usize::from(lattice.bonds[panel][corner].nodes[0]);
                // It may be gone from there by now.
                let astray = back * (self.node(node) - self.at) - lattice.nodes[node].at;
                if astray.length() > 0.3 {
                    continue;
                }
                if piece.glass() {
                    if let Some(pane) = lattice.panes.iter().position(|pane| pane.panel == panel) {
                        broken.insert(pane);
                        if lattice.panes[pane].laminated && dice.unit() < 0.3 {
                            broken.insert(lattice.panes.len() + node);
                        }
                    }
                    continue;
                }
                let steel = matches!(piece.finish, Finish::Paint | Finish::Mechanical);
                let shows = steel || matches!(piece.finish, Finish::Trim | Finish::Plastic);
                if piece.finish == Finish::Radiator {
                    self.pierced += 0.02;
                }
                if shows {
                    holes.push(Hole {
                        panel: panel as u16,
                        triangle: t as u32,
                        share,
                        size: size * (0.8 + 0.5 * dice.unit()),
                    });
                }
                if !hit {
                    hit = true;
                    struck.push(self.at + self.turn * (from + along * far));
                }
                left -= if steel { 1.0 } else { 0.4 };
                if left <= 0.0 || lattice.nodes[node].class == Class::Motor {
                    return false;
                }
            }
            if let Some((_, wheel)) = tire {
                self.health.burst(wheel);
                return false;
            }
            !hit
        });
        for k in broken {
            if k >= lattice.panes.len() {
                self.crack(k - lattice.panes.len());
            } else if !lattice.panes[k].laminated {
                self.crumble(k);
            }
        }
        self.drill(holes);
        struck
    }

    /// Throws the whole car, as no grenade would: `lift` in m/s, and `spin` in rad/s.
    pub fn hurl(&mut self, lift: Vec3, spin: Vec3) {
        let middle = self.at + self.turn * lattice(self.make).middle;
        for k in 0..self.soft.count() {
            if self.soft.light(k) > 0.0 {
                let by = lift + spin.cross(self.soft.at(k) - middle);
                self.soft.set(k, self.soft.velocity(k) + by);
            }
        }
        self.wake();
    }

    /// Blows off whatever hangs on hinges, away from `from`, and some of the wheels.
    pub fn strip(&mut self, from: Vec3, wheels: &[usize], dice: &mut Dice) {
        let lattice = lattice(self.make);
        for (gate, held) in lattice.gates.iter().zip(&mut self.health.gates) {
            if *held == Held::Torn {
                continue;
            }
            let beams = [&gate.latch, &gate.hinges, &gate.strap, &gate.seal];
            for &beam in beams.into_iter().flatten() {
                self.soft.cut(beam as usize);
            }
            *held = Held::Torn;
            let count = gate.nodes.len() as f32;
            let middle = gate
                .nodes
                .iter()
                .map(|&k| self.soft.at(k as usize))
                .sum::<Vec3>()
                / count;
            let out = (middle - from).normalize_or(Vec3::Y) + Vec3::Y * 0.45;
            let fast = out * (6.0 + 5.0 * dice.unit());
            let spin = vec3(dice.spread(5.0), dice.spread(5.0), dice.spread(5.0));
            for &k in &gate.nodes {
                let k = k as usize;
                if self.soft.light(k) > 0.0 {
                    let by = fast + spin.cross(self.soft.at(k) - middle);
                    self.soft.set(k, self.soft.velocity(k) + by);
                }
            }
        }
        for &wheel in wheels.iter().filter(|&&k| !self.wheels[k].lost) {
            let corner = &lattice.corners[wheel];
            for &arm in &corner.arms {
                self.soft.cut(arm as usize);
            }
            let out = self.turn * Vec3::X * lattice.make.figures().hubs[wheel].x.signum();
            for k in [corner.upper, corner.lower] {
                let k = k as usize;
                let by = out * (3.0 + 3.0 * dice.unit()) + Vec3::Y * 2.0;
                self.soft.set(k, self.soft.velocity(k) + by);
            }
        }
        for k in 0..lattice.panes.len() {
            if !lattice.panes[k].laminated && !self.wear.gone[k] {
                self.crumble(k);
            }
        }
    }

    /// Burns for `dt` seconds. `share` is how far the fire got.
    pub fn burn(&mut self, share: f32) {
        self.runs = false;
        self.health.seized = true;
        for (k, node) in lattice(self.make).nodes.iter().enumerate() {
            // Not everywhere at once, nor as black.
            let luck = ((k * 7919) % 97) as f32 / 97.0;
            let low = if node.like.y < 0.45 { 0.7 } else { 0.86 };
            let to = ((share * 1.5 - luck * 0.5) * low).clamp(0.0, low + 0.12 * luck);
            self.singe(k, to);
        }
    }
}
