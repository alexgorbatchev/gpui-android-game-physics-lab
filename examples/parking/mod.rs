//! A driver for the truck of Truck parking, who holds the wheel with one finger and the
//! pedals with another.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Quat, Vec2, Vec3};
use gpui_android_game_physics_lab::{
    games::parking::{Gear, Places, RIM, Spot, TURNS},
    scene::semi::{TAIL, TANDEM, WHEELBASE},
    sim::Sim,
};

/// How far the front wheels turn, in radians.
const LOCK: f32 = 0.8;
/// How fast a hand turns the wheel, in radians a second.
const HAND: f32 = 9.0;
/// How far ahead on its path the driver looks, in meters.
const LOOK: f32 = 6.0;

/// What to do next.
pub enum Leg {
    /// Ahead through these points, up to a speed.
    Ahead(Vec<Vec2>, f32),
    /// Back into a bay: where the back of the trailer goes, its heading there, and how much
    /// of the way in is straight.
    Back(Vec2, f32, f32),
    Park,
}

pub struct Pilot {
    legs: Vec<Leg>,
    /// The way back, once it was chosen.
    path: Option<Vec<Vec2>>,
    /// How far the wheel is turned to the left.
    angle: f32,
    gear: Option<Gear>,
    /// Frames since the hand left the pedals for the gears.
    reach: u32,
}

fn way(heading: f32) -> Vec2 {
    Vec2::new(heading.sin(), heading.cos())
}

fn heading(turn: Quat) -> f32 {
    let nose = turn * Vec3::Z;
    nose.x.atan2(nose.z)
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The point `LOOK` further along a path than the one nearest to `at`, and what is left of the
/// path from there.
fn along(path: &[Vec2], at: Vec2) -> (Vec2, f32) {
    let mut near = (f32::MAX, 0.0);
    let mut gone = 0.0;
    for pair in path.windows(2) {
        let (step, long) = (pair[1] - pair[0], pair[0].distance(pair[1]));
        let share = ((at - pair[0]).dot(step) / (long * long)).clamp(0.0, 1.0);
        let off = at.distance(pair[0] + step * share);
        if off < near.0 {
            near = (off, gone + share * long);
        }
        gone += long;
    }
    let left = gone - near.1;
    let mut want = near.1 + LOOK;
    for pair in path.windows(2) {
        let long = pair[0].distance(pair[1]);
        if want <= long {
            return (pair[0].lerp(pair[1], want / long), left);
        }
        want -= long;
    }
    let [.., before, last] = path else {
        return (at, 0.0);
    };
    (last + (last - before).normalize() * want, left)
}

/// A bow from one place and direction to another.
fn bow(from: Vec2, out: Vec2, to: Vec2, into: Vec2) -> Vec<Vec2> {
    let at = |k: u8| {
        let t = f32::from(k) / 24.0;
        let (t2, t3) = (t * t, t * t * t);
        from * (2.0 * t3 - 3.0 * t2 + 1.0)
            + out * (t3 - 2.0 * t2 + t)
            + to * (3.0 * t2 - 2.0 * t3)
            + into * (t3 - t2)
    };
    (0..=24).map(at).collect()
}

/// The two parts of the truck as seen from above: each where it is coupled, and its heading.
fn truck(sim: &Sim) -> Option<([(Vec2, f32); 2], f32)> {
    let look = sim.game.as_ref()?.semi()?;
    let parts = [look.tractor, look.trailer].map(|body| {
        let (at, turn) = sim.pose(body);
        (Vec2::new(at.x, at.z), heading(turn))
    });
    let speed = sim.velocity(look.tractor);
    let speed = Vec2::new(speed.x, speed.z).dot(way(parts[0].1));
    Some((parts, speed))
}

impl Pilot {
    pub fn new(legs: Vec<Leg>) -> Self {
        Self {
            legs,
            path: None,
            angle: 0.0,
            gear: None,
            reach: 0,
        }
    }

    /// How many legs are left.
    pub fn left(&self) -> usize {
        self.legs.len()
    }

    /// Where the fingers are `dt` seconds after the last time, on a scene of this size.
    pub fn fingers(&mut self, sim: &Sim, area: Vec2, dt: f32) -> Vec<Vec2> {
        let Some(([cab, van], speed)) = truck(sim) else {
            return Vec::new();
        };
        let mut done = false;
        let (lock, push, brake, gear) = match self.legs.first() {
            None => return Vec::new(),
            Some(Leg::Park) => (0.0, 0.0, 0.0, Gear::Park),
            Some(Leg::Ahead(path, most)) => {
                let at = cab.0 - way(cab.1) * 0.25;
                let (to, left) = along(path, at);
                let off = wrap((to - at).x.atan2((to - at).y) - cab.1);
                let lock = (WHEELBASE * 2.0 * off.sin() / at.distance(to).max(3.0)).atan();
                let slow = if lock.abs() > 0.3 { 0.6 } else { 1.0 };
                let pace = (0.9 * (left - 0.1).max(0.0)).sqrt().min(most * slow);
                done = left < 0.15 && speed.abs() < 0.03;
                let (push, brake) = match () {
                    () if left < 0.15 => (0.0, 0.5),
                    () if speed > pace + 0.25 => (0.0, 0.25),
                    () => (pace / 4.6, 0.0),
                };
                (lock, push, brake, Gear::Ahead)
            }
            Some(&Leg::Back(bay, facing, straight)) => {
                let axis = way(facing);
                let end = bay + axis * (TANDEM - TAIL);
                let at = van.0 + way(van.1) * TANDEM;
                let path = self.path.get_or_insert_with(|| {
                    let line = end + axis * straight;
                    let far = at.distance(line) * 1.35;
                    let mut path = if (at - end).dot(axis) < straight + 2.0 {
                        vec![at]
                    } else {
                        bow(at, -way(van.1) * far, line, -axis * far)
                    };
                    path.push(end);
                    path
                });
                let (to, _) = along(path, at);
                let left = (at - end).dot(axis) - 0.1;
                let off = wrap((to - at).x.atan2((to - at).y) - van.1 - PI);
                // First the fold that brings the trailer round, then the wheels for the fold.
                let bend = 2.0 * TANDEM * off.sin() / at.distance(to).max(3.0);
                let want = bend.clamp(-0.92, 0.92).asin();
                let fold = wrap(cab.1 - van.1);
                let hold = -WHEELBASE / TANDEM * fold.sin();
                let lock = (hold - WHEELBASE * 0.32 * (want - fold)).atan();
                let most = if left < 1.2 { 0.45 } else { 1.7 };
                let pace = (0.5 * (left - 0.05).max(0.0)).sqrt().min(most);
                done = left < 0.06 && speed.abs() < 0.03;
                let (push, brake) = match () {
                    () if left < 0.06 => (0.0, 0.5),
                    () if -speed > pace + 0.2 => (0.0, 0.2),
                    () => (pace / 1.8, 0.0),
                };
                (lock, push, brake, Gear::Back)
            }
        };
        if done {
            self.legs.remove(0);
            self.path = None;
        }
        let want = (lock / LOCK).clamp(-1.0, 1.0) * TURNS;
        self.angle += (want - self.angle).clamp(-HAND * dt, HAND * dt);
        self.hold(&Places::new(area), push, brake, gear)
    }

    fn hold(&mut self, places: &Places, push: f32, brake: f32, gear: Gear) -> Vec<Vec2> {
        let mut all = vec![places.wheel + Vec2::from_angle(-self.angle) * RIM * 0.9];
        let foot = |spot: Spot, share: f32| {
            let high = share.clamp(0.13, 1.0) * (spot.size.y - 14.0);
            Vec2::new(spot.middle().x, spot.at.y + spot.size.y - high)
        };
        if self.gear != Some(gear) {
            self.reach += 1;
            if (9..16).contains(&self.reach) {
                let k = match gear {
                    Gear::Back => 0,
                    Gear::Neutral => 1,
                    Gear::Ahead => 2,
                    Gear::Park => 3,
                };
                all.push(places.gears[k].middle());
            } else if self.reach > 24 {
                self.reach = 0;
                self.gear = Some(gear);
            }
        } else if brake > 0.0 {
            all.push(foot(places.brake, brake));
        } else if push > 0.0 {
            all.push(foot(places.throttle, push));
        }
        all
    }
}

/// Past the free door and back into it, on the level with the loading dock.
pub fn docking() -> Vec<Leg> {
    let path = [(-10.0, 23.0), (6.0, 23.0), (16.0, 29.0), (20.0, 35.0)];
    vec![
        Leg::Ahead(path.map(Vec2::from).to_vec(), 3.0),
        Leg::Back(Vec2::new(-4.2, 0.14), 0.0, 9.0),
        Leg::Park,
    ]
}

/// The same at the truck stop, between two sleeping trucks.
pub fn resting() -> Vec<Leg> {
    let path = [(-15.0, 31.0), (6.0, 31.0), (20.0, 37.0), (24.0, 43.0)];
    vec![
        Leg::Ahead(path.map(Vec2::from).to_vec(), 3.0),
        Leg::Back(Vec2::new(0.0, 1.5), 0.0, 15.0),
        Leg::Park,
    ]
}

/// Along the curb and back to it.
pub fn curb() -> Vec<Leg> {
    let path = [(-10.0, 7.6), (20.0, 7.6), (35.0, 7.6)];
    vec![
        Leg::Ahead(path.map(Vec2::from).to_vec(), 3.0),
        Leg::Back(Vec2::new(-13.0, 2.2), FRAC_PI_2, 4.0),
        Leg::Park,
    ]
}

/// Too fast into the wall across the yard.
pub fn crash() -> Vec<Leg> {
    vec![Leg::Ahead(
        vec![Vec2::new(5.0, 34.0), Vec2::new(9.0, -40.0)],
        4.6,
    )]
}
