//! Dice: five of them in a tray. Shake the phone to roll them.

use bevy::math::{Quat, Vec2, Vec3};

use super::{
    Field, Game, Hud, Reach, Sight, Verdict,
    tray::{self, Ear, Hold},
};
use crate::{
    camera::Orbit,
    feel::EARTH,
    scene::{Body, Dice, GRASS, PALE, RED, RUBBER, Recipe, Shape, Trim},
};

const COUNT: usize = 5;
/// Half the size of a die.
const HALF: f32 = 0.64;
/// How far the sides stand out, and how high a die may jump.
const TALL: f32 = 1.3;
const ROOF: f32 = 4.2;
/// How many times as fast as they should they fall, so that they move like small ones.
const QUICK: f32 = 3.2;
/// How many times more than that a shake moves them. A hand moves a phone by a few centimeters.
const RATTLE: f32 = 4.0;
/// A shake this hard, in m/s², throws up dice that lie on the floor, so often a second.
const HARD: f32 = 9.0;
const OFTEN: f32 = 7.0;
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
    toss: bool,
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
fn face(side: u8) -> (u8, Vec3) {
    let way = SIDES[usize::from(side % 3)];
    if side < 3 {
        (side + 1, way)
    } else {
        (9 - side, -way)
    }
}

/// Where the pips of a side are, as shares of a die's half size.
fn pips(count: u8) -> Vec<Vec2> {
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
        let mut die = Body::new(Shape::Cuboid(Vec3::splat(HALF)), at.extend(HALF + 1.5));
        let mut any = || luck.spread(3.0);
        die.turn = Quat::from_rotation_x(any()) * Quat::from_rotation_y(any());
        die.color = PALE;
        die.bounce = Some(0.35);
        die.grip = 0.8;
        die.velocity = (-around * 4.0).extend(-2.0);
        recipe.bodies.push(die);
        for side in 0..6u8 {
            let (count, way) = face(side);
            let turn = Quat::from_rotation_arc(Vec3::Z, way);
            for spot in pips(count) {
                let size = if count == 1 { 0.21 } else { 0.14 };
                let mut pip = Trim::new(
                    first + k,
                    turn * spot.extend(1.0) * HALF,
                    Vec3::new(size, size, 0.03) * HALF * 1.2,
                    if count == 1 { RED } else { RUBBER },
                );
                pip.turn = turn;
                pip.round = true;
                recipe.trims.push(pip);
            }
        }
    }
    let game = Roller {
        height,
        dice: (first..first + COUNT).collect(),
        luck,
        hold: Hold::default(),
        ear: Ear::default(),
        tilts: false,
        toss: false,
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
        let pull = (pull + rattle) * QUICK * gravity / EARTH;
        self.hold.look(pull, dt);
        self.hold.tilt(field, pull);
        if std::mem::take(&mut self.toss) {
            for &k in &self.dice {
                let mut any = |most: f32| self.luck.spread(most);
                let to = Vec3::new(any(11.0), any(11.0), 13.0 + any(3.0));
                let spin = Vec3::new(any(16.0), any(16.0), any(16.0));
                field.world.push(k, to);
                field.world.spin(k, spin);
            }
            field.thump(0.6);
        }
        let (low, high) = inside(self.height);
        for &k in &self.dice {
            let (at, turn) = field.world.pose(k);
            let speed = field.world.velocity(k);
            if at.z > ROOF && speed.z > 0.0 {
                field.world.push(k, speed.with_z(-speed.z * 0.3));
            }
            if hard && at.z < HALF * 1.8 && self.luck.unit() < OFTEN * dt {
                let mut any = |most: f32| self.luck.spread(most);
                let up = Vec3::new(any(5.0), any(5.0), 9.0 + any(3.0));
                let spin = Vec3::new(any(15.0), any(15.0), any(15.0));
                field.world.push(k, up);
                field.world.spin(k, spin);
            }
            // Over the side, or through it.
            let flat = at.truncate();
            let back = flat.clamp(low + Vec2::splat(HALF), high - Vec2::splat(HALF));
            if flat.distance(back) > HALF || at.z < -0.5 {
                field
                    .world
                    .place(k, back.extend(at.z.clamp(HALF, ROOF)), turn);
                field.world.push(k, ((back - flat) * 3.0).extend(0.0));
            }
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
        self.toss = true;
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
            None if self.rolls < 2 && self.tilts => Some("Shake the phone, or tap.".into()),
            None if self.rolls < 2 => Some("Tap to roll.".into()),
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
