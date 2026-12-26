//! The building: what is on each floor, and where everything stands.
//!
//! Seen from the front, a wing of rooms lies to either side of a hall. The shafts and the
//! stairs are at the back of the hall, with their doors to the viewer. x goes to the right, y up
//! and z to the viewer, in meters. The doors of the shafts are at z = 0.

use bevy::math::{Vec2, Vec3};

pub const FLOORS: (usize, usize) = (4, 20);
pub const SHAFTS: (usize, usize) = (1, 6);

/// How wide a wing is, and what a shaft and the stairs take of the hall.
pub const WING: f32 = 7.2;
pub const PITCH: f32 = 2.5;
pub const STAIRS: f32 = 4.0;
/// Where the building begins and ends.
pub const BACK: f32 = -2.9;
pub const FRONT: f32 = 4.2;
/// From one floor to the next, the first of which is higher, and how thick a floor is.
pub const STOREY: f32 = 3.5;
pub const FIRST: f32 = 4.4;
pub const SLAB: f32 = 0.32;
/// How deep the pit is and how far a shaft goes on above the last floor.
pub const PIT: f32 = 2.6;
pub const HEADROOM: f32 = 4.2;
/// Where people walk along a floor.
pub const AISLE: f32 = 1.7;
/// Half as wide as the way through a door, for the wings and for a shaft.
pub const GATE: f32 = 0.62;
pub const DOOR: f32 = 0.55;
/// How far out from the building the street goes on, to the stairs of the metro.
pub const STREET: f32 = 13.0;
/// A car, by half its width, its height and how far its front is from the landing doors.
pub const CAR_HALF: f32 = 0.95;
pub const CAR_HIGH: f32 = 2.35;
pub const SILL: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Room {
    Lobby,
    Cafe,
    Office,
    Flat,
    Hotel,
    Restaurant,
    Conference,
    Gym,
    Terrace,
}

impl Room {
    pub fn name(self) -> &'static str {
        match self {
            Self::Lobby => "Lobby",
            Self::Cafe => "Café",
            Self::Office => "Offices",
            Self::Flat => "Flats",
            Self::Hotel => "Hotel",
            Self::Restaurant => "Restaurant",
            Self::Conference => "Conference",
            Self::Gym => "Gym",
            Self::Terrace => "Terrace",
        }
    }
}

/// What the building is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Usage {
    Mixed,
    Offices,
    Flats,
    Hotel,
}

impl Usage {
    pub const ALL: [(&'static str, Self); 4] = [
        ("Mixed", Self::Mixed),
        ("Offices", Self::Offices),
        ("Flats", Self::Flats),
        ("Hotel", Self::Hotel),
    ];

    /// The rooms to the left and right of the hall on every floor.
    fn rooms(self, floors: usize) -> Vec<[Room; 2]> {
        use Room::{Cafe, Conference, Flat, Gym, Hotel, Lobby, Office, Restaurant, Terrace};
        let top = floors - 1;
        (0..floors)
            .map(|floor| match self {
                _ if floor == 0 => [Lobby, Cafe],
                Self::Mixed if floor == top => [Terrace; 2],
                Self::Mixed if floor == top - 1 && floors > 5 => [Restaurant; 2],
                Self::Mixed => {
                    let below = if floors > 5 { top - 1 } else { top };
                    let offices = (below as f32 * 0.6).round() as usize;
                    match floor {
                        k if k == offices && floors > 7 => [Conference, Gym],
                        k if k <= offices => [Office; 2],
                        _ => [Flat; 2],
                    }
                }
                Self::Offices if floor == top => [Restaurant, Conference],
                Self::Offices => [Office; 2],
                Self::Flats if floor == top => [Gym, Terrace],
                Self::Flats => [Flat; 2],
                Self::Hotel if floor == top => [Terrace; 2],
                Self::Hotel if floor == top - 1 => [Restaurant, Gym],
                Self::Hotel if floor == 1 && floors > 6 => [Conference; 2],
                Self::Hotel => [Hotel; 2],
            })
            .collect()
    }
}

/// How somebody holds a place in a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Stand,
    Sit,
    Lie,
    Run,
}

/// A place in a room: how far from the hall and from the shaft doors, and which way it faces.
/// 0 looks at the viewer and a quarter turn looks away from the hall.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub at: Vec2,
    pub face: f32,
    pub pose: Pose,
}

const fn seat(u: f32, z: f32, face: f32, pose: Pose) -> Seat {
    Seat {
        at: Vec2::new(u, z),
        face,
        pose,
    }
}

const AWAY: f32 = std::f32::consts::PI;
const OUT: f32 = std::f32::consts::FRAC_PI_2;
const IN: f32 = -std::f32::consts::FRAC_PI_2;

use Pose::{Lie, Run, Sit, Stand};

const OFFICE: [Seat; 12] = [
    seat(1.2, -1.72, AWAY, Sit),
    seat(2.9, -1.72, AWAY, Sit),
    seat(4.6, -1.72, AWAY, Sit),
    seat(6.3, -1.72, AWAY, Sit),
    seat(1.2, -0.92, 0.0, Sit),
    seat(2.9, -0.92, 0.0, Sit),
    seat(4.6, -0.92, 0.0, Sit),
    seat(6.3, -0.92, 0.0, Sit),
    seat(1.4, 3.4, OUT, Sit),
    seat(3.2, 3.4, IN, Sit),
    seat(5.2, 3.6, AWAY, Sit),
    seat(6.0, 3.6, AWAY, Sit),
];
const FLAT: [Seat; 7] = [
    seat(5.25, -1.75, 0.0, Lie),
    seat(6.05, -1.75, 0.0, Lie),
    seat(1.3, -2.25, 0.0, Sit),
    seat(2.2, -2.25, 0.0, Sit),
    seat(1.0, 3.4, OUT, Sit),
    seat(2.7, 3.4, IN, Sit),
    seat(5.4, 3.0, 0.0, Stand),
];
const HOTEL: [Seat; 6] = [
    seat(1.35, -1.75, 0.0, Lie),
    seat(2.05, -1.75, 0.0, Lie),
    seat(4.95, -1.75, 0.0, Lie),
    seat(5.65, -1.75, 0.0, Lie),
    seat(1.7, 3.5, AWAY, Sit),
    seat(5.3, 3.5, AWAY, Sit),
];
const RESTAURANT: [Seat; 16] = [
    seat(0.75, -1.6, OUT, Sit),
    seat(2.15, -1.6, IN, Sit),
    seat(2.95, -1.6, OUT, Sit),
    seat(4.35, -1.6, IN, Sit),
    seat(5.15, -1.6, OUT, Sit),
    seat(6.55, -1.6, IN, Sit),
    seat(1.45, -2.35, 0.0, Sit),
    seat(3.65, -2.35, 0.0, Sit),
    seat(5.85, -2.35, 0.0, Sit),
    seat(1.45, -0.85, AWAY, Sit),
    seat(3.65, -0.85, AWAY, Sit),
    seat(5.85, -0.85, AWAY, Sit),
    seat(1.3, 3.4, OUT, Sit),
    seat(2.7, 3.4, IN, Sit),
    seat(4.3, 3.4, OUT, Sit),
    seat(5.7, 3.4, IN, Sit),
];
const CONFERENCE: [Seat; 25] = {
    let mut all = [seat(6.1, -0.6, IN, Stand); 25];
    let mut k = 0;
    while k < 24 {
        let row = [-2.35, -1.7, -1.05, -0.4, 3.05, 3.7][k / 4];
        all[k] = seat(1.0 + (k % 4) as f32 * 0.95, row, OUT, Sit);
        k += 1;
    }
    all
};
const GYM: [Seat; 8] = [
    seat(1.3, -1.6, 0.0, Run),
    seat(2.7, -1.6, 0.0, Run),
    seat(4.1, -1.6, 0.0, Run),
    seat(5.9, -1.7, 0.0, Sit),
    seat(5.9, -0.4, 0.0, Stand),
    seat(1.8, 3.4, 0.0, Stand),
    seat(3.6, 3.4, 0.0, Stand),
    seat(5.4, 3.4, 0.0, Stand),
];
const TERRACE: [Seat; 10] = [
    seat(1.2, -1.6, 0.0, Sit),
    seat(2.7, -1.6, 0.0, Sit),
    seat(4.2, -1.6, 0.0, Sit),
    seat(5.7, -1.6, 0.0, Sit),
    seat(1.1, 3.4, OUT, Stand),
    seat(2.3, 3.4, IN, Stand),
    seat(3.4, 3.4, OUT, Stand),
    seat(4.6, 3.4, IN, Stand),
    seat(5.6, 3.4, OUT, Stand),
    seat(6.7, 3.4, IN, Stand),
];
const LOBBY: [Seat; 7] = [
    seat(1.7, -2.3, 0.0, Stand),
    seat(3.9, -2.2, 0.0, Sit),
    seat(4.7, -2.2, 0.0, Sit),
    seat(5.5, -2.2, 0.0, Sit),
    seat(2.2, 3.6, AWAY, Sit),
    seat(3.0, 3.6, AWAY, Sit),
    seat(5.4, 3.6, AWAY, Sit),
];
const CAFE: [Seat; 11] = [
    seat(6.2, -2.35, 0.0, Stand),
    seat(0.8, -1.5, OUT, Sit),
    seat(2.2, -1.5, IN, Sit),
    seat(3.0, -1.5, OUT, Sit),
    seat(4.4, -1.5, IN, Sit),
    seat(1.5, -2.25, 0.0, Sit),
    seat(3.7, -2.25, 0.0, Sit),
    seat(1.2, 3.4, OUT, Sit),
    seat(2.6, 3.4, IN, Sit),
    seat(3.8, 3.4, OUT, Sit),
    seat(5.2, 3.4, IN, Sit),
];

impl Room {
    pub fn seats(self) -> &'static [Seat] {
        match self {
            Self::Lobby => &LOBBY,
            Self::Cafe => &CAFE,
            Self::Office => &OFFICE,
            Self::Flat => &FLAT,
            Self::Hotel => &HOTEL,
            Self::Restaurant => &RESTAURANT,
            Self::Conference => &CONFERENCE,
            Self::Gym => &GYM,
            Self::Terrace => &TERRACE,
        }
    }

    /// The seats that only those who work there take.
    pub fn staffed(self) -> usize {
        usize::from(matches!(self, Self::Lobby | Self::Cafe))
    }
}

/// A place in the building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub floor: usize,
    /// 0 for the wing on the left and 1 for the one on the right.
    pub side: usize,
    pub seat: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub rooms: Vec<[Room; 2]>,
    pub shafts: usize,
    pub usage: Usage,
}

impl Plan {
    pub fn new(usage: Usage, floors: usize, shafts: usize) -> Self {
        let floors = floors.clamp(FLOORS.0, FLOORS.1);
        Self {
            rooms: usage.rooms(floors),
            shafts: shafts.clamp(SHAFTS.0, SHAFTS.1),
            usage,
        }
    }

    pub fn floors(&self) -> usize {
        self.rooms.len()
    }

    pub fn top(&self) -> usize {
        self.rooms.len() - 1
    }

    /// Whether the last floor lies under the open sky, but for the hall.
    pub fn open(&self, side: usize) -> bool {
        self.rooms[self.top()][side] == Room::Terrace
    }

    /// How high the floor is that people walk on.
    pub fn level(&self, floor: usize) -> f32 {
        match floor {
            0 => 0.0,
            k => FIRST + (k - 1) as f32 * STOREY,
        }
    }

    /// From this floor to the next.
    pub fn storey(&self, floor: usize) -> f32 {
        if floor == 0 { FIRST } else { STOREY }
    }

    /// The floor nearest to a height.
    pub fn nearest(&self, high: f32) -> usize {
        let floors = 0..self.floors();
        let off = |floor: usize| (self.level(floor) - high).abs();
        floors
            .min_by(|&a, &b| off(a).total_cmp(&off(b)))
            .unwrap_or(0)
    }

    /// Where the roof of the hall is, and with it the floor of the machine room.
    pub fn roof(&self) -> f32 {
        self.level(self.top()) + HEADROOM
    }

    /// How wide the hall is, with the stairs.
    pub fn hall(&self) -> f32 {
        self.shafts as f32 * PITCH + STAIRS
    }

    /// The left or the right end of the hall.
    pub fn end(&self, side: usize) -> f32 {
        [-0.5, 0.5][side] * self.hall()
    }

    /// Which way a wing goes from the hall.
    pub fn out(side: usize) -> f32 {
        [-1.0, 1.0][side]
    }

    /// Half as wide as the building.
    pub fn half(&self) -> f32 {
        self.hall() / 2.0 + WING
    }

    /// The middle of a shaft.
    pub fn shaft(&self, k: usize) -> f32 {
        self.end(0) + (k as f32 + 0.5) * PITCH
    }

    /// Where the stairs begin and end.
    pub fn stairs(&self) -> [f32; 2] {
        [self.end(1) - STAIRS, self.end(1)]
    }

    /// The way up from a floor to the next one: along the front flight, across the landing, up
    /// the flight behind it and back to where the next one begins.
    pub fn climb(&self, floor: usize) -> [Vec3; 5] {
        let [left, right] = self.stairs();
        let (near, far) = (left + 0.5, right - 0.6);
        let high = self.storey(floor);
        [
            Vec3::new(near, 0.0, -0.75),
            Vec3::new(far, high / 2.0, -0.75),
            Vec3::new(far, high / 2.0, -1.95),
            Vec3::new(near, high, -1.95),
            Vec3::new(near, high, -0.75),
        ]
    }

    pub fn room(&self, spot: Spot) -> Room {
        self.rooms[spot.floor][spot.side]
    }

    /// Where a place is on its floor, and which way it faces: 0 is to the viewer and a quarter
    /// turn is to the right.
    pub fn seat(&self, spot: Spot) -> (Vec2, f32, Pose) {
        let seat = self.room(spot).seats()[spot.seat];
        let out = Self::out(spot.side);
        let x = self.end(spot.side) + out * seat.at.x;
        (Vec2::new(x, seat.at.y), seat.face * out, seat.pose)
    }

    /// Which part of a floor a place is in: a wing, or the hall between them.
    pub fn zone(&self, x: f32) -> Zone {
        if x < self.end(0) {
            Zone::Wing(0)
        } else if x > self.end(1) {
            Zone::Wing(1)
        } else {
            Zone::Hall
        }
    }

    /// The nearest place to `at` where somebody can stand, on foot and outside the shafts.
    pub fn inside(&self, floor: usize, at: Vec2) -> Vec2 {
        let front = FRONT - 0.3;
        // Through a door in the wall of a wing, there is only the way through.
        let near = |x: f32| (at.x - x).abs() < 0.32;
        let half = self.half();
        if near(self.end(0)) || near(self.end(1)) || floor == 0 && (near(half) || near(-half)) {
            return Vec2::new(at.x, at.y.clamp(AISLE - GATE, AISLE + GATE));
        }
        if at.x.abs() > half {
            // The street, which only the ground floor has.
            let x = if floor == 0 {
                at.x.clamp(-half - STREET, half + STREET)
            } else {
                at.x.clamp(-half + 0.3, half - 0.3)
            };
            return Vec2::new(x, at.y.clamp(0.2, 3.4));
        }
        match self.zone(at.x) {
            // The stairs begin behind the front of the shafts.
            Zone::Hall if (at.x - self.stairs()[0] - 0.5).abs() < 0.45 => {
                Vec2::new(at.x, at.y.clamp(-1.1, front))
            }
            Zone::Hall => Vec2::new(at.x, at.y.clamp(0.3, front)),
            Zone::Wing(_) => Vec2::new(
                if floor == 0 {
                    at.x
                } else {
                    at.x.clamp(-half + 0.3, half - 0.3)
                },
                at.y.clamp(BACK + 0.4, front),
            ),
        }
    }

    /// The corners on the way from one place on a floor to another.
    pub fn route(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let region = |at: Vec2| {
            let half = self.half();
            match self.zone(at.x) {
                _ if at.x < -half => 0,
                Zone::Wing(0) => 1,
                Zone::Hall => 2,
                Zone::Wing(_) if at.x <= half => 3,
                Zone::Wing(_) => 4,
            }
        };
        let (a, b) = (region(from), region(to));
        // Everybody keeps to the right.
        let lane = AISLE + 0.3 * (to.x - from.x).signum();
        let mut way = Vec::new();
        if a != b || matches!(a, 1 | 3) {
            if matches!(a, 1 | 3) {
                // Out of a row of desks before anything else.
                way.push(Vec2::new(from.x, lane));
            }
            let doors = [-self.half(), self.end(0), self.end(1), self.half()];
            if a < b {
                way.extend(doors[a..b].iter().map(|&x| Vec2::new(x, lane)));
            } else {
                way.extend(doors[b..a].iter().rev().map(|&x| Vec2::new(x, lane)));
            }
            if matches!(b, 1 | 3) {
                way.push(Vec2::new(to.x, lane));
            }
        }
        way.push(to);
        way
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Hall,
    Wing(usize),
}

/// How deep a car is that holds so many.
pub fn depth(places: usize) -> f32 {
    // What the rules allow for each person, on top of the first few.
    let area = 0.37 + 0.152 * places as f32;
    (area / (2.0 * CAR_HALF)).clamp(1.05, 2.15)
}

/// How many stand side by side in it.
pub fn across(places: usize) -> usize {
    if places > 16 { 5 } else { 4 }
}

/// Where the `k`th place is in a car, from the middle of its floor. The first ones are at the
/// back.
pub fn place(k: usize, places: usize) -> Vec2 {
    let across = across(places);
    let rows = places.div_ceil(across);
    let deep = depth(places);
    let (row, column) = (k / across, k % across);
    // From the sides to the middle.
    let order = [0, across - 1, 1, across - 2, 2][column.min(4)];
    let wide = 2.0 * CAR_HALF - 0.5;
    let x = (order as f32 / (across - 1) as f32 - 0.5) * wide;
    let step = (deep - 0.5) / (rows.max(2) - 1) as f32;
    let z = -deep / 2.0 + 0.25 + row as f32 * step;
    Vec2::new(x, z)
}

/// How far the middle of a car is behind the landing doors.
pub fn middle(places: usize) -> f32 {
    -SILL - depth(places) / 2.0
}
