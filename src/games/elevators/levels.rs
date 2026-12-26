//! The shifts to play, and what each upgrade costs.

use super::{
    dispatch::{Parking, Rule},
    events::{Event, Traffic},
    house::Dials,
    plan::Usage,
};

pub const NAMES: [&str; 8] = [
    "Open house",
    "Quiet flats",
    "Office morning",
    "Lunch",
    "Check-out",
    "One car short",
    "Stadium night",
    "Bad day",
];

pub struct Level {
    /// What to achieve, or `None` for the open house, which has no end.
    pub goal: Option<Goal>,
    pub dials: Dials,
    /// When it begins, in hours.
    pub hour: f32,
    /// A car that is out of service all the time.
    pub broken: Option<usize>,
    /// What happens on its own, by minutes from the start.
    pub happens: &'static [(f32, Event)],
}

pub struct Goal {
    pub text: &'static str,
    /// How long the shift is, in minutes.
    pub minutes: f32,
    /// What upgrades may cost.
    pub budget: f32,
    /// The points for one, two and three stars.
    pub need: [u32; 3],
}

/// What the player starts out with: old machines and a simple rule.
fn plain(usage: Usage, floors: usize, shafts: usize) -> Dials {
    Dials {
        usage,
        floors,
        shafts,
        speed: 1.5,
        push: 0.7,
        jerk: 1.0,
        places: 8,
        dwell: 4.0,
        doors: 2.6,
        rule: Rule::Nearest,
        parking: Parking::Stay,
        regain: false,
        ..Dials::default()
    }
}

pub fn level(k: usize) -> Level {
    let goal = |text, minutes, budget, need| {
        Some(Goal {
            text,
            minutes,
            budget,
            need,
        })
    };
    let (goal, dials, hour) = match k {
        1 => (
            goal(
                "Two slow lifts, and everybody leaves for work. Choose what to improve, then start.",
                60.0,
                3.0,
                [60, 78, 86],
            ),
            Dials {
                traffic: Traffic::Evening,
                crowd: 0.8,
                ..plain(Usage::Flats, 10, 2)
            },
            7.2,
        ),
        2 => (
            goal(
                "Everybody comes at nine and wants up. Keep the average wait low.",
                45.0,
                5.0,
                [50, 75, 92],
            ),
            Dials {
                traffic: Traffic::Morning,
                crowd: 1.8,
                ..plain(Usage::Offices, 12, 4)
            },
            8.6,
        ),
        3 => (
            goal(
                "Half the building goes down to eat, while the other half comes back.",
                45.0,
                4.0,
                [78, 86, 92],
            ),
            Dials {
                traffic: Traffic::Lunch,
                crowd: 1.3,
                ..plain(Usage::Offices, 12, 4)
            },
            12.0,
        ),
        4 => (
            goal(
                "Guests leave with suitcases, which take up room. Doors get blocked.",
                60.0,
                6.0,
                [45, 65, 80],
            ),
            Dials {
                traffic: Traffic::Evening,
                crowd: 1.0,
                ..plain(Usage::Hotel, 14, 3)
            },
            10.0,
        ),
        5 => (
            goal(
                "Car A is being repaired in the middle of the morning rush.",
                45.0,
                8.0,
                [40, 65, 85],
            ),
            Dials {
                traffic: Traffic::Morning,
                crowd: 1.0,
                ..plain(Usage::Offices, 14, 4)
            },
            8.6,
        ),
        6 => (
            goal(
                "The game is over and the whole hotel comes home at once.",
                45.0,
                8.0,
                [40, 60, 78],
            ),
            Dials {
                traffic: Traffic::Morning,
                crowd: 1.45,
                ..plain(Usage::Hotel, 18, 4)
            },
            22.5,
        ),
        7 => (
            goal(
                "A conference ends, a car gets stuck and the power fails. Get everybody through.",
                90.0,
                7.0,
                [50, 68, 80],
            ),
            Dials {
                traffic: Traffic::Between,
                crowd: 1.0,
                ..plain(Usage::Mixed, 16, 4)
            },
            14.0,
        ),
        _ => (None, Dials::default(), 8.6),
    };
    Level {
        goal,
        dials,
        hour,
        broken: (k == 5).then_some(0),
        happens: match k {
            7 => &[
                (8.0, Event::Conference),
                (25.0, Event::Stuck),
                (45.0, Event::Outage),
                (70.0, Event::Conference),
            ],
            _ => &[],
        },
    }
}

/// What it costs to turn `from` into `to`. Settings of the control are free, and machines are
/// not.
pub fn cost(from: &Dials, to: &Dials) -> f32 {
    let more = |a: f32, b: f32| (b - a).max(0.0);
    let destination = |dials: &Dials| f32::from(dials.rule == Rule::Destination) * 3.0;
    more(from.speed, to.speed) * 2.0
        + more(from.push, to.push) * 4.0
        + more(from.places as f32, to.places as f32) * 0.5
        + more(to.doors, from.doors) * 2.5
        + more(destination(from), destination(to))
        + f32::from(to.regain && !from.regain)
}
