//! The parts of the machines: how large each one is, what the engine gets of it and how it
//! looks. What the working ones do is in `run`.

use std::{f32::consts::FRAC_PI_2, sync::Arc};

use bevy::math::{Quat, Vec2, Vec3};

use super::run::{Device, Does, Phase};
use crate::{
    form::{Form, Model, Paint},
    scene::{Body, Joint, Recipe, Shape, Trim, UNSEEN},
};

/// How far apart the holes in the board are, in meters. Parts snap to them.
pub const STEP: f32 = 0.5;
/// Half the width of the board and its height, in steps.
pub const WIDE: i8 = 8;
pub const HIGH: i8 = 18;
/// How far the front plane is before the back one.
pub const LANE: f32 = 1.6;
/// Half as deep as a part is.
pub const DEEP: f32 = 0.5;
/// How much what should not hop about bounces.
const TAME: Option<f32> = Some(0.05);
/// Half as thick as a plank.
const THIN: f32 = 0.07;

const INK: u32 = 0x23_29_33;
const CREAM: u32 = 0xf4_ec_dc;
const RED: u32 = 0xe5_48_3a;
const STEEL: u32 = 0xb4_c0_cc;
const BRASS: u32 = 0xe0_a8_3a;
const FLAME: u32 = 0xff_b0_3a;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Ramp,
    Chute,
    Dominoes,
    Seesaw,
    Trampoline,
    Spring,
    Belt,
    Fan,
    Buckets,
    Burner,
    Magnet,
    Passage,
    Bowling,
    Tennis,
    Iron,
    Balloon,
    /// A shelf, by its length in steps.
    Ledge(u8),
    /// By its height in steps.
    Wall(u8),
    Basket,
    Button,
    Lamp,
    Bell,
    Cat,
    Rocket,
    Pins,
    /// An iron ball on a rope, by the length of the rope in steps.
    Hang(u8),
}

/// A part in its place. Places count in steps from the middle of the foot of the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub kind: Kind,
    pub x: i8,
    pub y: i8,
    pub front: bool,
    /// Which of its ways it faces.
    pub turn: u8,
}

impl Spot {
    pub const fn new(kind: Kind, x: i8, y: i8, turn: u8) -> Self {
        Self {
            kind,
            x,
            y,
            front: false,
            turn,
        }
    }

    /// The same in the front plane.
    pub const fn front(self) -> Self {
        Self {
            front: true,
            ..self
        }
    }

    pub fn depth(&self) -> f32 {
        if self.front { LANE } else { 0.0 }
    }

    pub fn at(&self) -> Vec3 {
        Vec3::new(
            f32::from(self.x) * STEP,
            f32::from(self.y) * STEP,
            self.depth(),
        )
    }
}

/// A box that a part takes up on the board, from its spot.
#[derive(Clone, Copy, Debug)]
pub struct Foot {
    pub at: Vec2,
    pub half: Vec2,
    pub angle: f32,
}

impl Foot {
    const fn new(x: f32, y: f32, wide: f32, high: f32) -> Self {
        Self {
            at: Vec2::new(x, y),
            half: Vec2::new(wide, high),
            angle: 0.0,
        }
    }

    pub fn corners(&self) -> [Vec2; 4] {
        let turn = Vec2::from_angle(self.angle);
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| self.at + turn.rotate(self.half * Vec2::new(x, y)))
    }

    /// Whether two boxes overlap, the second one moved by `by`.
    pub fn meets(&self, other: &Self, by: Vec2) -> bool {
        let (a, b) = (self.corners(), other.corners().map(|at| at + by));
        let apart = |angle: f32| {
            let along = Vec2::from_angle(angle);
            [along, along.perp()].into_iter().any(|axis| {
                let span = |all: &[Vec2; 4]| {
                    all.iter()
                        .map(|at| at.dot(axis))
                        .fold((f32::MAX, f32::MIN), |(low, high), k| {
                            (low.min(k), high.max(k))
                        })
                };
                let ((a, b), (c, d)) = (span(&a), span(&b));
                b <= c || d <= a
            })
        };
        !apart(self.angle) && !apart(other.angle)
    }

    /// How far `at` is from it.
    pub fn distance(&self, at: Vec2) -> f32 {
        let at = Vec2::from_angle(-self.angle).rotate(at - self.at).abs();
        (at - self.half).max(Vec2::ZERO).length()
    }
}

/// The balls, by radius, density, how they bounce and what the air takes of their speed.
fn ball(kind: Kind) -> Option<(f32, f32, f32, f32)> {
    match kind {
        Kind::Bowling => Some((0.3, 7.0, 0.05, 0.08)),
        Kind::Tennis => Some((0.22, 1.0, 0.6, 0.12)),
        Kind::Iron => Some((0.25, 5.0, 0.1, 0.08)),
        Kind::Balloon => Some((0.38, 0.06, 0.3, 1.2)),
        _ => None,
    }
}

const GENTLE: f32 = 0.25;
const ROUND: f32 = 1.5;
/// How far a seesaw tips to either side, in radians.
const TIP: f32 = 0.3;
/// How far a trampoline leans, in radians.
const LEAN: f32 = 0.38;
/// How far a bucket goes, in meters, and half its size.
const LIFT: f32 = 1.5;
pub const BUCKET: Vec3 = Vec3::new(0.56, 0.35, 0.42);
const SPRING: f32 = std::f32::consts::FRAC_PI_3;

/// Which way a part that comes in two goes.
fn way(turn: u8) -> f32 {
    if turn.is_multiple_of(2) { 1.0 } else { -1.0 }
}

/// Half the length and fall of a ramp.
fn slope(turn: u8) -> Vec2 {
    let fall = if turn < 2 { GENTLE } else { GENTLE * 2.0 };
    Vec2::new(1.0, -way(turn) * fall)
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ramp => "Ramp",
            Self::Chute => "Chute",
            Self::Dominoes => "Dominoes",
            Self::Seesaw => "Seesaw",
            Self::Trampoline => "Trampoline",
            Self::Spring => "Spring",
            Self::Belt => "Conveyor",
            Self::Fan => "Fan",
            Self::Buckets => "Buckets",
            Self::Burner => "Burner",
            Self::Magnet => "Magnet",
            Self::Passage => "Passage",
            Self::Bowling => "Bowling ball",
            Self::Tennis => "Tennis ball",
            Self::Iron => "Iron ball",
            Self::Balloon => "Balloon",
            Self::Ledge(_) => "Shelf",
            Self::Wall(_) => "Wall",
            Self::Basket => "Basket",
            Self::Button => "Button",
            Self::Lamp => "Lamp",
            Self::Bell => "Bell",
            Self::Cat => "Cat",
            Self::Rocket => "Rocket",
            Self::Pins => "Pins",
            Self::Hang(_) => "Ball on a rope",
        }
    }

    /// What it does, for a player who meets it.
    pub fn about(self) -> &'static str {
        match self {
            Self::Ramp => "Rolls things down to one side, gently or steeply.",
            Self::Chute => "Catches what falls and sends it off to the side.",
            Self::Dominoes => "Pass a push along.",
            Self::Seesaw => "A heavy ball on its high end throws what lies on the low one.",
            Self::Trampoline => "Throws back what falls on it. It can lean.",
            Self::Spring => "Shoots off what lands on its red plate.",
            Self::Belt => "Carries things along. Needs power.",
            Self::Fan => "Blows light things away. Needs power.",
            Self::Buckets => "A heavy ball in one bucket lifts the other.",
            Self::Burner => "Its flame burns ropes, lights fuses and pops balloons. Needs power.",
            Self::Magnet => "Pulls iron balls, and nothing else.",
            Self::Passage => "Takes what falls in to the other plane.",
            Self::Bowling => "Heavy. Hardly bounces.",
            Self::Tennis => "Light, and bounces well.",
            Self::Iron => "Heavy, and a magnet pulls it.",
            Self::Balloon => "Rises. Pins and flames pop it.",
            Self::Ledge(_) | Self::Wall(_) => "Bolted to the board.",
            Self::Basket => "Holds what falls in.",
            Self::Button => "Gives power to everything electric once something heavy hits it.",
            Self::Lamp => "Shines when it gets power.",
            Self::Bell => "Rings when something hits it.",
            Self::Cat => "Asleep. A knock wakes it.",
            Self::Rocket => "Takes off once a flame lights its fuse.",
            Self::Pins => "Pop balloons.",
            Self::Hang(_) => "Falls when a flame burns the rope.",
        }
    }

    /// How many ways it can face.
    pub fn turns(self) -> u8 {
        match self {
            Self::Ramp | Self::Magnet => 4,
            Self::Trampoline | Self::Fan | Self::Pins | Self::Button => 3,
            Self::Chute
            | Self::Seesaw
            | Self::Spring
            | Self::Belt
            | Self::Buckets
            | Self::Burner
            | Self::Passage
            | Self::Rocket => 2,
            _ => 1,
        }
    }

    /// Whether it is in both planes at once.
    pub fn deep(self) -> bool {
        self == Self::Passage
    }

    /// Whether it is free to go.
    pub fn loose(self) -> bool {
        ball(self).is_some()
    }

    /// Whether it waits for a button, if there is one.
    pub fn electric(self) -> bool {
        matches!(self, Self::Belt | Self::Fan | Self::Burner | Self::Lamp)
    }

    /// What it takes up on the board.
    pub fn feet(self, turn: u8) -> Vec<Foot> {
        if let Some((r, ..)) = ball(self) {
            return vec![Foot::new(0.0, r + 0.05, r - 0.04, r - 0.04)];
        }
        let s = way(turn);
        match self {
            Self::Ramp => {
                let half = slope(turn);
                vec![Foot {
                    at: Vec2::new(0.0, -0.04),
                    half: Vec2::new(half.length() - 0.03, 0.09),
                    angle: half.to_angle(),
                }]
            }
            Self::Chute => {
                let path = arc(s);
                let pairs = path.windows(2);
                pairs
                    .map(|pair| Foot {
                        at: (pair[0] + pair[1]) / 2.0,
                        half: Vec2::new(pair[0].distance(pair[1]) / 2.0, 0.07),
                        angle: (pair[1] - pair[0]).to_angle(),
                    })
                    .collect()
            }
            Self::Dominoes => vec![Foot::new(0.0, 0.4, 0.97, 0.52)],
            Self::Seesaw => vec![
                Foot {
                    at: Vec2::ZERO,
                    half: Vec2::new(1.38, 0.1),
                    angle: s * TIP,
                },
                Foot::new(0.0, -0.3, 0.2, 0.2),
            ],
            Self::Trampoline => vec![Foot {
                at: Vec2::ZERO,
                half: Vec2::new(0.78, 0.1),
                angle: lean(turn),
            }],
            Self::Spring => vec![Foot {
                at: Vec2::new(0.2 * s, 0.15),
                half: Vec2::new(0.72, 0.42),
                angle: if s > 0.0 { SPRING } else { -SPRING },
            }],
            Self::Belt => vec![Foot::new(0.0, -0.13, 1.38, 0.17)],
            Self::Fan if turn == 2 => vec![Foot::new(0.0, 0.0, 0.48, 0.24)],
            Self::Fan => vec![Foot::new(0.0, 0.0, 0.24, 0.48)],
            Self::Buckets => {
                // All the way that they go.
                let (left, right) = heights(turn);
                let (middle, high) = ((left + right) / 2.0, LIFT / 2.0 + BUCKET.y);
                vec![
                    Foot::new(0.0, 1.5, 1.45, 0.14),
                    Foot::new(-1.0, middle, BUCKET.x, high - 0.03),
                    Foot::new(1.0, middle, BUCKET.x, high - 0.03),
                ]
            }
            Self::Burner => vec![Foot::new(0.0, 0.3, 0.26, 0.28)],
            Self::Magnet if turn < 2 => vec![Foot::new(0.0, 0.0, 0.42, 0.36)],
            Self::Magnet => vec![Foot::new(0.0, 0.0, 0.36, 0.42)],
            Self::Passage => vec![Foot::new(0.0, 0.0, 0.55, 0.74)],
            Self::Ledge(long) => {
                vec![Foot::new(
                    0.0,
                    -0.08,
                    f32::from(long) * STEP / 2.0 - 0.02,
                    0.09,
                )]
            }
            Self::Wall(high) => {
                let half = f32::from(high) * STEP / 2.0;
                vec![Foot::new(0.0, half, 0.09, half - 0.02)]
            }
            Self::Basket => vec![Foot::new(0.0, 0.42, 0.72, 0.4)],
            Self::Button if turn == 0 => vec![Foot::new(0.0, 0.12, 0.4, 0.11)],
            Self::Button => vec![Foot::new(0.0, 0.45, 0.2, 0.42)],
            Self::Lamp => vec![Foot::new(0.0, 0.6, 0.26, 0.58)],
            Self::Bell => vec![Foot::new(0.0, -0.4, 0.38, 0.42)],
            Self::Cat => vec![Foot::new(0.0, 0.42, 0.62, 0.4)],
            Self::Rocket => vec![
                Foot::new(0.0, 0.95, 0.24, 0.93),
                Foot::new(-0.25 * s, 0.25, 0.3, 0.2),
            ],
            Self::Pins if turn == 0 => vec![Foot::new(0.0, -0.18, 0.7, 0.18)],
            Self::Pins => vec![Foot::new(0.0, 0.0, 0.18, 0.7)],
            Self::Hang(long) => {
                let rope = f32::from(long) * STEP;
                vec![
                    Foot::new(0.0, -rope / 2.0, 0.08, rope / 2.0),
                    Foot::new(0.0, -rope, 0.23, 0.23),
                ]
            }
            Self::Bowling | Self::Tennis | Self::Iron | Self::Balloon => Vec::new(),
        }
    }
}

fn lean(turn: u8) -> f32 {
    [0.0, -LEAN, LEAN][usize::from(turn % 3)]
}

/// The heights at which the left and the right bucket start.
fn heights(turn: u8) -> (f32, f32) {
    let (high, low) = (0.55, 0.55 - LIFT);
    if turn.is_multiple_of(2) {
        (high, low)
    } else {
        (low, high)
    }
}

/// The inside of a chute, from its top down. It opens to the right, or with -1 to the left.
fn arc(side: f32) -> Vec<Vec2> {
    const PARTS: u8 = 9;
    let middle = Vec2::splat(ROUND / 2.0);
    (0..=PARTS)
        .map(|k| {
            let angle = f32::from(k) / f32::from(PARTS) * FRAC_PI_2 + std::f32::consts::PI;
            (middle + Vec2::from_angle(angle) * ROUND) * Vec2::new(side, 1.0)
        })
        .collect()
}

/// A ball that is free to go.
#[derive(Clone, Copy, Debug)]
pub struct Loose {
    pub kind: Kind,
    pub body: usize,
    pub radius: f32,
    pub mass: f32,
    pub model: usize,
    pub gone: bool,
}

/// A rope between two places, each on a body or in the scene.
#[derive(Clone, Copy, Debug)]
pub struct Cord {
    pub ends: [(Option<usize>, Vec3); 2],
    pub cut: bool,
}

/// Lays parts out for the engine.
#[derive(Default)]
pub struct Maker {
    pub recipe: Recipe,
    pub models: Vec<Model>,
    pub devices: Vec<Device>,
    pub loose: Vec<Loose>,
    pub cords: Vec<Cord>,
    /// Where the part that is being made goes, and whether it is the player's.
    at: Vec3,
    own: bool,
    /// What of it never moves.
    skin: Form,
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn spin(angle: f32) -> Quat {
    Quat::from_rotation_z(angle)
}

/// What takes a cylinder from standing along y to lying along z, or along x.
fn along_z() -> Quat {
    Quat::from_rotation_x(FRAC_PI_2)
}

fn along_x() -> Quat {
    Quat::from_rotation_z(-FRAC_PI_2)
}

/// Turns what faces right into what faces the way of its kind: right, left, up, down.
fn faced(turn: u8) -> Quat {
    match turn {
        0 => Quat::IDENTITY,
        1 => Quat::from_rotation_y(std::f32::consts::PI),
        2 => spin(FRAC_PI_2),
        _ => spin(-FRAC_PI_2),
    }
}

/// A part as a picture of itself, all in one form.
pub fn picture(kind: Kind, turn: u8, own: bool) -> Form {
    let mut make = Maker::default();
    let mut spot = Spot::new(kind, 0, 0, turn);
    spot.front = false;
    make.put(&spot, own);
    let mut all = Form::default();
    let place = |body: Option<usize>| {
        body.map_or((Vec3::ZERO, Quat::IDENTITY), |k| {
            (make.recipe.bodies[k].at, make.recipe.bodies[k].turn)
        })
    };
    for model in make.models.iter().filter(|model| !model.hidden) {
        let (at, turn) = place(model.body);
        all.take(
            &model.form,
            at + turn * model.at,
            turn * model.turn,
            model.scale,
        );
    }
    for cord in &make.cords {
        let [a, b] = cord.ends.map(|(body, off)| {
            let (at, turn) = place(body);
            at + turn * off
        });
        all.bar(a, b, 0.03, CREAM);
    }
    all
}

impl Maker {
    fn wood(&self) -> u32 {
        if self.own { 0xe8_9c_3c } else { 0x8c_98_a8 }
    }

    /// Rails and edges, which tell the player's parts from those of the level.
    fn trim(&self) -> u32 {
        if self.own { 0xd8_36_1c } else { 0x56_62_74 }
    }

    fn body(&mut self, body: Body) -> usize {
        self.recipe.bodies.push(Body {
            at: self.at + body.at,
            color: UNSEEN,
            ..body
        });
        self.recipe.bodies.len() - 1
    }

    /// Something that never moves.
    fn solid(&mut self, half: Vec3, at: Vec3, turn: Quat) -> usize {
        self.body(Body {
            turn,
            bounce: TAME,
            ..Body::wall(Shape::Cuboid(half), at)
        })
    }

    /// The same, and it looks like what it is.
    fn block(&mut self, half: Vec3, at: Vec3, turn: Quat, color: u32) -> usize {
        self.skin.block(at, half, turn, color);
        self.solid(half, at, turn)
    }

    fn ride(&mut self, body: usize, form: Form) -> usize {
        self.models.push(Model::new(form, Some(body), Vec3::ZERO));
        self.models.len() - 1
    }

    /// Something for show that a device moves.
    fn show(&mut self, form: Form, at: Vec3, turn: Quat) -> usize {
        let model = Model {
            turn,
            ..Model::new(form, None, self.at + at)
        };
        self.models.push(model);
        self.models.len() - 1
    }

    fn device(&mut self, does: Does) {
        self.devices.push(Device::new(does));
    }

    fn joint(&mut self, a: usize, b: usize, anchor: Vec3) -> &mut Joint {
        self.recipe.joints.push(Joint {
            a,
            b,
            anchor: self.at + anchor,
            limits: None,
            slide: None,
            axis: None,
            hold: 0.0,
        });
        self.recipe.joints.last_mut().expect("one was just added")
    }

    /// A plank whose upper side runs from `a` to `b`, with a rail on both sides.
    fn plank(&mut self, a: Vec2, b: Vec2) {
        let along = b - a;
        let turn = spin(along.to_angle());
        let (middle, half) = ((a + b) / 2.0, along.length() / 2.0);
        let up = along.perp().normalize_or(Vec2::Y);
        let (wood, trim) = (self.wood(), self.trim());
        let at = (middle - up * THIN).extend(0.0);
        self.block(v(half, THIN, DEEP), at, turn, wood);
        for side in [-1.0, 1.0] {
            let at = (middle + up * 0.02).extend(side * (DEEP + 0.03));
            self.block(v(half, 0.12, 0.03), at, turn, trim);
        }
        if !self.own {
            for end in [-1.0, 1.0] {
                let at = middle + up * 0.02 + along.normalize_or(Vec2::X) * end * (half - 0.14);
                self.bolt(at.extend(DEEP + 0.06));
            }
        }
    }

    /// The head of a bolt, which marks what cannot be moved.
    fn bolt(&mut self, at: Vec3) {
        let outline = [(0.055, 0.0), (0.045, 0.025), (0.0, 0.035)];
        self.skin.lathe(at, along_z(), &outline, 8, 0xe3_e8_ef);
    }

    pub fn put(&mut self, spot: &Spot, own: bool) {
        // What is in both planes begins at the back.
        self.at = if spot.kind.deep() {
            spot.at().with_z(0.0)
        } else {
            spot.at()
        };
        self.own = own;
        let (kind, turn) = (spot.kind, spot.turn);
        let s = way(turn);
        match kind {
            Kind::Ramp => {
                let half = slope(turn);
                self.plank(-half, half);
            }
            Kind::Ledge(long) => {
                let half = Vec2::X * f32::from(long) * STEP / 2.0;
                self.plank(-half, half);
            }
            Kind::Chute => self.chute(s),
            Kind::Wall(high) => {
                let half = f32::from(high) * STEP / 2.0;
                let (wood, trim) = (self.wood(), self.trim());
                let turn = Quat::IDENTITY;
                self.block(v(0.08, half, DEEP), v(0.0, half, 0.0), turn, wood);
                for y in [0.1, half * 2.0 - 0.1] {
                    self.skin
                        .block(v(0.0, y, 0.0), v(0.11, 0.08, DEEP + 0.03), turn, trim);
                    self.bolt(v(0.0, y, DEEP + 0.03));
                }
            }
            Kind::Dominoes => self.dominoes(),
            Kind::Seesaw => self.seesaw(s),
            Kind::Trampoline => self.trampoline(lean(turn)),
            Kind::Spring => self.spring(s),
            Kind::Belt => self.belt(s),
            Kind::Fan => self.fan(faced(turn)),
            Kind::Buckets => self.buckets(turn),
            Kind::Burner => self.burner(s),
            Kind::Magnet => self.magnet(faced(turn)),
            Kind::Passage => self.passage(turn),
            Kind::Bowling | Kind::Tennis | Kind::Iron | Kind::Balloon => {
                let (r, ..) = ball(kind).expect("it is one");
                self.ball(kind, Vec3::Y * (r + 0.03));
            }
            Kind::Basket => self.basket(),
            Kind::Button => self.button(turn),
            Kind::Lamp => self.lamp(),
            Kind::Bell => self.bell(),
            Kind::Cat => self.cat(),
            Kind::Rocket => self.rocket(s),
            Kind::Pins => self.pins(turn),
            Kind::Hang(long) => self.hang(f32::from(long) * STEP),
        }
        let skin = std::mem::take(&mut self.skin);
        if !skin.points.is_empty() {
            self.models.push(Model::new(skin, None, self.at));
        }
    }

    fn chute(&mut self, side: f32) {
        let path = arc(side);
        let (wood, trim) = (self.wood(), self.trim());
        for pair in path.windows(2) {
            let along = pair[1] - pair[0];
            let turn = spin(along.to_angle());
            // The hollow side is where the middle of the circle is.
            let up = along.perp().normalize_or(Vec2::Y) * side;
            let middle = (pair[0] + pair[1]) / 2.0;
            let half = along.length() / 2.0;
            let at = (middle - up * THIN).extend(0.0);
            self.block(v(half + 0.012, THIN, DEEP), at, turn, wood);
            for edge in [-1.0, 1.0] {
                let at = (middle + up * 0.02).extend(edge * (DEEP + 0.03));
                self.block(v(half + 0.01, 0.12, 0.03), at, turn, trim);
            }
        }
        if !self.own {
            for k in [0, path.len() - 1] {
                self.bolt(path[k].extend(DEEP + 0.06));
            }
        }
    }

    fn dominoes(&mut self) {
        let (wood, trim) = (self.wood(), self.trim());
        let flat = Quat::IDENTITY;
        self.block(v(1.0, THIN, DEEP), v(0.0, -THIN, 0.0), flat, wood);
        for side in [-1.0, 1.0] {
            let at = v(0.0, -THIN, side * (DEEP + 0.03));
            self.skin.block(at, v(1.0, THIN, 0.03), flat, trim);
        }
        let half = v(0.07, 0.42, 0.32);
        for k in 0..4_u8 {
            let at = v(f32::from(k) * 0.5 - 0.75, half.y + 0.005, 0.0);
            let body = Body::new(Shape::Cuboid(half), at).density(2.0);
            let tile = self.body(Body {
                bounce: TAME,
                ..body
            });
            let mut form = Form::default();
            form.block(Vec3::ZERO, half, flat, CREAM);
            form.block(
                Vec3::ZERO,
                v(half.x + 0.006, 0.02, half.z * 0.8),
                flat,
                trim,
            );
            let pips = [(0.0, 0.0), (-0.14, -0.1), (0.14, 0.1)];
            for face in [-1.0, 1.0] {
                for (z, y) in pips.iter().take(usize::from(k % 3) + 1) {
                    for low in [-0.21, 0.21] {
                        let at = v(face * half.x, low + y, *z);
                        form.ball(at, v(0.012, 0.045, 0.045), INK);
                    }
                }
            }
            self.ride(tile, form);
        }
    }

    fn seesaw(&mut self, side: f32) {
        let trim = self.trim();
        let wood = self.wood();
        let foot = [
            Vec2::new(-0.3, -0.5),
            Vec2::new(0.3, -0.5),
            Vec2::new(0.07, 0.02),
            Vec2::new(-0.07, 0.02),
        ];
        for z in [-DEEP + 0.02, DEEP - 0.08] {
            self.skin.slab(&foot, z, z + 0.06, trim);
        }
        self.skin
            .bar(v(0.0, 0.0, -DEEP), v(0.0, 0.0, DEEP + 0.03), 0.05, STEEL);
        let stand = self.solid(v(0.1, 0.18, 0.4), v(0.0, -0.32, 0.0), Quat::IDENTITY);
        let (half, wall) = (v(1.4, 0.11, 0.4), 0.05);
        let turn = spin(side * TIP);
        let plank = self.body(Body {
            turn,
            bounce: TAME,
            drag: 0.2,
            ..Body::new(Shape::Bin(half, wall), Vec3::ZERO).density(2.5)
        });
        *self.joint(stand, plank, Vec3::ZERO) = Joint {
            axis: Some(Vec3::Z),
            // From how it lies now.
            limits: Some((-TIP - side * TIP, TIP - side * TIP)),
            a: stand,
            b: plank,
            anchor: self.at,
            slide: None,
            hold: 0.0,
        };
        self.ride(plank, tub(half, wall, wood, trim));
        if !self.own {
            self.bolt(v(0.0, -0.36, DEEP - 0.02));
        }
    }

    fn trampoline(&mut self, angle: f32) {
        let (trim, wood) = (self.trim(), self.wood());
        let turn = spin(angle);
        let pad = self.solid(v(0.72, 0.06, DEEP - 0.04), turn * v(0.0, -0.06, 0.0), turn);
        self.recipe.bodies[pad].bounce = Some(0.9);
        self.skin
            .block(turn * v(0.0, -0.05, 0.0), v(0.68, 0.045, 0.42), turn, INK);
        for y in [-0.2, 0.0, 0.2] {
            let at = turn * v(y * 2.0, -0.008, 0.0);
            self.skin.block(at, v(0.03, 0.01, 0.38), turn, CREAM);
        }
        for side in [-1.0, 1.0] {
            let at = turn * v(side * 0.75, -0.04, 0.0);
            self.block(v(0.05, 0.07, DEEP), at, turn, trim);
            let at = turn * v(0.0, -0.04, side * (DEEP - 0.02));
            self.skin.block(at, v(0.78, 0.07, 0.05), turn, trim);
            let foot = turn * v(side * 0.6, -0.1, 0.0);
            for z in [-0.4, 0.4] {
                let low = v(foot.x, foot.y - 0.18, z);
                self.skin.bar(foot.with_z(z), low, 0.035, STEEL);
            }
        }
        if !self.own {
            self.skin
                .block(turn * v(0.0, -0.16, 0.0), v(0.5, 0.04, 0.3), turn, wood);
            for side in [-0.62, 0.62] {
                self.bolt(turn * v(side, -0.04, DEEP + 0.03));
            }
        }
    }

    fn spring(&mut self, side: f32) {
        let way = v(SPRING.cos() * side, SPRING.sin(), 0.0);
        // Open on the side that things fall in from.
        let up = v(-way.y, way.x, 0.0) * side;
        let turn = spin(way.truncate().to_angle());
        let (wood, trim) = (self.wood(), self.trim());
        let bore = 0.34;
        // From where the plate rests to the ends of the trough.
        let (back, front) = (-0.55, 0.95);
        let (middle, half) = ((back + front) / 2.0, (front - back) / 2.0);
        let base = v(0.0, 0.05, 0.0);
        self.block(
            v(half, THIN, DEEP),
            base + way * middle - up * (bore + THIN),
            turn,
            wood,
        );
        for z in [-1.0, 1.0] {
            let at = base + way * middle - up * 0.1 + Vec3::Z * z * (DEEP - 0.03);
            self.block(v(half, bore - 0.1, 0.03), at, turn, trim);
        }
        let wall = self.block(
            v(0.05, bore - 0.02, DEEP - 0.06),
            base + way * back - up * 0.04,
            turn,
            trim,
        );
        if !self.own {
            for end in [back + 0.15, front - 0.12] {
                self.bolt(base + way * end - up * 0.1 + Vec3::Z * DEEP);
            }
        }
        let half = v(0.06, bore - 0.05, DEEP - 0.09);
        let (density, stroke, speed) = (8.0, 0.65, 9.5);
        let start = base - way * 0.3;
        let piston = self.body(Body {
            turn,
            grip: 0.0,
            bounce: TAME,
            ..Body::new(Shape::Cuboid(half), start).density(density)
        });
        // Enough for itself and the heaviest ball to be at full speed halfway.
        let mass = half.x * half.y * half.z * 8.0 * density + 0.8;
        let push = mass * speed * speed / stroke;
        let slide = self.recipe.joints.len();
        *self.joint(wall, piston, start) = Joint {
            slide: Some(way),
            limits: Some((0.0, stroke)),
            hold: push,
            a: wall,
            b: piston,
            anchor: self.at + start,
            axis: None,
        };
        let mut plate = Form::default();
        plate.block(Vec3::ZERO, half, Quat::IDENTITY, RED);
        plate.bar(v(-0.5, 0.0, 0.0), Vec3::ZERO, 0.045, STEEL);
        self.ride(piston, plate);
        // A coil about the rod, which stretches with it.
        let mut coil = Form::default();
        const TURNS: u8 = 5;
        let ring = |k: u8| {
            let angle = f32::from(k) / 8.0 * std::f32::consts::TAU;
            let x = f32::from(k) / f32::from(TURNS * 8);
            v(x * 0.22, angle.cos() * 0.17, angle.sin() * 0.17)
        };
        for k in 0..TURNS * 8 {
            coil.bar(ring(k), ring(k + 1), 0.022, STEEL);
        }
        self.show(coil, base + way * (back + 0.03), turn);
        let from = self.at + start;
        self.device(Does::Spring {
            piston,
            slide,
            way,
            from,
            stroke,
            speed,
            push,
            phase: Phase::Ready(0.0),
        });
    }

    fn belt(&mut self, side: f32) {
        let (long, half) = (1.22, 0.14);
        let trim = self.trim();
        let shape = Shape::Cuboid(v(long, half, DEEP - 0.04));
        let body = self.body(Body {
            grip: 1.6,
            bounce: TAME,
            ..Body::mover(shape, v(0.0, -half, 0.0))
        });
        for end in [-1.0, 1.0] {
            let at = v(end * long, -half, 0.0);
            // Round ends, so that nothing catches on them.
            let shape = Shape::Capsule(DEEP - 0.04 - half, half);
            self.body(Body {
                turn: along_z(),
                bounce: TAME,
                ..Body::wall(shape, at)
            });
            self.skin.bar(
                at - Vec3::Z * (DEEP - 0.05),
                at + Vec3::Z * (DEEP - 0.05),
                half - 0.01,
                STEEL,
            );
            let at = v(0.0, -half + 0.05, end * (DEEP + 0.03));
            self.block(v(long + 0.16, 0.2, 0.03), at, Quat::IDENTITY, trim);
            if !self.own {
                self.bolt(v(end * 1.2, -half + 0.05, DEEP + 0.06));
            }
        }
        // Arrows on the side say which way it runs.
        for k in -1..=1 {
            let at = v(k as f32 * 0.7 + 0.06 * side, -0.09, DEEP + 0.065);
            let tip = [(-0.1, 0.09), (0.1, 0.0), (-0.1, -0.09)];
            let corners = tip.map(|(x, y)| at + v(x * side, y, 0.0));
            self.skin.face(&corners, Vec3::Z, CREAM);
        }
        let mut band = Form::default();
        band.block(
            v(0.0, 0.0, 0.0),
            v(long, 0.02, DEEP - 0.06),
            Quat::IDENTITY,
            INK,
        );
        let strip = |band: &Form| {
            let mut strip = band.clone();
            for k in -4..=4 {
                let at = v(k as f32 * RIB, 0.014, 0.0);
                strip.block(at, v(0.02, 0.012, DEEP - 0.06), Quat::IDENTITY, 0x6b_78_8c);
            }
            strip
        };
        let form = Arc::new(strip(&band));
        let top = self.models.len();
        for (y, turn) in [
            (-0.02, Quat::IDENTITY),
            (-half * 2.0 + 0.02, along_z() * along_z()),
        ] {
            self.models.push(Model {
                turn,
                ..Model::new(form.clone(), None, self.at + v(0.0, y, 0.0))
            });
        }
        let home = self.at + v(0.0, -half, 0.0);
        self.device(Does::Belt {
            body,
            home,
            way: side,
            bands: [top, top + 1],
            middle: self.at.x,
            run: 0.0,
        });
    }

    fn fan(&mut self, turn: Quat) {
        let (trim, wood) = (self.trim(), self.wood());
        self.solid(v(0.2, 0.44, 0.44), Vec3::ZERO, turn);
        // A drum about the way it blows.
        let lie = turn * along_x();
        let drum = [
            (0.4, -0.18),
            (0.47, -0.18),
            (0.47, 0.2),
            (0.4, 0.2),
            (0.4, -0.18),
        ];
        self.skin.lathe(Vec3::ZERO, lie, &drum, 28, trim);
        let hub = [(0.0, -0.22), (0.13, -0.22), (0.13, -0.05), (0.0, -0.05)];
        self.skin.lathe(Vec3::ZERO, lie, &hub, 16, wood);
        for k in 0..4 {
            let way = Quat::from_rotation_x(k as f32 * FRAC_PI_2 + 0.4) * Vec3::Y;
            let at = v(-0.17, 0.0, 0.0);
            self.skin.bar(
                turn * (at + way * 0.1),
                turn * (at + way * 0.43),
                0.022,
                STEEL,
            );
            self.skin.bar(
                turn * (v(0.19, 0.0, 0.0) + way * 0.05),
                turn * (v(0.19, 0.0, 0.0) + way * 0.43),
                0.012,
                STEEL,
            );
        }
        let mut blades = Form::default();
        blades.ball(Vec3::ZERO, v(0.1, 0.09, 0.09), RED);
        for k in 0..4 {
            let way = Quat::from_rotation_x(k as f32 * FRAC_PI_2);
            let twist = way * Quat::from_rotation_y(0.6);
            blades.block(way * v(0.0, 0.22, 0.0), v(0.012, 0.15, 0.09), twist, CREAM);
        }
        let blades = self.show(blades, Vec3::ZERO, turn);
        if !self.own {
            self.bolt(v(0.0, 0.0, DEEP - 0.03));
        }
        let at = self.at;
        self.device(Does::Fan {
            at,
            way: turn * Vec3::X,
            blades,
            turn,
            angle: 0.0,
        });
    }

    fn buckets(&mut self, turn: u8) {
        let (trim, wood) = (self.trim(), self.wood());
        let back = -DEEP + 0.03;
        let top = 1.5;
        self.block(v(1.4, 0.07, 0.05), v(0.0, top, back), Quat::IDENTITY, trim);
        let (left, right) = heights(turn);
        let mut pair = [0; 2];
        for (k, (x, y)) in [(-1.0, left), (1.0, right)].into_iter().enumerate() {
            let wheel = [
                (0.0, -0.05),
                (0.2, -0.05),
                (0.15, -0.02),
                (0.15, 0.02),
                (0.2, 0.05),
                (0.0, 0.05),
            ];
            self.skin
                .lathe(v(x, top, back + 0.09), along_z(), &wheel, 20, BRASS);
            let bucket = self.body(Body {
                bounce: TAME,
                ..Body::mover(Shape::Bin(BUCKET, 0.05), v(x, y, 0.0))
            });
            pair[k] = bucket;
            let mut form = tub(BUCKET, 0.05, wood, trim);
            // A strap up its back, to the rope.
            form.block(
                v(0.0, 0.1, back + 0.07),
                v(0.06, 0.4, 0.02),
                Quat::IDENTITY,
                STEEL,
            );
            self.ride(bucket, form);
            self.cords.push(Cord {
                ends: [
                    (None, self.at + v(x, top + 0.15, back + 0.09)),
                    (Some(bucket), v(0.0, 0.5, back + 0.09)),
                ],
                cut: false,
            });
        }
        self.cords.push(Cord {
            ends: [-1.0, 1.0].map(|x| (None, self.at + v(x, top + 0.16, back + 0.09))),
            cut: false,
        });
        if !self.own {
            for x in [-0.5, 0.5] {
                self.bolt(v(x, top, back + 0.05));
            }
        }
        let home = [(-1.0, left), (1.0, right)].map(|(x, y)| self.at + v(x, y, 0.0));
        let down = if left > right {
            (-LIFT, 0.0)
        } else {
            (0.0, LIFT)
        };
        self.device(Does::Buckets {
            pair,
            home,
            down,
            by: 0.0,
            speed: 0.0,
        });
    }

    /// Its flame lies on its side, so that it reaches what stands next to it.
    fn burner(&mut self, side: f32) {
        let (trim, wood) = (self.trim(), self.wood());
        self.solid(v(0.25, 0.14, 0.25), v(0.0, 0.14, 0.0), Quat::IDENTITY);
        self.solid(v(0.2, 0.12, 0.12), v(0.0, 0.42, 0.0), Quat::IDENTITY);
        let tank = [
            (0.0, 0.0),
            (0.26, 0.0),
            (0.26, 0.2),
            (0.2, 0.28),
            (0.06, 0.3),
            (0.06, 0.44),
        ];
        self.skin.lathe(Vec3::ZERO, Quat::IDENTITY, &tank, 20, trim);
        let lie = spin(-FRAC_PI_2 * side);
        let nozzle = [
            (0.0, -0.2),
            (0.08, -0.2),
            (0.08, 0.05),
            (0.12, 0.1),
            (0.12, 0.24),
            (0.09, 0.24),
            (0.09, 0.15),
        ];
        self.skin.lathe(v(0.0, 0.44, 0.0), lie, &nozzle, 18, wood);
        let collar = [(0.262, 0.06), (0.275, 0.08), (0.275, 0.13), (0.262, 0.15)];
        self.skin
            .lathe(Vec3::ZERO, Quat::IDENTITY, &collar, 20, wood);
        if !self.own {
            self.bolt(v(0.0, 0.1, 0.27));
        }
        let mut flame = Form::default();
        let outline = [
            (0.0, 0.0),
            (0.09, 0.04),
            (0.12, 0.14),
            (0.08, 0.3),
            (0.03, 0.44),
            (0.0, 0.52),
        ];
        flame.lathe(Vec3::ZERO, lie, &outline, 14, FLAME);
        let flame = self.show(flame, v(0.2 * side, 0.44, 0.0), Quat::IDENTITY);
        self.models[flame].paint = Paint::Glow;
        self.models[flame].hidden = true;
        let at = self.at + v(0.5 * side, 0.44, 0.0);
        self.device(Does::Burner { at, flame });
    }

    fn magnet(&mut self, turn: Quat) {
        let paint = if self.own { RED } else { 0x56_62_74 };
        self.solid(v(0.4, 0.34, 0.2), Vec3::ZERO, turn);
        let mut form = Form::default();
        for side in [-1.0, 1.0] {
            let y = side * 0.24;
            form.block(v(0.12, y, 0.0), v(0.18, 0.1, 0.2), Quat::IDENTITY, paint);
            form.block(v(0.35, y, 0.0), v(0.06, 0.1, 0.2), Quat::IDENTITY, STEEL);
        }
        // The bend at its back.
        const PARTS: u8 = 8;
        for k in 0..PARTS {
            let on = |k: u8, r: f32| {
                let angle = f32::from(k) / f32::from(PARTS) * std::f32::consts::PI + FRAC_PI_2;
                Vec2::from_angle(angle) * r + Vec2::new(-0.05, 0.0)
            };
            let ring = [on(k, 0.34), on(k + 1, 0.34), on(k + 1, 0.14), on(k, 0.14)];
            form.slab(&ring, -0.2, 0.2, paint);
        }
        self.skin.take(&form, Vec3::ZERO, turn, 1.0);
        self.skin
            .bar(v(0.0, 0.0, -DEEP - 0.1), v(0.0, 0.0, -0.1), 0.06, STEEL);
        if !self.own {
            self.bolt(turn * v(-0.29, 0.0, 0.2));
        }
        let pole = self.at + turn * v(0.42, 0.0, 0.0);
        self.device(Does::Magnet { pole });
    }

    /// A box that slopes from one plane to the other. What falls into its open top in one comes
    /// out of its open bottom in the other.
    fn passage(&mut self, turn: u8) {
        let (trim, wood) = (self.trim(), self.wood());
        let (from, to) = if turn == 0 { (0.0, LANE) } else { (LANE, 0.0) };
        let ahead = (to - from) / LANE;
        let long = LANE / 2.0 + DEEP;
        let middle = LANE / 2.0;
        let flat = Quat::IDENTITY;
        for side in [-1.0, 1.0] {
            self.block(v(0.04, 0.72, long), v(side * 0.52, 0.0, middle), flat, trim);
        }
        // The floor, up to where the hole begins.
        let (a, b) = (
            v(0.0, 0.22, from - ahead * DEEP),
            v(0.0, -0.32, to - ahead * 0.42),
        );
        let (along, length) = (b - a).normalize_and_length();
        let slope = Quat::from_rotation_arc(Vec3::Z, along);
        self.block(
            v(0.48, 0.05, length / 2.0),
            (a + b) / 2.0 - Vec3::Y * 0.05,
            slope,
            wood,
        );
        // Both ends. The one in front has a window.
        let ends = [
            (from - ahead * (DEEP - 0.03), true),
            (to + ahead * (DEEP - 0.03), false),
        ];
        for (z, _) in ends {
            self.solid(v(0.48, 0.72, 0.03), v(0.0, 0.0, z), flat);
            if z < middle {
                self.skin
                    .block(v(0.0, 0.0, z), v(0.48, 0.72, 0.03), flat, wood);
                continue;
            }
            for (y, high) in [(0.62, 0.1), (-0.62, 0.1)] {
                self.skin
                    .block(v(0.0, y, z), v(0.48, high, 0.03), flat, wood);
            }
            for x in [-0.24, 0.0, 0.24] {
                self.skin.bar(v(x, -0.55, z), v(x, 0.55, z), 0.022, STEEL);
            }
        }
        // A lid over the plane it leads to, or it would work both ways.
        let at = v(0.0, 0.67, to);
        self.block(v(0.48, 0.05, DEEP), at, flat, wood);
        if !self.own {
            for side in [-0.52, 0.52] {
                self.bolt(v(side, 0.6, LANE + DEEP));
            }
        }
    }

    fn ball(&mut self, kind: Kind, at: Vec3) -> usize {
        let (r, density, bounce, drag) = ball(kind).expect("it is one");
        let floats = kind == Kind::Balloon;
        let body = self.body(Body {
            bounce: Some(bounce),
            drag,
            afloat: floats,
            roams: floats,
            ..Body::new(Shape::Ball(r), at).density(density)
        });
        let mut form = Form::default();
        match kind {
            Kind::Bowling => {
                form.ball(Vec3::ZERO, Vec3::splat(r), 0x3f_5b_d6);
                for (x, y) in [(-0.09, 0.08), (0.09, 0.08), (0.0, -0.07)] {
                    let out = v(x, y, 0.27).normalize() * (r - 0.012);
                    form.ball(out, Vec3::splat(0.036), INK);
                }
            }
            Kind::Tennis => {
                form.ball(Vec3::ZERO, Vec3::splat(r), 0xd6_ee_3e);
                let seam = |k: u8| {
                    let t = f32::from(k) / 32.0 * std::f32::consts::TAU;
                    let z = 0.75 * (2.0 * t).sin();
                    let wide = (1.0 - z * z).sqrt();
                    v(t.cos() * wide, t.sin() * wide, z).normalize() * r
                };
                for k in 0..32 {
                    form.bar(seam(k), seam(k + 1), 0.014, 0xff_ff_ff);
                }
            }
            Kind::Iron => {
                form.ball(Vec3::ZERO, Vec3::splat(r), 0x9a_a7_b6);
                let band = [(r + 0.004, -0.04), (r + 0.008, 0.0), (r + 0.004, 0.04)];
                form.lathe(Vec3::ZERO, Quat::IDENTITY, &band, 20, 0x5c_68_78);
            }
            _ => {
                form.ball(
                    v(0.0, 0.02, 0.0),
                    v(r * 0.94, r * 1.05, r * 0.94),
                    0xff_5a_7a,
                );
                let knot = [(0.0, -r - 0.07), (0.06, -r - 0.07), (0.02, -r + 0.01)];
                form.lathe(Vec3::ZERO, Quat::IDENTITY, &knot, 10, 0xd6_3a_5a);
                form.bar(v(0.0, -r - 0.05, 0.0), v(0.03, -r - 0.2, 0.0), 0.01, CREAM);
                form.bar(v(0.03, -r - 0.2, 0.0), v(-0.02, -r - 0.4, 0.0), 0.01, CREAM);
            }
        }
        let model = self.ride(body, form);
        self.loose.push(Loose {
            kind,
            body,
            radius: r,
            mass: r.powi(3) * density * std::f32::consts::PI * 4.0 / 3.0,
            model,
            gone: false,
        });
        body
    }

    fn basket(&mut self) {
        let (wide, high) = (0.72, 0.82);
        let flat = Quat::IDENTITY;
        self.solid(v(wide, 0.05, DEEP), v(0.0, 0.05, 0.0), flat);
        for side in [-1.0, 1.0] {
            let at = v(side * (wide - 0.05), high / 2.0, 0.0);
            self.solid(v(0.05, high / 2.0, DEEP), at, flat);
            let at = v(0.0, high / 2.0, side * (DEEP - 0.04));
            self.solid(v(wide, high / 2.0, 0.04), at, flat);
        }
        let tones = [0xd0_93_4a, 0xb8_78_34];
        self.skin.block(
            v(0.0, 0.05, 0.0),
            v(wide - 0.03, 0.05, DEEP - 0.03),
            flat,
            tones[1],
        );
        for row in 0..5_u8 {
            let y = f32::from(row) * 0.15 + 0.1;
            let bulge = if row % 2 == 0 { 0.0 } else { 0.025 };
            let color = tones[usize::from(row % 2)];
            for side in [-1.0, 1.0] {
                let at = v(side * (wide - 0.05 + bulge), y, 0.0);
                self.skin.block(at, v(0.045, 0.072, DEEP), flat, color);
                let at = v(0.0, y, side * (DEEP - 0.04 + bulge));
                self.skin.block(at, v(wide, 0.072, 0.04), flat, color);
            }
        }
        for side in [-1.0, 1.0] {
            let y = high;
            let at = v(side * (wide - 0.04), y, 0.0);
            self.skin
                .block(at, v(0.08, 0.05, DEEP + 0.05), flat, 0xf0_c2_6a);
            let at = v(0.0, y, side * (DEEP - 0.02));
            self.skin.block(at, v(wide, 0.05, 0.07), flat, 0xf0_c2_6a);
        }
        let at = self.at + v(0.0, high / 2.0, 0.0);
        self.device(Does::Basket {
            at,
            half: Vec2::new(wide, high / 2.0),
        });
    }

    fn button(&mut self, turn: u8) {
        let trim = self.trim();
        let (way, at) = match turn {
            0 => (Vec3::Y, v(0.0, 0.0, 0.0)),
            1 => (Vec3::X, v(-0.2, 0.45, 0.0)),
            _ => (Vec3::NEG_X, v(0.2, 0.45, 0.0)),
        };
        let lie = Quat::from_rotation_arc(Vec3::Y, way);
        self.block(v(0.4, 0.08, 0.4), at + way * 0.08, lie, trim);
        self.bolt(at + way * 0.08 + v(0.0, 0.0, 0.4));
        let cap = self.solid(v(0.32, 0.05, 0.32), at + way * 0.2, lie);
        let mut form = Form::default();
        let outline = [(0.33, -0.05), (0.33, 0.02), (0.29, 0.05), (0.0, 0.055)];
        form.lathe(Vec3::ZERO, Quat::IDENTITY, &outline, 24, RED);
        let model = self.ride(cap, form);
        self.device(Does::Button { cap, model });
    }

    fn lamp(&mut self) {
        let trim = self.trim();
        self.solid(v(0.24, 0.04, 0.24), v(0.0, 0.04, 0.0), Quat::IDENTITY);
        self.solid(v(0.05, 0.4, 0.05), v(0.0, 0.4, 0.0), Quat::IDENTITY);
        let shape = Shape::Ball(0.24);
        self.body(Body {
            bounce: TAME,
            ..Body::wall(shape, v(0.0, 1.0, 0.0))
        });
        let foot = [
            (0.0, 0.0),
            (0.28, 0.0),
            (0.28, 0.05),
            (0.06, 0.12),
            (0.05, 0.6),
            (0.13, 0.68),
            (0.13, 0.82),
            (0.0, 0.82),
        ];
        self.skin.lathe(Vec3::ZERO, Quat::IDENTITY, &foot, 20, trim);
        self.skin
            .ball(v(0.0, 1.0, 0.0), v(0.24, 0.26, 0.24), 0xe3_e8_ef);
        let room = self.recipe.bodies[0].at;
        let mut light = Trim::new(
            0,
            self.at + v(0.0, 1.0, 0.0) - room,
            Vec3::splat(0.001),
            crate::scene::GLOW,
        );
        light.round = true;
        self.recipe.trims.push(light);
        let trim = self.recipe.trims.len() - 1;
        let mut bulb = Form::default();
        bulb.ball(Vec3::ZERO, v(0.25, 0.27, 0.25), 0xff_f0_b4);
        let bulb = self.show(bulb, v(0.0, 1.0, 0.0), Quat::IDENTITY);
        self.models[bulb].paint = Paint::Glow;
        self.models[bulb].hidden = true;
        self.device(Does::Lamp { trim, bulb });
    }

    fn bell(&mut self) {
        let trim = self.trim();
        let pin = self.solid(v(0.04, 0.04, 0.1), v(0.0, 0.0, -DEEP + 0.1), Quat::IDENTITY);
        self.skin
            .bar(v(0.0, 0.0, -DEEP - 0.1), v(0.0, 0.0, 0.12), 0.05, trim);
        self.bolt(v(0.0, 0.0, 0.12));
        let body = self.body(Body {
            drag: 0.6,
            bounce: Some(0.3),
            ..Body::new(Shape::Ball(0.33), v(0.0, -0.45, 0.0)).density(1.0)
        });
        self.joint(pin, body, Vec3::ZERO).axis = Some(Vec3::Z);
        let mut form = Form::default();
        let outline = [
            (0.3, -0.34),
            (0.38, -0.36),
            (0.39, -0.3),
            (0.3, -0.16),
            (0.26, 0.08),
            (0.2, 0.24),
            (0.08, 0.32),
            (0.0, 0.33),
        ];
        form.lathe(Vec3::ZERO, Quat::IDENTITY, &outline, 26, BRASS);
        form.lathe(
            Vec3::ZERO,
            Quat::IDENTITY,
            &[(0.0, -0.2), (0.3, -0.34)],
            26,
            0x8a_60_1c,
        );
        form.ball(v(0.0, -0.36, 0.0), Vec3::splat(0.09), INK);
        form.bar(v(0.0, 0.3, 0.0), v(0.0, 0.45, 0.0), 0.04, STEEL);
        self.ride(body, form);
        self.device(Does::Bell { body });
    }

    fn cat(&mut self) {
        let (fur, light) = (0xf0_9a_4a, 0xff_e0_b8);
        let flat = Quat::IDENTITY;
        self.skin
            .block(v(0.0, 0.07, 0.0), v(0.62, 0.07, 0.42), flat, 0x7a_5a_d0);
        self.solid(v(0.62, 0.07, 0.42), v(0.0, 0.07, 0.0), flat);
        let body = self.body(Body {
            turn: along_x(),
            bounce: Some(0.3),
            ..Body::wall(Shape::Capsule(0.34, 0.26), v(0.0, 0.38, 0.0))
        });
        let ears = |form: &mut Form, at: Vec3| {
            for z in [-0.1, 0.1] {
                let ear = [(0.07, 0.0), (0.0, 0.15)];
                form.lathe(at + v(0.0, 0.14, z), flat, &ear, 8, fur);
            }
        };
        let mut asleep = Form::default();
        asleep.ball(v(0.08, 0.32, 0.0), v(0.42, 0.22, 0.28), fur);
        let head = v(-0.3, 0.3, 0.12);
        asleep.ball(head, Vec3::splat(0.19), fur);
        ears(&mut asleep, head);
        asleep.ball(head + v(-0.13, -0.05, 0.08), v(0.08, 0.06, 0.08), light);
        for z in [0.02, 0.15] {
            let at = head + v(-0.13, 0.04, z);
            asleep.bar(
                at + v(0.0, 0.0, -0.035),
                at + v(0.0, 0.0, 0.035),
                0.012,
                INK,
            );
        }
        for k in 0..6_u8 {
            let on = |k: u8| {
                let angle = f32::from(k) / 6.0 * 2.4 - 0.6;
                v(0.08 + angle.cos() * 0.42, 0.2, angle.sin() * 0.34)
            };
            asleep.bar(on(k), on(k + 1), 0.055, if k < 5 { fur } else { light });
        }
        let mut awake = Form::default();
        awake.ball(v(0.08, 0.4, 0.0), v(0.36, 0.26, 0.24), fur);
        let head = v(-0.24, 0.72, 0.06);
        awake.ball(head, Vec3::splat(0.21), fur);
        ears(&mut awake, head + v(0.0, 0.03, 0.0));
        awake.ball(head + v(-0.13, -0.06, 0.06), v(0.09, 0.07, 0.09), light);
        for z in [0.0, 0.16] {
            let at = head + v(-0.15, 0.05, z);
            awake.ball(at, Vec3::splat(0.055), 0xd8_ff_70);
            awake.ball(at + v(-0.03, 0.0, 0.02), Vec3::splat(0.035), INK);
        }
        for (x, z) in [(-0.16, -0.12), (-0.16, 0.14), (0.3, -0.12), (0.3, 0.14)] {
            awake.bar(v(x, 0.14, z), v(x, 0.42, z), 0.06, light);
        }
        awake.bar(v(0.38, 0.45, 0.0), v(0.55, 0.8, 0.0), 0.05, fur);
        awake.bar(v(0.55, 0.8, 0.0), v(0.5, 1.02, 0.0), 0.05, light);
        let asleep = self.show(asleep, Vec3::ZERO, flat);
        let awake = self.show(awake, Vec3::ZERO, flat);
        self.models[awake].hidden = true;
        self.device(Does::Cat {
            body,
            looks: [asleep, awake],
        });
    }

    fn rocket(&mut self, side: f32) {
        let trim = self.trim();
        let flat = Quat::IDENTITY;
        self.block(v(0.4, 0.05, 0.4), v(0.0, 0.05, 0.0), flat, trim);
        self.bolt(v(0.0, 0.05, 0.4));
        let half = v(0.18, 0.8, 0.18);
        let body = self.body(Body {
            bounce: TAME,
            ..Body::new(Shape::Cuboid(half), v(0.0, 0.91, 0.0)).density(1.0)
        });
        let mut form = Form::default();
        let hull = [
            (0.0, -0.66),
            (0.13, -0.66),
            (0.2, -0.45),
            (0.22, 0.0),
            (0.19, 0.35),
        ];
        form.lathe(Vec3::ZERO, flat, &hull, 24, CREAM);
        let nose = [(0.19, 0.35), (0.13, 0.6), (0.05, 0.77), (0.0, 0.81)];
        form.lathe(Vec3::ZERO, flat, &nose, 24, RED);
        let jet = [(0.0, -0.78), (0.15, -0.78), (0.1, -0.66)];
        form.lathe(Vec3::ZERO, flat, &jet, 18, INK);
        form.ball(v(0.0, 0.12, 0.17), v(0.11, 0.11, 0.07), 0x5f_c4_f0);
        for k in 0..4 {
            let turn = Quat::from_rotation_y(k as f32 * FRAC_PI_2 + 0.785);
            let fin = [
                Vec2::new(0.16, -0.62),
                Vec2::new(0.42, -0.8),
                Vec2::new(0.42, -0.55),
                Vec2::new(0.18, -0.2),
            ];
            let mut one = Form::default();
            one.slab(&fin, -0.025, 0.025, RED);
            form.take(&one, Vec3::ZERO, turn, 1.0);
        }
        self.ride(body, form);
        let fuse = v(-0.5 * side, 0.32, 0.0);
        let mut cord = Form::default();
        cord.bar(
            v(-0.1 * side, 0.18, 0.0),
            v(-0.32 * side, 0.2, 0.0),
            0.022,
            CREAM,
        );
        cord.bar(v(-0.32 * side, 0.2, 0.0), fuse, 0.022, CREAM);
        let cord = self.show(cord, Vec3::ZERO, flat);
        let mut spark = Form::default();
        spark.ball(Vec3::ZERO, Vec3::splat(0.08), FLAME);
        let spark = self.show(spark, fuse, flat);
        let mut flame = Form::default();
        let outline = [
            (0.0, -1.2),
            (0.06, -0.9),
            (0.15, -0.35),
            (0.11, 0.0),
            (0.0, 0.0),
        ];
        flame.lathe(v(0.0, -0.76, 0.0), flat, &outline, 14, FLAME);
        let flame = self.ride(body, flame);
        for glow in [spark, flame] {
            self.models[glow].paint = Paint::Glow;
            self.models[glow].hidden = true;
        }
        let at = self.at;
        self.device(Does::Rocket {
            body,
            fuse: [at + fuse, at + v(-0.1 * side, 0.18, 0.0)],
            looks: [cord, spark, flame],
            from: at.y + 0.91,
            lit: None,
        });
    }

    fn pins(&mut self, turn: u8) {
        let trim = self.trim();
        let way = [Vec3::NEG_Y, Vec3::X, Vec3::NEG_X][usize::from(turn % 3)];
        let lie = Quat::from_rotation_arc(Vec3::Y, way);
        self.block(v(0.7, 0.05, DEEP), way * 0.05, lie, trim);
        for x in 0..5_u8 {
            for z in 0..3_u8 {
                let at = lie * v(f32::from(x) * 0.29 - 0.58, 0.09, f32::from(z) * 0.34 - 0.34);
                self.skin
                    .lathe(at, lie, &[(0.05, 0.0), (0.0, 0.26)], 8, 0xe3_e8_ef);
            }
        }
        let at = self.at + way * 0.2;
        self.device(Does::Pins {
            at,
            half: (lie * v(0.68, 0.16, DEEP)).abs(),
        });
    }

    fn hang(&mut self, rope: f32) {
        let trim = self.trim();
        let hook = self.solid(v(0.05, 0.05, 0.05), Vec3::ZERO, Quat::IDENTITY);
        self.skin
            .bar(v(0.0, 0.0, -DEEP - 0.1), v(0.0, 0.0, 0.1), 0.06, trim);
        self.bolt(v(0.0, 0.0, 0.1));
        let ball = self.ball(Kind::Iron, v(0.0, -rope, 0.0));
        let joint = self.recipe.joints.len();
        self.joint(hook, ball, Vec3::ZERO);
        let cord = self.cords.len();
        self.cords.push(Cord {
            ends: [(None, self.at), (Some(ball), v(0.0, 0.22, 0.0))],
            cut: false,
        });
        self.device(Does::Hang {
            hook: self.at,
            ball,
            joint,
            cord,
            burnt: 0.0,
        });
    }
}

/// How far apart the ribs of a conveyor are.
pub const RIB: f32 = 0.25;

/// A box without a lid, with a rim in another color.
fn tub(half: Vec3, wall: f32, wood: u32, trim: u32) -> Form {
    let mut form = Form::default();
    let flat = Quat::IDENTITY;
    let thick = wall / 2.0;
    form.block(
        v(0.0, thick - half.y, 0.0),
        v(half.x, thick, half.z),
        flat,
        wood,
    );
    for side in [-1.0, 1.0] {
        let at = v(side * (half.x - thick), 0.0, 0.0);
        form.block(at, v(thick, half.y, half.z), flat, trim);
        let at = v(0.0, 0.0, side * (half.z - thick));
        form.block(at, v(half.x, half.y, thick), flat, trim);
    }
    form
}

/// A box as the levels need it for the frame of the board.
pub fn frame(make: &mut Maker, half: Vec3, at: Vec3) {
    make.at = Vec3::ZERO;
    make.solid(half, at, Quat::IDENTITY);
}
