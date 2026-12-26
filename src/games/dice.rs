//! Dice: five of them in a tray. Shake the phone to roll them.

use bevy::math::{Quat, Vec2, Vec3};

use super::{
    Field, Game, Hud, Reach, Sight, Verdict,
    tray::{self, Ear, Hold},
};
use crate::{
    camera::Orbit,
    feel::EARTH,
    scene::{Body, Dice, GRASS, PALE, Recipe, Shape},
};

const COUNT: usize = 5;
/// Half the size of a die.
const HALF: f32 = 0.64;
/// How far the sides stand out.
const TALL: f32 = 1.3;
/// How far toward the eye the hardest flick throws them, as a share of the way.
const ROOF: f32 = 0.55;
/// How high a tap throws them, as a share of that, and the least that a flick does.
const TAPPED: f32 = 0.6;
const LEAST: f32 = 0.35;
/// A finger this fast, in points a second, throws them all the way up, and so does a shake this
/// hard, in m/s².
const SWIFT: f32 = 2200.0;
const FIERCE: f32 = 38.0;
/// A finger that went less far than this, in points, tapped.
const TAP: f32 = 14.0;
/// How far back to look for how fast a finger is, in seconds.
const LATELY: f32 = 0.08;
/// How fast a flick sends them the way the finger went, in m/s.
const ALONG: f32 = 6.0;
/// How many times as fast as they should they fall, so that they move like small ones.
const QUICK: f32 = 3.2;
/// How many times more than that a shake moves them. A hand moves a phone by a few centimeters.
const RATTLE: f32 = 4.0;
/// A shake this hard, in m/s², throws up dice that lie on the floor, so often a second.
const HARD: f32 = 9.0;
const OFTEN: f32 = 25.0;
/// The phone gets used to a new way of being held in so many seconds.
const DRIFT: f32 = 1.2;
/// A roll begins once the dice move this fast, and ends once they stay slower than that for a
/// while.
const ROLL: f32 = 3.0;
const STILL: f32 = 0.12;
const WAIT: f32 = 0.3;
/// The sides with 1, 2 and 3 pips. Opposite sides add up to seven.
const SIDES: [Vec3; 3] = [Vec3::Z, Vec3::X, Vec3::Y];

struct Roller {
    height: f32,
    dice: Vec<usize>,
    luck: Dice,
    hold: Hold,
    ear: Ear,
    tilts: bool,
    /// How high to throw them in the next step, and which way.
    toss: Option<(f32, Vec2)>,
    /// Seconds since the scene began, and where the finger was when.
    clock: f32,
    path: Vec<(f32, Vec2)>,
    /// How well each die flies: the share it gets of the height of a throw.
    lifts: [f32; COUNT],
    /// How long they have been still, unless they did not roll since they were last read.
    rolling: Option<f32>,
    rolls: u32,
    faces: Vec<u8>,
}

/// The low and the high corner of their tray. They are tall, so those at the sides would reach
/// over the edge of the screen in one as wide as others.
fn inside(height: f32) -> (Vec2, Vec2) {
    let (low, high) = tray::inside(height);
    let room = Vec2::new(0.4, 0.2);
    (low + room, high - room)
}

/// How many pips a side has, and which way it faces.
pub fn face(side: u8) -> (u8, Vec3) {
    let way = SIDES[usize::from(side % 3)];
    if side < 3 {
        (side + 1, way)
    } else {
        (9 - side, -way)
    }
}

/// Where the pips of a side are, as shares of a die's half size.
pub fn pips(count: u8) -> Vec<Vec2> {
    const OFF: f32 = 0.5;
    let pair = |x: f32, y: f32| [Vec2::new(x, y) * OFF, Vec2::new(-x, -y) * OFF];
    let mut spots = Vec::new();
    if count % 2 == 1 {
        spots.push(Vec2::ZERO);
    }
    if count > 1 {
        spots.extend(pair(1.0, 1.0));
    }
    if count > 3 {
        spots.extend(pair(1.0, -1.0));
    }
    if count > 5 {
        spots.extend(pair(1.0, 0.0));
    }
    spots
}

pub fn build(height: f32) -> (Recipe, Box<dyn Game>) {
    let mut recipe = Recipe::default();
    let (low, high) = inside(height);
    let mut floor = Body::wall(
        Shape::Cuboid(((high - low) / 2.0 + Vec2::splat(0.5)).extend(0.5)),
        ((low + high) / 2.0).extend(-0.5),
    );
    floor.color = GRASS;
    recipe.bodies.push(floor);
    recipe.bodies.extend(tray::sides(low, high, TALL));
    let mut luck = Dice(0x005D_1CE5);
    let first = recipe.bodies.len();
    for k in 0..COUNT {
        let around = Vec2::from_angle(k as f32 / COUNT as f32 * std::f32::consts::TAU + 0.5);
        let at = (low + high) / 2.0 + around * 2.5;
        let mut die = Body::new(Shape::Die(HALF), at.extend(HALF + 1.5));
        let mut any = || luck.spread(3.0);
        die.turn = Quat::from_rotation_x(any()) * Quat::from_rotation_y(any());
        die.color = PALE;
        die.bounce = Some(0.35);
        die.grip = 0.8;
        die.velocity = (-around * 4.0).extend(-2.0);
        recipe.bodies.push(die);
    }
    let game = Roller {
        height,
        dice: (first..first + COUNT).collect(),
        luck,
        hold: Hold::default(),
        ear: Ear::default(),
        tilts: false,
        toss: None,
        clock: 0.0,
        path: Vec::new(),
        lifts: [1.0; COUNT],
        rolling: Some(0.0),
        rolls: 0,
        faces: Vec::new(),
    };
    (recipe, Box::new(game))
}

/// The number on top of a die turned by `turn`, and how squarely it faces up.
fn top(turn: Quat) -> (u8, f32) {
    let up = turn.inverse() * Vec3::Z;
    (0..6)
        .map(face)
        .map(|(count, way)| (count, way.dot(up)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a die has sides")
}

/// What a roll is worth telling about.
fn name(faces: &[u8]) -> Option<&'static str> {
    let mut counts = [0; 7];
    for &face in faces {
        counts[usize::from(face)] += 1;
    }
    let mut sizes = counts;
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    let straight = counts[1..6].iter().all(|&k| k == 1) || counts[2..7].iter().all(|&k| k == 1);
    match (sizes[0], sizes[1]) {
        (5, _) => Some("Five of a kind!"),
        (4, _) => Some("Four of a kind!"),
        (3, 2) => Some("Full house!"),
        _ if straight => Some("Straight!"),
        (3, _) => Some("Three of a kind"),
        (2, 2) => Some("Two pairs"),
        (2, _) => Some("A pair"),
        _ => None,
    }
}

impl Roller {
    /// How high the hardest flick throws a die.
    fn roof(&self) -> f32 {
        ROOF * self.hold.sight(tray::screen(self.height)).at.length()
    }

    /// Where the middle of a die may be that is `high` up. The higher it flies, the less the eye
    /// sees around it, and it should stay before the tray.
    fn bounds(&self, high: f32) -> (Vec2, Vec2) {
        let (low, top) = inside(self.height);
        let share = 1.0 - high * ROOF / self.roof();
        let room = Vec2::splat(HALF);
        let middle = (low + top) / 2.0 * share;
        // In a very low window there is no room at all.
        let half = ((top - low) / 2.0 * share - room).max(Vec2::ZERO);
        (middle - half, middle + half)
    }

    /// Throws one so that it gets up to `share` of the roof, about.
    fn throw(&mut self, field: &mut Field, which: usize, share: f32, along: Vec2, pull: f32) {
        let lift = 0.65 + 0.35 * self.luck.unit();
        self.lifts[which] = lift;
        let up = (2.0 * pull * self.roof() * share * lift).sqrt();
        // It gets there while the eye still sees it.
        let at = field.world.pose(self.dice[which]).0.truncate();
        let (low, high) = self.bounds(up * up / (2.0 * pull));
        let inward = (at.clamp(low, high) - at) * pull / up;
        let mut any = |most: f32| self.luck.spread(most);
        let to = (along + inward + Vec2::new(any(2.0), any(2.0))).extend(up);
        let spin = along.perp().extend(0.0) * -2.0 + Vec3::new(any(16.0), any(16.0), any(16.0));
        field.world.push(self.dice[which], to);
        field.world.spin(self.dice[which], spin);
    }

    /// Keeps a die below the roof and on the screen.
    fn mind(&self, field: &mut Field, k: usize, pull: f32) {
        let ((at, turn), speed) = (field.world.pose(k), field.world.velocity(k));
        let mut to = speed;
        // No faster than gets it there, so it slows down on the way like anything thrown.
        let most = (2.0 * pull * (self.roof() - at.z).max(0.0)).sqrt();
        to.z = to.z.min(most);
        let flat = at.truncate();
        if at.z > TALL + HALF {
            let (low, high) = self.bounds(at.z);
            for way in 0..2 {
                let out = flat[way] - flat[way].clamp(low[way], high[way]);
                if out * to[way] > 0.0 {
                    to[way] *= -0.4;
                }
                to[way] -= out * 0.8;
            }
        }
        if to != speed {
            field.world.push(k, to);
        }
        // Over the side, or through it.
        let (low, high) = self.bounds(0.0);
        let back = flat.clamp(low, high);
        if flat.distance(back) > HALF || at.z < -0.5 {
            let high = at.z.clamp(HALF, self.roof());
            field.world.place(k, back.extend(high), turn);
            field.world.push(k, ((back - flat) * 3.0).extend(0.0));
        }
    }

    /// Reads the dice once they lie still.
    fn read(&mut self, field: &mut Field, dt: f32) {
        let fastest = self
            .dice
            .iter()
            .map(|&k| field.speed(k))
            .fold(0.0, f32::max);
        if fastest > ROLL {
            self.rolling = Some(0.0);
            return;
        }
        let Some(still) = self.rolling else { return };
        let still = if fastest < STILL { still + dt } else { 0.0 };
        self.rolling = Some(still);
        if still < WAIT {
            return;
        }
        // One that leans on another or on the side has no number, and one on top of either
        // would hide it.
        let (low, high) = inside(self.height);
        let middle = (low + high) / 2.0;
        let mut leans = false;
        for &k in &self.dice {
            let (at, turn) = field.world.pose(k);
            if top(turn).1 < 0.96 || at.z > HALF * 1.4 {
                leans = true;
                let away = (middle - at.truncate()).clamp_length_max(4.0)
                    + Vec2::new(self.luck.spread(3.0), self.luck.spread(3.0));
                let spin = Vec3::new(self.luck.spread(9.0), self.luck.spread(9.0), 0.0);
                field.world.push(k, away.extend(7.0));
                field.world.spin(k, spin);
            }
        }
        if leans {
            self.rolling = Some(0.0);
            return;
        }
        let faces = self.dice.iter().map(|&k| top(field.world.pose(k).1).0);
        self.faces = faces.collect();
        self.rolls += 1;
        self.rolling = None;
        field.thump(0.5);
    }
}

impl Game for Roller {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        self.tilts = field.feel.pull.is_some();
        let pull = field.feel.pull.unwrap_or(Vec3::NEG_Z * EARTH);
        let pull = self.hold.level(pull, Some(DRIFT), dt);
        let shake = pull - Vec3::NEG_Z * EARTH;
        let hard = shake.length() > HARD;
        let rattle = if hard { shake * RATTLE } else { Vec3::ZERO };
        // Whatever presses them to the floor would only cut their flight short.
        let rattle = rattle.with_z(rattle.z.max(0.0));
        let quick = QUICK * gravity / EARTH;
        // What a throw works against. Without gravity they still need some speed.
        let weight = (pull.length() * quick).max(8.0);
        let pull = (pull + rattle) * quick;
        self.hold.look(pull, dt);
        self.hold.tilt(field, pull);
        self.clock += dt;
        if let Some((share, along)) = self.toss.take() {
            for which in 0..COUNT {
                self.throw(field, which, share, along, weight);
            }
            field.thump(0.6);
        }
        let share = (shake.length() / FIERCE).clamp(LEAST, 1.0);
        for which in 0..COUNT {
            let k = self.dice[which];
            let (at, rise) = (field.world.pose(k).0, field.world.velocity(k).z);
            if hard && at.z < HALF * 1.8 && rise < 3.0 {
                if self.luck.unit() < OFTEN * dt {
                    self.throw(field, which, share, Vec2::ZERO, weight);
                }
            } else if hard && at.z < 4.0 && rise > 3.0 {
                // The shake got harder since it left the floor.
                let up = (2.0 * weight * self.roof() * share * self.lifts[which]).sqrt();
                let speed = field.world.velocity(k);
                if up > rise {
                    field.world.push(k, speed.with_z(up));
                }
            }
            self.mind(field, k, weight);
        }
        let knock = self.ear.listen(field, &self.dice, pull, dt);
        if knock > 2.5 {
            field.thump(knock / 24.0);
        }
        self.read(field, dt);
    }

    fn reach(&self) -> Reach {
        Reach::Anywhere
    }

    fn press(&mut self) {
        self.path = vec![(self.clock, Vec2::ZERO)];
    }

    fn aim(&mut self, by: Vec2, _yaw: f32) {
        self.path.push((self.clock, by));
    }

    fn release(&mut self, _field: &mut Field) {
        let path = std::mem::take(&mut self.path);
        let Some(&(_, end)) = path.last() else { return };
        self.toss = Some(if path.iter().all(|(_, by)| by.length() < TAP) {
            (TAPPED, Vec2::ZERO)
        } else {
            // Where the finger was a moment ago tells how fast it left.
            let since = self.clock - LATELY;
            let from = path.iter().rev().find(|(when, _)| *when <= since);
            let &(when, start) = from.unwrap_or(&path[0]);
            let speed = (end - start) / (self.clock - when).max(1.0 / 60.0);
            let share = (speed.length() / SWIFT).clamp(LEAST, 1.0);
            let along = Vec2::new(speed.x, -speed.y).normalize_or_zero() * ALONG * share;
            (share, along)
        });
    }

    fn cancel(&mut self) {
        self.path.clear();
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn sight(&self) -> Option<Sight> {
        Some(self.hold.sight(tray::screen(self.height)))
    }

    fn sun(&self) -> Option<Vec3> {
        Some(tray::SUN)
    }

    fn hud(&self) -> Hud {
        let total: u32 = self.faces.iter().map(|&face| u32::from(face)).sum();
        let hint = match self.rolling {
            Some(_) => None,
            None if self.rolls < 2 && self.tilts => Some("Shake the phone, or flick up.".into()),
            None if self.rolls < 2 => Some("Flick to throw, tap to roll.".into()),
            None => name(&self.faces).map(Into::into),
        };
        Hud {
            facts: vec![
                (
                    "Total",
                    match self.rolling {
                        None => total.to_string(),
                        Some(_) => "–".into(),
                    },
                ),
                ("Rolls", self.rolls.to_string()),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        None
    }
}
