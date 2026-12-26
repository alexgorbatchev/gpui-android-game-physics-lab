//! The levels: where the truck starts, where the trailer goes and what is in the way.
//!
//! Up the screen is −z, where docks and bays are. A truck that backs up the screen then goes
//! to the side its steering wheel is turned to.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::{Quat, Vec2, Vec3, vec3};

use super::drive::Gear;
use crate::scene::{
    Body, Joint, Recipe, Shape, UNSEEN,
    semi::{Bay, House, PLATE, Part, Stripe, TAIL, Yard, ahead},
};

pub const NAMES: [&str; 10] = [
    "Pull through",
    "Straight back",
    "One bay over",
    "At an angle",
    "Loading dock",
    "Blind side",
    "At the curb",
    "Truck stop, 2 a.m.",
    "Long way round",
    "Last dock",
];

/// The time a careful driver takes, in seconds.
pub const PARS: [f32; 10] = [
    40.0, 45.0, 75.0, 60.0, 90.0, 100.0, 90.0, 100.0, 140.0, 130.0,
];

/// Behind a dock's bumpers, in meters.
const BUMPERS: f32 = 0.14;
/// Half as wide as a bay, and from one to the next.
const HALF_BAY: f32 = 1.85;
const PITCH: f32 = 4.2;

const WHITE: u32 = 0xd9_dc_d8;
const YELLOW: u32 = 0xe0_b0_35;

/// What a truck should stay off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cone,
    Dock,
    Solid,
}

pub struct Lot {
    pub recipe: Recipe,
    pub yard: Yard,
    pub bay: Bay,
    /// Bodies in the way.
    pub things: Vec<(usize, Kind)>,
    pub tractor: usize,
    pub trailer: usize,
    pub gear: Gear,
}

impl Lot {
    fn add(&mut self, mut body: Body, heading: f32) -> usize {
        body.turn = Quat::from_rotation_y(heading);
        self.recipe.bodies.push(body);
        self.recipe.bodies.len() - 1
    }

    fn part(&mut self, part: Part, at: Vec3, heading: f32, fixed: bool, color: u8) -> usize {
        let body = Body {
            fixed,
            color,
            bounce: Some(0.0),
            ..Body::new(Shape::Semi(part), at).density(part.density())
        };
        self.add(body, heading)
    }

    fn block(&mut self, at: Vec3, half: Vec3, kind: Kind) {
        let mut body = Body::wall(Shape::Cuboid(half), at);
        body.color = UNSEEN;
        body.bounce = Some(0.0);
        let k = self.add(body, 0.0);
        self.things.push((k, kind));
    }

    fn cone(&mut self, x: f32, z: f32) {
        let k = self.part(Part::Cone, vec3(x, 0.0, z), 0.0, false, 0);
        self.things.push((k, Kind::Cone));
    }

    /// Cones from one place to another, both included.
    fn cones(&mut self, from: Vec2, to: Vec2, count: usize) {
        for k in 0..count {
            let at = from.lerp(to, k as f32 / (count - 1).max(1) as f32);
            self.cone(at.x, at.y);
        }
    }

    /// A trailer that stands with the middle of its back at a place.
    fn parked(&mut self, x: f32, z: f32, heading: f32, color: u8) {
        let at = vec3(x, 0.0, z) - ahead(heading) * TAIL;
        let k = self.part(Part::Parked, at, heading, true, color);
        self.things.push((k, Kind::Solid));
    }

    /// The same with its tractor.
    fn rig(&mut self, x: f32, z: f32, heading: f32, color: u8) {
        let at = vec3(x, 0.0, z) - ahead(heading) * TAIL;
        self.parked(x, z, heading, color);
        let k = self.part(Part::Tractor, at, heading, true, color);
        self.things.push((k, Kind::Solid));
    }

    fn car(&mut self, x: f32, z: f32, heading: f32, color: u8) {
        let k = self.part(Part::Car, vec3(x, 0.0, z), heading, false, color);
        self.things.push((k, Kind::Solid));
    }

    fn pole(&mut self, x: f32, z: f32) {
        self.yard.poles.push(Vec2::new(x, z));
        self.block(vec3(x, 1.5, z), vec3(0.3, 1.5, 0.3), Kind::Solid);
    }

    /// A concrete barrier.
    fn wall(&mut self, x: f32, z: f32, half: Vec2) {
        self.yard.walls.push((Vec2::new(x, z), half));
        self.block(vec3(x, 0.45, z), vec3(half.x, 0.45, half.y), Kind::Solid);
    }

    fn stripe(&mut self, from: (f32, f32), to: (f32, f32), color: u32) {
        self.yard.stripes.push(Stripe {
            from: from.into(),
            to: to.into(),
            wide: 0.13,
            color,
        });
    }

    /// A warehouse along the top of the yard, with a bay for each of its doors.
    fn house(&mut self, from: f32, to: f32, doors: &[f32]) {
        self.yard.houses.push(House {
            from,
            to,
            wall: 0.0,
            doors: doors.to_vec(),
        });
        let middle = (from + to) / 2.0;
        self.block(
            vec3(middle, 3.0, -4.0),
            vec3((to - from) / 2.0, 3.0, 4.0),
            Kind::Dock,
        );
        for x in doors {
            for side in [-1.0, 1.0] {
                let x = x + side * PITCH / 2.0;
                self.stripe((x, 0.2), (x, 17.5), WHITE);
            }
        }
    }

    /// Low walls all around the paved ground.
    fn fence(&mut self) {
        let (low, high) = (self.yard.low, self.yard.high);
        let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
        for side in [-1.0, 1.0] {
            let x = middle.x + side * half.x;
            self.wall(x, middle.y, Vec2::new(0.25, half.y));
            let z = middle.y + side * half.y;
            // A warehouse closes that side.
            if side > 0.0 || self.yard.houses.is_empty() {
                self.wall(middle.x, z, Vec2::new(half.x, 0.25));
            }
        }
    }

    /// Lines of bays side by side, that begin at a place and run `along`.
    fn bays(&mut self, first: Vec2, across: Vec2, count: usize, along: f32, long: f32) {
        let way = ahead(along);
        let way = Vec2::new(way.x, way.z) * long;
        for k in 0..=count {
            let from = first + across * k as f32;
            self.stripe(from.into(), (from + way).into(), WHITE);
        }
    }
}

/// Where the middle of the back of the trailer is at first, and which way the truck faces.
type Start = (f32, f32, f32);

pub fn lot(level: usize) -> Lot {
    let at_dock = |x: f32| Bay {
        at: vec3(x, 0.0, BUMPERS),
        heading: 0.0,
        half: HALF_BAY,
        dock: true,
        through: false,
    };
    let open = |x: f32, z: f32, heading: f32| Bay {
        at: vec3(x, 0.0, z),
        heading,
        half: HALF_BAY,
        dock: false,
        through: level == 0,
    };
    // Each level's start, bay, and the corners of its paved ground.
    let (start, bay, low, high): (Start, Bay, (f32, f32), (f32, f32)) = match level {
        0 => (
            (5.0, 50.0, PI),
            open(0.0, 7.5, PI),
            (-24.0, -26.0),
            (24.0, 56.0),
        ),
        1 => (
            (0.0, 25.0, 0.0),
            open(0.0, 1.5, 0.0),
            (-20.0, -6.0),
            (20.0, 58.0),
        ),
        2 => (
            (-4.2, 27.0, 0.0),
            open(0.0, 1.5, 0.0),
            (-24.0, -6.0),
            (24.0, 68.0),
        ),
        3 => (
            (12.5, 32.5, FRAC_PI_2 * 0.5),
            at_dock(0.0),
            (-32.0, -1.0),
            (36.0, 56.0),
        ),
        4 => (
            (-19.0, 23.0, FRAC_PI_2),
            at_dock(-4.2),
            (-36.0, -1.0),
            (36.0, 50.0),
        ),
        5 => (
            (19.0, 23.0, -FRAC_PI_2),
            at_dock(4.2),
            (-36.0, -1.0),
            (36.0, 50.0),
        ),
        6 => (
            (-23.0, 7.6, FRAC_PI_2),
            open(-13.0, 2.2, FRAC_PI_2),
            (-34.0, -2.5),
            (50.0, 32.0),
        ),
        7 => (
            (-25.0, 31.0, FRAC_PI_2),
            open(0.0, 1.5, 0.0),
            (-40.0, -3.0),
            (40.0, 82.0),
        ),
        8 => ((-27.0, 78.0, PI), at_dock(8.4), (-34.0, -1.0), (40.0, 84.0)),
        _ => (
            (23.0, 23.0, -FRAC_PI_2),
            at_dock(8.4),
            (-32.0, -1.0),
            (38.0, 45.0),
        ),
    };
    let mut lot = Lot {
        recipe: Recipe::default(),
        yard: Yard {
            night: level == 7,
            low: low.into(),
            high: high.into(),
            ..Yard::default()
        },
        bay,
        things: Vec::new(),
        tractor: 0,
        trailer: 0,
        gear: if level == 1 { Gear::Back } else { Gear::Ahead },
    };
    let mut ground = Body::wall(Shape::Cuboid(vec3(150.0, 0.5, 150.0)), Vec3::NEG_Y * 0.5);
    ground.color = UNSEEN;
    lot.recipe.bodies.push(ground);
    let (x, z, heading) = start;
    let at = vec3(x, 0.0, z) - ahead(heading) * TAIL;
    lot.tractor = lot.part(Part::Tractor, at, heading, false, 0);
    lot.trailer = lot.part(Part::Trailer, at, heading, false, 0);
    lot.recipe.joints.push(Joint {
        a: lot.tractor,
        b: lot.trailer,
        anchor: at + Vec3::Y * PLATE,
        limits: None,
        slide: None,
        axis: None,
        hold: 0.0,
    });
    furnish(&mut lot, level);
    lot.fence();
    lot
}

fn furnish(lot: &mut Lot, level: usize) {
    let v = Vec2::new;
    match level {
        0 => {
            lot.bays(v(-12.6 - 2.1, 9.5), v(PITCH, 0.0), 7, PI, 26.0);
            for (k, x) in [-12.6, -8.4, -4.2, 4.2, 8.4, 12.6].into_iter().enumerate() {
                if k == 1 {
                    lot.parked(x, 8.0, PI, 3);
                } else {
                    lot.rig(x, 8.0, PI, k as u8 + 1);
                }
            }
            for x in [-19.0, 19.0] {
                lot.pole(x, 12.0);
                lot.pole(x, 40.0);
            }
        }
        1 => {
            lot.cones(v(-2.6, 2.0), v(-2.6, 24.0), 7);
            lot.cones(v(2.6, 2.0), v(2.6, 24.0), 7);
            lot.cones(v(-1.3, -0.6), v(1.3, -0.6), 3);
            lot.parked(-9.5, 1.0, 0.0, 1);
            lot.parked(9.5, 1.0, 0.0, 4);
            lot.pole(-15.0, 26.0);
            lot.pole(15.0, 26.0);
        }
        2 => {
            lot.bays(v(-6.3, 1.0), v(PITCH, 0.0), 2, 0.0, 20.0);
            lot.cones(v(-2.1, 3.0), v(-2.1, 18.0), 5);
            lot.cones(v(2.1, 3.0), v(2.1, 18.0), 5);
            lot.cones(v(-1.2, -0.8), v(1.2, -0.8), 3);
            lot.parked(-12.0, 1.0, 0.0, 2);
            lot.car(9.0, 6.0, 0.0, 0);
            lot.car(12.0, 6.0, 0.0, 3);
            lot.car(15.0, 6.0, PI, 5);
            lot.pole(-18.0, 34.0);
            lot.pole(18.0, 34.0);
        }
        3 => {
            let doors = [-12.6, -8.4, -4.2, 0.0, 4.2, 8.4, 12.6];
            lot.house(-20.0, 20.0, &doors);
            lot.cones(v(-2.3, 3.0), v(-2.3, 14.0), 4);
            lot.cones(v(2.3, 3.0), v(2.3, 14.0), 4);
            lot.parked(-12.6, 0.2, 0.0, 1);
            lot.parked(12.6, 0.2, 0.0, 4);
            lot.pole(-26.0, 6.0);
            lot.pole(26.0, 6.0);
        }
        4 => {
            let doors = [-16.8, -12.6, -8.4, -4.2, 0.0, 4.2, 8.4, 12.6];
            lot.house(-23.0, 20.0, &doors);
            lot.parked(-8.4, 0.2, 0.0, 1);
            lot.parked(0.0, 0.2, 0.0, 3);
            lot.parked(12.6, 0.2, 0.0, 2);
            lot.pole(-30.0, 8.0);
            lot.pole(28.0, 8.0);
            lot.car(-32.0, 44.0, 0.0, 5);
            lot.car(-29.0, 44.0, 0.0, 0);
        }
        5 => {
            let doors = [-12.6, -8.4, -4.2, 0.0, 4.2, 8.4, 12.6, 16.8];
            lot.house(-20.0, 23.0, &doors);
            lot.parked(8.4, 0.2, 0.0, 5);
            lot.parked(0.0, 0.2, 0.0, 1);
            lot.parked(-12.6, 0.2, 0.0, 4);
            lot.pole(30.0, 8.0);
            lot.pole(-28.0, 8.0);
        }
        6 => {
            // The curb is at the top, with the space between two rigs.
            lot.stripe((-16.0, 4.1), (17.0, 4.1), WHITE);
            lot.stripe((-16.0, 0.4), (-16.0, 4.1), WHITE);
            lot.stripe((17.0, 0.4), (17.0, 4.1), WHITE);
            lot.parked(-33.2, 2.2, FRAC_PI_2, 1);
            lot.car(21.5, 2.0, FRAC_PI_2, 1);
            lot.car(27.5, 2.0, FRAC_PI_2, 3);
            lot.car(33.5, 2.0, FRAC_PI_2, 0);
            for k in 0..9 {
                let x = -30.0 + k as f32 * 8.0;
                lot.stripe((x, 11.5), (x + 4.0, 11.5), YELLOW);
            }
            for x in [-20.0, -14.0, 12.0, 22.0] {
                lot.car(x, 29.0, -FRAC_PI_2, (x as i32).unsigned_abs() as u8 % 6);
            }
            lot.pole(0.0, 30.5);
            lot.pole(34.0, 30.5);
        }
        7 => {
            lot.bays(v(-14.7, 1.0), v(PITCH, 0.0), 7, 0.0, 23.0);
            for (k, x) in [-12.6, -8.4, -4.2, 4.2, 8.4].into_iter().enumerate() {
                lot.rig(x, 1.6, 0.0, [4, 2, 1, 3, 5][k]);
            }
            for (k, x) in [-21.0, -12.0, 4.0, 13.0].into_iter().enumerate() {
                lot.rig(x, 79.0, PI, [3, 0, 4, 1][k]);
            }
            for x in [-20.0, 16.5] {
                lot.pole(x, 2.0);
            }
            lot.pole(-30.0, 52.0);
            lot.pole(30.0, 40.0);
        }
        8 => {
            let doors = [-16.8, -12.6, -8.4, 0.0, 4.2, 8.4, 12.6, 16.8, 21.0];
            lot.house(-23.0, 26.0, &doors);
            for (x, color) in [(-16.8, 2), (-8.4, 5), (4.2, 1), (12.6, 4)] {
                lot.parked(x, 0.2, 0.0, color);
            }
            // Around the first barrier, and through the gap between the cones.
            lot.wall(-14.5, 52.0, v(5.5, 0.3));
            lot.wall(-9.0, 62.0, v(0.3, 10.0));
            lot.wall(12.0, 52.0, v(14.0, 0.3));
            lot.cones(v(-21.0, 38.0), v(-21.0, 50.0), 4);
            lot.cones(v(-6.0, 37.0), v(-6.0, 50.0), 4);
            for (k, x) in [0.0, 3.0, 6.0, 12.0, 15.0].into_iter().enumerate() {
                lot.car(x, 56.0, PI, k as u8);
            }
            lot.pole(30.0, 44.0);
            lot.pole(-30.0, 30.0);
        }
        _ => {
            let doors = [-12.6, -8.4, -4.2, 0.0, 4.2, 8.4, 12.6, 16.8];
            lot.house(-20.0, 23.0, &doors);
            for (x, color) in [(-8.4, 3), (0.0, 2), (4.2, 1), (12.6, 5)] {
                lot.parked(x, 0.2, 0.0, color);
            }
            for (k, x) in [-30.0, -27.0].into_iter().enumerate() {
                lot.car(x, 41.5, 0.0, k as u8 + 2);
            }
            lot.cones(v(24.0, 12.0), v(30.0, 12.0), 3);
            lot.pole(30.0, 6.0);
            lot.pole(-24.0, 8.0);
        }
    }
}
