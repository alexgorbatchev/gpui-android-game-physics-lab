//! The scenes, described once and built by any engine.
//!
//! Flat scenes lie in the plane z = 0 and turn about z alone, so both dimensions share
//! every type here.

use std::f32::consts::FRAC_PI_2;

use bevy::math::{Quat, Vec2, Vec3};

use crate::{
    settings::{Engine, Space},
    works::Works,
};

mod contraption;
pub mod land;
mod machine;
pub mod semi;
pub mod truck;

/// Half the width of a flat arena, in meters. Its height follows the screen.
pub const FLAT_HALF_WIDTH: f32 = 5.0;
/// Half the side of the 3D floor, in meters.
pub const FLOOR_HALF: f32 = 11.0;
/// How many palette colors moving bodies cycle through.
pub const COLORS: u8 = 6;
/// Palette colors that only parts of machines wear.
pub const RUBBER: u8 = 17;
pub const PALE: u8 = 18;
/// What stands on the floor and never moves, so it stands out from it.
pub const STONE: u8 = 19;
/// What the contraption is made of.
pub const WOOD: u8 = 20;
pub const BRASS: u8 = 21;
pub const STEEL: u8 = 22;
/// Targets.
pub const RED: u8 = 23;
/// What is lit.
pub const GLOW: u8 = 24;
/// Seen through, in 3D only.
pub const GLASS: u8 = 25;
/// What games are played on.
pub const GRASS: u8 = 26;
pub const SAND: u8 = 27;
pub const POND: u8 = 28;
/// What goes off when it is knocked about.
pub const KEG: u8 = 29;
/// What floats about in space.
pub const ORE: u8 = 30;
pub const ROCK: u8 = 31;
pub const RUBBLE: u8 = 32;
/// Signal lamps, which shine.
pub const LAMP: u8 = 33;
pub const HULL: u8 = 34;
pub const PINK: u8 = 35;
/// What bodies feel and nobody sees, in 3D only.
pub const UNSEEN: u8 = 36;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A circle or sphere.
    Ball(f32),
    /// Half extents. A flat scene ignores the third.
    Cuboid(Vec3),
    /// Half the straight part, then the radius; it stands along y.
    Capsule(f32, f32),
    /// A regular polygon, by corners and radius. Flat scenes only.
    Polygon(u8, f32),
    /// Half the width, then the radius. Its axle lies along x. 3D scenes only.
    Wheel(f32, f32),
    /// A gear by its number of teeth, which decides its size. In front of it, on the same
    /// axle, are bars, by how many there are and how far they reach. Its axle lies along z.
    Gear(u8, u8, f32),
    /// A cup open at the top, by half its width and height. Flat scenes only.
    Cup(f32, f32),
    /// A clump of blocks, by which one it is and how far it reaches. 3D scenes only.
    Rock(u8, f32),
    /// A planet, by what it looks like and its radius. 3D scenes only.
    Globe(u8, f32),
    /// A slab with a round hole through it, by half its size and the hole's radius. It lies
    /// flat to z. 3D scenes only.
    Tile(Vec3, f32),
    /// A box open at the top, by half its size and the thickness of its walls. 3D scenes only.
    Bin(Vec3, f32),
    /// A die, by half its size. Bodies meet it as a cube. 3D scenes only.
    Die(f32),
    /// A closed box that bodies ride in, by half its size inside. Its middle is in the middle of
    /// its floor. 3D scenes only.
    Cab(Vec3),
    /// Half a box, cut from its lower front edge to its upper back edge, by half the size of the
    /// box. What is left is below and behind the cut: behind is toward -z. 3D scenes only.
    Wedge(Vec3),
    /// A wheel with its axle along z, by half its width and its radius. All engines have it as
    /// it looks. 3D scenes only.
    Drum(f32, f32),
    /// A part of the yard that a semitrailer parks in. 3D scenes only.
    Semi(semi::Part),
    /// Triangles in colors of their own. 3D scenes only.
    Land(&'static land::Land),
}

/// A piece of a shape made of several, from its middle.
#[derive(Clone, Debug)]
pub enum Piece {
    Disk(f32),
    /// Its corners, counterclockwise.
    Hull(Vec<Vec2>),
}

/// Gears whose teeth are this much of their distance across, in meters, mesh.
const MODULE: f32 = 0.14;
/// Half as thick as the walls of a cup, and as the bars on a gear.
const THIN: f32 = 0.045;
/// Half as thick as a gear in a 3D scene, and how far its bars stand out in front of it.
pub const GEAR_HALF: f32 = 0.12;
pub const PADDLE: f32 = 0.9;
/// How many flats a drum rolls on.
const DRUM_SIDES: u8 = 32;

/// A piece of a gear in a 3D scene: corners, counterclockwise, drawn out along z.
pub struct Prism {
    pub corners: Vec<Vec2>,
    pub back: f32,
    pub front: f32,
}

impl Prism {
    /// All of its corners.
    pub fn points(&self) -> impl Iterator<Item = Vec3> {
        let side = |z: f32| self.corners.iter().map(move |at| at.extend(z));
        side(self.back).chain(side(self.front))
    }
}

fn slab(low: Vec2, high: Vec2) -> Piece {
    Piece::Hull(vec![
        low,
        Vec2::new(high.x, low.y),
        high,
        Vec2::new(low.x, high.y),
    ])
}

/// How thick the walls of a cab are.
pub const SHELL: f32 = 0.12;

/// The floor, the roof and the four walls of a cab.
fn cab(half: Vec3) -> Vec<Prism> {
    let high = half.y * 2.0;
    let slab = |x: [f32; 2], y: [f32; 2], z: [f32; 2]| Prism {
        corners: vec![
            Vec2::new(x[0], y[0]),
            Vec2::new(x[1], y[0]),
            Vec2::new(x[1], y[1]),
            Vec2::new(x[0], y[1]),
        ],
        back: z[0],
        front: z[1],
    };
    let (wide, deep) = ([-half.x, half.x], [-half.z, half.z]);
    vec![
        slab(wide, [-SHELL, 0.0], deep),
        slab(wide, [high, high + SHELL], deep),
        slab([-half.x - SHELL, -half.x], [0.0, high], deep),
        slab([half.x, half.x + SHELL], [0.0, high], deep),
        slab(wide, [0.0, high], [-half.z - SHELL, -half.z]),
        slab(wide, [0.0, high], [half.z, half.z + SHELL]),
    ]
}

impl Shape {
    /// How far from its middle a gear meets the next one.
    pub fn pitch(teeth: u8) -> f32 {
        f32::from(teeth) * MODULE / 2.0
    }

    /// The pieces of a gear or a cup, and the layer of each. Nothing for simpler shapes.
    pub fn pieces(self) -> Vec<(Piece, Layer)> {
        match self {
            Self::Gear(teeth, bars, reach) => {
                let pitch = Self::pitch(teeth);
                let root = pitch - MODULE;
                let tooth = [
                    (root - 0.04, 0.13),
                    (pitch, 0.092),
                    (pitch + MODULE * 0.8, 0.045),
                ];
                let round = std::f32::consts::TAU;
                let teeth = (0..teeth).map(|k| {
                    let turn = Vec2::from_angle(f32::from(k) / f32::from(teeth) * round);
                    let low = tooth.iter().map(|&(x, y)| Vec2::new(x, -y));
                    let high = tooth.iter().rev().map(|&(x, y)| Vec2::new(x, y));
                    let corners = low.chain(high).map(|at| turn.rotate(at)).collect();
                    (Piece::Hull(corners), Layer::Back)
                });
                let bars = (0..bars).map(|k| {
                    let turn = Vec2::from_angle(f32::from(k) / f32::from(bars) * round);
                    let corners = [(0.0, -THIN), (reach, -THIN), (reach, THIN), (0.0, THIN)]
                        .map(|(x, y)| turn.rotate(Vec2::new(x, y)));
                    (Piece::Hull(corners.to_vec()), Layer::Front)
                });
                std::iter::once((Piece::Disk(root), Layer::Back))
                    .chain(teeth)
                    .chain(bars)
                    .collect()
            }
            Self::Cup(x, y) => [
                slab(Vec2::new(-x, -y), Vec2::new(x, -y + THIN * 2.0)),
                slab(Vec2::new(-x, -y), Vec2::new(-x + THIN * 2.0, y)),
                slab(Vec2::new(x - THIN * 2.0, -y), Vec2::new(x, y)),
            ]
            .map(|piece| (piece, Layer::Front))
            .to_vec(),
            _ => Vec::new(),
        }
    }

    /// The pieces of a gear or a rock in a 3D scene.
    pub fn prisms(self) -> Vec<Prism> {
        if let Self::Rock(kind, reach) = self {
            return clump(kind, reach);
        }
        if let Self::Tile(half, hole) = self {
            return tile(half, hole);
        }
        if let Self::Cab(half) = self {
            return cab(half);
        }
        if let Self::Drum(half, r) = self {
            return vec![Prism {
                corners: Self::corners(DRUM_SIDES, r),
                back: -half,
                front: half,
            }];
        }
        if let Self::Semi(part) = self {
            return part.prisms();
        }
        if let Self::Bin(half, wall) = self {
            return bin(half, wall);
        }
        // A wheel full of bars has a plate behind them, which keeps what falls on the bars out
        // of the teeth.
        let plate = match self {
            Self::Gear(_, bars, reach) if bars > 4 => Some(Prism {
                corners: Self::corners(32, reach),
                back: GEAR_HALF + 0.02,
                front: GEAR_HALF + 0.06,
            }),
            _ => None,
        };
        let pieces = self.pieces().into_iter();
        pieces
            .map(|(piece, layer)| {
                let corners = match piece {
                    Piece::Disk(r) => Self::corners(24, r),
                    Piece::Hull(corners) => corners,
                };
                let (back, front) = match layer {
                    Layer::Back => (-GEAR_HALF, GEAR_HALF),
                    // Clear of the gears next to this one.
                    _ => (GEAR_HALF + 0.02, GEAR_HALF + PADDLE),
                };
                Prism {
                    corners,
                    back,
                    front,
                }
            })
            .chain(plate)
            .collect()
    }

    /// The corners of a shape without dents that is neither round nor a box.
    pub fn hull(self) -> Option<Vec<Vec3>> {
        match self {
            Self::Wedge(half) => {
                let corner = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * half;
                Some(vec![
                    corner(-1.0, -1.0, -1.0),
                    corner(1.0, -1.0, -1.0),
                    corner(-1.0, 1.0, -1.0),
                    corner(1.0, 1.0, -1.0),
                    corner(-1.0, -1.0, 1.0),
                    corner(1.0, -1.0, 1.0),
                ])
            }
            Self::Drum(..) => Some(self.prisms()[0].points().collect()),
            _ => None,
        }
    }

    /// The box around it before it turns.
    pub fn half_extents(self) -> Vec3 {
        match self {
            Self::Ball(r)
            | Self::Polygon(_, r)
            | Self::Rock(_, r)
            | Self::Globe(_, r)
            | Self::Die(r) => Vec3::splat(r),
            Self::Cuboid(half) | Self::Tile(half, _) | Self::Bin(half, _) | Self::Cab(half) => half,
            Self::Capsule(half, r) => Vec3::new(r, half + r, r),
            Self::Wheel(half, r) => Vec3::new(half, r, r),
            Self::Wedge(half) => half,
            Self::Drum(half, r) => Vec3::new(r, r, half),
            // Thin, so that a finger finds what is in front of a gear first.
            Self::Gear(teeth, _, reach) => {
                let r = Self::pitch(teeth).max(reach);
                Vec3::new(r, r, 0.01)
            }
            Self::Cup(x, y) => Vec3::new(x, y, 0.1),
            Self::Semi(part) => part.half_extents(),
            Self::Land(land) => land.half_extents(),
        }
    }

    /// A polygon's corners, counterclockwise.
    pub fn corners(sides: u8, radius: f32) -> Vec<Vec2> {
        (0..sides)
            .map(|k| {
                Vec2::from_angle(f32::from(k) / f32::from(sides) * std::f32::consts::TAU) * radius
            })
            .collect()
    }
}

/// Blocks from the edge of a round hole to the edge of a slab, all the way around.
fn tile(half: Vec3, hole: f32) -> Vec<Prism> {
    const STEPS: usize = 8;
    let corners = Shape::corners(4, 1.0).into_iter().map(|at| {
        // From a diamond to a box.
        Vec2::from_angle(std::f32::consts::FRAC_PI_4).rotate(at) * 2.0_f32.sqrt() * half.truncate()
    });
    let corners: Vec<Vec2> = corners.collect();
    let rim: Vec<Vec2> = (0..4 * STEPS)
        .map(|k| {
            let (from, to) = (corners[k / STEPS], corners[(k / STEPS + 1) % 4]);
            from.lerp(to, (k % STEPS) as f32 / STEPS as f32)
        })
        .collect();
    (0..rim.len())
        .map(|k| {
            let (a, b) = (rim[k], rim[(k + 1) % rim.len()]);
            Prism {
                corners: vec![a.normalize() * hole, a, b, b.normalize() * hole],
                back: -half.z,
                front: half.z,
            }
        })
        .collect()
}

/// A floor and four walls that stand on it.
fn bin(half: Vec3, wall: f32) -> Vec<Prism> {
    let block = |low: Vec3, high: Vec3| Prism {
        corners: vec![
            low.truncate(),
            Vec2::new(high.x, low.y),
            high.truncate(),
            Vec2::new(low.x, high.y),
        ],
        back: low.z,
        front: high.z,
    };
    let inner = half - Vec3::splat(wall);
    let floor = wall - half.y;
    vec![
        block(-half, half.with_y(floor)),
        block(-half.with_y(-floor), half.with_x(-inner.x)),
        block(Vec3::new(inner.x, floor, -half.z), half),
        block(
            Vec3::new(-inner.x, floor, -half.z),
            Vec3::new(inner.x, half.y, -inner.z),
        ),
        block(
            Vec3::new(-inner.x, floor, inner.z),
            Vec3::new(inner.x, half.y, half.z),
        ),
    ]
}

/// A core with a block on every side, each a little off the middle, so that no two kinds of
/// rock look alike.
fn clump(kind: u8, reach: f32) -> Vec<Prism> {
    let mut dice = Dice(0x51_7C_C1 + u32::from(kind) * 7919);
    let block = |at: Vec3, half: Vec3, turn: f32| {
        let turn = Vec2::from_angle(turn);
        let corner = |x: f32, y: f32| at.truncate() + turn.rotate(Vec2::new(x, y));
        Prism {
            corners: vec![
                corner(-half.x, -half.y),
                corner(half.x, -half.y),
                corner(half.x, half.y),
                corner(-half.x, half.y),
            ],
            back: at.z - half.z,
            front: at.z + half.z,
        }
    };
    let core = Vec3::splat(reach * 0.56);
    let mut blocks = vec![block(Vec3::ZERO, core, dice.spread(0.4))];
    for side in [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ] {
        let mut off = || dice.spread(0.2);
        let at = side * 0.5 + (Vec3::ONE - side.abs()) * Vec3::new(off(), off(), off());
        let half = Vec3::splat(0.33) + Vec3::new(off(), off(), off()) * 0.35;
        blocks.push(block(at * reach, half * reach, dice.spread(0.5)));
    }
    blocks
}

/// What a body collides with: only what is in the same layer. In a 3D scene, what is in the
/// back layer meets the front, but not the rest of the back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Front,
    /// Behind the rest, for gears and ropes.
    Back,
    /// With nothing at all.
    Ghost,
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub shape: Shape,
    pub at: Vec3,
    pub turn: Quat,
    pub fixed: bool,
    pub color: u8,
    pub density: f32,
    /// How many times the usual friction its surface has.
    pub grip: f32,
    /// How far below its middle it balances, in meters. For boxes only.
    pub ballast: f32,
    pub velocity: Vec3,
    /// The share of its speed that the air takes, per second. What hangs never comes to rest
    /// without it, because joints have no friction.
    pub drag: f32,
    /// Weightless, and kept at the depth where it began. For 3D scenes only.
    pub afloat: bool,
    /// Free to leave that depth, if it floats.
    pub roams: bool,
    /// Goes only where `World::swing` takes it, and pushes what is in its way.
    pub guided: bool,
    /// Turns about z only, if it floats.
    pub level: bool,
    /// Moves in the x-y plane and turns about z only, under normal gravity.
    pub planar: bool,
    pub layer: Layer,
    /// How much it bounces, if not as the tweaks say.
    pub bounce: Option<f32>,
}

impl Body {
    pub fn new(shape: Shape, at: Vec3) -> Self {
        Self {
            shape,
            at,
            turn: Quat::IDENTITY,
            fixed: false,
            color: 0,
            density: 1.0,
            grip: 1.0,
            ballast: 0.0,
            velocity: Vec3::ZERO,
            drag: 0.0,
            afloat: false,
            roams: false,
            guided: false,
            level: false,
            planar: false,
            layer: Layer::Front,
            bounce: None,
        }
    }

    pub fn wall(shape: Shape, at: Vec3) -> Self {
        Self {
            fixed: true,
            ..Self::new(shape, at)
        }
    }

    /// Something solid that a game moves.
    pub fn mover(shape: Shape, at: Vec3) -> Self {
        Self {
            guided: true,
            ..Self::wall(shape, at)
        }
    }

    pub fn stone(shape: Shape, at: Vec3) -> Self {
        Self {
            color: STONE,
            ..Self::wall(shape, at)
        }
    }

    pub fn color(mut self, k: usize) -> Self {
        self.color = (k % COLORS as usize) as u8;
        self
    }

    pub fn density(mut self, density: f32) -> Self {
        self.density = density;
        self
    }

    pub fn angle(mut self, radians: f32) -> Self {
        self.turn = Quat::from_rotation_z(radians);
        self
    }
}

/// Two bodies that turn freely about a shared point.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub a: usize,
    pub b: usize,
    /// In world space, where the bodies start.
    pub anchor: Vec3,
    /// Least and greatest angle between the two, for a hinge.
    pub limits: Option<(f32, f32)>,
    /// `b` slides along this instead of turning, within the limits.
    pub slide: Option<Vec3>,
    /// What a hinge turns about in a 3D scene. Without it, the two turn any way.
    pub axis: Option<Vec3>,
    /// The most torque or force of a motor that holds it still.
    pub hold: f32,
}

/// Two bodies held together at a point, so that neither moves nor turns against the other. For
/// 3D scenes only.
#[derive(Clone, Copy, Debug)]
pub struct Weld {
    pub a: usize,
    pub b: usize,
    /// In world space, where the bodies start.
    pub at: Vec3,
}

/// Joints that give way together once the first of them is pulled hard enough.
#[derive(Clone, Debug)]
pub struct Tie {
    pub joints: Vec<usize>,
    /// Which rope it is part of.
    pub rope: usize,
    /// In newtons.
    pub strength: f32,
}

/// A deformable disk.
#[derive(Clone, Copy, Debug)]
pub struct Blob {
    pub at: Vec2,
    pub radius: f32,
    pub color: u8,
}

/// A cloth pinned along its top edge.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    /// The top left corner.
    pub corner: Vec3,
    pub width: f32,
    pub height: f32,
    /// The distance between threads.
    pub cell: f32,
    pub color: u8,
}

/// A box or a ball that rides on a body for show. Nothing collides with it.
#[derive(Clone, Copy, Debug)]
pub struct Trim {
    pub body: usize,
    /// From the body's middle.
    pub at: Vec3,
    pub turn: Quat,
    pub half: Vec3,
    pub round: bool,
    pub color: u8,
    /// The gadget that makes it glow once it is on.
    pub gadget: Option<usize>,
}

impl Trim {
    pub fn new(body: usize, at: Vec3, half: Vec3, color: u8) -> Self {
        Self {
            body,
            at,
            turn: Quat::IDENTITY,
            half,
            round: false,
            color,
            gadget: None,
        }
    }
}

/// Turns one link of an arm about an axis.
#[derive(Clone, Copy, Debug)]
pub struct Hinge {
    /// Both in world space, where the bodies start.
    pub anchor: Vec3,
    pub axis: Vec3,
}

/// Two weights on one rope that runs over a beam.
#[derive(Clone, Copy, Debug)]
pub struct Pulley {
    pub weights: [usize; 2],
    /// Where the rope is tied to each weight, from its middle.
    pub knots: [Vec3; 2],
    /// Where it comes down from the beam, above each weight.
    pub over: [Vec3; 2],
    /// What hangs down on both sides together.
    pub length: f32,
}

/// The box that water fills.
#[derive(Clone, Copy, Debug)]
pub struct Water {
    pub low: Vec3,
    pub high: Vec3,
}

/// What an engine drives or acts on by itself, beyond bodies and plain joints.
#[derive(Clone, Debug)]
pub enum Rig {
    Car(Box<truck::Truck>),
    /// A capsule that stays upright and goes where it is told.
    Walker(usize),
    /// From the fixed foot to the hand. Each hinge joins a link to the next one.
    Arm {
        links: Vec<usize>,
        hinges: Vec<Hinge>,
    },
    Pulleys(Vec<Pulley>),
    Water(Water),
    Wind,
}

impl Rig {
    /// The body that stands for the whole machine: what a finger moves when it holds any
    /// part, and what the eye follows.
    pub fn lead(&self) -> Option<usize> {
        match self {
            Self::Car(truck) => Some(truck.chassis),
            Self::Walker(body) => Some(*body),
            Self::Arm { links, .. } => links.last().copied(),
            Self::Pulleys(_) | Self::Water(_) | Self::Wind => None,
        }
    }

    /// Whether `body` is a part of the machine.
    pub fn owns(&self, body: usize) -> bool {
        match self {
            Self::Car(truck) => truck.bodies().contains(&body),
            Self::Walker(walker) => *walker == body,
            Self::Arm { links, .. } => links.contains(&body),
            Self::Pulleys(_) | Self::Water(_) | Self::Wind => false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Recipe {
    pub bodies: Vec<Body>,
    pub joints: Vec<Joint>,
    /// Numbered after the joints.
    pub welds: Vec<Weld>,
    pub ties: Vec<Tie>,
    pub blobs: Vec<Blob>,
    pub sheets: Vec<Sheet>,
    pub trims: Vec<Trim>,
    pub rig: Option<Rig>,
    /// Trucks that race the one the player drives.
    pub rivals: Vec<truck::Truck>,
    pub works: Option<Works>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Pile,
    Machine,
    Pyramid,
    Galton,
    Chains,
    Ragdolls,
    Jelly,
    Tank,
    Breeze,
    Heap,
    Contraption,
    Car,
    Walker,
    Arm,
    Cloth,
    Pool,
    Flags,
    Pulleys,
    Wrecking,
    Dominoes,
    Bridge,
    Siege,
    Golf,
    Tower,
    Space,
    Flight,
    Race,
    Span,
    Construction,
    Workshop,
    Gadgets,
    Parking,
    Elevators,
    Tumbler,
    Factory,
    SkiJump,
    DoomBridge,
    Slingshot,
    Seesaw,
    Shaft,
    Plow,
    Punch,
    Swing,
    Hammer,
    Cannon,
    Drop,
    Crusher,
    Winch,
    Stack,
    Pileup,
    Grenade,
    Cliff,
    Shredder,
    Alpine,
    Viaduct,
    Catapult,
    Lever,
    Chute,
    Ram,
    Street,
    Crash,
    Stunts,
    Labyrinth,
    Dice,
    Fold,
    Hourglass,
    Pinball,
}

impl Scene {
    pub const ALL: [Self; 67] = [
        Self::Pile,
        Self::Machine,
        Self::Pyramid,
        Self::Galton,
        Self::Chains,
        Self::Ragdolls,
        Self::Jelly,
        Self::Tank,
        Self::Breeze,
        Self::Heap,
        Self::Contraption,
        Self::Car,
        Self::Walker,
        Self::Arm,
        Self::Cloth,
        Self::Pool,
        Self::Flags,
        Self::Pulleys,
        Self::Wrecking,
        Self::Dominoes,
        Self::Bridge,
        Self::Siege,
        Self::Golf,
        Self::Tower,
        Self::Space,
        Self::Flight,
        Self::Race,
        Self::Span,
        Self::Construction,
        Self::Workshop,
        Self::Gadgets,
        Self::Parking,
        Self::Elevators,
        Self::Tumbler,
        Self::Factory,
        Self::SkiJump,
        Self::DoomBridge,
        Self::Slingshot,
        Self::Seesaw,
        Self::Shaft,
        Self::Plow,
        Self::Punch,
        Self::Swing,
        Self::Hammer,
        Self::Cannon,
        Self::Drop,
        Self::Crusher,
        Self::Winch,
        Self::Stack,
        Self::Pileup,
        Self::Grenade,
        Self::Cliff,
        Self::Shredder,
        Self::Alpine,
        Self::Viaduct,
        Self::Catapult,
        Self::Lever,
        Self::Chute,
        Self::Ram,
        Self::Street,
        Self::Crash,
        Self::Stunts,
        Self::Labyrinth,
        Self::Dice,
        Self::Fold,
        Self::Hourglass,
        Self::Pinball,
    ];

    /// The engines that run it. The others lack what it shows.
    pub fn engines(self) -> &'static [Engine] {
        use Engine::{Avian3d, Box2d, Box3d, Rapier2d, Rapier3d};
        match self {
            Self::Pile
            | Self::Machine
            | Self::Pyramid
            | Self::Galton
            | Self::Chains
            | Self::Ragdolls
            | Self::Hourglass
            | Self::Pinball => &[Rapier2d, Box2d],
            Self::Jelly => &[Rapier2d],
            Self::Tank | Self::Breeze => &[Box2d],
            Self::Heap
            | Self::Contraption
            | Self::Walker
            | Self::Wrecking
            | Self::Dominoes
            | Self::Bridge
            | Self::Siege
            | Self::Golf
            | Self::Tower
            | Self::Space
            | Self::Flight
            | Self::Span
            | Self::Construction
            | Self::Workshop
            | Self::Gadgets
            | Self::Elevators
            | Self::Tumbler
            | Self::Factory
            | Self::SkiJump
            | Self::DoomBridge
            | Self::Slingshot
            | Self::Seesaw
            | Self::Shaft
            | Self::Plow
            | Self::Punch
            | Self::Swing
            | Self::Hammer
            | Self::Cannon
            | Self::Drop
            | Self::Crusher
            | Self::Winch
            | Self::Stack
            | Self::Pileup
            | Self::Grenade
            | Self::Cliff
            | Self::Shredder
            | Self::Alpine
            | Self::Viaduct
            | Self::Catapult
            | Self::Lever
            | Self::Chute
            | Self::Ram
            | Self::Street
            | Self::Crash
            | Self::Stunts
            | Self::Labyrinth
            | Self::Dice
            | Self::Fold
            | Self::Parking => &[Rapier3d, Box3d, Avian3d],
            Self::Car | Self::Race => &[Rapier3d, Box3d],
            Self::Arm | Self::Cloth => &[Rapier3d],
            Self::Pool | Self::Flags => &[Box3d],
            Self::Pulleys => &[Avian3d],
        }
    }

    pub fn space(self) -> Space {
        self.engines()[0].space()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Pile | Self::Heap => "Pile",
            Self::Machine | Self::Contraption => "Machine",
            Self::Pyramid => "Pyramid",
            Self::Galton => "Galton",
            Self::Chains => "Chains",
            Self::Ragdolls => "Ragdolls",
            Self::Jelly => "Jelly",
            Self::Tank | Self::Pool => "Water",
            Self::Breeze | Self::Flags => "Wind",
            Self::Car => "Car",
            Self::Walker => "Walker",
            Self::Arm => "Robot arm",
            Self::Cloth => "Cloth",
            Self::Pulleys => "Pulleys",
            Self::Wrecking => "Wrecking ball",
            Self::Dominoes => "Dominoes",
            Self::Bridge => "Bridge",
            Self::Siege => "Siege",
            Self::Golf => "Golf",
            Self::Tower => "Tower",
            Self::Space => "Space",
            Self::Flight => "Flight",
            Self::Race => "RC race",
            Self::Span => "Bridge builder",
            Self::Construction => "Construction",
            Self::Workshop => "Free build",
            Self::Gadgets => "Chain reaction",
            Self::Parking => "Truck parking",
            Self::Elevators => "Elevators",
            Self::Tumbler => "Tumbler",
            Self::Factory => "Scrap factory",
            Self::SkiJump => "Ski jump",
            Self::DoomBridge => "Doom bridge",
            Self::Slingshot => "Car slingshot",
            Self::Seesaw => "Seesaw relay",
            Self::Shaft => "Crusher shaft",
            Self::Plow => "Scrapyard plow",
            Self::Punch => "Punch",
            Self::Swing => "Wrecking ball",
            Self::Hammer => "Hammer",
            Self::Cannon => "Cannon",
            Self::Drop => "Drop",
            Self::Crusher => "Crusher",
            Self::Winch => "Winch",
            Self::Stack => "Stack",
            Self::Pileup => "Pile-up",
            Self::Grenade => "Grenade",
            Self::Cliff => "Cliff drop",
            Self::Shredder => "Shredder line",
            Self::Alpine => "Alpine jump",
            Self::Viaduct => "Bridge drop",
            Self::Catapult => "Car catapult",
            Self::Lever => "Seesaw launch",
            Self::Chute => "Drop shaft",
            Self::Ram => "Plow run",
            Self::Street => "Road",
            Self::Crash => "Crash test",
            Self::Stunts => "Stunts",
            Self::Labyrinth => "Labyrinth",
            Self::Dice => "Dice",
            Self::Fold => "Fold",
            Self::Hourglass => "Hourglass",
            Self::Pinball => "Pinball",
        }
    }

    /// Whether it is played rather than watched.
    pub fn game(self) -> bool {
        matches!(
            self,
            Self::Siege
                | Self::Golf
                | Self::Tower
                | Self::Space
                | Self::Flight
                | Self::Race
                | Self::Span
                | Self::Construction
                | Self::Workshop
                | Self::Gadgets
                | Self::Parking
                | Self::Elevators
                | Self::Tumbler
                | Self::Factory
                | Self::SkiJump
                | Self::DoomBridge
                | Self::Slingshot
                | Self::Seesaw
                | Self::Shaft
                | Self::Plow
        ) || self.toy()
            || self.wreck()
    }

    /// Whether it is about cars that crumple.
    pub fn wreck(self) -> bool {
        matches!(
            self,
            Self::Punch
                | Self::Swing
                | Self::Hammer
                | Self::Cannon
                | Self::Drop
                | Self::Crusher
                | Self::Winch
                | Self::Stack
                | Self::Pileup
                | Self::Grenade
                | Self::Cliff
                | Self::Shredder
                | Self::Alpine
                | Self::Viaduct
                | Self::Catapult
                | Self::Lever
                | Self::Chute
                | Self::Ram
                | Self::Street
                | Self::Crash
                | Self::Stunts
        )
    }

    /// Whether it is a game played with what the phone feels.
    pub fn toy(self) -> bool {
        matches!(
            self,
            Self::Labyrinth | Self::Dice | Self::Fold | Self::Hourglass | Self::Pinball
        )
    }

    /// Whether the stats would cover the start of a machine, the road ahead or a game.
    pub fn tall(self) -> bool {
        matches!(self, Self::Machine | Self::Contraption | Self::Car) || self.game()
    }

    /// How many of its seconds pass in one on the screen.
    ///
    /// What is far away and big falls slowly for its size. Most 3D scenes read as models on a
    /// table, so they run as models a quarter of their size would. The car and the walker are
    /// as big as they look, and in space nothing falls.
    pub fn pace(self) -> f32 {
        match self {
            Self::Car | Self::Walker | Self::Space | Self::Flight => 1.0,
            Self::Race
            | Self::Span
            | Self::Parking
            | Self::Elevators
            | Self::Tumbler
            | Self::Factory
            | Self::SkiJump
            | Self::DoomBridge
            | Self::Slingshot
            | Self::Seesaw
            | Self::Shaft
            | Self::Plow => 1.0,
            // They say themselves how fast things fall.
            _ if self.toy() || self.wreck() => 1.0,
            _ if self.space() == Space::Solid => 2.0,
            _ => 1.0,
        }
    }

    /// Whether it is laid out for the shape of the screen.
    pub fn fitted(self) -> bool {
        self.space() == Space::Flat || matches!(self, Self::Space | Self::Labyrinth | Self::Dice)
    }

    /// The least height of a flat arena that holds it, in meters.
    pub fn least_height(self) -> f32 {
        if self == Self::Machine {
            machine::HEIGHT
        } else {
            0.0
        }
    }

    /// The scene with about `count` moving bodies. `height` is a flat arena's.
    pub fn build(self, count: u32, height: f32) -> Recipe {
        let count = count as usize;
        let mut recipe = Recipe::default();
        match self.space() {
            Space::Flat => arena(&mut recipe, height, self == Self::Galton),
            // It has a hole for the water.
            Space::Solid if self == Self::Pool => {}
            Space::Solid => floor(
                &mut recipe,
                if self == Self::Car { TRACK } else { FLOOR_HALF },
            ),
        }
        let mut dice = Dice(0x9E37_79B9);
        match self {
            Self::Pile => {
                for k in 0..count {
                    let body = flat_body(&mut dice, k).at_grid(k, 9, 1.0, height * 0.35);
                    recipe.bodies.push(body);
                }
            }
            Self::Machine => machine::build(&mut recipe, count),
            Self::Pyramid => pyramid(&mut recipe, count),
            Self::Galton => galton(&mut recipe, count, height, &mut dice),
            Self::Chains => chains(&mut recipe, count, height),
            Self::Ragdolls => {
                for k in 0..(count / 11).max(1) {
                    let x = (k % 4) as f32 * 2.3 - 3.45 + dice.spread(0.2);
                    ragdoll(
                        &mut recipe,
                        Vec2::new(x, 3.0 + (k / 4) as f32 * 3.2),
                        dice.spread(0.5),
                        k,
                    );
                }
            }
            Self::Jelly => {
                for k in 0..(count / 16).max(1) {
                    recipe.blobs.push(Blob {
                        at: Vec2::new(
                            (k % 4) as f32 * 2.3 - 3.45 + dice.spread(0.25),
                            2.0 + (k / 4) as f32 * 2.2,
                        ),
                        radius: 0.7 + dice.unit() * 0.25,
                        color: k as u8 % COLORS,
                    });
                }
                for k in 0..count / 8 {
                    let body = flat_body(&mut dice, k).at_grid(k, 9, 1.0, height * 0.7);
                    recipe.bodies.push(body);
                }
            }
            Self::Heap => {
                for k in 0..count {
                    recipe.bodies.push(solid_body(&mut dice, k));
                }
            }
            Self::Contraption => contraption::build(&mut recipe, count),
            Self::Wrecking => wrecking(&mut recipe, count),
            Self::Dominoes => dominoes(&mut recipe, count),
            Self::Bridge => bridge(&mut recipe, count, &mut dice),
            Self::Cloth => cloth(&mut recipe, count, &mut dice),
            Self::Tank => tank(&mut recipe, count, height, &mut dice),
            Self::Breeze => breeze(&mut recipe, count, height, &mut dice),
            Self::Car => car(&mut recipe, count),
            Self::Walker => walker(&mut recipe, count, &mut dice),
            Self::Arm => arm(&mut recipe, count),
            Self::Pool => pool(&mut recipe, count, &mut dice),
            Self::Flags => flags(&mut recipe, count, &mut dice),
            Self::Pulleys => pulleys(&mut recipe, count, &mut dice),
            // `games::build` lays these out.
            _ => {}
        }
        recipe
    }
}

impl Body {
    /// Puts it in slot `k` of a loose grid that fills upward from `base`.
    fn at_grid(mut self, k: usize, columns: usize, gap: f32, base: f32) -> Self {
        self.at = Vec3::new(
            ((k % columns) as f32 - (columns - 1) as f32 / 2.0) * gap
                + (k / columns % 2) as f32 * 0.12,
            base + (k / columns) as f32 * gap * 0.8,
            0.0,
        );
        self
    }
}

/// A small repeatable source of variety, so every engine gets the same scene.
#[derive(Clone, Debug)]
pub struct Dice(pub u32);

impl Dice {
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn spread(&mut self, reach: f32) -> f32 {
        (self.unit() * 2.0 - 1.0) * reach
    }
}

pub fn flat_body(dice: &mut Dice, k: usize) -> Body {
    let size = 0.18 + dice.unit() * 0.16;
    let shape = match k % 5 {
        0 | 1 => Shape::Ball(size),
        2 => Shape::Cuboid(Vec3::new(size, size * 0.8, 1.0)),
        3 => Shape::Capsule(size * 0.8, size * 0.6),
        _ => Shape::Polygon(3 + (k / 5 % 4) as u8, size * 1.15),
    };
    Body::new(shape, Vec3::ZERO)
        .color(k)
        .angle(dice.spread(1.5))
}

pub fn solid_body(dice: &mut Dice, k: usize) -> Body {
    // A few sizes rather than any, so capsules can share meshes.
    let size = 0.3 + (dice.unit() * 4.0).floor() * 0.07;
    let shape = match k % 3 {
        0 => Shape::Ball(size),
        1 => Shape::Cuboid(Vec3::new(size, size * 0.8, size * 0.9)),
        _ => Shape::Capsule(size * 0.8, size * 0.7),
    };
    let ring = Vec2::from_angle(k as f32 * 2.4) * (0.6 + dice.unit() * 2.4);
    let mut body = Body::new(shape, Vec3::new(ring.x, 2.0 + k as f32 * 0.16, ring.y)).color(k);
    body.turn = Quat::from_rotation_x(dice.spread(3.0)) * Quat::from_rotation_z(dice.spread(3.0));
    body
}

fn arena(recipe: &mut Recipe, height: f32, open: bool) {
    let side = Shape::Cuboid(Vec3::new(0.5, height, 1.0));
    for x in [-1.0, 1.0] {
        let at = Vec3::new(x * (FLAT_HALF_WIDTH + 0.5), height / 2.0, 0.0);
        recipe.bodies.push(Body::wall(side, at));
    }
    if !open {
        recipe.bodies.push(Body::wall(
            Shape::Cuboid(Vec3::new(FLAT_HALF_WIDTH + 1.0, 0.5, 1.0)),
            Vec3::new(0.0, -0.4, 0.0),
        ));
    }
}

fn floor(recipe: &mut Recipe, half: f32) {
    recipe.bodies.push(Body::wall(
        Shape::Cuboid(Vec3::new(half, 0.5, half)),
        Vec3::new(0.0, -0.5, 0.0),
    ));
}

fn pyramid(recipe: &mut Recipe, count: usize) {
    let half = Vec3::new(0.28, 0.2, 1.0);
    let rows = ((count as f32 * 2.0).sqrt() as usize).clamp(2, 17);
    for row in 0..rows {
        for k in 0..rows - row {
            let x = (k as f32 - (rows - row - 1) as f32 / 2.0) * (half.x * 2.0 + 0.02);
            let y = 0.1 + half.y + row as f32 * (half.y * 2.0 + 0.005);
            recipe
                .bodies
                .push(Body::new(Shape::Cuboid(half), Vec3::new(x, y, 0.0)).color(row));
        }
    }
}

fn galton(recipe: &mut Recipe, count: usize, height: f32, dice: &mut Dice) {
    for row in 0..11 {
        for k in 0..13 {
            let x = (k as f32 - 6.0) * 0.8 + (row % 2) as f32 * 0.4;
            let y = height * 0.32 + row as f32 * height * 0.045;
            recipe
                .bodies
                .push(Body::wall(Shape::Ball(0.1), Vec3::new(x, y, 0.0)));
        }
    }
    for k in 0..=12 {
        recipe.bodies.push(Body::wall(
            Shape::Cuboid(Vec3::new(0.05, height * 0.1, 1.0)),
            Vec3::new((k as f32 - 6.0) * 0.8, height * 0.1, 0.0),
        ));
    }
    for k in 0..count {
        let at = Vec3::new(dice.spread(0.5), height * 0.9 + k as f32 * 0.24, 0.0);
        recipe
            .bodies
            .push(Body::new(Shape::Ball(0.15), at).color(k));
    }
}

/// What a chain's links and the wrecking ball's cable bear, in newtons.
const CHAIN: f32 = 90.0;
const CABLE: f32 = 1000.0;

/// Joins pairs of bodies, each at a point, with joints that break together.
fn tie(recipe: &mut Recipe, rope: usize, strength: f32, joints: &[(usize, usize, Vec3)]) {
    let first = recipe.joints.len();
    for &(a, b, anchor) in joints {
        recipe.joints.push(Joint {
            a,
            b,
            anchor,
            limits: None,
            slide: None,
            axis: None,
            hold: 0.0,
        });
    }
    recipe.ties.push(Tie {
        joints: (first..recipe.joints.len()).collect(),
        rope,
        strength,
    });
}

/// The drag on what hangs, so that it settles in about half a minute.
const DRAG: f32 = 0.5;

fn chains(recipe: &mut Recipe, count: usize, height: f32) {
    let (half, radius) = (0.16, 0.07);
    let pitch = half * 2.0 + radius;
    let links = ((height * 0.55 / pitch) as usize).clamp(4, 30);
    let ropes = (count / links).clamp(1, 7);
    let weight = 0.3;
    let length = pitch * links as f32 + weight;
    let gap = 6.0 / ropes as f32;
    // Strung out sideways, so the ropes swing from the start, but none past the wall.
    let last_rope = (ropes - 1) as f32 / 2.0 * gap;
    let room = FLAT_HALF_WIDTH - last_rope - weight - 0.1;
    let hang = Quat::from_rotation_z((room / length).min(0.78).asin());
    let along = hang * Vec3::NEG_Y;
    for rope in 0..ropes {
        let x = rope as f32 * gap - last_rope;
        let top = Vec3::new(x, height * 0.92, 0.0);
        let mut last = recipe.bodies.len();
        recipe.bodies.push(Body::wall(Shape::Ball(0.12), top));
        for k in 0..links {
            let next = recipe.bodies.len();
            let shape = Shape::Capsule(half, radius);
            let mut link = Body::new(shape, top + along * pitch * (k as f32 + 0.5)).color(rope);
            link.turn = hang;
            link.drag = DRAG;
            recipe.bodies.push(link);
            tie(
                recipe,
                rope,
                CHAIN,
                &[(last, next, top + along * pitch * k as f32)],
            );
            last = next;
        }
        let next = recipe.bodies.len();
        let at = top + along * length;
        let mut ball = Body::new(Shape::Ball(weight), at).color(rope);
        ball.drag = DRAG;
        recipe.bodies.push(ball);
        let end = top + along * pitch * links as f32;
        tie(recipe, rope, CHAIN, &[(last, next, end)]);
    }
}

fn ragdoll(recipe: &mut Recipe, at: Vec2, lean: f32, k: usize) {
    let lean = Quat::from_rotation_z(lean);
    let first = recipe.bodies.len();
    let place = |x: f32, y: f32| at.extend(0.0) + lean * Vec3::new(x, y, 0.0);
    // Head, chest, hips, then each side's arm and leg from the body outward.
    let parts = [
        (Shape::Ball(0.24), 0.0, 1.02),
        (Shape::Cuboid(Vec3::new(0.27, 0.28, 1.0)), 0.0, 0.48),
        (Shape::Cuboid(Vec3::new(0.23, 0.15, 1.0)), 0.0, 0.03),
        (Shape::Capsule(0.13, 0.09), -0.38, 0.52),
        (Shape::Capsule(0.13, 0.08), -0.38, 0.12),
        (Shape::Capsule(0.13, 0.09), 0.38, 0.52),
        (Shape::Capsule(0.13, 0.08), 0.38, 0.12),
        (Shape::Capsule(0.17, 0.1), -0.13, -0.38),
        (Shape::Capsule(0.17, 0.09), -0.13, -0.88),
        (Shape::Capsule(0.17, 0.1), 0.13, -0.38),
        (Shape::Capsule(0.17, 0.09), 0.13, -0.88),
    ];
    for (shape, x, y) in parts {
        let mut body = Body::new(shape, place(x, y)).color(k);
        body.turn = lean;
        recipe.bodies.push(body);
    }
    let joints = [
        (1, 0, 0.0, 0.77, 0.4),
        (1, 2, 0.0, 0.19, 0.3),
        (1, 3, -0.36, 0.7, 1.6),
        (3, 4, -0.38, 0.32, 1.2),
        (1, 5, 0.36, 0.7, 1.6),
        (5, 6, 0.38, 0.32, 1.2),
        (2, 7, -0.13, -0.12, 1.0),
        (7, 8, -0.13, -0.63, 1.2),
        (2, 9, 0.13, -0.12, 1.0),
        (9, 10, 0.13, -0.63, 1.2),
    ];
    for (a, b, x, y, reach) in joints {
        recipe.joints.push(Joint {
            a: first + a,
            b: first + b,
            anchor: place(x, y),
            limits: Some((-reach, reach)),
            slide: None,
            axis: None,
            hold: 0.0,
        });
    }
}

fn wrecking(recipe: &mut Recipe, count: usize) {
    let half = Vec3::new(0.5, 0.25, 0.25);
    let columns = 9;
    for k in 0..count {
        let (row, column) = (k / columns, k % columns);
        let x = (column as f32 - (columns - 1) as f32 / 2.0) * 1.02 + (row % 2) as f32 * 0.5;
        let at = Vec3::new(x - 0.25, half.y + row as f32 * 0.5, 0.0);
        recipe
            .bodies
            .push(Body::new(Shape::Cuboid(half), at).color(row));
    }
    let pivot = Vec3::new(0.0, 13.0, 0.0);
    let anchor = recipe.bodies.len();
    recipe.bodies.push(Body::wall(Shape::Ball(0.2), pivot));
    let mut ball = Body::new(Shape::Ball(1.1), Vec3::new(0.0, 8.0, 9.7)).color(2);
    ball.density = 5.0;
    ball.drag = 0.3;
    let load = ball.at;
    recipe.bodies.push(ball);
    // The cable ends just inside the ball.
    let (along, length) = (load - pivot).normalize_and_length();
    let (radius, length) = (0.08, length - 1.0);
    let mut cable = Body::new(
        Shape::Capsule(length / 2.0 - radius, radius),
        pivot + along * length / 2.0,
    )
    .color(2);
    cable.turn = Quat::from_rotation_arc(Vec3::Y, along);
    cable.density = 5.0;
    cable.drag = 0.3;
    recipe.bodies.push(cable);
    // The ball hangs from the pivot itself: a heavy load on a light cable's joints would
    // stretch them. When it breaks loose, it leaves the cable behind.
    tie(
        recipe,
        0,
        CABLE,
        &[(anchor, anchor + 1, pivot), (anchor + 2, anchor + 1, load)],
    );
    recipe.joints.push(Joint {
        a: anchor,
        b: anchor + 2,
        anchor: pivot,
        limits: None,
        slide: None,
        axis: None,
        hold: 0.0,
    });
}

fn dominoes(recipe: &mut Recipe, count: usize) {
    let half = Vec3::new(0.32, 0.6, 0.08);
    // A spiral that winds outward at a constant gap between tiles.
    let (mut angle, gap) = (4.0_f32, 0.62);
    for k in 0..count {
        let radius = 0.35 * angle;
        if radius > FLOOR_HALF - 1.0 {
            break;
        }
        let at = Vec3::new(angle.cos() * radius, half.y, angle.sin() * radius);
        let mut tile = Body::new(Shape::Cuboid(half), at).color(k / 6);
        // Face along the path.
        tile.turn = Quat::from_rotation_y(-angle);
        if k == 0 {
            let along = Vec3::new(-angle.sin(), 0.0, angle.cos());
            let mut ball = Body::new(Shape::Ball(0.3), at + along * -1.2 + Vec3::Y * 0.3).color(2);
            ball.density = 4.0;
            ball.velocity = along * 5.0;
            recipe.bodies.push(ball);
        }
        recipe.bodies.push(tile);
        angle += gap / radius;
    }
}

fn bridge(recipe: &mut Recipe, count: usize, dice: &mut Dice) {
    let planks = 16;
    let half = Vec3::new(0.38, 0.08, 1.3);
    let pitch = 0.82;
    let start = -(planks as f32) / 2.0 * pitch;
    let y = 3.0;
    let mut last = recipe.bodies.len();
    let tower = Shape::Cuboid(Vec3::new(0.6, 1.6, 1.5));
    recipe
        .bodies
        .push(Body::wall(tower, Vec3::new(start - 0.6, 1.6, 0.0)));
    recipe
        .bodies
        .push(Body::wall(tower, Vec3::new(-start + 0.6, 1.6, 0.0)));
    let far = last + 1;
    for k in 0..=planks {
        let next = if k == planks {
            far
        } else {
            recipe.bodies.len()
        };
        let x = start + k as f32 * pitch;
        if k < planks {
            let mut plank =
                Body::new(Shape::Cuboid(half), Vec3::new(x + pitch / 2.0, y, 0.0)).color(k / 2);
            plank.density = 2.0;
            recipe.bodies.push(plank);
        }
        for z in [-1.1, 1.1] {
            recipe.joints.push(Joint {
                a: last,
                b: next,
                anchor: Vec3::new(x, y, z),
                limits: None,
                slide: None,
                axis: None,
                hold: 0.0,
            });
        }
        last = next;
    }
    for k in 0..count.saturating_sub(planks) {
        let mut body = solid_body(dice, k);
        body.at = Vec3::new(dice.spread(5.0), 5.5 + k as f32 * 0.22, dice.spread(0.8));
        recipe.bodies.push(body);
    }
}

fn cloth(recipe: &mut Recipe, count: usize, dice: &mut Dice) {
    let (width, height, cell) = (6.0, 5.0, 0.25);
    let rail = 6.2;
    let post = Shape::Capsule(rail / 2.0, 0.12);
    for x in [-1.0, 1.0] {
        let at = Vec3::new(x * (width / 2.0 + 0.4), rail / 2.0, 0.0);
        recipe.bodies.push(Body::wall(post, at));
    }
    let bar = Shape::Capsule(width / 2.0 + 0.4, 0.12);
    recipe
        .bodies
        .push(Body::wall(bar, Vec3::Y * rail).angle(FRAC_PI_2));
    recipe.sheets.push(Sheet {
        corner: Vec3::new(-width / 2.0, rail - 0.19, 0.0),
        width,
        height,
        cell,
        color: 1,
    });
    // Things to throw at it, clear of its foot on both sides.
    for k in 0..count / 8 {
        let mut body = solid_body(dice, k);
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let (row, column) = (k / 2 / 6, k / 2 % 6);
        body.at = Vec3::new(
            column as f32 - 2.5,
            0.8 + (row / 3) as f32,
            side * (2.5 + (row % 3) as f32),
        );
        recipe.bodies.push(body);
    }
}

/// How dense things in water are, against water itself, by color.
const DENSITIES: [f32; COLORS as usize] = [1.6, 0.8, 0.3, 0.5, 1.15, 0.15];

fn tank(recipe: &mut Recipe, count: usize, height: f32, dice: &mut Dice) {
    recipe.rig = Some(Rig::Water(Water {
        low: Vec3::new(-FLAT_HALF_WIDTH, 0.1, 0.0),
        high: Vec3::new(FLAT_HALF_WIDTH, height * 0.4, 0.0),
    }));
    let raft = Shape::Cuboid(Vec3::new(1.5, 0.14, 1.0));
    recipe.bodies.push(
        Body::new(raft, Vec3::Y * height * 0.42)
            .color(2)
            .density(0.3),
    );
    for k in 0..count / 2 {
        let body = flat_body(dice, k).at_grid(k, 9, 1.0, height * 0.5);
        recipe
            .bodies
            .push(body.density(DENSITIES[k % DENSITIES.len()]));
    }
}

/// Strings `count` plates out from `from` along x, each hinged to the one before, the first
/// to body `pole`. In 3D, where the hinges stand upright, each has two points.
fn flag(recipe: &mut Recipe, pole: usize, from: Vec3, count: usize, plate: Body, color: usize) {
    let half = plate.shape.half_extents();
    let edges: &[f32] = if half.z < 0.1 { &[-0.9, 0.9] } else { &[0.0] };
    let pitch = half.x * 2.0 + 0.02;
    let mut last = pole;
    for k in 0..count {
        let next = recipe.bodies.len();
        let hinge = from + Vec3::X * pitch * k as f32;
        let mut plate = plate.color(color);
        plate.at = hinge + Vec3::X * pitch / 2.0;
        recipe.bodies.push(plate);
        for edge in edges {
            recipe.joints.push(Joint {
                a: last,
                b: next,
                anchor: hinge + Vec3::Y * half.y * *edge,
                limits: None,
                slide: None,
                axis: None,
                hold: 0.0,
            });
        }
        last = next;
    }
}

fn breeze(recipe: &mut Recipe, count: usize, height: f32, dice: &mut Dice) {
    recipe.rig = Some(Rig::Wind);
    let plate = Body::new(Shape::Cuboid(Vec3::new(0.14, 0.04, 1.0)), Vec3::ZERO).density(8.0);
    for (k, share) in [0.36, 0.52, 0.68].into_iter().enumerate() {
        let x = (k as f32 - 1.0) * 3.0;
        let top = height * share;
        let post = Shape::Cuboid(Vec3::new(0.05, top / 2.0, 1.0));
        let pole = recipe.bodies.len();
        recipe
            .bodies
            .push(Body::wall(post, Vec3::new(x, top / 2.0, 0.0)));
        let from = Vec3::new(x, top, 0.0);
        flag(recipe, pole, from, 7, plate, k);
    }
    for k in 0..count / 4 {
        let body = flat_body(dice, k).at_grid(k, 9, 1.0, height * 0.1);
        recipe.bodies.push(body.density(0.4 + (k % 4) as f32 * 0.6));
    }
}

/// Half the side of the car's floor, in meters.
const TRACK: f32 = 20.0;

fn car(recipe: &mut Recipe, count: usize) {
    for side in [-1.0, 1.0] {
        let edge = side * (TRACK - 0.2);
        let long = Vec3::new(TRACK, 0.6, 0.2);
        let bodies = [
            (long, Vec3::new(0.0, 0.6, edge)),
            (Vec3::new(0.2, 0.6, TRACK), Vec3::new(edge, 0.6, 0.0)),
        ];
        for (half, at) in bodies {
            recipe.bodies.push(Body::wall(Shape::Cuboid(half), at));
        }
    }
    // Ramps to jump, and a washboard for the suspension.
    for (x, z, turn) in [(0.0, -3.0, 0.0), (10.0, 9.0, 1.9), (-11.0, 4.0, 3.6)] {
        let mut ramp = Body::stone(
            Shape::Cuboid(Vec3::new(1.8, 0.2, 2.6)),
            Vec3::new(x, 0.32, z),
        );
        ramp.turn = Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.2);
        recipe.bodies.push(ramp);
    }
    for k in 0..7 {
        let at = Vec3::new(-9.0, -0.02, -14.0 + k as f32 * 1.3);
        recipe
            .bodies
            .push(Body::stone(Shape::Capsule(2.0, 0.17), at).angle(FRAC_PI_2));
    }
    // Split the crates between two walls. Grow them sideways as well as up.
    let half = Vec3::new(0.225, 0.175, 0.175);
    let pitch = 2.0 * half.x + 0.02;
    for (x, z, total) in [(0.0, 8.0, count.div_ceil(2)), (8.0, -6.0, count / 2)] {
        let columns = (total as f32 * 1.25).sqrt().round() as usize;
        for k in 0..total {
            let (row, column) = (k / columns, k % columns);
            let width = columns.min(total - row * columns);
            let center = (width - 1) as f32 / 2.0;
            let stagger = if row % 2 == 0 { -0.15 } else { 0.15 };
            let at = Vec3::new(
                x + pitch * (column as f32 - center + stagger),
                half.y * (2 * row + 1) as f32,
                z,
            );
            recipe
                .bodies
                .push(Body::new(Shape::Cuboid(half), at).color(row));
        }
    }
    truck::build(recipe, Vec3::new(0.0, 0.0, -13.0));
}

fn walker(recipe: &mut Recipe, count: usize, dice: &mut Dice) {
    let deck = 2.0;
    recipe.bodies.push(Body::stone(
        Shape::Cuboid(Vec3::new(2.5, deck / 2.0, 2.0)),
        Vec3::new(0.0, deck / 2.0, -3.5),
    ));
    // Taller than the round foot of a capsule can slide up.
    let steps = 4;
    let (rise, run) = (deck / (steps + 1) as f32, 0.55);
    for k in 0..steps {
        let height = rise * (steps - k) as f32;
        recipe.bodies.push(Body::stone(
            Shape::Cuboid(Vec3::new(1.5, height / 2.0, run / 2.0)),
            Vec3::new(0.0, height / 2.0, -1.5 + run * (k as f32 + 0.5)),
        ));
    }
    // A slope up the side, for those who cannot climb the steps.
    let slope = 0.4_f32;
    let length = deck / slope.sin();
    let half = Vec3::new(length / 2.0, 0.15, 1.2);
    let middle = Vec3::new(2.5 + length * slope.cos() / 2.0, deck / 2.0, -3.5);
    let down = Quat::from_rotation_z(-slope);
    let mut ramp = Body::stone(Shape::Cuboid(half), middle - down * Vec3::Y * half.y);
    ramp.turn = down;
    recipe.bodies.push(ramp);
    for k in 0..count / 5 {
        let size = 0.25 + dice.unit() * 0.15;
        let turn = Vec2::from_angle(k as f32 * 0.7);
        let at = turn * (5.5 + (k % 3) as f32 * 1.1) + Vec2::new(0.0, 1.0);
        if at.y < 0.0 {
            continue;
        }
        let mut crate_ = Body::new(
            Shape::Cuboid(Vec3::splat(size)),
            Vec3::new(at.x, size, at.y),
        )
        .color(k)
        .density(0.4);
        crate_.turn = Quat::from_rotation_y(dice.spread(1.0));
        recipe.bodies.push(crate_);
    }
    let body = recipe.bodies.len();
    recipe
        .bodies
        .push(Body::new(Shape::Capsule(0.45, 0.35), Vec3::new(0.0, 0.9, 3.6)).color(2));
    // Eyes, to see which way it faces.
    for x in [-0.13, 0.13] {
        recipe.trims.push(Trim::new(
            body,
            Vec3::new(x, 0.5, 0.3),
            Vec3::new(0.06, 0.09, 0.05),
            RUBBER,
        ));
    }
    recipe.rig = Some(Rig::Walker(body));
}

fn arm(recipe: &mut Recipe, count: usize) {
    let mut links = vec![recipe.bodies.len()];
    recipe.bodies.push(Body::stone(
        Shape::Cuboid(Vec3::new(0.8, 0.3, 0.8)),
        Vec3::Y * 0.3,
    ));
    let mut hinges = Vec::new();
    let mut at = Vec3::Y * 0.6;
    let mut turn = Quat::IDENTITY;
    // Each link: its half size, how far it bends from the last one, and about which axis.
    let parts = [
        (Vec3::new(0.5, 0.35, 0.5), Vec3::Y, 0.0, 4),
        (Vec3::new(0.22, 1.3, 0.22), Vec3::X, 0.5, 1),
        (Vec3::new(0.18, 1.15, 0.18), Vec3::X, 1.3, 2),
        (Vec3::new(0.14, 0.4, 0.14), Vec3::X, 0.7, 1),
    ];
    for (half, axis, bend, color) in parts {
        hinges.push(Hinge {
            anchor: at,
            axis: turn * axis,
        });
        turn *= Quat::from_axis_angle(axis, bend);
        links.push(recipe.bodies.len());
        let mut link = Body::new(Shape::Cuboid(half), at + turn * Vec3::Y * half.y).color(color);
        link.turn = turn;
        recipe.bodies.push(link);
        at += turn * Vec3::Y * half.y * 2.0;
    }
    if let Some(&body) = links.last() {
        recipe.trims.push(Trim::new(
            body,
            Vec3::Y * 0.4,
            Vec3::new(0.3, 0.08, 0.2),
            PALE,
        ));
    }
    recipe.rig = Some(Rig::Arm { links, hinges });
    // Towers around it, to knock down.
    let half = Vec3::new(0.3, 0.3, 0.3);
    let towers = (count / 20).clamp(1, 14);
    for k in 0..count / 4 {
        let (tower, level) = (k % towers, k / towers);
        let out = Vec2::from_angle((tower as f32 + 0.5) / towers as f32 * std::f32::consts::TAU);
        let at = out * 3.6;
        let at = Vec3::new(at.x, half.y + level as f32 * half.y * 2.0, at.y);
        recipe
            .bodies
            .push(Body::new(Shape::Cuboid(half), at).color(tower).density(0.3));
    }
}

fn pool(recipe: &mut Recipe, count: usize, dice: &mut Dice) {
    let (half, deep) = (5.5, 4.0);
    let rim = (FLOOR_HALF - half) / 2.0;
    let mid = half + rim;
    let slabs = [
        (
            Vec3::new(FLOOR_HALF, deep / 2.0, rim),
            Vec3::new(0.0, 0.0, mid),
        ),
        (
            Vec3::new(FLOOR_HALF, deep / 2.0, rim),
            Vec3::new(0.0, 0.0, -mid),
        ),
        (Vec3::new(rim, deep / 2.0, half), Vec3::new(mid, 0.0, 0.0)),
        (Vec3::new(rim, deep / 2.0, half), Vec3::new(-mid, 0.0, 0.0)),
    ];
    for (size, at) in slabs {
        let at = at - Vec3::Y * deep / 2.0;
        recipe.bodies.push(Body::wall(Shape::Cuboid(size), at));
    }
    recipe.bodies.push(Body::wall(
        Shape::Cuboid(Vec3::new(FLOOR_HALF, 0.25, FLOOR_HALF)),
        Vec3::Y * (-deep - 0.25),
    ));
    recipe.rig = Some(Rig::Water(Water {
        low: Vec3::new(-half, -deep, -half),
        high: Vec3::new(half, -0.35, half),
    }));
    let raft = Shape::Cuboid(Vec3::new(1.6, 0.2, 1.1));
    recipe.bodies.push(
        Body::new(raft, Vec3::new(2.0, 0.2, 2.0))
            .color(2)
            .density(0.3),
    );
    for k in 0..count / 2 {
        let mut body = solid_body(dice, k);
        body.at.y += 1.0;
        recipe
            .bodies
            .push(body.density(DENSITIES[k % DENSITIES.len()]));
    }
}

fn flags(recipe: &mut Recipe, count: usize, dice: &mut Dice) {
    recipe.rig = Some(Rig::Wind);
    let plate = Body::new(Shape::Cuboid(Vec3::new(0.24, 0.75, 0.03)), Vec3::ZERO).density(5.0);
    for k in 0..3 {
        let foot = Vec3::new(k as f32 * 4.5 - 6.0, 0.0, k as f32 * -2.5 + 2.0);
        let half = 2.6 + k as f32 * 0.5;
        let pole = recipe.bodies.len();
        let post = Shape::Capsule(half, 0.09);
        recipe.bodies.push(Body::wall(post, foot + Vec3::Y * half));
        let from = foot + Vec3::new(0.12, half * 2.0 - 0.8, 0.0);
        flag(recipe, pole, from, 6, plate, k);
    }
    for k in 0..count / 3 {
        let mut body = solid_body(dice, k);
        body.at.y = 0.5 + (k / 20) as f32;
        body.at.x *= 2.0;
        body.at.z *= 2.0;
        recipe
            .bodies
            .push(body.density(0.15 + (k % 4) as f32 * 0.25));
    }
}

fn pulleys(recipe: &mut Recipe, count: usize, dice: &mut Dice) {
    let (rail, reach) = (7.0, 5.4);
    for x in [-1.0, 1.0] {
        let post = Shape::Capsule(rail / 2.0, 0.14);
        recipe
            .bodies
            .push(Body::wall(post, Vec3::new(x * reach, rail / 2.0, 0.0)));
    }
    let beam = Shape::Capsule(reach, 0.14);
    recipe
        .bodies
        .push(Body::wall(beam, Vec3::Y * rail).angle(FRAC_PI_2));
    let mut all = Vec::new();
    for k in 0..4 {
        let x = k as f32 * 2.5 - 3.75;
        // Uneven pairs, so each starts to move at once.
        let sizes = [0.42, 0.42 + (k % 2) as f32 * 0.08 + 0.03];
        let heights = [2.2 + k as f32 * 0.4, 4.6 - k as f32 * 0.3];
        let mut pulley = Pulley {
            weights: [0; 2],
            knots: [Vec3::ZERO; 2],
            over: [Vec3::ZERO; 2],
            length: 0.0,
        };
        for side in 0..2 {
            let (half, y) = (sizes[side], heights[side]);
            let at = Vec3::new(x + side as f32 * 1.2 - 0.6, y, 0.0);
            pulley.weights[side] = recipe.bodies.len();
            pulley.knots[side] = Vec3::Y * half;
            pulley.over[side] = at.with_y(rail);
            pulley.length += rail - y - half;
            let body = Body::new(Shape::Cuboid(Vec3::splat(half)), at);
            recipe.bodies.push(body.color(k * 2 + side));
        }
        all.push(pulley);
    }
    recipe.rig = Some(Rig::Pulleys(all));
    for k in 0..count / 8 {
        let mut body = solid_body(dice, k);
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        body.at = Vec3::new(
            (k / 2 % 6) as f32 * 1.4 - 3.5,
            0.6 + (k / 36) as f32,
            side * (2.4 + (k / 12 % 3) as f32 * 1.1),
        );
        recipe.bodies.push(body);
    }
}
