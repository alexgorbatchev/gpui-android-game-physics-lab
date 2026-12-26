//! The tracks of RC race: where the lane goes, what it is made of, and the quickest way around.

use std::{f32::consts::PI, sync::OnceLock};

use bevy::math::{Quat, Vec2, Vec3};

use crate::scene::{Dice, land::Land};

/// Half the width of the lane, in meters.
pub const HALF: f32 = 4.4;
/// About how far apart the stations along it are.
const STEP: f32 = 0.5;
/// How many strips the lane has from side to side.
const STRIPS: usize = 12;
/// How far off the middle of the lane the middle of a truck may drive.
pub const ROOM: f32 = HALF - 1.5;
/// How thick the pipe along both edges is, by its radius.
const PIPE: f32 = 0.26;
/// How far the yard lies below the lane.
const YARD: f32 = -0.05;
/// How high the earth behind the pipe is, and how far out it ends.
const HEAP: f32 = 0.27;
const SKIRT: f32 = 2.4;
/// How far the fence is from the outermost lane.
const MARGIN: f32 = 10.0;
/// How hard a truck can turn and slow down on dirt, in m/s², and its top speed.
const TURNING: f32 = 7.5;
const SLOWING: f32 = 6.0;
const TOP: f32 = 13.6;

/// What is on a straight. Each is laid along the way a truck comes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bump {
    None,
    Roll,
    /// A jump with a flat top to land on.
    Table,
    /// Two jumps with a gap to clear.
    Double,
    Whoops,
    /// Rollers to jump from one to the next.
    Rhythm,
}

impl Bump {
    /// How long it is, in meters.
    fn length(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Roll => 9.0,
            Self::Table => 16.5,
            Self::Double => 17.5,
            Self::Whoops => 18.4,
            Self::Rhythm => 22.5,
        }
    }

    /// How high it is `at` meters from where it begins.
    fn height(self, at: f32) -> f32 {
        if !(0.0..self.length()).contains(&at) {
            return 0.0;
        }
        // It gets steeper toward the lip, which throws a truck up.
        let lip = |t: f32| t.clamp(0.0, 1.0).powf(1.5);
        let ease = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let waves = |pitch: f32| 0.5 - 0.5 * (at / pitch * 2.0 * PI).cos();
        match self {
            Self::None => 0.0,
            Self::Roll => 0.7 * waves(9.0),
            Self::Table => 1.25 * lip(at / 5.0) * ease((16.5 - at) / 6.5),
            Self::Double => {
                let first = 1.15 * lip(at / 5.0) * (1.0 - 0.6 * ease((at - 5.0) / 3.4));
                let second = 1.05 * ease((at - 8.2) / 3.4) * ease((17.5 - at) / 6.0);
                if at < 5.0 {
                    first
                } else {
                    first.max(second) * ease((17.5 - at) / 6.0)
                }
            }
            Self::Whoops => 0.4 * waves(4.6),
            Self::Rhythm => 0.8 * waves(7.5),
        }
    }
}

/// A corner: where the straights to either side of it would meet, how wide it is, and what is
/// on the straight after it, how far along.
type Corner = (f32, f32, f32, Bump, f32);

pub struct Plan {
    pub name: &'static str,
    pub laps: u32,
    /// How fast each rival drives, as a share of the best it could.
    pub pace: [f32; 3],
    corners: &'static [Corner],
}

/// The race starts on the first straight.
pub const PLANS: [Plan; 4] = [
    Plan {
        name: "Club day",
        laps: 3,
        pace: [0.54, 0.51, 0.48],
        corners: &[
            (-36.0, -15.0, 10.0, Bump::None, 0.0),
            (36.0, -15.0, 14.0, Bump::None, 0.0),
            (36.0, 15.0, 14.0, Bump::Table, 0.45),
            (-36.0, 15.0, 10.0, Bump::None, 0.0),
        ],
    },
    Plan {
        name: "Hairpins",
        laps: 3,
        pace: [0.58, 0.55, 0.52],
        corners: &[
            (-34.0, -24.0, 10.0, Bump::None, 0.0),
            (30.0, -24.0, 6.5, Bump::None, 0.0),
            (30.0, -11.0, 6.5, Bump::Rhythm, 0.45),
            (-16.0, -11.0, 6.5, Bump::None, 0.0),
            (-16.0, 2.0, 6.5, Bump::Whoops, 0.45),
            (36.0, 2.0, 6.5, Bump::None, 0.0),
            (36.0, 15.0, 6.5, Bump::Table, 0.5),
            (-34.0, 15.0, 10.0, Bump::None, 0.0),
        ],
    },
    Plan {
        name: "Doubles",
        laps: 3,
        pace: [0.62, 0.59, 0.55],
        corners: &[
            (-40.0, -30.0, 10.0, Bump::None, 0.0),
            (34.0, -30.0, 13.0, Bump::None, 0.0),
            (34.0, -4.0, 11.0, Bump::Double, 0.42),
            (-8.0, -4.0, 6.5, Bump::None, 0.0),
            (-8.0, 9.0, 6.5, Bump::None, 0.0),
            (14.0, 9.0, 9.0, Bump::None, 0.0),
            (22.0, 22.0, 9.0, Bump::None, 0.0),
            (46.0, 22.0, 6.5, Bump::None, 0.0),
            (46.0, 35.0, 6.5, Bump::Rhythm, 0.45),
            (-20.0, 35.0, 9.0, Bump::None, 0.0),
            (-26.0, 16.0, 9.0, Bump::None, 0.0),
            (-40.0, 10.0, 9.0, Bump::Whoops, 0.5),
        ],
    },
    Plan {
        name: "Grand final",
        laps: 3,
        pace: [0.65, 0.62, 0.59],
        corners: &[
            (-44.0, -30.0, 9.0, Bump::None, 0.0),
            (10.0, -30.0, 10.0, Bump::None, 0.0),
            (20.0, -16.0, 10.0, Bump::None, 0.0),
            (44.0, -16.0, 9.0, Bump::Whoops, 0.5),
            (44.0, 30.0, 13.0, Bump::Double, 0.42),
            (-10.0, 30.0, 6.5, Bump::None, 0.0),
            (-10.0, 17.0, 6.5, Bump::Rhythm, 0.5),
            (26.0, 17.0, 6.5, Bump::None, 0.0),
            (26.0, 4.0, 6.5, Bump::Roll, 0.5),
            (-18.0, 4.0, 9.0, Bump::None, 0.0),
            (-28.0, 20.0, 8.0, Bump::None, 0.0),
            (-44.0, 20.0, 8.0, Bump::Table, 0.5),
        ],
    },
];

/// One place along the lane.
#[derive(Clone, Copy, Debug)]
pub struct Station {
    /// The middle of the lane, on the ground.
    pub at: Vec2,
    /// Which way it goes there.
    pub along: Vec2,
    /// How sharply it turns to the left, as a share of a circle's radius.
    bend: f32,
    /// How high the middle is.
    rise: f32,
    /// How high the bank is at the edge, on the left if above 0 and else on the right.
    bank: f32,
    /// How far to the left of the middle the quickest way is, and how fast it goes there.
    pub line: f32,
    pub speed: f32,
}

impl Station {
    /// Which way is left.
    pub fn left(&self) -> Vec2 {
        left(self.along)
    }

    /// How high the surface is, `side` meters to the left of the middle.
    fn height(&self, side: f32) -> f32 {
        let outward = side / HALF * self.bank.signum();
        self.rise + self.bank.abs() * ((outward + 0.25) / 1.25).max(0.0).powi(2)
    }

    /// A place on the surface.
    fn spot(&self, side: f32) -> Vec3 {
        let at = self.at + self.left() * side;
        Vec3::new(at.x, self.height(side), at.y)
    }
}

/// Seen from above, with the second axis along z, left is the other way around.
fn left(along: Vec2) -> Vec2 {
    Vec2::new(along.y, -along.x)
}

pub struct Track {
    /// In the order they are driven, from the start line.
    pub stations: Vec<Station>,
    /// How far apart they are, in meters.
    pub step: f32,
    pub lane: Land,
    pub pipes: Land,
    pub yard: Land,
    /// The boards around it, the stand and all else that never moves.
    pub props: Land,
    /// The corners of the fence.
    pub low: Vec2,
    pub high: Vec2,
    /// Where cones stand.
    pub cones: Vec<Vec3>,
}

/// Every track is laid out once.
pub fn track(level: usize) -> &'static Track {
    static ALL: [OnceLock<Track>; PLANS.len()] = [const { OnceLock::new() }; PLANS.len()];
    let level = level % PLANS.len();
    ALL[level].get_or_init(|| Track::new(&PLANS[level]))
}

pub fn cone() -> &'static Land {
    static CONE: OnceLock<Land> = OnceLock::new();
    CONE.get_or_init(|| {
        let mut land = Land::default();
        let mut ring = |from: (f32, f32), to: (f32, f32), color| {
            let y = |y: f32| Vec3::Y * (y - 0.35);
            land.rod(y(from.1), y(to.1), [from.0, to.0], 10, color);
        };
        ring((0.3, 0.0), (0.3, 0.05), 0x2a_2d_33);
        ring((0.21, 0.05), (0.15, 0.28), 0xff_6a_1a);
        ring((0.15, 0.28), (0.1, 0.45), 0xf4_f4_f0);
        ring((0.1, 0.45), (0.045, 0.7), 0xff_6a_1a);
        land
    })
}

/// The straights of a plan with round corners between them, as a closed line, and where each
/// straight begins and ends.
fn outline(corners: &[Corner]) -> (Vec<Vec2>, Vec<[Vec2; 2]>) {
    let count = corners.len();
    let place = |k: usize| Vec2::new(corners[k % count].0, corners[k % count].1);
    let (mut line, mut ends) = (Vec::new(), Vec::new());
    for (k, &(_, _, radius, ..)) in corners.iter().enumerate() {
        let at = place(k);
        let back = (place(k + count - 1) - at).normalize();
        let on = (place(k + 1) - at).normalize();
        let half = back.angle_to(on).abs() / 2.0;
        let (enter, leave) = (
            at + back * (radius / half.tan()),
            at + on * (radius / half.tan()),
        );
        let middle = at + (back + on).normalize() * (radius / half.sin());
        let (from, to) = (enter - middle, leave - middle);
        let sweep = from.angle_to(to);
        line.extend(
            (0..=16).map(|k| middle + Vec2::from_angle(sweep * k as f32 / 16.0).rotate(from)),
        );
        ends.push([enter, leave]);
    }
    let straights = (0..count).map(|k| [ends[k][1], ends[(k + 1) % count][0]]);
    let straights = straights.collect();
    (line, straights)
}

/// Points the same distance apart along a closed line, and that distance.
fn even(line: &[Vec2]) -> (Vec<Vec2>, f32) {
    let next = |k: usize| line[(k + 1) % line.len()];
    let length: f32 = (0..line.len()).map(|k| line[k].distance(next(k))).sum();
    let count = (length / STEP).round();
    let step = length / count;
    let (mut out, mut k, mut gone) = (Vec::new(), 0, 0.0);
    for n in 0..count as usize {
        let goal = n as f32 * step;
        while k + 1 < line.len() && gone + line[k].distance(next(k)) < goal {
            gone += line[k].distance(next(k));
            k += 1;
        }
        let part = line[k].distance(next(k)).max(1e-4);
        out.push(line[k].lerp(next(k), ((goal - gone) / part).min(1.0)));
    }
    (out, step)
}

/// Rounds off what jerks along a closed row, `times` times.
fn soften<T: Copy>(all: &mut Vec<T>, times: u32, mix: impl Fn(T, T, T) -> T) {
    let count = all.len();
    for _ in 0..times {
        *all = (0..count)
            .map(|k| mix(all[(k + count - 1) % count], all[k], all[(k + 1) % count]))
            .collect();
    }
}

/// How sharply a line turns to the left at `b`.
fn bend(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    let sides = a.distance(b) * b.distance(c) * a.distance(c);
    -2.0 * (b - a).perp_dot(c - b) / sides.max(1e-4)
}

impl Track {
    fn new(plan: &Plan) -> Self {
        let (line, straights) = outline(plan.corners);
        let (mut line, _) = even(&line);
        soften(&mut line, 24, |a, b, c| (a + b * 2.0 + c) / 4.0);
        let (mut line, step) = even(&line);
        let nearest = |line: &[Vec2], to: Vec2| {
            let far = |k: &usize| line[*k].distance(to);
            (0..line.len())
                .min_by(|a, b| far(a).total_cmp(&far(b)))
                .unwrap_or_default()
        };
        // The grid needs room behind the line.
        let [from, to] = straights[0];
        let start = from + (to - from).normalize() * (from.distance(to) * 0.4).max(16.0);
        let start = nearest(&line, start);
        line.rotate_left(start);
        let count = line.len();
        let far = |k: usize, by: isize| line[(k as isize + by).rem_euclid(count as isize) as usize];
        let mut bends: Vec<f32> = (0..count)
            .map(|k| bend(far(k, -4), line[k], far(k, 4)))
            .collect();
        soften(&mut bends, 6, |a, b, c| (a + b * 2.0 + c) / 4.0);
        // Only sharp corners are banked, and the banks rise slowly.
        let mut banks: Vec<f32> = bends
            .iter()
            .map(|bend| -bend.signum() * ((bend.abs() - 0.06) * 16.0).clamp(0.0, 1.0))
            .collect();
        soften(&mut banks, 40, |a, b, c| (a + b * 2.0 + c) / 4.0);
        let mut rises = vec![0.0; count];
        for (corner, [from, to]) in plan.corners.iter().zip(&straights) {
            let (bump, share) = (corner.3, corner.4);
            let middle = nearest(&line, from.lerp(*to, share)) as f32 * step;
            for (k, rise) in rises.iter_mut().enumerate() {
                let around = count as f32 * step;
                let off = (k as f32 * step - middle + around * 1.5) % around - around / 2.0;
                *rise = bump.height(off + bump.length() / 2.0).max(*rise);
            }
        }
        let stations = (0..count)
            .map(|k| Station {
                at: line[k],
                along: (far(k, 1) - far(k, -1)).normalize(),
                bend: bends[k],
                rise: rises[k],
                bank: banks[k],
                line: 0.0,
                speed: TOP,
            })
            .collect();
        let edge = Vec2::splat(HALF + MARGIN);
        let low = line.iter().copied().reduce(Vec2::min).unwrap_or_default() - edge;
        let high = line.iter().copied().reduce(Vec2::max).unwrap_or_default() + edge;
        let mut track = Self {
            stations,
            step,
            lane: Land::default(),
            pipes: Land::default(),
            yard: Land::default(),
            props: Land::default(),
            low,
            high,
            cones: Vec::new(),
        };
        track.hurry();
        track.pave();
        track.edge();
        track.level();
        track.dress();
        track
    }

    pub fn length(&self) -> f32 {
        self.stations.len() as f32 * self.step
    }

    /// The station `by` after this one.
    pub fn on(&self, station: usize, by: isize) -> usize {
        (station as isize + by).rem_euclid(self.stations.len() as isize) as usize
    }

    /// The station nearest to `at` of those up to `reach` before and after `around`.
    pub fn nearest(&self, at: Vec3, around: usize, reach: usize) -> usize {
        let at = Vec2::new(at.x, at.z);
        let reach = reach.min(self.stations.len() / 2) as isize;
        (-reach..=reach)
            .map(|by| self.on(around, by))
            .min_by(|a, b| {
                let far = |k: usize| self.stations[k].at.distance_squared(at);
                far(*a).total_cmp(&far(*b))
            })
            .unwrap_or(around)
    }

    /// How far to the left of the middle of the lane `at` is.
    pub fn side(&self, at: Vec3, station: usize) -> f32 {
        let Station { at: middle, .. } = self.stations[station];
        (Vec2::new(at.x, at.z) - middle).dot(self.stations[station].left())
    }

    /// Where a truck stands `side` meters to the left of the middle, and how it is turned.
    pub fn stand(&self, station: usize, side: f32) -> (Vec3, Quat) {
        let at = |by| self.stations[self.on(station, by)].spot(side);
        // From the front axle to the rear one.
        let (front, back) = (at(3), at(-3));
        let ahead = front - back;
        let yaw = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
        let climb = (ahead.y / ahead.with_y(0.0).length()).atan();
        let place = (front + back) / 2.0;
        (
            place.with_y(place.y.max(at(0).y)),
            yaw * Quat::from_rotation_x(-climb),
        )
    }

    /// Finds the quickest way around: the one that bends least, and how fast it can be driven.
    fn hurry(&mut self) {
        // Every fourth station decides. The ones between follow.
        let every = 4;
        let count = self.stations.len() / every;
        let posts: Vec<Station> = (0..count).map(|k| self.stations[k * every]).collect();
        let mut sides = vec![0.0_f32; count];
        let at = |sides: &[f32], k: usize| {
            let k = k % count;
            posts[k].at + posts[k].left() * sides[k]
        };
        for _ in 0..1500 {
            for k in 0..count {
                let far = |by: usize| at(&sides, k + count + by);
                let (near, wide) = (
                    far(1) + at(&sides, k + count - 1),
                    far(2) + at(&sides, k + count - 2),
                );
                let best = (near * 4.0 - wide) / 6.0;
                // A shorter way counts a little as well.
                let best = best.lerp(near / 2.0, 0.03);
                sides[k] = (best - posts[k].at).dot(posts[k].left()).clamp(-ROOM, ROOM);
            }
        }
        let all = self.stations.len();
        for (k, station) in self.stations.iter_mut().enumerate() {
            let (post, share) = (k / every, (k % every) as f32 / every as f32);
            let (a, b) = (sides[post.min(count - 1)], sides[(post + 1) % count]);
            station.line = a + (b - a) * share;
        }
        let way: Vec<Vec2> = self
            .stations
            .iter()
            .map(|station| station.at + station.left() * station.line)
            .collect();
        for k in 0..all {
            let sharp = bend(way[(k + all - 6) % all], way[k], way[(k + 6) % all]).abs();
            self.stations[k].speed = (TURNING / sharp.max(1e-3)).sqrt().min(TOP);
        }
        // Slow down in time. Twice around, for the line is closed.
        for k in (0..all * 2).rev() {
            let next = self.stations[(k + 1) % all].speed;
            let most = (next * next + 2.0 * SLOWING * self.step).sqrt();
            let station = &mut self.stations[k % all];
            station.speed = station.speed.min(most);
        }
    }

    /// The lane itself, dark where the trucks drive and loose at the edges.
    /// How much of the usual width the heaped earth has to the right and the left of each
    /// station. Inside of a sharp turn there is less room for it.
    fn room(&self) -> Vec<[f32; 2]> {
        let count = self.stations.len();
        let tight = |k: usize, side: f32| {
            let bend = self.stations[k % count].bend * side;
            ((0.8 / bend.max(1e-3) - HALF) / SKIRT).clamp(0.2, 1.0)
        };
        let least = |k: usize, side: f32| {
            let near = (0..=24_usize).map(|by| {
                let off = by.abs_diff(12);
                tight(k + count + by - 12, side) + 0.09 * off as f32
            });
            near.fold(1.0, f32::min)
        };
        (0..count)
            .map(|k| [least(k, -1.0), least(k, 1.0)])
            .collect()
    }

    fn pave(&mut self) {
        let mut dice = Dice(0x7AC_E12);
        let count = self.stations.len();
        let room = self.room();
        let land = &mut self.lane;
        // Earth is heaped up behind the pipe and comes down to the yard. Without it a truck
        // with two wheels over the pipe would run along it as on a rail.
        let row = STRIPS + 7;
        let across = |k: usize, strip: usize| {
            let edge = match strip.min(row - 1 - strip) {
                0 => (SKIRT, None),
                1 => (0.9, Some(HEAP)),
                2 => (0.12, Some(HEAP)),
                _ => {
                    let share = (strip - 3) as f32 / STRIPS as f32;
                    return (HALF * (share * 2.0 - 1.0), Some(0.0));
                }
            };
            let side = if strip < row / 2 { -1.0 } else { 1.0 };
            (
                side * (HALF + edge.0 * room[k][(side > 0.0) as usize]),
                edge.1,
            )
        };
        for (k, station) in self.stations.iter().enumerate() {
            for strip in 0..row {
                let (side, heap) = across(k, strip);
                let spot = station.spot(side);
                let groove = (1.0 - ((side - station.line).abs() / 1.9).powi(2)).max(0.0);
                let loose = (side.abs() / HALF).powi(6);
                let color = blend(0xa8_77_4c, 0x6e_49_2e, groove * 0.85);
                let color = blend(color, 0xbd_90_62, loose.min(1.0) * 0.8);
                // What rises is lit by its color too, so that a jump shows from afar.
                let color = blend(color, 0xd6_a8_74, (station.rise * 0.45).clamp(0.0, 0.5));
                let spot = spot.with_y(heap.map_or(YARD, |heap| spot.y + heap));
                land.point(spot, Vec3::ZERO, shade(color, 1.0 + dice.spread(0.05)));
            }
        }
        for k in 0..count {
            for strip in 0..row - 1 {
                let [a, b] = [k, (k + 1) % count].map(|k| (k * row + strip) as u32);
                // Strips are numbered from right to left.
                land.triangles.push([a, b, b + 1]);
                land.triangles.push([a, b + 1, a + 1]);
            }
        }
        smooth(land);
    }

    /// A pipe along both edges, striped in corners.
    fn edge(&mut self) {
        const SIDES: usize = 7;
        let every = 2;
        let count = self.stations.len() / every;
        for side in [-1.0, 1.0] {
            let first = self.pipes.points.len();
            for k in 0..count {
                let station = self.stations[k * every];
                let middle = station.spot(side * HALF) + Vec3::Y * PIPE * 0.35;
                let turns = station.bend.abs() > 0.05;
                let band = k / 2 % 2 == 0;
                let color = match (turns, band) {
                    (true, true) => 0xd8_33_26,
                    (true, false) => 0xf1_ee_e6,
                    (false, true) => 0x26_2c_38,
                    (false, false) => 0x33_3c_4c,
                };
                // Each stretch has points of its own at both ends, so its color ends sharply.
                let next = self.stations[(k + 1) % count * every];
                let ahead = next.spot(side * HALF) + Vec3::Y * PIPE * 0.35;
                for (at, out) in [(middle, station.left()), (ahead, next.left())] {
                    let out = Vec3::new(out.x, 0.0, out.y);
                    for n in 0..SIDES {
                        let (y, x) = (n as f32 / SIDES as f32 * 2.0 * PI).sin_cos();
                        let normal = out * x + Vec3::Y * y;
                        self.pipes.point(at + normal * PIPE, normal, color);
                    }
                }
            }
            for k in 0..count {
                let ring = first + k * 2 * SIDES;
                for n in 0..SIDES {
                    let [a, b] = [n, (n + 1) % SIDES].map(|n| (ring + n) as u32);
                    let far = SIDES as u32;
                    self.pipes.triangles.push([a, b, b + far]);
                    self.pipes.triangles.push([a, b + far, a + far]);
                }
            }
        }
    }

    /// The ground between the lanes, up to the fence.
    fn level(&mut self) {
        let mut dice = Dice(0x0DD_BA11);
        let size = self.high - self.low;
        let (across, down) = (
            (size.x / 3.0).round() as usize,
            (size.y / 3.0).round() as usize,
        );
        let land = &mut self.yard;
        for j in 0..=down {
            for i in 0..=across {
                let share = Vec2::new(i as f32 / across as f32, j as f32 / down as f32);
                let at = self.low + size * share;
                // Grass comes through in patches.
                let patch = (at.x * 0.19).sin() * (at.y * 0.23 + 1.3).cos() + dice.spread(0.35);
                let color = blend(0x8a_6c_48, 0x6c_7f_3d, (patch * 1.1).clamp(0.0, 1.0));
                let color = shade(color, 1.0 + dice.spread(0.05));
                land.point(Vec3::new(at.x, YARD, at.y), Vec3::Y, color);
            }
        }
        let row = across as u32 + 1;
        for j in 0..down as u32 {
            for i in 0..across as u32 {
                let a = j * row + i;
                land.triangles.push([a, a + row, a + row + 1]);
                land.triangles.push([a, a + row + 1, a + 1]);
            }
        }
        // A meadow all around.
        let (low, high) = (self.low, self.high);
        let far = 70.0;
        for (from, to) in [
            (low - far, Vec2::new(high.x + far, low.y)),
            (Vec2::new(low.x - far, high.y), high + far),
            (Vec2::new(low.x - far, low.y), Vec2::new(low.x, high.y)),
            (Vec2::new(high.x, low.y), Vec2::new(high.x + far, high.y)),
        ] {
            let at = |x: f32, z: f32| Vec3::new(x, YARD, z);
            let corners = [
                at(from.x, from.y),
                at(from.x, to.y),
                at(to.x, to.y),
                at(to.x, from.y),
            ];
            land.face(&corners, 0x5e_78_36);
        }
    }

    /// All that stands around the lane.
    fn dress(&mut self) {
        let mut dice = Dice(0x51_DE_CA);
        self.fence();
        self.gantry();
        self.stand_up();
        let count = self.stations.len();
        // Straw outside of the corners, cones inside, and a flag where each begins.
        let sharp = |k: usize| self.stations[k % count].bend.abs() > 0.07;
        let (mut cones, mut flags) = (Vec::new(), Vec::new());
        let mut bales = Vec::new();
        let (mut since, mut inside) = (0, 0.0);
        for k in 0..count {
            let station = self.stations[k];
            if !sharp(k) {
                (since, inside) = (0, 1.3);
                continue;
            }
            let outside = -station.bend.signum();
            if since == 0 {
                flags.push(station.spot(outside * (HALF + SKIRT)).with_y(YARD));
            }
            if since % 3 == 2 && since > 6 {
                bales.push((station, outside * (HALF + SKIRT)));
            }
            // The inside of a sharp turn is short.
            inside += (1.0 - (HALF + 0.7) * station.bend.abs()) * self.step;
            if inside > 2.6 {
                inside = 0.0;
                cones.push(station.spot(-outside * (HALF + 0.7)) + Vec3::Y * (HEAP + 0.36));
            }
            since += 1;
        }
        self.cones = cones;
        for (station, side) in bales {
            let along = Vec3::new(station.along.x, 0.0, station.along.y);
            let out = Vec3::Y.cross(along);
            let at = station.spot(side).with_y(0.3);
            let color = shade(0xd9_b2_5a, 1.0 + dice.spread(0.1));
            let axes = [out * 0.42, Vec3::Y * 0.4, along * 0.68];
            self.props.block(at, axes, color);
            for end in [-0.35, 0.35] {
                let band = [out * 0.43, Vec3::Y * 0.41, along * 0.03];
                self.props.block(at + along * end, band, 0x8c_5a_2c);
            }
        }
        let colors = [0xe8_3a_2c, 0x1f_6b_ff, 0xff_b7_1f, 0x2f_bf_4a];
        for (k, foot) in flags.into_iter().enumerate() {
            self.props
                .rod(foot, foot + Vec3::Y * 3.3, [0.045, 0.03], 6, 0xe6_e8_ec);
            // A feather that leans in the wind.
            let (color, top) = (colors[k % 4], foot + Vec3::Y * 3.25);
            let sail = [
                top,
                top + Vec3::new(0.55, -0.35, 0.12),
                top + Vec3::new(0.75, -1.1, 0.2),
                top + Vec3::new(0.62, -2.2, 0.15),
                top + Vec3::new(0.0, -2.45, 0.0),
            ];
            self.props.face(&sail, color);
            let back: Vec<Vec3> = sail.into_iter().rev().collect();
            self.props.face(&back, color);
        }
        self.plant(&mut dice);
    }

    /// Boards all around, which also keep trucks in.
    fn fence(&mut self) {
        let colors = [
            0xe9_e6_dc, 0x2b_5f_c4, 0xe9_e6_dc, 0xd6_3a_2e, 0xe9_e6_dc, 0xf0_b0_2c,
        ];
        let (low, high) = (self.low, self.high);
        let rounds = [
            low,
            Vec2::new(high.x, low.y),
            high,
            Vec2::new(low.x, high.y),
        ];
        for side in 0..4 {
            let (from, to) = (rounds[side], rounds[(side + 1) % 4]);
            let boards = (from.distance(to) / 4.0).round() as usize;
            let along = (to - from) / boards as f32;
            let x = Vec3::new(along.x, 0.0, along.y) / 2.0;
            let out = x.normalize().cross(Vec3::Y);
            for k in 0..boards {
                let middle = from + along * (k as f32 + 0.5);
                let at = Vec3::new(middle.x, 0.5, middle.y);
                let axes = [x * 0.985, Vec3::Y * 0.55, out * 0.06];
                self.props
                    .block(at, axes, colors[(k + side) % colors.len()]);
                let post = at + x;
                self.props.rod(
                    post - Vec3::Y * 0.6,
                    post + Vec3::Y * 0.65,
                    [0.09; 2],
                    6,
                    0x55_5e_6e,
                );
            }
        }
    }

    /// The frame over the start line, and the line itself. The lamps on it are the game's.
    fn gantry(&mut self) {
        let station = self.stations[0];
        let along = Vec3::new(station.along.x, 0.0, station.along.y);
        let across = Vec3::Y.cross(along);
        let middle = station.spot(0.0);
        for side in [-1.0, 1.0] {
            let foot = middle + across * side * POST;
            for off in [-0.3, 0.3] {
                let leg = foot + along * off;
                self.props.rod(
                    leg - Vec3::Y * 0.1,
                    leg + Vec3::Y * 5.0,
                    [0.07; 2],
                    6,
                    0xb8_c0_cc,
                );
            }
            for rung in 0..5 {
                let y = Vec3::Y * (0.5 + rung as f32);
                let (a, b) = (
                    foot - along * 0.3 + y,
                    foot + along * 0.3 + y + Vec3::Y * 0.5,
                );
                self.props.rod(a, b, [0.04; 2], 5, 0x8a_94_a4);
            }
            let block = [across * 0.55, Vec3::Y * 0.3, along * 0.6];
            self.props.block(foot + Vec3::Y * 0.2, block, 0x39_42_52);
        }
        let beam = middle + Vec3::Y * GANTRY;
        let face = [across * POST, Vec3::Y * 0.62, along * 0.16];
        self.props.block(beam, face, 0x1a_20_2c);
        // Checkers along both faces of the beam, and on the ground.
        for k in 0..24 {
            let side = (k as f32 + 0.5) / 24.0 * 2.0 - 1.0;
            for row in 0..2 {
                let light = (k + row) % 2 == 0;
                let color = if light { 0xf5_f5_f0 } else { 0x14_17_1e };
                let y = Vec3::Y * (0.86 - 0.24 * row as f32 - 0.12);
                let at = beam + y + across * side * POST;
                let half = [across * POST / 24.0, Vec3::Y * 0.12, along * 0.17];
                self.props.block(at, half, color);
                let ground = middle
                    + across * side * (HALF - PIPE)
                    + along * (row as f32 - 0.5) * 0.36
                    + Vec3::Y * 0.012;
                let (x, z) = (across * (HALF - PIPE) / 24.0, along * 0.18);
                self.props.face(
                    &[
                        ground - x - z,
                        ground - x + z,
                        ground + x + z,
                        ground + x - z,
                    ],
                    color,
                );
            }
        }
    }

    /// Where the drivers stand with their transmitters, each in the color of a truck.
    fn stand_up(&mut self) {
        let start = self.stations[self.on(0, (9.0 / self.step) as isize)];
        // On the outer side of the first straight.
        let along = Vec3::new(start.along.x, 0.0, start.along.y);
        let across = Vec3::Y.cross(along);
        let at = start.spot(HALF + 6.0).with_y(0.0);
        let land = &mut self.props;
        let deck = 1.9;
        land.block(
            at + Vec3::Y * deck,
            [across * 1.7, Vec3::Y * 0.09, along * 5.0],
            0x9c_6f_44,
        );
        for (x, z) in [
            (-1.5, -4.7),
            (-1.5, 0.0),
            (-1.5, 4.7),
            (1.5, -4.7),
            (1.5, 0.0),
            (1.5, 4.7),
        ] {
            let foot = at + across * x + along * z;
            let tall = if x > 0.0 { 5.0 } else { deck + 1.0 };
            land.rod(foot, foot + Vec3::Y * tall, [0.08; 2], 6, 0x6b_4a_2c);
        }
        for y in [0.5, 1.0] {
            let rail = at - across * 1.5 + Vec3::Y * (deck + y);
            land.rod(
                rail - along * 4.7,
                rail + along * 4.7,
                [0.05; 2],
                6,
                0xe9_e6_dc,
            );
        }
        // Half a roof, so that the drivers show from the lane.
        let slope = (across + Vec3::Y * 0.28).normalize();
        land.block(
            at + across * 1.1 + Vec3::Y * 5.0,
            [slope * 1.0, along.cross(slope) * 0.06, along * 5.3],
            0xd6_3a_2e,
        );
        let shirts = [0xff_65_06, 0x1f_6b_ff, 0x2f_bf_4a, 0xb0_40_f0];
        for (k, shirt) in shirts.into_iter().enumerate() {
            let foot = at - across * 0.75 + along * (k as f32 - 1.5) * 2.3 + Vec3::Y * deck;
            let up = Vec3::Y;
            for leg in [-0.13, 0.13] {
                let foot = foot + along * leg;
                land.rod(
                    foot + up * 0.09,
                    foot + up * 0.9,
                    [0.1, 0.12],
                    6,
                    0x2c_36_4a,
                );
            }
            land.rod(foot + up * 0.85, foot + up * 1.5, [0.23, 0.27], 8, shirt);
            land.rod(foot + up * 1.5, foot + up * 1.62, [0.08; 2], 6, 0xd9_a0_78);
            land.rod(
                foot + up * 1.6,
                foot + up * 1.9,
                [0.14, 0.12],
                8,
                0xd9_a0_78,
            );
            land.rod(
                foot + up * 1.82,
                foot + up * 1.97,
                [0.15, 0.1],
                8,
                0x23_29_33,
            );
            let radio = foot - across * 0.45 + up * 1.15;
            for arm in [-1.0, 1.0] {
                let shoulder = foot + along * 0.27 * arm + up * 1.42;
                land.rod(shoulder, radio + along * 0.12 * arm, [0.07, 0.05], 6, shirt);
            }
            land.block(radio, [across * 0.06, up * 0.08, along * 0.17], 0x20_24_2c);
            land.rod(
                radio,
                radio + up * 0.45 - across * 0.12,
                [0.012; 2],
                4,
                0xc4_cc_d6,
            );
        }
    }

    /// Trees behind the fence.
    fn plant(&mut self, dice: &mut Dice) {
        let (low, high) = (self.low - 3.0, self.high + 3.0);
        let size = high - low;
        let around = (size.x + size.y) * 2.0;
        let mut gone = 3.0;
        while gone < around {
            let at = match gone {
                k if k < size.x => Vec2::new(low.x + k, low.y),
                k if k < size.x + size.y => Vec2::new(high.x, low.y + k - size.x),
                k if k < size.x * 2.0 + size.y => Vec2::new(high.x - (k - size.x - size.y), high.y),
                k => Vec2::new(low.x, high.y - (k - size.x * 2.0 - size.y)),
            };
            let out = (at - (low + high) / 2.0).normalize() * dice.unit() * 7.0;
            let foot = Vec3::new(at.x + out.x, -0.1, at.y + out.y);
            let tall = 3.2 + dice.unit() * 2.4;
            let green = shade(0x3f_7a_3a, 1.0 + dice.spread(0.2));
            self.props.rod(
                foot,
                foot + Vec3::Y * tall * 0.4,
                [0.2, 0.14],
                5,
                0x5e_44_2c,
            );
            for (from, to, wide) in [(0.25, 0.7, 0.36), (0.5, 1.0, 0.27)] {
                let (a, b) = (foot + Vec3::Y * tall * from, foot + Vec3::Y * tall * to);
                self.props.rod(a, b, [tall * wide, 0.0], 7, green);
            }
            gone += 5.0 + dice.unit() * 6.0;
        }
    }
}

/// How high the beam over the start line is.
pub const GANTRY: f32 = 4.9;
/// How far from the middle its posts stand: far enough for a truck that rides on the pipe.
const POST: f32 = HALF + 2.2;

/// Normals that take after all triangles around a point.
fn smooth(land: &mut Land) {
    for corners in &land.triangles {
        let [a, b, c] = corners.map(|k| land.points[k as usize]);
        let normal = (b - a).cross(c - a);
        for k in corners {
            land.normals[*k as usize] += normal;
        }
    }
    for normal in &mut land.normals {
        *normal = normal.normalize_or(Vec3::Y);
    }
}

fn blend(from: u32, to: u32, share: f32) -> u32 {
    each(|shift| {
        let part = |color: u32| (color >> shift & 0xff) as f32;
        part(from) + (part(to) - part(from)) * share
    })
}

fn shade(color: u32, by: f32) -> u32 {
    each(|shift| (color >> shift & 0xff) as f32 * by)
}

fn each(part: impl Fn(u32) -> f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |all, shift| {
        all | (part(shift).round().clamp(0.0, 255.0) as u32) << shift
    })
}
