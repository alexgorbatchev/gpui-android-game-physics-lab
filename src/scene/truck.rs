//! Hard points for the trophy truck, in meters from the chassis center. Forward is +z.
//! All the links, hubs and the axle are bodies so a replay carries the whole suspension.

use std::ops::RangeInclusive;

use bevy::math::{Mat3, Quat, Vec3, vec3};

use super::{Body, Joint, RUBBER, Recipe, Rig, STEEL, Shape};

pub const HALF_BASE: f32 = 1.5;
pub const HALF_TRACK: f32 = 0.95;
pub const RADIUS: f32 = 0.45;
/// Half as wide as a tire.
pub const TREAD: f32 = 0.15;
const HUB_Y: f32 = -0.27;
const KINGPIN: f32 = 0.89;
const SIDES: [f32; 2] = [-1.0, 1.0];

#[derive(Clone, Debug)]
pub struct Truck {
    pub chassis: usize,
    pub axle: usize,
    pub front: [Front; 2],
    /// Lower trailing arm and upper link on each side.
    pub rear: [[usize; 2]; 2],
    /// Front wheels first, then rear. The other arrays follow the same order.
    pub wheels: [usize; 4],
    pub spin: [usize; 4],
    pub shocks: [Shock; 4],
    /// Which of the trucks in a race it is, from 0. Its parts touch those of the others alone.
    pub order: usize,
    /// Only the frame and the tires touch anything, which is cheaper with several trucks.
    pub slim: bool,
}

impl Truck {
    /// Whether a part of it touches anything.
    pub fn feels(&self, body: usize) -> bool {
        !self.slim || body == self.chassis || self.wheels.contains(&body)
    }

    /// The truck goes into the recipe in one piece, chassis first and wheels last.
    pub fn bodies(&self) -> RangeInclusive<usize> {
        self.chassis..=self.wheels[3]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Front {
    pub arms: [usize; 2],
    pub upright: usize,
    pub knuckle: usize,
    pub steer: usize,
}

/// A coilover from a tower on the frame to a point on a moving lower arm.
#[derive(Clone, Copy, Debug)]
pub struct Shock {
    pub top: Vec3,
    pub arm: usize,
    pub foot: Vec3,
    /// From the top eye to the foot at design ride height.
    pub span: Vec3,
}

impl Shock {
    /// The truck's weight takes up the first part of the stroke.
    pub fn free_length(self) -> f32 {
        self.span.length() + 0.11
    }

    pub const BUMP: f32 = 0.18;
    pub const DROOP: f32 = 0.22;
}

pub fn tower(side: f32, end: f32) -> Vec3 {
    let ahead = if end < 0.0 { 0.24 } else { 0.0 };
    vec3(0.54 * side, 0.352, end * HALF_BASE + ahead)
}

pub fn seat(k: usize) -> Vec3 {
    let z = if k < 2 { HALF_BASE } else { -HALF_BASE };
    vec3(SIDES[k % 2] * HALF_TRACK, HUB_Y, z)
}

/// Both wishbones hinge fore and aft, with the upper one a little shorter for camber gain.
pub fn wishbones(side: f32) -> [[Vec3; 2]; 2] {
    let pin = |x, y| vec3(side * x, y, HALF_BASE);
    [
        [pin(0.20, -0.31), pin(KINGPIN, HUB_Y - 0.135)],
        [pin(0.27, -0.05), pin(KINGPIN, HUB_Y + 0.135)],
    ]
}

/// The upper links meet near the differential, locating the axle sideways as it rolls.
pub fn four_link(side: f32) -> [[Vec3; 2]; 2] {
    let pin = |x, y, forward| vec3(x * side, y, forward - HALF_BASE);
    [
        [pin(0.56, -0.225, 1.32), pin(0.68, HUB_Y - 0.072, 0.0)],
        [pin(0.53, 0.026, 1.08), pin(0.12, HUB_Y + 0.17, 0.0)],
    ]
}

struct Frame<'a> {
    recipe: &'a mut Recipe,
    origin: Vec3,
    chassis: usize,
}

impl Frame<'_> {
    fn part(&mut self, half: Vec3, at: Vec3, mass: f32) -> usize {
        let id = self.recipe.bodies.len();
        let density = mass / (8.0 * half.x * half.y * half.z);
        self.recipe.bodies.push(Body {
            color: STEEL,
            ..Body::new(Shape::Cuboid(half), self.origin + at).density(density)
        });
        id
    }

    fn joint(&mut self, a: usize, b: usize, pin: Vec3, axis: Option<Vec3>) -> usize {
        let id = self.recipe.joints.len();
        self.recipe.joints.push(Joint {
            a,
            b,
            axis,
            anchor: self.origin + pin,
            limits: None,
            slide: None,
            hold: 0.0,
        });
        id
    }

    /// Each arm runs along its local z axis from the frame to the outboard pivot.
    fn arm(&mut self, [a, b]: [Vec3; 2], width: f32, mass: f32) -> usize {
        let (along, length) = (b - a).normalize_and_length();
        let id = self.part(vec3(width, 0.041, length * 0.5), (a + b) * 0.5, mass);
        let across = Vec3::Y.cross(along).normalize();
        self.recipe.bodies[id].turn =
            Quat::from_mat3(&Mat3::from_cols(across, along.cross(across), along));
        id
    }

    fn front(&mut self, side: f32) -> Front {
        let [low, high] = wishbones(side);
        let center = (low[1] + high[1]) * 0.5;
        let upright = self.part(vec3(0.082, 0.15, 0.115), center, 1.05);
        let lower = self.arm(low, 0.16, 0.9);
        let upper = self.arm(high, 0.13, 0.65);
        for (arm, pins) in [(lower, low), (upper, high)] {
            let pivot = self.joint(self.chassis, arm, pins[0], Some(Vec3::Z));
            self.recipe.joints[pivot].limits = Some((-0.68, 0.68));
        }
        self.joint(lower, upright, low[1], Some(Vec3::Z));
        self.joint(upper, upright, high[1], None);

        // Steering is separate from wheel spin and from the upright's camber.
        let knuckle = self.part(vec3(0.10, 0.133, 0.133), center, 1.05);
        let steer = self.joint(upright, knuckle, center, Some(Vec3::Y));
        self.recipe.joints[steer].limits = Some((-0.8, 0.8));
        Front {
            arms: [lower, upper],
            upright,
            knuckle,
            steer,
        }
    }

    fn rear(&mut self, side: f32, axle: usize) -> [usize; 2] {
        let [low, high] = four_link(side);
        let lower = self.arm(low, 0.048, 1.0);
        let upper = self.arm(high, 0.028, 0.65);
        for (arm, [a, b]) in [(lower, low), (upper, high)] {
            self.joint(self.chassis, arm, a, None);
            self.joint(arm, axle, b, None);
        }
        [lower, upper]
    }

    fn shock(&self, k: usize, arm: usize) -> Shock {
        let top = tower(SIDES[k % 2], if k < 2 { 1.0 } else { -1.0 });
        let lower = &self.recipe.bodies[arm];
        let along = if k < 2 { 0.46 } else { 0.64 };
        let foot = Vec3::Z * along * lower.shape.half_extents().z;
        let span = lower.at + lower.turn * foot - (self.origin + top);
        Shock {
            top,
            arm,
            foot,
            span,
        }
    }
}

pub(super) fn build(recipe: &mut Recipe, start: Vec3) {
    let truck = assemble(recipe, start);
    recipe.rig = Some(Rig::Car(Box::new(truck)));
}

/// Adds one truck for a race, which stands on `start` and faces along `turn`.
pub fn enter(recipe: &mut Recipe, start: Vec3, turn: Quat, order: usize) -> Truck {
    let joints = recipe.joints.len();
    let truck = assemble(recipe, Vec3::ZERO);
    for body in &mut recipe.bodies[truck.bodies()] {
        body.at = start + turn * body.at;
        body.turn = turn * body.turn;
    }
    // Low enough to slide before it tips.
    recipe.bodies[truck.chassis].ballast = 0.3;
    for joint in &mut recipe.joints[joints..] {
        joint.anchor = start + turn * joint.anchor;
        joint.axis = joint.axis.map(|axis| turn * axis);
    }
    Truck {
        order,
        slim: true,
        ..truck
    }
}

fn assemble(recipe: &mut Recipe, start: Vec3) -> Truck {
    let chassis = recipe.bodies.len();
    let origin = start + Vec3::Y * (RADIUS - HUB_Y);
    let hull = Shape::Cuboid(vec3(0.75, 0.3, HALF_BASE + 0.55));
    recipe.bodies.push(Body {
        ballast: 0.15,
        ..Body::new(hull, origin).color(1).density(7.5)
    });
    let mut frame = Frame {
        recipe,
        origin,
        chassis,
    };
    let axle = frame.part(vec3(0.79, 0.085, 0.085), vec3(0.0, HUB_Y, -HALF_BASE), 2.6);
    let front = SIDES.map(|side| frame.front(side));
    let rear = SIDES.map(|side| frame.rear(side, axle));
    let carriers = [front[0].knuckle, front[1].knuckle, axle, axle];
    let wheels = std::array::from_fn(|k| {
        let wheel = frame.recipe.bodies.len();
        frame.recipe.bodies.push(Body {
            color: RUBBER,
            grip: 5.0,
            bounce: Some(0.0),
            ..Body::new(Shape::Wheel(TREAD, RADIUS), origin + seat(k)).density(8.0)
        });
        wheel
    });
    let spin = std::array::from_fn(|k| frame.joint(carriers[k], wheels[k], seat(k), Some(Vec3::X)));
    let lower = [front[0].arms[0], front[1].arms[0], rear[0][0], rear[1][0]];
    let shocks = std::array::from_fn(|k| frame.shock(k, lower[k]));
    Truck {
        chassis,
        axle,
        front,
        rear,
        wheels,
        spin,
        shocks,
        order: 0,
        slim: false,
    }
}
