//! An 18-wheeler and the yard it parks in, in meters and as large as the real ones.
//!
//! Parts have their origin on the ground, with +z ahead and +x to the driver's left. The
//! tractor's is under its fifth wheel and the trailer's under its kingpin, so both are in the
//! same place while the two are coupled.

use std::sync::Arc;

use bevy::math::{Quat, Vec2, Vec3, vec3};

use super::Prism;

/// How far the tires' middles are from the ground.
pub const RADIUS: f32 = 0.51;
/// Half as wide as one tire.
pub const TREAD: f32 = 0.14;
/// The steer axle, and the two drive axles.
pub const STEER_Z: f32 = 5.95;
pub const DRIVES_Z: [f32; 2] = [0.41, -0.91];
/// The trailer's two axles.
pub const TANDEM_Z: [f32; 2] = [-11.8, -13.04];
/// Between them, which is the point a trailer turns about.
pub const TANDEM: f32 = -12.42;
/// From the middle of the drive axles to the steer axle.
pub const WHEELBASE: f32 = 6.2;
/// Where tires stand to either side: one in front, and two side by side elsewhere.
pub const STEER_X: f32 = 1.03;
pub const DUAL_X: [f32; 2] = [0.8, 1.13];
/// The front of the tractor, the back of its sleeper and the end of its frame.
pub const BUMPER: f32 = 7.2;
pub const CAB_BACK: f32 = 1.75;
pub const FRAME_END: f32 = -1.75;
/// The front and the back of the trailer, 53 feet apart.
pub const NOSE: f32 = 0.91;
pub const TAIL: f32 = -15.24;
/// Half as wide as the trailer, and where its floor and its roof are.
pub const HALF_WIDTH: f32 = 1.3;
pub const FLOOR: f32 = 1.2;
pub const ROOF: f32 = 4.1;
/// Where the trailer rests on the tractor.
pub const PLATE: f32 = 1.15;
/// What they weigh, in kilograms. The trailer is about half loaded.
const TRACTOR: f32 = 8_600.0;
const TRAILER: f32 = 22_000.0;
const CAR: f32 = 1_500.0;
const CONE: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Tractor,
    Trailer,
    /// Without a tractor, on its landing gear.
    Parked,
    Cone,
    Car,
}

/// A box by its lowest and highest corners.
fn slab(low: Vec3, high: Vec3) -> Prism {
    Prism {
        corners: vec![
            Vec2::new(low.x, low.y),
            Vec2::new(high.x, low.y),
            Vec2::new(high.x, high.y),
            Vec2::new(low.x, high.y),
        ],
        back: low.z,
        front: high.z,
    }
}

/// The same, as wide to either side.
fn even(half: f32, [bottom, top]: [f32; 2], [back, front]: [f32; 2]) -> Prism {
    slab(vec3(-half, bottom, back), vec3(half, top, front))
}

impl Part {
    /// What bodies feel of it. Wheels are boxes that stop short of the ground, for the tires
    /// carry the truck and these only knock things over.
    pub fn prisms(self) -> Vec<Prism> {
        let wheels = |z: f32, long: f32| even(1.27, [0.12, 1.04], [z - long, z + long]);
        let van = || even(HALF_WIDTH, [FLOOR, ROOF], [TAIL, NOSE]);
        match self {
            Self::Tractor => vec![
                even(1.05, [0.5, 2.05], [4.9, 6.95]),
                even(1.22, [0.9, 3.9], [CAB_BACK, 4.9]),
                even(1.22, [0.35, 0.9], [1.9, 4.2]),
                even(0.45, [0.6, 1.1], [FRAME_END, CAB_BACK]),
                even(1.2, [0.3, 0.95], [6.95, BUMPER]),
                wheels(STEER_Z, 0.5),
                wheels(-0.25, 1.17),
            ],
            Self::Trailer | Self::Parked => {
                // The legs are down while it stands alone.
                let feet = if self == Self::Parked { 0.0 } else { 0.42 };
                vec![
                    van(),
                    even(0.95, [feet, FLOOR], [-2.65, -2.4]),
                    even(1.2, [0.5, FLOOR], [TAIL, TAIL + 0.12]),
                    wheels(TANDEM, 1.13),
                ]
            }
            Self::Cone => {
                let cone = |deep: f32| Prism {
                    corners: vec![
                        Vec2::new(-0.17, 0.05),
                        Vec2::new(0.17, 0.05),
                        Vec2::new(0.04, 1.0),
                        Vec2::new(-0.04, 1.0),
                    ],
                    back: -deep,
                    front: deep,
                };
                vec![even(0.25, [0.0, 0.05], [-0.25, 0.25]), cone(0.1)]
            }
            Self::Car => vec![
                even(0.9, [0.25, 0.85], [-2.25, 2.25]),
                even(0.78, [0.85, 1.42], [-1.6, 0.9]),
                even(0.88, [0.0, 0.3], [-1.75, 1.75]),
            ],
        }
    }

    pub fn half_extents(self) -> Vec3 {
        match self {
            Self::Tractor => vec3(1.27, 3.9, BUMPER),
            Self::Trailer | Self::Parked => vec3(HALF_WIDTH, ROOF, -TAIL),
            Self::Cone => vec3(0.25, 1.0, 0.25),
            Self::Car => vec3(0.9, 1.42, 2.25),
        }
    }

    /// The density that gives it its weight, for engines weigh shapes by volume.
    pub fn density(self) -> f32 {
        let weight = match self {
            Self::Tractor => TRACTOR,
            Self::Trailer | Self::Parked => TRAILER,
            Self::Cone => CONE,
            Self::Car => CAR,
        };
        weight / self.volume().0
    }

    /// How much weight there is on the ground, and how far ahead of its origin.
    pub fn weight(self) -> (f32, f32) {
        let (volume, middle) = self.volume();
        (self.density() * volume, middle)
    }

    fn volume(self) -> (f32, f32) {
        let (mut all, mut moment) = (0.0, 0.0);
        for prism in self.prisms() {
            let next = prism.corners.iter().cycle().skip(1);
            let area: f32 = prism
                .corners
                .iter()
                .zip(next)
                .map(|(a, b)| a.perp_dot(*b))
                .sum();
            let volume = area / 2.0 * (prism.front - prism.back);
            all += volume;
            moment += volume * (prism.front + prism.back) / 2.0;
        }
        (all, moment / all)
    }
}

/// The way something faces that is turned by `heading`. At 0 it faces down the screen.
pub fn ahead(heading: f32) -> Vec3 {
    Quat::from_rotation_y(heading) * Vec3::Z
}

/// Where the back of the trailer belongs, and which way the trailer then faces.
#[derive(Clone, Copy, Debug)]
pub struct Bay {
    pub at: Vec3,
    pub heading: f32,
    /// Half as wide as the space between its lines.
    pub half: f32,
    /// At a dock the back must be right against it.
    pub dock: bool,
    /// The truck drives in forward, over where the back will be.
    pub through: bool,
}

/// A stripe on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Stripe {
    pub from: Vec2,
    pub to: Vec2,
    pub wide: f32,
    pub color: u32,
}

/// A warehouse with its doors in a wall that faces +z.
#[derive(Clone, Debug)]
pub struct House {
    /// Its left and right ends, and where the wall is.
    pub from: f32,
    pub to: f32,
    pub wall: f32,
    /// The middle of each door.
    pub doors: Vec<f32>,
}

/// What stands still, and is drawn as one.
#[derive(Clone, Debug, Default)]
pub struct Yard {
    pub night: bool,
    /// Keeps the -x side free of trees so a side-view camera never looks through foliage.
    pub clear_side: bool,
    /// The paved ground, by its corners in x and z.
    pub low: Vec2,
    pub high: Vec2,
    pub stripes: Vec<Stripe>,
    pub houses: Vec<House>,
    /// Light poles, and concrete barriers by their middle and half their size.
    pub poles: Vec<Vec2>,
    pub walls: Vec<(Vec2, Vec2)>,
}

/// One tire as it is now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tire {
    pub trailer: bool,
    /// Its middle, seen from its part of the truck.
    pub at: Vec3,
    /// How far it is steered to the left, and how far it has rolled.
    pub steer: f32,
    pub roll: f32,
}

/// What the renderer needs to know about the truck beyond where its two bodies are.
#[derive(Clone, Debug)]
pub struct Look {
    pub tractor: usize,
    pub trailer: usize,
    pub tires: [Tire; 18],
    pub braking: bool,
    pub backing: bool,
    pub yard: Arc<Yard>,
}
