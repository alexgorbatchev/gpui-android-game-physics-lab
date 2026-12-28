//! Who lives and works in the building, what they look like, and what they mean to do today.

use bevy::math::{Vec2, Vec3};

use super::{
    luck::Luck,
    plan::{Plan, Pose, Room, Spot, Usage},
};

pub const HOUR: f64 = 3600.0;
/// When a day begins: everybody is asleep then.
pub const DAWN: f64 = 4.0 * HOUR;
pub const DAY: f64 = 24.0 * HOUR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Worker,
    Resident,
    Guest,
    Visitor,
    Cleaner,
    Guard,
    Mover,
    Staff,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Self::Worker => "Works here",
            Self::Resident => "Lives here",
            Self::Guest => "Hotel guest",
            Self::Visitor => "Visitor",
            Self::Cleaner => "Cleaner",
            Self::Guard => "Night guard",
            Self::Mover => "Mover",
            Self::Staff => "Staff",
        }
    }
}

/// What somebody has with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cargo {
    Nothing,
    Bag,
    Suitcase,
    /// A cleaner's trolley.
    Trolley,
    /// Furniture on a dolly, by what it is.
    Furniture(u8),
}

impl Cargo {
    /// In kilograms.
    pub fn mass(self) -> f32 {
        match self {
            Self::Nothing => 0.0,
            Self::Bag => 4.0,
            Self::Suitcase => 18.0,
            Self::Trolley => 45.0,
            Self::Furniture(_) => 95.0,
        }
    }

    /// How many people would fit in its place.
    pub fn room(self) -> usize {
        match self {
            Self::Nothing | Self::Bag => 0,
            Self::Suitcase => 1,
            Self::Trolley => 2,
            Self::Furniture(_) => 3,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// In meters.
    pub height: f32,
    /// How broad, as a share of the usual.
    pub build: f32,
    /// Each a color of its kind.
    pub skin: u8,
    pub hair: u8,
    pub top: u8,
    pub legs: u8,
    pub shoes: u8,
    pub long_hair: bool,
    pub skirt: bool,
    pub hat: bool,
}

/// Something to do.
#[derive(Clone, Copy, Debug)]
pub struct Errand {
    /// Seconds since midnight, on past 24 hours.
    pub at: f64,
    /// `None` is out of the house.
    pub to: Option<Spot>,
    pub cargo: Cargo,
}

/// On the way to somewhere.
#[derive(Clone, Copy, Debug)]
pub struct Journey {
    pub to: Option<Spot>,
    pub began: f64,
    /// When they got to the lifts, and when they got into one.
    pub called: Option<f64>,
    pub boarded: Option<f64>,
}

impl Journey {
    /// The floor to get to.
    pub fn floor(&self) -> usize {
        self.to.map_or(0, |spot| spot.floor)
    }
}

/// What to do at the end of a walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Settle,
    Queue,
    Stairs,
    Leave,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Doing {
    /// Out of the house.
    Away,
    /// Where they meant to be.
    Rest,
    Walk(Goal),
    /// For a lift.
    Wait,
    /// Called into this lift, and walking to its door or through it.
    Board(usize),
    Ride(usize),
    /// On the way out of this lift.
    Alight(usize),
    /// Up or down the stairs, by how far along the flights of this storey.
    Climb {
        storey: usize,
        along: f32,
        up: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Person {
    pub role: Role,
    pub look: Look,
    /// Without what they carry, in kilograms.
    pub mass: f32,
    /// How fast they walk, in m/s.
    pub brisk: f32,
    /// How long they wait before they think of the stairs, in seconds.
    pub patience: f32,
    /// The place that is theirs, if any.
    pub own: Option<Spot>,
    /// What is still to do today, the next thing last.
    pub errands: Vec<Errand>,
    pub cargo: Cargo,

    pub doing: Doing,
    pub journey: Option<Journey>,
    /// Where they are, or are on the way to with a place kept.
    pub spot: Option<Spot>,
    pub floor: usize,
    /// On the floor, seen from above. In a lift, from the middle of its floor.
    pub at: Vec2,
    /// How high over the floor, on stairs.
    pub up: f32,
    /// Which way they look, 0 at the viewer.
    pub face: f32,
    /// How far they walked, which moves their legs, and how fast they go now.
    pub steps: f32,
    pub going: f32,
    /// The corners left on their way, the next one last.
    pub way: Vec<Vec2>,
    /// The lift they were told to take, and the one they stand at.
    pub told: Option<usize>,
    pub shaft: usize,
    /// Their place in a lift.
    pub place: usize,
    /// When they got where they are.
    pub since: f64,
    /// A lift they just had to get out of, because it was too heavy.
    pub shuns: Option<usize>,
    /// Whether they already thought about the stairs.
    pub stayed: bool,
    /// Where they go back to after an alarm.
    pub back: Option<Spot>,
}

impl Person {
    pub fn new(role: Role, luck: &mut Luck) -> Self {
        let height = luck.around(1.7, 0.09);
        let build = luck.around(1.0, 0.1);
        let look = Look {
            height,
            build,
            skin: luck.pick(5) as u8,
            hair: luck.pick(6) as u8,
            top: match role {
                Role::Cleaner => 20,
                Role::Guard => 21,
                Role::Mover => 22,
                Role::Staff => 23,
                Role::Worker => luck.pick(9) as u8,
                _ => 4 + luck.pick(16) as u8,
            },
            legs: match role {
                Role::Guard | Role::Staff => 0,
                _ => luck.pick(7) as u8,
            },
            shoes: luck.pick(3) as u8,
            long_hair: luck.chance(0.42),
            skirt: matches!(role, Role::Worker | Role::Visitor | Role::Resident)
                && luck.chance(0.16),
            hat: role == Role::Mover || role == Role::Guard || luck.chance(0.05),
        };
        Self {
            role,
            mass: (22.5 * height * height * build * build).clamp(44.0, 112.0),
            brisk: luck.within(1.05, 1.5),
            patience: luck.within(80.0, 240.0),
            look,
            own: None,
            errands: Vec::new(),
            cargo: Cargo::Nothing,
            doing: Doing::Away,
            journey: None,
            spot: None,
            floor: 0,
            at: Vec2::ZERO,
            up: 0.0,
            face: 0.0,
            steps: luck.unit() * 4.0,
            going: 0.0,
            way: Vec::new(),
            told: None,
            shaft: 0,
            place: 0,
            since: 0.0,
            shuns: None,
            stayed: false,
            back: None,
        }
    }

    /// With what they carry, in kilograms.
    pub fn weight(&self) -> f32 {
        self.mass + self.cargo.mass()
    }

    /// How many places they take in a lift.
    pub fn room(&self) -> usize {
        1 + self.cargo.room()
    }

    /// The lift they are in, whole.
    pub fn riding(&self) -> Option<usize> {
        match self.doing {
            Doing::Ride(lift) | Doing::Alight(lift) => Some(lift),
            _ => None,
        }
    }

    /// Whether they are anywhere to be seen.
    pub fn here(&self) -> bool {
        self.doing != Doing::Away
    }

    /// Where their feet are, for somebody who is not in a lift.
    pub fn feet(&self, plan: &Plan) -> Vec3 {
        Vec3::new(self.at.x, plan.level(self.floor) + self.up, self.at.y)
    }

    /// Adds something to do. They must be added in order.
    fn plan(&mut self, hour: f32, to: Option<Spot>, cargo: Cargo) {
        let at = f64::from(hour) * HOUR;
        // Nobody can be in two places, and each takes a while.
        let last = self.errands.last().map_or(DAWN, |errand| errand.at + 240.0);
        self.errands.push(Errand {
            at: at.max(last),
            to,
            cargo,
        });
    }
}

/// The seats of a kind of room, all over the building.
struct Seats {
    free: Vec<Spot>,
}

impl Seats {
    fn of(plan: &Plan, room: Room) -> Self {
        let mut free = Vec::new();
        for (floor, rooms) in plan.rooms.iter().enumerate() {
            for (side, _) in rooms.iter().enumerate().filter(|(_, own)| **own == room) {
                let seats = room.staffed()..room.seats().len();
                free.extend(seats.map(|seat| Spot { floor, side, seat }));
            }
        }
        Self { free }
    }

    /// Takes one for good.
    fn take(&mut self, luck: &mut Luck) -> Option<Spot> {
        (!self.free.is_empty()).then(|| self.free.swap_remove(luck.pick(self.free.len())))
    }

    fn any(&self, luck: &mut Luck) -> Option<Spot> {
        (!self.free.is_empty()).then(|| self.free[luck.pick(self.free.len())])
    }
}

/// Everybody who will be in the building in a day that begins at dawn, with all they mean to do.
/// `crowd` is how many there are, where 1 is usual.
pub fn day(plan: &Plan, crowd: f32, luck: &mut Luck) -> Vec<Person> {
    let mut all = Vec::new();
    let mut desks = Seats::of(plan, Room::Office);
    let mut beds = Seats::of(plan, Room::Flat);
    let mut rooms = Seats::of(plan, Room::Hotel);
    // Where people go to eat, to sit and to meet. Whoever finds no seat there stays outside.
    let mut tables = Seats::of(plan, Room::Restaurant);
    tables.free.extend(Seats::of(plan, Room::Cafe).free);
    let meals = tables.free.len();
    let mut spare = Seats::of(plan, Room::Terrace);
    spare.free.extend(Seats::of(plan, Room::Gym).free);
    spare.free.extend(Seats::of(plan, Room::Lobby).free);
    let halls = Seats::of(plan, Room::Conference);
    let nothing = Cargo::Nothing;

    // The last two seats of an office are for meetings.
    let meeting = Seats {
        free: {
            let (meet, own) = desks.free.iter().partition(|spot| spot.seat >= 10);
            desks.free = own;
            meet
        },
    };
    let workers = (desks.free.len() as f32 * (0.9 * crowd).min(1.0)) as usize;
    for _ in 0..workers {
        let Some(desk) = desks.take(luck) else { break };
        let mut one = Person::new(Role::Worker, luck);
        one.own = Some(desk);
        let bag = if luck.chance(0.6) {
            Cargo::Bag
        } else {
            nothing
        };
        one.plan(luck.around(8.75, 0.36).max(6.8), Some(desk), bag);
        if luck.chance(0.35) {
            let at = luck.within(9.8, 11.4);
            let to = match luck.pick(3) {
                0 => halls.any(luck).or_else(|| meeting.any(luck)),
                1 => spare.any(luck),
                _ => meeting.any(luck),
            };
            one.plan(at, to.or(Some(desk)), nothing);
            one.plan(at + luck.within(0.2, 0.7), Some(desk), nothing);
        }
        let lunch = luck.around(12.4, 0.35);
        if luck.chance(0.85) {
            let to = if luck.chance(0.62) {
                tables.any(luck)
            } else {
                None
            };
            one.plan(lunch, to, nothing);
            one.plan(lunch + luck.within(0.5, 0.8), Some(desk), nothing);
        }
        if luck.chance(0.45) {
            let at = luck.within(14.0, 16.0);
            let to = if luck.chance(0.5) {
                meeting.any(luck)
            } else {
                spare.any(luck)
            };
            one.plan(at, to.or(Some(desk)), nothing);
            one.plan(at + luck.within(0.2, 0.8), Some(desk), nothing);
        }
        one.plan(luck.around(17.6, 0.5), None, bag);
        all.push(one);
    }

    let living = (beds.free.len() as f32 * (0.8 * crowd).min(1.0)) as usize;
    // Beds first.
    beds.free.sort_by_key(|spot| spot.seat);
    for spot in beds.free.drain(..living) {
        let mut one = Person::new(Role::Resident, luck);
        one.own = Some(spot);
        one.spot = Some(spot);
        if luck.chance(0.62) {
            let out = luck.around(7.75, 0.5);
            one.plan(out, None, Cargo::Bag);
            one.plan(
                luck.around(17.8, 0.9).max(out + 3.0),
                Some(spot),
                Cargo::Bag,
            );
        } else {
            for hour in [9.5, 13.0, 15.5] {
                if luck.chance(0.6) {
                    let at = hour + luck.within(0.0, 1.5);
                    let to = if luck.chance(0.6) {
                        None
                    } else {
                        spare.any(luck)
                    };
                    one.plan(at, to, nothing);
                    one.plan(at + luck.within(0.4, 1.4), Some(spot), Cargo::Bag);
                }
            }
        }
        if luck.chance(0.45) {
            let at = luck.within(19.0, 21.0);
            let to = match luck.pick(3) {
                0 => None,
                1 => tables.any(luck),
                _ => spare.any(luck),
            };
            one.plan(at, to, nothing);
            one.plan(at + luck.within(0.8, 2.2), Some(spot), nothing);
        }
        all.push(one);
    }

    let guests = (rooms.free.len() as f32 * (0.85 * crowd).min(1.0)) as usize;
    for k in 0..guests {
        let Some(bed) = rooms.take(luck) else { break };
        let mut one = Person::new(Role::Guest, luck);
        one.own = Some(bed);
        // Half of them leave today, and as many come.
        if k % 2 == 0 {
            one.spot = Some(bed);
            let at = luck.within(7.0, 8.6);
            one.plan(at, tables.any(luck), nothing);
            one.plan(at + 0.6, Some(bed), nothing);
            if luck.chance(0.5) {
                one.plan(luck.around(10.2, 0.6), None, Cargo::Suitcase);
                all.push(one);
                continue;
            }
            one.plan(luck.around(10.4, 0.8), None, nothing);
            one.plan(luck.around(17.0, 0.8), Some(bed), nothing);
        } else {
            one.plan(luck.around(15.8, 1.0), Some(bed), Cargo::Suitcase);
        }
        if luck.chance(0.75) {
            let at = luck.around(19.2, 0.6);
            let to = if luck.chance(0.6) {
                tables.any(luck)
            } else {
                None
            };
            one.plan(at, to, nothing);
            one.plan(at + luck.within(1.0, 3.5), Some(bed), nothing);
        }
        all.push(one);
    }

    // Those who only visit: people with appointments, couriers, and guests of the restaurant.
    let offices = desks.free.len() + workers;
    for _ in 0..(offices as f32 * 0.8 * crowd) as usize {
        let mut one = Person::new(Role::Visitor, luck);
        let to = halls.any(luck).filter(|_| luck.chance(0.5));
        let to = to.or_else(|| meeting.any(luck)).or_else(|| spare.any(luck));
        let at = luck.within(8.9, 16.6);
        one.plan(at, to, Cargo::Bag);
        one.plan(at + luck.within(0.15, 1.2), None, Cargo::Bag);
        all.push(one);
    }
    for k in 0..(meals as f32 * 2.2 * crowd) as usize {
        let mut one = Person::new(Role::Visitor, luck);
        let at = if k % 3 == 0 {
            luck.around(12.6, 0.4)
        } else {
            luck.around(19.6, 0.8)
        };
        let to = if luck.chance(0.8) {
            tables.any(luck)
        } else {
            spare.any(luck)
        };
        one.plan(at, to, nothing);
        one.plan(at + luck.within(0.7, 2.0), None, nothing);
        all.push(one);
    }
    let calls = match plan.usage {
        Usage::Flats => plan.floors() * 3,
        _ => plan.floors(),
    };
    for _ in 0..(calls as f32 * crowd) as usize {
        // With a parcel, and gone again.
        let homes = Seats::of(plan, Room::Flat);
        let desks = Seats::of(plan, Room::Office);
        let mut one = Person::new(Role::Visitor, luck);
        let at = luck.within(8.0, 20.0);
        let to = homes.any(luck).or_else(|| desks.any(luck));
        one.plan(at, to.or_else(|| rooms.any(luck)), Cargo::Bag);
        one.plan(at + luck.within(0.07, 0.15), None, nothing);
        all.push(one);
    }

    // Cleaners go through the house from the top in the evening, and a guard walks it at night.
    let top = plan.top();
    for k in 0..(top / 4).max(1) {
        let mut one = Person::new(Role::Cleaner, luck);
        let mut hour = 19.0 + k as f32 * 0.1;
        for floor in (0..=top)
            .rev()
            .filter(|floor| floor % (top / 4).max(1) == k)
        {
            for (side, room) in plan.rooms[floor].iter().enumerate() {
                let seat = luck.pick(room.seats().len());
                one.plan(hour, Some(Spot { floor, side, seat }), Cargo::Trolley);
                hour += 0.22;
            }
        }
        one.plan(hour, None, Cargo::Trolley);
        all.push(one);
    }
    let mut guard = Person::new(Role::Guard, luck);
    for (k, hour) in [22.0, 23.5, 25.0, 26.5].into_iter().enumerate() {
        let lobby = Spot {
            floor: 0,
            side: 0,
            seat: 3,
        };
        guard.plan(hour, Some(lobby), nothing);
        for step in 0..3 {
            let floor = top - (step * top / 3 + k % 2).min(top);
            let spot = Spot {
                floor,
                side: step % 2,
                seat: 2,
            };
            guard.plan(hour + 0.3 + step as f32 * 0.2, Some(spot), nothing);
        }
        guard.plan(hour + 1.1, Some(lobby), nothing);
    }
    guard.plan(27.8, None, nothing);
    all.push(guard);

    // Behind the desk of the lobby and the counter of the café.
    for side in 0..2 {
        let spot = Spot {
            floor: 0,
            side,
            seat: 0,
        };
        let mut one = Person::new(Role::Staff, luck);
        one.own = Some(spot);
        one.plan(6.5 + side as f32 * 0.3, Some(spot), nothing);
        one.plan(22.5 - side as f32, None, nothing);
        all.push(one);
    }
    for one in &mut all {
        one.errands.reverse();
    }
    all
}

/// How they hold themselves where they are.
pub fn pose(person: &Person, plan: &Plan, night: bool) -> Pose {
    match (&person.doing, person.spot) {
        (Doing::Rest, Some(spot)) => match plan.seat(spot).2 {
            // By day people sit on their beds.
            Pose::Lie if !night => Pose::Sit,
            pose => pose,
        },
        _ => Pose::Stand,
    }
}
