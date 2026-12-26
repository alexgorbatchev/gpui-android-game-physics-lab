//! One car: its doors, who is in it, and where it stops next.

use super::{
    motion::{Limits, State, Trip},
    plan::Plan,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    Shut,
    Opening,
    Open,
    Closing,
}

/// What a car is there for now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Duty {
    Service,
    /// Takes nobody in any more, and stands still once it is empty.
    Out,
    /// The player has the handle.
    Manual,
    /// To the lobby and no further, because of an alarm.
    Recall,
    /// Without power, for this many seconds yet.
    Dark(f32),
    /// Stopped between floors, for this many seconds yet.
    Stuck(f32),
    /// Its rope is cut. The engine moves it.
    Falling,
    /// Hangs in its safety gear, or lies on its buffer, for this many seconds yet.
    Caught(f32),
    /// Winched to a floor, slowly.
    Rescue,
}

impl Duty {
    pub fn name(self) -> &'static str {
        match self {
            Self::Service => "In service",
            Self::Out => "Out of service",
            Self::Manual => "By hand",
            Self::Recall => "Recalled",
            Self::Dark(_) => "No power",
            Self::Stuck(_) => "Stuck",
            Self::Falling => "Falling",
            Self::Caught(_) => "Safety gear",
            Self::Rescue => "Being rescued",
        }
    }
}

/// Floors, as bits.
pub type Floors = u32;

pub fn has(floors: Floors, floor: usize) -> bool {
    floors >> floor & 1 == 1
}

pub fn above(floors: Floors, floor: usize) -> Floors {
    floors & !((2 << floor) - 1)
}

pub fn below(floors: Floors, floor: usize) -> Floors {
    floors & ((1 << floor) - 1)
}

fn lowest(floors: Floors) -> Option<usize> {
    (floors != 0).then(|| floors.trailing_zeros() as usize)
}

fn highest(floors: Floors) -> Option<usize> {
    (floors != 0).then(|| 31 - floors.leading_zeros() as usize)
}

#[derive(Clone, Debug)]
pub struct Lift {
    pub motion: State,
    pub trip: Option<Trip>,
    /// The floor it goes to, or else is at.
    pub target: usize,
    /// Up is 1 and down is -1 for as long as it has something to do that way.
    pub heading: i8,
    pub duty: Duty,
    pub door: Door,
    /// How far its doors are open, up to 1.
    pub gap: f32,
    /// Seconds until the doors close, unless somebody comes.
    pub linger: f32,
    /// Seconds the doors have not been shut.
    pub open: f32,
    /// How often they had to open again at this stop.
    pub again: u32,
    /// Kept open by the player.
    pub hold: bool,
    pub riders: Vec<usize>,
    pub load: f32,
    /// Who is in the doorway.
    pub gate: Option<usize>,
    /// Who has to get out again, because the car is too heavy.
    pub over: Option<usize>,
    /// Where riders want out, and where the player sent it.
    pub inside: Floors,
    pub sent: Floors,
    /// Where people wait that it is to pick up, by which way they want to go.
    pub up: Floors,
    pub down: Floors,
    /// How far the handle is pushed, up to 1 upward.
    pub handle: f32,
    /// Seconds without anything to do.
    pub idle: f32,
    /// Whether it only goes somewhere to wait.
    pub parking: bool,
    /// Where the engine says it is and how fast it goes, while the engine runs.
    pub sensed: Option<(f32, f32)>,
    /// Whether its safety gear works, and has it.
    pub gear: bool,
    pub braked: bool,
    /// The hardest that those inside were pressed to the floor since the rope was cut, in g.
    pub jolt: f32,
    /// Seconds since it came to rest after a fall.
    pub rest: f32,
}

/// Where a car goes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Nothing,
    Stop(usize),
    /// Everything there is to do is the other way.
    Turn,
}

impl Lift {
    pub fn new(plan: &Plan, floor: usize) -> Self {
        Self {
            motion: State::still(plan.level(floor)),
            trip: None,
            target: floor,
            heading: 0,
            duty: Duty::Service,
            door: Door::Shut,
            gap: 0.0,
            linger: 0.0,
            open: 0.0,
            again: 0,
            hold: false,
            riders: Vec::new(),
            load: 0.0,
            gate: None,
            over: None,
            inside: 0,
            sent: 0,
            up: 0,
            down: 0,
            handle: 0.0,
            idle: 0.0,
            parking: false,
            sensed: None,
            gear: true,
            braked: false,
            jolt: 0.0,
            rest: 0.0,
        }
    }

    /// The height of its floor. The engine has the last word while it runs.
    pub fn high(&self) -> f32 {
        self.sensed.map_or(self.motion.at, |(at, _)| at)
    }

    pub fn moving(&self) -> bool {
        self.trip.is_some() || self.motion.speed != 0.0
    }

    /// Whether it is level with a floor and stands still, so that its doors may open.
    pub fn level(&self, plan: &Plan) -> bool {
        let floor = plan.level(self.target);
        let near = |at: f32| (at - floor).abs() < 0.012;
        !self.moving() && near(self.motion.at) && self.sensed.is_none_or(|(at, _)| near(at))
    }

    /// Where it stands with its doors not shut.
    pub fn stop(&self) -> Option<usize> {
        (self.door != Door::Shut).then_some(self.target)
    }

    /// Whether the dispatcher may count on it.
    pub fn serves(&self) -> bool {
        self.duty == Duty::Service
    }

    /// The floors where it has to stop at all, but for people it has no room for.
    pub fn stops(&self) -> Floors {
        self.inside | self.sent | self.up | self.down
    }

    /// What to do next for a car that could stop at `next` at the earliest, going `way`. `full`
    /// ones pass those who wait.
    pub fn aim(&self, next: usize, way: i8, full: bool) -> Aim {
        let own = self.inside | self.sent;
        let (up, down) = if full { (0, 0) } else { (self.up, self.down) };
        let all = own | up | down;
        if all == 0 {
            return Aim::Nothing;
        }
        let here = 1 << next;
        if way >= 0 {
            let ahead = |floors: Floors| above(floors, next) | floors & here;
            if let Some(floor) = lowest(ahead(own | up)).or_else(|| highest(ahead(down))) {
                return Aim::Stop(floor);
            }
        } else {
            let ahead = |floors: Floors| below(floors, next) | floors & here;
            if let Some(floor) = highest(ahead(own | down)).or_else(|| lowest(ahead(up))) {
                return Aim::Stop(floor);
            }
        }
        Aim::Turn
    }

    /// Which way it goes on from `floor`, where it just got to.
    pub fn turn(&self, floor: usize) -> i8 {
        let stops = self.stops();
        let (more_up, more_down) = (above(stops, floor) != 0, below(stops, floor) != 0);
        let (up, down) = (has(self.up, floor), has(self.down, floor));
        match self.heading {
            1 if more_up || up => 1,
            1 if more_down || down => -1,
            -1 if more_down || down => -1,
            -1 if more_up || up => 1,
            0 if up => 1,
            0 if down => -1,
            0 if more_up => 1,
            0 if more_down => -1,
            _ => 0,
        }
    }

    /// The first floor where it could still stop, going the way it goes.
    pub fn next(&self, plan: &Plan, limits: Limits) -> usize {
        let State { at, speed, .. } = self.motion;
        if speed == 0.0 && self.trip.is_none() {
            return plan.nearest(at);
        }
        let up = self.trip.as_ref().map_or(speed > 0.0, |trip| trip.to > at);
        let mut floors: Vec<usize> = (0..plan.floors()).collect();
        if !up {
            floors.reverse();
        }
        let ahead = floors.into_iter().find(|&floor| {
            let to = plan.level(floor);
            (if up { to >= at } else { to <= at }) && Trip::plan(self.motion, to, limits).is_some()
        });
        ahead.unwrap_or(self.target)
    }
}
