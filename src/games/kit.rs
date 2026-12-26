//! What the building games share: the parts, the plan they are put together on with one finger,
//! and the joints that hold them once they are let loose.

use bevy::math::{IVec3, Quat, Vec2, Vec3};

use super::{Field, Key, Tip, Touch};
use crate::{
    camera::Camera,
    scene::{
        BRASS, Body, GLASS, GRASS, HULL, Joint, KEG, LAMP, PALE, RED, RUBBER, Recipe, STEEL, STONE,
        Shape, Trim, UNSEEN, WOOD, Weld,
    },
    sim::Ray,
};

/// What the plate to build on is painted in.
const SLATE: u8 = HULL;
/// The grid, in meters. Every part is a whole number of these long, wide and high.
pub const GRID: f32 = 0.25;
/// Bodies are this much smaller all around, so that those that only meet at an edge do not catch
/// on each other.
const GAP: f32 = 0.005;
/// How far above the finger a part is held, in points, and how far the finger goes until it is.
const LIFT: f32 = 62.0;
const RISE: f32 = 70.0;
/// How near a finger must land to the chosen part to move it, in points.
const NEARBY: f32 = 48.0;
/// The highest anything may reach, in grid steps.
const TALLEST: i32 = 24;
/// How many changes can be taken back.
const MEMORY: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Block,
    Beam,
    Post,
    Plank,
    Wall,
    Wedge,
    Wheel,
    /// A wheel with a motor.
    Drive,
    Hinge,
    /// Turns what stands on its shaft.
    Motor,
    Piston,
    Spring,
    /// Pushes away from its nozzle.
    Jet,
    Balloon,
    Rope,
    Bomb,
    /// Lies loose, to be thrown about.
    Ball,
    Globe,
    Figure,
}

/// What a part is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Wood,
    Stone,
    Steel,
}

impl Stuff {
    pub const ALL: [Self; 3] = [Self::Wood, Self::Stone, Self::Steel];

    pub fn name(self) -> &'static str {
        match self {
            Self::Wood => "Wood",
            Self::Stone => "Stone",
            Self::Steel => "Steel",
        }
    }

    pub fn color(self) -> u8 {
        match self {
            Self::Wood => WOOD,
            Self::Stone => STONE,
            Self::Steel => STEEL,
        }
    }

    /// In tonnes a cubic meter. Steel parts are hollow.
    fn density(self) -> f32 {
        match self {
            Self::Wood => 0.5,
            Self::Stone => 2.2,
            Self::Steel => 2.6,
        }
    }

    /// What a cubic meter of it costs.
    fn price(self) -> f32 {
        match self {
            Self::Wood => 12.0,
            Self::Stone => 16.0,
            Self::Steel => 40.0,
        }
    }

    /// What a joint bears before it tears open, and before it shears off, in kilonewtons a square
    /// meter.
    fn strength(self) -> (f32, f32) {
        match self {
            Self::Wood => (900.0, 450.0),
            Self::Stone => (240.0, 300.0),
            Self::Steel => (5200.0, 2600.0),
        }
    }
}

/// How a face of a part holds on to what touches it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Weld,
    /// Turns about this axis, through the middle of the part.
    Turn(Vec3),
    /// Turns any way about the middle of the face.
    Ball,
}

/// A rectangle on the outside of a part, in half grid steps.
#[derive(Clone, Copy, Debug)]
struct Face {
    /// Straight out of the part.
    way: IVec3,
    low: IVec3,
    high: IVec3,
    /// Which of the part's bodies it is on.
    body: usize,
    hold: Hold,
}

impl Kind {
    pub const SHAPES: [Self; 6] = [
        Self::Block,
        Self::Beam,
        Self::Post,
        Self::Plank,
        Self::Wall,
        Self::Wedge,
    ];
    const ALL: [(Self, &'static str); 19] = [
        (Self::Block, "Block"),
        (Self::Beam, "Beam"),
        (Self::Post, "Post"),
        (Self::Plank, "Plank"),
        (Self::Wall, "Wall"),
        (Self::Wedge, "Wedge"),
        (Self::Wheel, "Wheel"),
        (Self::Drive, "Drive"),
        (Self::Hinge, "Hinge"),
        (Self::Motor, "Motor"),
        (Self::Piston, "Piston"),
        (Self::Spring, "Spring"),
        (Self::Jet, "Jet"),
        (Self::Balloon, "Balloon"),
        (Self::Rope, "Rope"),
        (Self::Bomb, "Bomb"),
        (Self::Ball, "Ball"),
        (Self::Globe, "Globe"),
        (Self::Figure, "Figure"),
    ];

    pub fn name(self) -> &'static str {
        let mut all = Self::ALL.into_iter();
        all.find(|(kind, _)| *kind == self)
            .map_or("", |(_, name)| name)
    }

    /// Whether it comes in wood, stone and steel.
    pub fn plain(self) -> bool {
        Self::SHAPES.contains(&self)
    }

    /// What the player keeps from harm, which belongs to a level and cannot be deleted.
    pub fn ward(self) -> bool {
        matches!(self, Self::Globe | Self::Figure)
    }

    /// In grid steps, before it is turned.
    fn size(self) -> IVec3 {
        let [x, y, z] = match self {
            Self::Block | Self::Wedge | Self::Balloon => [4, 4, 4],
            Self::Beam => [12, 2, 2],
            Self::Post => [2, 8, 2],
            Self::Plank => [12, 1, 4],
            Self::Wall => [8, 8, 1],
            Self::Wheel | Self::Drive => [4, 4, 2],
            Self::Hinge | Self::Motor | Self::Bomb | Self::Ball | Self::Globe => [2, 2, 2],
            Self::Piston | Self::Spring | Self::Figure | Self::Jet => [2, 4, 2],
            Self::Rope => [1, 8, 1],
        };
        IVec3::new(x, y, z)
    }

    /// The ways to set it down. Each can face four ways besides.
    fn stances(self) -> Vec<Quat> {
        use std::f32::consts::FRAC_PI_2;
        let (over, side) = (
            |k: u8| Quat::from_rotation_x(FRAC_PI_2 * f32::from(k)),
            Quat::from_rotation_z(FRAC_PI_2),
        );
        match self {
            Self::Block | Self::Balloon | Self::Globe | Self::Figure | Self::Bomb | Self::Ball => {
                vec![Quat::IDENTITY]
            }
            Self::Beam | Self::Post | Self::Rope => vec![Quat::IDENTITY, side],
            Self::Plank => vec![Quat::IDENTITY, over(1), side],
            Self::Wall | Self::Wheel | Self::Drive => vec![Quat::IDENTITY, over(1)],
            Self::Hinge => vec![over(0), over(1), over(2), over(3), side * over(1)],
            _ => (0..4).map(over).collect(),
        }
    }

    /// In cubic meters.
    fn volume(self) -> f32 {
        let all = self.size().as_vec3() * GRID;
        let share = if self == Self::Wedge { 0.5 } else { 1.0 };
        all.x * all.y * all.z * share
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: Kind,
    pub stuff: Stuff,
    pub stance: u8,
    /// Quarter turns about the vertical.
    pub yaw: u8,
    /// Its lowest corner, in grid steps.
    pub low: IVec3,
}

/// One body of a part, as it lies before the part is turned.
struct Piece {
    shape: Shape,
    at: Vec3,
    turn: Quat,
    color: u8,
    density: f32,
}

impl Part {
    pub fn new(kind: Kind, stuff: Stuff, low: [i32; 3]) -> Self {
        Self {
            kind,
            stuff,
            stance: 0,
            yaw: 0,
            low: IVec3::from(low),
        }
    }

    /// The same set down another way.
    pub fn posed(mut self, stance: u8, yaw: u8) -> Self {
        (self.stance, self.yaw) = (stance, yaw);
        self
    }

    pub fn turn(self) -> Quat {
        let stances = self.kind.stances();
        let quarter = std::f32::consts::FRAC_PI_2 * f32::from(self.yaw % 4);
        Quat::from_rotation_y(quarter) * stances[usize::from(self.stance) % stances.len()]
    }

    /// In grid steps, as it lies.
    pub fn size(self) -> IVec3 {
        spun(self.turn(), self.kind.size()).abs()
    }

    pub fn high(self) -> IVec3 {
        self.low + self.size()
    }

    pub fn middle(self) -> Vec3 {
        (self.low.as_vec3() + self.size().as_vec3() / 2.0) * GRID
    }

    pub fn price(self) -> u32 {
        if !self.kind.plain() {
            return 0;
        }
        (self.kind.volume() * self.stuff.price()).round().max(1.0) as u32
    }

    fn meets(self, other: Self) -> bool {
        self.low.cmplt(other.high()).all() && other.low.cmplt(self.high()).all()
    }

    /// Whether one lies over the other, seen from above.
    fn covers(self, other: Self) -> bool {
        let (a, b) = (self.high(), other.high());
        self.low.x < b.x && other.low.x < a.x && self.low.z < b.z && other.low.z < a.z
    }

    /// The outside of it, where others can hold on.
    fn faces(self) -> Vec<Face> {
        let half = self.kind.size();
        let side = |way: IVec3, body: usize, hold: Hold| {
            // From one corner of the box to the other, flat at the end that `way` points to.
            let flat = way * half;
            let rest = (IVec3::ONE - way.abs()) * half;
            Face {
                way,
                low: flat - rest,
                high: flat + rest,
                body,
                hold,
            }
        };
        let six = [
            IVec3::Y,
            IVec3::NEG_Y,
            IVec3::X,
            IVec3::NEG_X,
            IVec3::Z,
            IVec3::NEG_Z,
        ];
        let turn = self.turn();
        let all: Vec<Face> = match self.kind {
            Kind::Wedge => {
                let mut faces = vec![
                    side(IVec3::NEG_Y, 0, Hold::Weld),
                    side(IVec3::NEG_Z, 0, Hold::Weld),
                ];
                for way in [IVec3::X, IVec3::NEG_X] {
                    // The square inside the triangle.
                    let mut face = side(way, 0, Hold::Weld);
                    (face.high.y, face.high.z) = (0, 0);
                    faces.push(face);
                }
                faces
            }
            Kind::Wheel | Kind::Drive => [IVec3::Z, IVec3::NEG_Z]
                .map(|way| side(way, 0, Hold::Turn(turn * Vec3::Z)))
                .to_vec(),
            Kind::Hinge => six
                .map(|way| match way {
                    IVec3::NEG_Y => side(way, 0, Hold::Weld),
                    _ => side(way, 0, Hold::Turn(turn * Vec3::X)),
                })
                .to_vec(),
            Kind::Motor => six
                .map(|way| match way {
                    IVec3::Y => side(way, 0, Hold::Turn(turn * Vec3::Y)),
                    _ => side(way, 0, Hold::Weld),
                })
                .to_vec(),
            Kind::Piston | Kind::Spring => six
                .map(|way| side(way, usize::from(way == IVec3::Y), Hold::Weld))
                .to_vec(),
            Kind::Jet => six[..1]
                .iter()
                .chain(&six[2..])
                .map(|&way| side(way, 0, Hold::Weld))
                .collect(),
            Kind::Balloon => vec![side(IVec3::NEG_Y, 0, Hold::Ball)],
            Kind::Rope => vec![
                side(IVec3::NEG_Y, 0, Hold::Ball),
                side(IVec3::Y, LINKS - 1, Hold::Ball),
            ],
            Kind::Ball | Kind::Globe | Kind::Figure => Vec::new(),
            _ => six.map(|way| side(way, 0, Hold::Weld)).to_vec(),
        };
        let middle = self.low * 2 + self.size();
        all.into_iter()
            .map(|face| {
                let (a, b) = (spun(turn, face.low), spun(turn, face.high));
                Face {
                    way: spun(turn, face.way),
                    low: middle + a.min(b),
                    high: middle + a.max(b),
                    ..face
                }
            })
            .collect()
    }

    fn pieces(self) -> Vec<Piece> {
        let half = self.kind.size().as_vec3() * GRID / 2.0;
        let slim = half - Vec3::splat(GAP);
        let one = |shape: Shape, color: u8, density: f32| {
            vec![Piece {
                shape,
                at: Vec3::ZERO,
                turn: Quat::IDENTITY,
                color,
                density,
            }]
        };
        match self.kind {
            Kind::Wedge => one(Shape::Wedge(slim), self.stuff.color(), self.stuff.density()),
            // A little narrower, so that it does not rub on what it is mounted on.
            Kind::Wheel | Kind::Drive => one(Shape::Drum(half.z - 0.04, half.x), RUBBER, 0.6),
            Kind::Hinge => one(Shape::Cuboid(slim), BRASS, 2.0),
            Kind::Motor => one(Shape::Cuboid(slim), HULL, 2.0),
            Kind::Jet => one(Shape::Cuboid(slim), PALE, 1.2),
            Kind::Balloon => one(Shape::Ball(half.x - GAP), RED, 0.05),
            Kind::Bomb => one(Shape::Cuboid(slim), KEG, 0.8),
            Kind::Ball => one(Shape::Ball(half.x - GAP), HULL, 3.0),
            // Something solid to stand on, with the model over it.
            Kind::Globe => one(Shape::Cuboid(slim), UNSEEN, 0.6),
            Kind::Figure => one(Shape::Cuboid(slim), UNSEEN, 0.6),
            Kind::Piston | Kind::Spring => {
                let (barrel, head) = (half.y - HEAD, HEAD);
                vec![
                    Piece {
                        shape: Shape::Cuboid(Vec3::new(slim.x, barrel - GAP, slim.z)),
                        at: Vec3::NEG_Y * head,
                        turn: Quat::IDENTITY,
                        color: HULL,
                        density: 1.6,
                    },
                    Piece {
                        shape: Shape::Cuboid(Vec3::new(slim.x, head - GAP, slim.z)),
                        at: Vec3::Y * barrel,
                        turn: Quat::IDENTITY,
                        color: BRASS,
                        density: 4.0,
                    },
                ]
            }
            Kind::Rope => {
                let long = half.y / LINKS as f32;
                (0..LINKS)
                    .map(|k| Piece {
                        shape: Shape::Capsule(long - ROPE, ROPE),
                        at: Vec3::Y * ((2 * k + 1) as f32 * long - half.y),
                        turn: Quat::IDENTITY,
                        color: BRASS,
                        density: 4.0,
                    })
                    .collect()
            }
            _ => one(
                Shape::Cuboid(slim),
                self.stuff.color(),
                self.stuff.density(),
            ),
        }
    }

    /// What it wears over its bodies, whose first is `body`.
    fn trims(self, body: usize) -> Vec<Trim> {
        let part = |at: [f32; 3], half: [f32; 3], color: u8| {
            Trim::new(body, Vec3::from(at), Vec3::from(half), color)
        };
        let ball = |at: [f32; 3], r: f32, color: u8| Trim {
            round: true,
            ..part(at, [r; 3], color)
        };
        match self.kind {
            Kind::Wheel | Kind::Drive => {
                let hub = if self.kind == Kind::Drive { LAMP } else { PALE };
                vec![
                    part([0.0; 3], [0.34, 0.07, 0.225], hub),
                    part([0.0; 3], [0.07, 0.34, 0.225], hub),
                    part([0.0; 3], [0.13, 0.13, 0.235], STEEL),
                ]
            }
            Kind::Hinge => vec![
                part([0.0, -0.2, 0.0], [0.252, 0.05, 0.252], STEEL),
                part([0.0, 0.0, 0.0], [0.27, 0.09, 0.09], RUBBER),
            ],
            Kind::Motor => vec![
                part([0.0, -0.05, 0.0], [0.256, 0.05, 0.256], LAMP),
                part([0.0, 0.21, 0.0], [0.13, 0.045, 0.13], STEEL),
            ],
            Kind::Jet => vec![
                part([0.0, 0.1, 0.0], [0.254, 0.06, 0.254], RED),
                part([0.0, -0.44, 0.0], [0.2, 0.065, 0.2], RUBBER),
            ],
            Kind::Balloon => vec![part([0.0, -0.47, 0.0], [0.06, 0.03, 0.06], PALE)],
            Kind::Bomb => vec![
                part([0.0, 0.13, 0.0], [0.254, 0.035, 0.254], RUBBER),
                part([0.0, -0.13, 0.0], [0.254, 0.035, 0.254], RUBBER),
                part([0.0, 0.25, 0.0], [0.05, 0.02, 0.05], RED),
            ],
            Kind::Piston | Kind::Spring => {
                let color = if self.kind == Kind::Spring {
                    LAMP
                } else {
                    PALE
                };
                let mut rod = part([0.0, -0.42, 0.0], [0.09, 0.4, 0.09], color);
                rod.body = body + 1;
                vec![rod, part([0.0, 0.1, 0.0], [0.254, 0.04, 0.254], STEEL)]
            }
            Kind::Globe => vec![
                part([0.0, -0.21, 0.0], [0.2, 0.04, 0.2], BRASS),
                part([0.0, -0.15, 0.0], [0.13, 0.03, 0.13], BRASS),
                ball([0.0, 0.05, 0.0], 0.2, GLASS),
                ball([0.0, 0.05, 0.0], 0.13, 5),
            ],
            Kind::Figure => vec![
                part([-0.08, -0.36, 0.0], [0.06, 0.14, 0.07], HULL),
                part([0.08, -0.36, 0.0], [0.06, 0.14, 0.07], HULL),
                part([0.0, -0.06, 0.0], [0.16, 0.18, 0.1], RED),
                part([-0.2, -0.05, 0.0], [0.04, 0.16, 0.06], RED),
                part([0.2, -0.05, 0.0], [0.04, 0.16, 0.06], RED),
                ball([0.0, 0.26, 0.0], 0.14, PALE),
                part([0.0, 0.38, 0.0], [0.15, 0.03, 0.15], 2),
                part([0.0, 0.42, 0.0], [0.09, 0.05, 0.09], 2),
            ],
            _ => Vec::new(),
        }
    }
}

/// Half as thick as the head of a piston, in meters.
const HEAD: f32 = 0.0625;
/// How far a piston reaches, in meters.
pub const STROKE: f32 = 0.8;
/// How many links a rope has, and half as thick as it is.
const LINKS: usize = 4;
const ROPE: f32 = 0.06;

fn spun(turn: Quat, by: IVec3) -> IVec3 {
    (turn * by.as_vec3()).round().as_ivec3()
}

/// Where two parts are welded.
#[derive(Clone, Copy, Debug)]
pub struct Seam {
    pub joint: usize,
    /// The two bodies.
    pub ends: [usize; 2],
    /// Where the middle of it is, from the first body.
    at: Vec3,
    /// How the first body was turned at the start.
    turn: Quat,
    /// From the first body to the second.
    way: Vec3,
    /// Half as wide as it is along each axis, in meters.
    half: Vec3,
    strength: (f32, f32),
    /// How near it is to breaking, up to 1.
    pub load: f32,
}

/// A joint that turns or slides.
#[derive(Clone, Copy, Debug)]
pub struct Pivot {
    pub joint: usize,
    /// The part it belongs to.
    pub part: usize,
    /// The bodies: what it is mounted on, and what moves.
    pub ends: [usize; 2],
    pub axis: Vec3,
}

/// What became of the parts in the scene.
pub struct Laid {
    /// The first body of each part, and how many it has.
    pub bodies: Vec<(usize, usize)>,
    pub seams: Vec<Seam>,
    pub pivots: Vec<Pivot>,
    /// The first weld that broke: where it was.
    pub first: Option<Vec3>,
    /// Seconds since all was let loose.
    age: f32,
    /// How much more the welds bear than they would.
    pub tough: f32,
}

impl Default for Laid {
    fn default() -> Self {
        Self {
            bodies: Vec::new(),
            seams: Vec::new(),
            pivots: Vec::new(),
            first: None,
            age: 0.0,
            tough: 1.0,
        }
    }
}

/// How long everything may settle before anything breaks, in seconds.
const SETTLE: f32 = 0.8;
/// How long a weld must be pulled too hard to break, in seconds.
const STRAIN: f32 = 0.035;

/// Puts the parts into the scene, fixed as planned, or loose and joined where they touch. What
/// else has joints must be in the recipe already.
pub fn lay(parts: &[Part], recipe: &mut Recipe, loose: bool) -> Laid {
    let mut laid = Laid::default();
    for part in parts {
        let first = recipe.bodies.len();
        let (middle, turn) = (part.middle(), part.turn());
        for piece in part.pieces() {
            let mut body = Body::new(piece.shape, middle + turn * piece.at);
            body.turn = turn * piece.turn;
            body.color = piece.color;
            body.density = piece.density;
            body.fixed = !loose;
            body.bounce = Some(0.05);
            if part.kind.ward() {
                // It stands firm on its base.
                body.ballast = part.kind.size().y as f32 * GRID / 2.0 * 0.7;
            }
            if part.kind == Kind::Balloon {
                body.drag = 0.6;
            }
            if matches!(part.kind, Kind::Wheel | Kind::Drive) {
                body.grip = 1.6;
            }
            recipe.bodies.push(body);
        }
        recipe.trims.extend(part.trims(first));
        laid.bodies.push((first, recipe.bodies.len() - first));
    }
    if !loose {
        return laid;
    }
    let mut welds = Vec::new();
    for (k, part) in parts.iter().enumerate() {
        inner(*part, k, recipe, &mut laid);
        for other in 0..k {
            join(parts, [other, k], recipe, &mut laid, &mut welds);
        }
    }
    let bars: Vec<[Vec<usize>; 2]> = parts
        .iter()
        .enumerate()
        .filter_map(|(k, part)| sides(part.kind, k, &welds, &laid))
        .collect();
    welds.retain(|(weld, _)| {
        // What a hinge or a piston moves would be stuck to what that is mounted on.
        !bars.iter().any(|[still, moved]| {
            let across = |a: usize, b: usize| still.contains(&a) && moved.contains(&b);
            across(weld.a, weld.b) || across(weld.b, weld.a)
        })
    });
    for (weld, seam) in welds {
        laid.seams.push(Seam {
            joint: recipe.joints.len() + recipe.welds.len(),
            ..seam
        });
        recipe.welds.push(weld);
    }
    laid
}

pub fn plain(a: usize, b: usize, anchor: Vec3) -> Joint {
    Joint {
        a,
        b,
        anchor,
        limits: None,
        slide: None,
        axis: None,
        hold: 0.0,
    }
}

/// The bodies that a part which moves others is mounted on, and those that it moves.
fn sides(kind: Kind, k: usize, welds: &[(Weld, Seam)], laid: &Laid) -> Option<[Vec<usize>; 2]> {
    let (first, count) = laid.bodies[k];
    let held = |body: usize| {
        let ends = welds.iter().filter_map(move |(weld, _)| match body {
            _ if weld.a == body => Some(weld.b),
            _ if weld.b == body => Some(weld.a),
            _ => None,
        });
        ends.collect::<Vec<_>>()
    };
    match kind {
        Kind::Hinge | Kind::Motor => {
            let turned = laid.pivots.iter().filter(|pivot| pivot.part == k);
            Some([held(first), turned.map(|pivot| pivot.ends[1]).collect()])
        }
        Kind::Piston | Kind::Spring => Some([held(first), held(first + count - 1)]),
        _ => None,
    }
}

/// The joints between the bodies of one part.
fn inner(part: Part, k: usize, recipe: &mut Recipe, laid: &mut Laid) {
    let first = laid.bodies[k].0;
    match part.kind {
        Kind::Piston | Kind::Spring => {
            let axis = part.turn() * Vec3::Y;
            let at = recipe.bodies[first + 1].at;
            laid.pivots.push(Pivot {
                joint: recipe.joints.len(),
                part: k,
                ends: [first, first + 1],
                axis,
            });
            recipe.joints.push(Joint {
                slide: Some(axis),
                limits: Some((0.0, STROKE)),
                hold: 1.0,
                ..plain(first, first + 1, at)
            });
        }
        Kind::Rope => {
            for link in first..first + LINKS - 1 {
                let at = (recipe.bodies[link].at + recipe.bodies[link + 1].at) / 2.0;
                recipe.joints.push(plain(link, link + 1, at));
            }
        }
        _ => {}
    }
}

/// Joins two parts wherever they touch.
fn join(
    parts: &[Part],
    [a, b]: [usize; 2],
    recipe: &mut Recipe,
    laid: &mut Laid,
    welds: &mut Vec<(Weld, Seam)>,
) {
    let (one, two) = (parts[a], parts[b]);
    // Neither touches the other if there is a step between them.
    let (low, high) = (one.low.max(two.low), one.high().min(two.high()));
    if low.cmpgt(high).any() {
        return;
    }
    let others = two.faces();
    // The bodies that turn or hang on each other already.
    let mut linked: Vec<[usize; 2]> = Vec::new();
    for face in one.faces() {
        for other in &others {
            if face.way != -other.way {
                continue;
            }
            let (low, high) = (face.low.max(other.low), face.high.min(other.high));
            let across = IVec3::ONE - face.way.abs();
            // Flat along the way they face, and wide along the rest.
            if low.cmpgt(high).any()
                || ((high - low) * across)
                    .cmple(IVec3::ZERO)
                    .bitmask()
                    .count_ones()
                    > 1
            {
                continue;
            }
            let ends = [laid.bodies[a].0 + face.body, laid.bodies[b].0 + other.body];
            let half = (high - low).as_vec3() * GRID / 4.0;
            let at = (low + high).as_vec3() * GRID / 4.0;
            let way = face.way.as_vec3();
            match (face.hold, other.hold) {
                (Hold::Ball, _) | (_, Hold::Ball) => {
                    recipe.joints.push(plain(ends[0], ends[1], at));
                }
                (Hold::Turn(axis), _) | (_, Hold::Turn(axis)) => {
                    if linked.contains(&ends) {
                        continue;
                    }
                    linked.push(ends);
                    let own = matches!(face.hold, Hold::Turn(_));
                    let part = if own { a } else { b };
                    // A wheel turns itself, and the rest turn what they touch.
                    let rolls = matches!(parts[part].kind, Kind::Wheel | Kind::Drive);
                    let ends = if own == rolls {
                        [ends[1], ends[0]]
                    } else {
                        ends
                    };
                    let hold = match parts[part].kind {
                        Kind::Drive | Kind::Motor => 1.0,
                        _ => 0.0,
                    };
                    laid.pivots.push(Pivot {
                        joint: recipe.joints.len(),
                        part,
                        ends,
                        axis,
                    });
                    recipe.joints.push(Joint {
                        axis: Some(axis),
                        hold,
                        ..plain(ends[0], ends[1], parts[part].middle())
                    });
                }
                (Hold::Weld, Hold::Weld) => {
                    let bodies = &recipe.bodies;
                    // Whatever is not plain is bolted right through what it sits on.
                    let bolted = !one.kind.plain() || !two.kind.plain();
                    let [first, second] = [one, two].map(|part| {
                        let stuff = if bolted { Stuff::Steel } else { part.stuff };
                        stuff.strength()
                    });
                    let turn = bodies[ends[0]].turn;
                    let seam = Seam {
                        joint: 0,
                        ends,
                        at: turn.inverse() * (at - bodies[ends[0]].at),
                        turn,
                        way,
                        half,
                        strength: (first.0.min(second.0), first.1.min(second.1)),
                        load: 0.0,
                    };
                    let [a, b] = ends;
                    welds.push((Weld { a, b, at }, seam));
                }
            }
        }
    }
}

impl Seam {
    /// How much of what it bears `force` and `torque` on its second body ask of it.
    fn asked(&self, force: Vec3, torque: Vec3) -> f32 {
        let wide = self.half * 2.0;
        let across = |axis: Vec3| wide.dot(axis);
        // The two axes that lie in it.
        let u = if self.way.x.abs() > 0.5 {
            Vec3::Y
        } else {
            Vec3::X
        };
        let v = self.way.cross(u).abs();
        let area = across(u) * across(v);
        let squeeze = force.dot(self.way);
        let shear = (force - self.way * squeeze).length() / area;
        // A torque about one axis opens it along the other.
        let bend = torque.dot(u).abs() * 6.0 / (across(u) * across(v).powi(2))
            + torque.dot(v).abs() * 6.0 / (across(v) * across(u).powi(2));
        let twist = torque.dot(self.way).abs() * 4.0 / (area * across(u).min(across(v)));
        let (tears, shears) = self.strength;
        // What presses it together must be overcome first, and adds friction.
        let open = (bend - squeeze / area).max(0.0) / tears;
        let slide = (shear + twist) / (shears + 0.5 * squeeze.max(0.0) / area);
        open.max(slide)
    }
}

impl Laid {
    /// Breaks the welds that are pulled too hard. Gives where the ones were that did.
    pub fn strain(&mut self, field: &mut Field, dt: f32) -> Vec<Vec3> {
        let share = 1.0 - (-dt / STRAIN).exp();
        self.age += dt;
        let settled = self.age > SETTLE;
        let mut broken = Vec::new();
        let world = &mut *field.world;
        self.seams.retain_mut(|seam| {
            let (at, turn) = world.pose(seam.ends[0]);
            let back = (turn * seam.turn.inverse()).inverse();
            let (force, torque) = world.strain(seam.joint);
            let load = seam.asked(back * force, back * torque) / self.tough;
            // One figure gone wild must not break it alone.
            seam.load += (load.min(12.0) - seam.load) * share;
            if seam.load < 1.0 || !settled {
                return true;
            }
            world.cut(seam.joint);
            broken.push(at + turn * seam.at);
            false
        });
        if self.first.is_none() {
            self.first = broken.first().copied();
        }
        broken
    }
}

/// A change of speed that is no blow, in m/s.
const NUDGE: f32 = 0.8;
/// How near something has to be to touch, in meters.
const TOUCH: f32 = 0.07;

/// The hardest blow that anything loose just dealt `body`, in tonnes times m/s. `before` is how
/// fast each body went one step ago, and `fell` what falling adds to that.
pub fn blow(field: &Field, body: usize, before: &[Vec3], fell: Vec3) -> f32 {
    let (at, turn) = field.world.pose(body);
    let half = field.bodies[body].shape.half_extents();
    let mut most = 0.0_f32;
    for (k, other) in field.bodies.iter().enumerate() {
        let Some(last) = before.get(k).filter(|_| !other.fixed && k != body) else {
            continue;
        };
        let now = field.world.velocity(k);
        let change = (now - *last).length().min((now - *last - fell).length());
        let dealt = change * weight(other);
        // What only leans on it or shifts a little hurts nobody.
        if change < NUDGE || dealt <= most {
            continue;
        }
        // From the place on this one that is nearest to the middle of the other.
        let (to, tilt) = field.world.pose(k);
        let near = at + turn * (turn.inverse() * (to - at)).clamp(-half, half);
        let off = tilt.inverse() * (near - to);
        let gap = match other.shape {
            Shape::Ball(r) | Shape::Rock(_, r) => off.length() - r,
            shape => {
                let reach = shape.half_extents();
                off.distance(off.clamp(-reach, reach))
            }
        };
        if gap < TOUCH {
            most = dealt;
        }
    }
    most
}

/// In tonnes.
pub fn weight(body: &Body) -> f32 {
    let volume = match body.shape {
        Shape::Ball(r) => 4.19 * r * r * r,
        Shape::Wedge(half) => half.element_product() * 4.0,
        Shape::Drum(half, r) => std::f32::consts::TAU * r * r * half,
        Shape::Capsule(half, r) => std::f32::consts::PI * r * r * (2.0 * half + 1.33 * r),
        _ => body.shape.half_extents().element_product() * 8.0,
    };
    volume * body.density
}

/// What a finger does to the chosen part.
struct Drag {
    /// From the finger to where the part was held at first, in points.
    from: Vec2,
    landed: Vec2,
    /// How far the finger went at most, in points.
    gone: f32,
    /// The plan before.
    before: Vec<Part>,
}

/// The plan, and the hand that changes it.
pub struct Bench {
    pub parts: Vec<Part>,
    pub chosen: Option<usize>,
    pub stuff: Stuff,
    /// How each kind was set down last, for the next one.
    stances: Vec<(Kind, u8, u8)>,
    past: Vec<Vec<Part>>,
    ahead: Vec<Vec<Part>>,
    /// Half as wide and as deep as the ground to build on, in grid steps.
    plot: (i32, i32),
    drag: Option<Drag>,
    /// Where the chosen part is drawn, on its way to where it goes.
    glide: Option<Vec3>,
    /// The parts changed, so the scene must be laid out afresh.
    pub changed: bool,
    /// The plan is worth keeping since it was last kept.
    pub fresh: bool,
    camera: Option<Camera>,
    /// The most that all of it may cost.
    pub limit: Option<u32>,
    /// What must be kept from harm stays where the level put it.
    pub pinned: bool,
    /// How near the eye stands as a share of the usual, and that and how far apart the fingers
    /// were when they began to pinch.
    pub near: f32,
    pinch: Option<(f32, f32)>,
    /// How far up the eye looks, in meters.
    look: f32,
    /// What the hand should feel.
    tick: f32,
}

/// How many lines show where the chosen part is, and how many of them are its edges.
const LINES: usize = 20;
const EDGES: usize = 12;

/// Lays out the ground, with a plate to build on. Gives the plate, whose top is at 0.
/// `sunk` is how far below that the grass is, in meters.
pub fn ground(plot: (i32, i32), sunk: f32, recipe: &mut Recipe) -> usize {
    let mut ground = Body::wall(
        Shape::Cuboid(Vec3::new(90.0, 0.5, 90.0)),
        Vec3::new(0.0, -0.5 - sunk, 0.0),
    );
    ground.color = GRASS;
    recipe.bodies.push(ground);
    for k in 0..LINES {
        let color = if k < EDGES { LAMP } else { PALE };
        let trim = Trim::new(0, Vec3::NEG_Y * 3.0, Vec3::ZERO, color);
        recipe.trims.push(trim);
    }
    let half = Vec3::new(plot.0 as f32, 0.0, plot.1 as f32) * GRID;
    let mut plate = Body::mover(
        Shape::Cuboid(half + Vec3::new(0.25, 0.25, 0.25)),
        Vec3::NEG_Y * 0.25,
    );
    plate.color = SLATE;
    plate.grip = 1.5;
    recipe.bodies.push(plate);
    // A line every meter.
    for (axis, reach) in [(0, plot.0), (2, plot.1)] {
        for k in (-reach..=reach).step_by(4) {
            let (mut at, mut long) = (Vec3::Y * 0.25, half);
            at[axis] = k as f32 * GRID;
            (long[axis], long.y) = (0.012, 0.004);
            recipe.trims.push(Trim::new(1, at, long, RUBBER));
        }
    }
    1
}

/// The buttons every building game has.
pub const TURN: usize = 1;
pub const TIP: usize = 2;
pub const DELETE: usize = 3;
pub const UNDO: usize = 4;
pub const REDO: usize = 5;
pub const UP: usize = 6;
pub const DOWN: usize = 7;
/// These are followed by one for each kind and each stuff.
const KINDS: usize = 100;
const STUFFS: usize = 200;

impl Bench {
    /// `plot` is half as wide and as deep as the ground to build on, in grid steps.
    pub fn new(parts: Vec<Part>, plot: (i32, i32)) -> Self {
        Self {
            parts,
            chosen: None,
            stuff: Stuff::Wood,
            stances: Vec::new(),
            past: Vec::new(),
            ahead: Vec::new(),
            plot,
            drag: None,
            glide: None,
            changed: false,
            fresh: false,
            camera: None,
            limit: None,
            pinned: false,
            near: 1.0,
            pinch: None,
            look: 0.0,
            tick: 0.0,
        }
    }

    /// What can still be spent.
    pub fn left(&self) -> u32 {
        self.limit.unwrap_or(u32::MAX).saturating_sub(self.cost())
    }

    /// Two fingers bring the eye nearer, or take it away.
    pub fn pinch(&mut self, at: &[Vec2]) {
        let [a, b] = at else {
            self.pinch = None;
            return;
        };
        let apart = a.distance(*b).max(20.0);
        let (from, near) = *self.pinch.get_or_insert((apart, self.near));
        self.near = (near * from / apart).clamp(0.45, 2.2);
    }

    /// How far up the eye should look. It holds still while a part is moved, or the part would
    /// slip from under the finger.
    pub fn look(&self) -> f32 {
        if self.drag.is_some() {
            self.look
        } else {
            (self.height() * 0.5 + 0.4).clamp(1.4, 2.6)
        }
    }

    pub fn cost(&self) -> u32 {
        self.parts.iter().map(|part| part.price()).sum()
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Whether the player put anything there.
    pub fn bare(&self) -> bool {
        self.parts.iter().all(|part| part.kind.ward())
    }

    /// The top of the highest part, in meters.
    pub fn height(&self) -> f32 {
        let tops = self.parts.iter().map(|part| part.high().y);
        tops.max().unwrap_or_default() as f32 * GRID
    }

    fn remember(&mut self, before: Vec<Part>) {
        if self.past.len() == MEMORY {
            self.past.remove(0);
        }
        self.past.push(before);
        self.ahead.clear();
        self.fresh = true;
    }

    /// Puts other parts in place of all of them.
    pub fn replace(&mut self, parts: Vec<Part>) {
        let before = std::mem::replace(&mut self.parts, parts);
        self.remember(before);
        self.chosen = None;
        self.changed = true;
    }

    fn inside(&self, part: Part) -> Part {
        let (size, mut part) = (part.size(), part);
        let (x, z) = self.plot;
        part.low.x = part.low.x.min(x - size.x).max(-x);
        part.low.z = part.low.z.min(z - size.z).max(-z);
        part.low.y = part.low.y.clamp(0, TALLEST - size.y);
        part
    }

    fn others(&self, own: Option<usize>) -> impl Iterator<Item = Part> + Clone {
        let all = self.parts.iter().enumerate();
        all.filter(move |(k, _)| Some(*k) != own)
            .map(|(_, part)| *part)
    }

    fn free(&self, part: Part, own: Option<usize>) -> bool {
        part.high().y <= TALLEST && !self.others(own).any(|other| part.meets(other))
    }

    /// Lifts a part until nothing is in its way.
    fn climb(&self, mut part: Part, own: Option<usize>) -> Part {
        while let Some(top) = self
            .others(own)
            .filter(|other| part.meets(*other))
            .map(|other| other.high().y)
            .max()
        {
            part.low.y = top;
        }
        part
    }

    /// The part around `at` on the level, on the grid. What it could stand on lets it line up
    /// with its middle and its edges too.
    fn around(&self, mut part: Part, at: Vec3, level: i32, near: impl Fn(Part) -> bool) -> Part {
        let size = part.size();
        for axis in [0, 2] {
            let wanted = at[axis] / GRID - size[axis] as f32 / 2.0;
            // Half a meter at a time, except for what is thinner than that.
            let step = if size[axis] % 2 == 0 { 2 } else { 1 };
            let mut best = (wanted / step as f32).round() as i32 * step;
            for other in self.parts.iter().filter(|other| near(**other)) {
                let (low, high) = (other.low[axis], other.high()[axis]);
                for to in [low, high - size[axis], (low + high - size[axis]) / 2] {
                    if (to as f32 - wanted).abs() < (best as f32 - wanted).abs() {
                        best = to;
                    }
                }
            }
            part.low[axis] = best;
        }
        part.low.y = level;
        self.inside(part)
    }

    /// Where the part goes whose middle a finger holds somewhere along `ray`.
    fn aim(&self, ray: Ray, part: Part, own: Option<usize>) -> Option<Part> {
        let mut hit: Option<(f32, IVec3, Part)> = None;
        for other in self.others(own) {
            if let Some((far, way)) = enters(ray, other)
                && hit.is_none_or(|(near, ..)| far < near)
            {
                hit = Some((far, way, other));
            }
        }
        let falls = ray.along.y < -0.01;
        let tall = part.size().y as f32 / 2.0;
        // Where its middle is once it stands on a level.
        let stands = |level: i32| {
            let far = ((level as f32 + tall) * GRID - ray.from.y) / ray.along.y;
            (falls && far > 0.0).then(|| ray.from + ray.along * far)
        };
        // On top of whatever it would stand on there, so that a beam can span a gap.
        let mut levels: Vec<i32> = self.others(own).map(|other| other.high().y).collect();
        levels.sort_unstable();
        levels.dedup();
        for level in levels.into_iter().rev() {
            let Some(at) = stands(level) else { continue };
            let near =
                |other: Part| Some(other) != own.map(|k| self.parts[k]) && other.high().y == level;
            let loose = self.around(part, at, level, |_| false);
            let there = self.around(part, at, level, |other| near(other) && other.covers(loose));
            let held = self
                .others(own)
                .any(|other| near(other) && other.covers(there));
            if held && self.free(there, own) {
                return Some(there);
            }
        }
        let there = match hit {
            Some((far, way, other)) if way.y == 0 => {
                // Flat against its side, about as high as the finger. The middle is some way in
                // front of that side.
                let deep = part.size().as_vec3().dot(way.abs().as_vec3()) * GRID / 2.0;
                let short = deep / ray.along.dot(way.as_vec3()).abs().max(0.2);
                let at = ray.from + ray.along * (far - short);
                let level = (at.y / GRID - tall).round() as i32;
                // What stands anywhere near the ground stands on it.
                let level = if part.kind.plain() && level < 2 {
                    0
                } else {
                    level.max(0)
                };
                let mut there = self.around(part, at, level, |near| near == other);
                let size = there.size();
                for axis in [0, 2] {
                    match way[axis] {
                        1 => there.low[axis] = other.high()[axis],
                        -1 => there.low[axis] = other.low[axis] - size[axis],
                        _ => {}
                    }
                }
                self.inside(there)
            }
            Some((far, _, other)) => {
                let at = ray.from + ray.along * far;
                self.around(part, at, other.high().y, |near| near == other)
            }
            None => self.around(part, stands(0)?, 0, |_| false),
        };
        let there = self.climb(there, own);
        self.free(there, own).then_some(there)
    }

    /// Adds a part near the last one, where it can be seen.
    pub fn add(&mut self, kind: Kind) {
        let mut part = Part::new(kind, self.stuff, [0, 0, 0]);
        if let Some((_, stance, yaw)) = self.stances.iter().find(|(known, ..)| *known == kind) {
            part = part.posed(*stance, *yaw);
        }
        let around = self.chosen.map(|k| self.parts[k].middle());
        let around = around.unwrap_or_default().with_y(0.0);
        let eye = self.camera.as_ref().and_then(Camera::eye);
        let toward = eye.map_or(Vec3::Z, |(eye, ..)| eye.with_y(0.0).normalize_or(Vec3::Z));
        let (x, z) = self.plot;
        let mut best: Option<(f32, Part)> = None;
        for across in (-x..=x).step_by(2) {
            for along in (-z..=z).step_by(2) {
                let at = Vec3::new(across as f32, 0.0, along as f32) * GRID;
                let there = self.around(part, at, 0, |_| false);
                // Nothing may hang over it, or it could not be seen.
                let hidden = self.others(None).any(|other| {
                    let (low, high) = (there.low.max(other.low), there.high().min(other.high()));
                    low.x < high.x && low.z < high.z
                });
                if hidden {
                    continue;
                }
                let off = there.middle().with_y(0.0) - around;
                let far = off.length() - 0.4 * off.dot(toward);
                if best.is_none_or(|(least, _)| far < least - 0.001) {
                    best = Some((far, there));
                }
            }
        }
        let there = match best {
            Some((_, there)) => there,
            // The ground is full, so it goes on top.
            None => self.climb(self.around(part, around, 0, |_| false), None),
        };
        if !self.free(there, None) || there.price() > self.left() {
            return;
        }
        let before = self.parts.clone();
        self.parts.push(there);
        self.remember(before);
        self.chosen = Some(self.parts.len() - 1);
        self.changed = true;
        self.tick = 0.25;
    }

    /// Changes the chosen part, if there is room for it that way.
    fn alter(&mut self, change: impl FnOnce(&mut Part)) {
        let Some(k) = self.chosen else { return };
        let old = self.parts[k];
        let mut part = old;
        change(&mut part);
        let level = part.low.y;
        let part = self.around(part, old.middle(), level, |_| false);
        let part = self.climb(part, Some(k));
        let dearer = part.price().saturating_sub(old.price());
        if part == old || !self.free(part, Some(k)) || dearer > self.left() {
            return;
        }
        let before = self.parts.clone();
        self.parts[k] = part;
        self.remember(before);
        self.note(part);
        // A part of another stuff looks another way.
        self.changed = true;
        self.tick = 0.2;
    }

    /// Moves the chosen part up or down by one step, past what is in its way.
    fn raise(&mut self, by: i32) {
        let Some(k) = self.chosen else { return };
        let old = self.parts[k];
        let mut part = old;
        part.low.y += by;
        while part.low.y >= 0 && part.high().y <= TALLEST && !self.free(part, Some(k)) {
            part.low.y += by;
        }
        if part.low.y < 0 || part.high().y > TALLEST {
            return;
        }
        let before = self.parts.clone();
        self.glide.get_or_insert(old.middle());
        self.parts[k] = part;
        self.remember(before);
        self.tick = 0.2;
    }

    /// Remembers how a kind was set down.
    fn note(&mut self, part: Part) {
        self.stances.retain(|(kind, ..)| *kind != part.kind);
        self.stances.push((part.kind, part.stance, part.yaw));
    }

    /// Does what a button of the kit says. False if it is none of them.
    pub fn strike(&mut self, key: usize) -> bool {
        match key {
            TURN => self.alter(|part| part.yaw = (part.yaw + 1) % 4),
            TIP => self.alter(|part| {
                part.stance = (part.stance + 1) % part.kind.stances().len() as u8;
            }),
            DELETE => match self.chosen {
                Some(k) if !self.parts[k].kind.ward() => {
                    let before = self.parts.clone();
                    self.parts.remove(k);
                    self.remember(before);
                    self.chosen = None;
                    self.changed = true;
                    self.tick = 0.2;
                }
                Some(_) => {}
                None => {
                    let wards = self.others(None).filter(|part| part.kind.ward());
                    let wards = wards.collect();
                    self.replace(wards);
                }
            },
            UP => self.raise(1),
            DOWN => self.raise(-1),
            UNDO => self.swap(true),
            REDO => self.swap(false),
            _ if (KINDS..KINDS + Kind::ALL.len()).contains(&key) => {
                self.add(Kind::ALL[key - KINDS].0);
            }
            _ if (STUFFS..STUFFS + Stuff::ALL.len()).contains(&key) => {
                self.stuff = Stuff::ALL[key - STUFFS];
                let stuff = self.stuff;
                self.alter(|part| {
                    if part.kind.plain() {
                        part.stuff = stuff;
                    }
                });
            }
            _ => return false,
        }
        true
    }

    /// Goes one change back, or on again.
    fn swap(&mut self, back: bool) {
        let (from, to) = if back {
            (&mut self.past, &mut self.ahead)
        } else {
            (&mut self.ahead, &mut self.past)
        };
        if let Some(parts) = from.pop() {
            to.push(std::mem::replace(&mut self.parts, parts));
            self.chosen = None;
            self.changed = true;
            self.fresh = true;
            self.tick = 0.2;
        }
    }

    /// The buttons that change the chosen part and take back changes. `lifts` adds those that
    /// move it up and down.
    pub fn edits(&self, lifts: bool) -> Vec<Key> {
        let live = |id: usize, label: &str, live: bool| Key {
            live,
            ..Key::new(id, label)
        };
        let undo = live(UNDO, "Undo", !self.past.is_empty());
        let Some(part) = self.chosen.map(|k| self.parts[k]) else {
            return vec![
                undo,
                live(REDO, "Redo", !self.ahead.is_empty()),
                live(DELETE, "Clear", !self.bare()),
            ];
        };
        let ward = part.kind.ward();
        // "Undo" stays where it is, and what is lost by mistake is last.
        let mut keys = vec![
            undo,
            live(TURN, "Turn", !ward),
            live(TIP, "Tip", part.kind.stances().len() > 1),
        ];
        if lifts {
            keys.push(live(UP, "Up", part.high().y < TALLEST));
            keys.push(live(DOWN, "Down", part.low.y > 0));
        }
        keys.push(live(DELETE, "Delete", !ward));
        keys
    }

    /// A button that adds a part.
    pub fn adds(&self, kind: Kind) -> Key {
        let at = Kind::ALL.iter().position(|(known, _)| *known == kind);
        let price = Part::new(kind, self.stuff, [0; 3]).price();
        Key {
            live: price <= self.left(),
            ..Key::new(KINDS + at.unwrap_or_default(), kind.name())
        }
    }

    /// The buttons that choose what parts are made of.
    pub fn stuffs(&self) -> Vec<Key> {
        let all = Stuff::ALL.into_iter().enumerate();
        all.map(|(k, stuff)| Key {
            on: stuff == self.stuff,
            apart: k == 0,
            ..Key::new(STUFFS + k, stuff.name())
        })
        .collect()
    }

    /// What the chosen part is, and what it costs.
    pub fn told(&self) -> Option<String> {
        let part = self.parts[self.chosen?];
        let name = part.kind.name().to_lowercase();
        Some(if part.kind.plain() {
            format!("{} {name}, {}", part.stuff.name(), part.price())
        } else {
            part.kind.name().into()
        })
    }

    /// A finger on the scene. True if it moves the chosen part.
    pub fn finger(&mut self, tip: Tip, touch: Touch) -> bool {
        self.camera = Some(tip.camera);
        match touch {
            Touch::Press => {
                let Some(part) = self.chosen.map(|k| self.parts[k]) else {
                    return false;
                };
                let Some(held) = tip.camera.project(part.middle()) else {
                    return false;
                };
                if off(&tip.camera, part, tip.at) > NEARBY {
                    return false;
                }
                self.look = self.look();
                self.drag = Some(Drag {
                    from: held - tip.at,
                    landed: tip.at,
                    gone: 0.0,
                    before: self.parts.clone(),
                });
            }
            Touch::Move => {
                let (Some(drag), Some(k)) = (&mut self.drag, self.chosen) else {
                    return false;
                };
                drag.gone = drag.gone.max(tip.at.distance(drag.landed));
                if drag.gone < 6.0 {
                    return true;
                }
                // It rises out from under the finger as that sets off.
                let rise = (drag.gone / RISE).min(1.0);
                let lifted = Vec2::new(0.0, -LIFT);
                let at = tip.at + drag.from.lerp(lifted, rise * rise * (3.0 - 2.0 * rise));
                let ray = tip.camera.ray(at.clamp(Vec2::ZERO, tip.area));
                if let Some(there) = self.aim(ray, self.parts[k], Some(k))
                    && there != self.parts[k]
                {
                    self.glide.get_or_insert(self.parts[k].middle());
                    self.parts[k] = there;
                    self.tick = self.tick.max(0.08);
                }
            }
            Touch::Lift => {
                if let Some(drag) = self.drag.take()
                    && drag.before != self.parts
                {
                    self.remember(drag.before);
                    self.tick = 0.35;
                }
            }
            Touch::Cancel => {
                if let Some(drag) = self.drag.take() {
                    self.parts = drag.before;
                    self.changed = true;
                }
            }
        }
        true
    }

    /// Chooses the part under a finger that tapped the scene, or none.
    pub fn tap(&mut self, tip: Tip) {
        self.camera = Some(tip.camera);
        let all = self.parts.iter().enumerate();
        let hit = all
            .filter(|(_, part)| !(self.pinned && part.kind.ward()))
            .filter_map(|(k, part)| Some((k, enters(tip.ray, *part)?.0)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k);
        if hit != self.chosen {
            self.tick = 0.15;
        }
        self.chosen = hit;
        if let Some(k) = hit
            && self.parts[k].kind.plain()
        {
            self.stuff = self.parts[k].stuff;
            self.note(self.parts[k]);
        }
        self.glide = None;
    }

    /// Moves the chosen part to where it goes.
    pub fn step(&mut self, laid: &Laid, field: &mut Field, dt: f32) {
        if self.tick > 0.0 {
            field.thump(std::mem::take(&mut self.tick));
        }
        let (Some(k), Some(at)) = (self.chosen, self.glide) else {
            return;
        };
        let to = self.parts[k].middle();
        let share = 1.0 - (-dt * 24.0).exp();
        let next = at.lerp(to, share);
        let there = next.distance(to) < 0.004;
        self.glide = (!there).then_some(next);
        let shown = if there { to } else { next };
        self.show(k, shown, laid, field);
    }

    fn show(&self, k: usize, middle: Vec3, laid: &Laid, field: &mut Field) {
        let Some((first, _)) = laid.bodies.get(k) else {
            return;
        };
        let turn = self.parts[k].turn();
        for (piece, own) in self.parts[k].pieces().iter().enumerate() {
            let at = middle + turn * own.at;
            field.world.place(first + piece, at, turn * own.turn);
        }
    }

    /// Draws the edges of the chosen part, and lines from it down to its place on the ground.
    /// They are the first trims, on the first body.
    pub fn draw(&self, field: &mut Field) {
        let from = field.bodies[0].at;
        let lines = self.frame();
        for (k, trim) in field.trims.iter_mut().take(LINES).enumerate() {
            let Some([a, b]) = lines.get(k) else {
                trim.half = Vec3::ZERO;
                trim.at = Vec3::NEG_Y * 3.0;
                continue;
            };
            let thin = if k < EDGES { 0.022 } else { 0.012 };
            trim.at = (*a + *b) / 2.0 - from;
            trim.half = (*b - *a).abs() / 2.0 + Vec3::splat(thin);
        }
    }

    /// First the edges, and then the rest.
    fn frame(&self) -> Vec<[Vec3; 2]> {
        let Some(part) = self.chosen.map(|k| self.parts[k]) else {
            return Vec::new();
        };
        let half = part.size().as_vec3() * GRID / 2.0 + Vec3::splat(0.03);
        let middle = self.glide.unwrap_or(part.middle());
        let corner = |x: f32, y: f32, z: f32| middle + Vec3::new(x, y, z) * half;
        let around = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let (mut lines, mut guides) = (Vec::new(), Vec::new());
        for k in 0..4 {
            let ((x, z), (u, w)) = (around[k], around[(k + 1) % 4]);
            for y in [-1.0, 1.0] {
                lines.push([corner(x, y, z), corner(u, y, w)]);
            }
            lines.push([corner(x, -1.0, z), corner(x, 1.0, z)]);
            let low = corner(x, -1.0, z);
            if low.y > 0.2 {
                let next = corner(u, -1.0, w).with_y(0.02);
                guides.push([low, low.with_y(0.02)]);
                guides.push([low.with_y(0.02), next]);
            }
        }
        lines.extend(guides);
        lines
    }

    /// The plan as text, a line for each part.
    pub fn text(&self) -> String {
        let lines = self.parts.iter().map(|part| {
            let Part {
                stance, yaw, low, ..
            } = part;
            format!(
                "{} {} {stance} {yaw} {} {} {}\n",
                part.kind.name(),
                part.stuff.name(),
                low.x,
                low.y,
                low.z
            )
        });
        lines.collect()
    }
}

/// Reads a plan that `Bench::text` wrote. What makes no sense is left out.
pub fn read(text: &str) -> Vec<Part> {
    let lines = text.lines().filter_map(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [kind, stuff, stance, yaw, x, y, z] = words[..] else {
            return None;
        };
        let kind = Kind::ALL.into_iter().find(|(_, name)| *name == kind)?.0;
        let stuff = Stuff::ALL.into_iter().find(|all| all.name() == stuff)?;
        let low = [x.parse().ok()?, y.parse().ok()?, z.parse().ok()?];
        Some(Part::new(kind, stuff, low).posed(stance.parse().ok()?, yaw.parse().ok()?))
    });
    lines.collect()
}

/// How far a ray goes until it enters a part, and which way the side points that it meets.
fn enters(ray: Ray, part: Part) -> Option<(f32, IVec3)> {
    let (low, high) = (part.low.as_vec3() * GRID, part.high().as_vec3() * GRID);
    through(ray, low, high)
}

/// The same for any box.
pub fn through(ray: Ray, low: Vec3, high: Vec3) -> Option<(f32, IVec3)> {
    let (mut near, mut far, mut way) = (0.0_f32, f32::INFINITY, IVec3::Y);
    for axis in 0..3 {
        let along = ray.along[axis];
        if along.abs() < 1e-6 {
            if ray.from[axis] < low[axis] || ray.from[axis] > high[axis] {
                return None;
            }
            continue;
        }
        let (a, b) = (
            (low[axis] - ray.from[axis]) / along,
            (high[axis] - ray.from[axis]) / along,
        );
        if a.min(b) > near {
            near = a.min(b);
            way = IVec3::ZERO;
            way[axis] = -along.signum() as i32;
        }
        far = far.min(a.max(b));
    }
    (near <= far).then_some((near, way))
}

/// How far a finger is from a part on the screen, in points.
fn off(camera: &Camera, part: Part, at: Vec2) -> f32 {
    let (low, high) = (part.low.as_vec3() * GRID, part.high().as_vec3() * GRID);
    let (mut least, mut most) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
    for k in 0..8 {
        let pick = |bit: usize| k >> bit & 1 == 1;
        let corner = Vec3::new(
            if pick(0) { high.x } else { low.x },
            if pick(1) { high.y } else { low.y },
            if pick(2) { high.z } else { low.z },
        );
        if let Some(seen) = camera.project(corner) {
            (least, most) = (least.min(seen), most.max(seen));
        }
    }
    at.distance(at.clamp(least, most.max(least)))
}
