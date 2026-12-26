//! The controls: what the panel shows, and what each control does.

use super::{
    Elevators, SPEEDS,
    crowd::{DAY, HOUR},
    dispatch::{Parking, Rule},
    events::{Event, Traffic},
    eye::{Target, View},
    house::{Dials, name},
    levels,
    lift::{Duty, has},
    plan::{FLOORS, SHAFTS, Usage},
    tally::{BINS, Tally},
};
use crate::{
    games::{Field, Key},
    panel::{CLOSE, Panel, Row, TAB},
};

pub const TABS: [&str; 7] = ["Car", "Lifts", "House", "Day", "Events", "Views", "Report"];

// The controls of the panel.
pub const CAR: usize = 1;
const SPEED: usize = 2;
const PUSH: usize = 3;
pub const JERK: usize = 4;
pub const PLACES: usize = 5;
pub const DWELL: usize = 6;
const DOORS: usize = 7;
pub const RULE: usize = 8;
pub const PARKING: usize = 9;
const REGAIN: usize = 10;
const USAGE: usize = 11;
const FLOORS_DIAL: usize = 12;
const SHAFTS_DIAL: usize = 13;
const CROWD: usize = 14;
const PATIENCE: usize = 15;
const TRAFFIC: usize = 16;
pub const CLOCK: usize = 17;
pub const PACE: usize = 18;
pub const VIEW: usize = 19;

// The buttons.
pub const OPEN: usize = 1;
const SLOWER: usize = 2;
const FASTER: usize = 3;
const PACES: usize = 4;
pub const SHIFT: usize = 5;
const HOLD: usize = 10;
const OUT: usize = 11;
const HAND: usize = 12;
const RIDE: usize = 13;
const WHOLE: usize = 14;
const EVENTS: usize = 40;
pub const SEND: usize = 100;

fn index<T: PartialEq + Copy>(all: &[(&'static str, T)], one: T) -> usize {
    all.iter().position(|(_, other)| *other == one).unwrap_or(0)
}

fn names<T>(all: &[(&'static str, T)]) -> Vec<String> {
    all.iter().map(|(name, _)| (*name).into()).collect()
}

/// A time of day, as a clock shows it.
pub fn clock(seconds: f64) -> String {
    let minutes = (seconds.rem_euclid(DAY) / 60.0) as u32;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// What the buttons in a car and in the halls say.
pub fn floor(k: usize) -> String {
    if k == 0 { "L".into() } else { k.to_string() }
}

impl Elevators {
    /// The car that commands go to.
    pub fn car(&self) -> usize {
        self.car.min(self.house.lifts.len() - 1)
    }

    pub fn deck(&self) -> Vec<Vec<Key>> {
        let mut rows = Vec::new();
        if let Target::Car(k) = self.target {
            let k = k.min(self.house.lifts.len() - 1);
            let duty = self.house.lifts[k].duty;
            let mut keys = self.commands(k);
            keys.retain(|key| key.id != OUT || duty == Duty::Out);
            rows.push(keys);
        }
        let mut open = Key::new(OPEN, "Controls");
        if self.waiting {
            let mut start = Key::new(SHIFT, "Start the shift");
            start.main = true;
            rows.push(vec![open, start]);
            return rows;
        }
        open.main = true;
        let mut slower = Key::new(SLOWER, "−");
        slower.live = self.speed > 0;
        let mut faster = Key::new(FASTER, "+");
        faster.live = self.speed + 1 < SPEEDS.len();
        let mut pace = Key::new(PACES, format!("{}×", self.pace()));
        pace.on = true;
        let mut row = vec![open, slower, pace, faster];
        if self.eye.view != View::Building {
            row.push(Key::new(WHOLE, "Building"));
        }
        rows.push(row);
        rows
    }

    fn commands(&self, k: usize) -> Vec<Key> {
        let lift = &self.house.lifts[k];
        let works = matches!(lift.duty, Duty::Service | Duty::Out | Duty::Manual);
        let key = |id, label: &str, on: bool| {
            let mut key = Key::new(id, label);
            key.on = on;
            key.live = works;
            key
        };
        let rides = self.eye.view == View::Inside;
        let mut ride = key(RIDE, if rides { "Get out" } else { "Ride inside" }, rides);
        ride.live = true;
        vec![
            key(HOLD, "Hold doors", lift.hold),
            key(HAND, "By hand", lift.duty == Duty::Manual),
            key(OUT, "Out of service", lift.duty == Duty::Out),
            ride,
        ]
    }

    pub fn sheet(&self) -> Panel {
        let rows = match self.tab {
            0 => self.car_rows(),
            1 => self.lift_rows(),
            2 => self.house_rows(),
            3 => self.day_rows(),
            4 => self.event_rows(),
            5 => self.view_rows(),
            _ => self.report_rows(),
        };
        Panel {
            tabs: TABS.to_vec(),
            tab: self.tab,
            rows,
        }
    }

    fn car_rows(&self) -> Vec<Row> {
        let house = &self.house;
        let k = self.car();
        let lift = &house.lifts[k];
        let rated = house.dials.rated();
        let state = match lift.duty {
            Duty::Service if lift.moving() && lift.parking => "Going to wait".into(),
            Duty::Service if lift.moving() => format!("Going to {}", floor(lift.target)),
            Duty::Service if lift.over.is_some() => "Too heavy".into(),
            Duty::Service if lift.gap > 0.0 => format!("Open at {}", floor(lift.target)),
            Duty::Service => format!("Waiting at {}", floor(lift.target)),
            Duty::Stuck(left) => format!("Stuck, help in {:.0} s", left.max(0.0)),
            duty => duty.name().into(),
        };
        let high = lift.high();
        let mut rows = vec![
            Row::Pick {
                id: CAR,
                label: "Car",
                options: (0..house.lifts.len())
                    .map(|k| name(k).to_string())
                    .collect(),
                on: k,
            },
            Row::Facts(vec![
                ("State", state),
                (
                    "At",
                    format!("{:.2} m", (high * 100.0).round() / 100.0 + 0.0),
                ),
                ("Speed", format!("{:.1} m/s", lift.motion.speed.abs())),
                (
                    "People",
                    format!("{} of {}", lift.riders.len(), house.dials.places),
                ),
                ("Load", format!("{:.0} of {rated:.0} kg", lift.load)),
            ]),
            Row::Keys(self.commands(k)),
            Row::Note("Send it to a floor. Lit floors are on its list.".into()),
        ];
        let floors = (0..house.plan.floors()).map(|at| {
            let mut key = Key::new(SEND + at, floor(at));
            key.on = has(lift.inside | lift.sent, at);
            key.live = matches!(lift.duty, Duty::Service | Duty::Out | Duty::Manual);
            key
        });
        rows.push(Row::Keys(floors.collect()));
        rows
    }

    fn lift_rows(&self) -> Vec<Row> {
        let dials = &self.house.dials;
        let slide = |id, label, value: f32, range, shown| Row::Slide {
            id,
            label,
            shown,
            value,
            range,
        };
        let mut rows = Vec::new();
        if let Some(goal) = &self.level.goal {
            let spent = levels::cost(&self.level.dials, dials);
            rows.push(Row::Title(format!(
                "Budget: {:.1} of {:.0} spent",
                spent, goal.budget
            )));
        }
        rows.extend([
            Row::Pick {
                id: RULE,
                label: "",
                options: names(&Rule::ALL),
                on: index(&Rule::ALL, dials.rule),
            },
            Row::Note(dials.rule.about().into()),
            Row::Pick {
                id: PARKING,
                label: "Idle cars",
                options: names(&Parking::ALL),
                on: index(&Parking::ALL, dials.parking),
            },
            slide(
                SPEED,
                "Speed",
                dials.speed,
                (0.5, 8.0, 0.25),
                format!("{:.2} m/s", dials.speed),
            ),
            slide(
                PUSH,
                "Acceleration",
                dials.push,
                (0.3, 1.6, 0.05),
                format!("{:.2} m/s²", dials.push),
            ),
            slide(
                JERK,
                "Jerk",
                dials.jerk,
                (0.4, 3.0, 0.1),
                format!("{:.1} m/s³", dials.jerk),
            ),
            slide(
                PLACES,
                "Capacity",
                dials.places as f32,
                (4.0, 21.0, 1.0),
                format!("{} people", dials.places),
            ),
            slide(
                DWELL,
                "Doors open",
                dials.dwell,
                (1.0, 10.0, 0.5),
                format!("{:.1} s", dials.dwell),
            ),
            slide(
                DOORS,
                "Door drive",
                dials.doors,
                (0.8, 4.0, 0.1),
                format!("{:.1} s", dials.doors),
            ),
            Row::Flip {
                id: REGAIN,
                label: "Drives give power back",
                on: dials.regain,
            },
        ]);
        rows
    }

    fn house_rows(&self) -> Vec<Row> {
        let dials = &self.house.dials;
        let traffic = [
            Row::Pick {
                id: TRAFFIC,
                label: "",
                options: names(&Traffic::ALL),
                on: index(&Traffic::ALL, dials.traffic),
            },
            Row::Note(dials.traffic.about().into()),
        ];
        if self.level.goal.is_some() {
            return vec![Row::Note(
                "The building and its people are given in a shift. Level 1 lets you change them."
                    .into(),
            )];
        }
        let mut rows = vec![
            Row::Pick {
                id: USAGE,
                label: "",
                options: names(&Usage::ALL),
                on: index(&Usage::ALL, dials.usage),
            },
            Row::Slide {
                id: FLOORS_DIAL,
                label: "Floors",
                shown: dials.floors.to_string(),
                value: dials.floors as f32,
                range: (FLOORS.0 as f32, FLOORS.1 as f32, 1.0),
            },
            Row::Slide {
                id: SHAFTS_DIAL,
                label: "Shafts",
                shown: dials.shafts.to_string(),
                value: dials.shafts as f32,
                range: (SHAFTS.0 as f32, SHAFTS.1 as f32, 1.0),
            },
            Row::Slide {
                id: CROWD,
                label: "People",
                shown: format!("{:.0}%", dials.crowd * 100.0),
                value: dials.crowd,
                range: (0.2, 3.0, 0.1),
            },
            Row::Slide {
                id: PATIENCE,
                label: "Patience",
                shown: format!("{:.0}%", dials.patience * 100.0),
                value: dials.patience,
                range: (0.2, 3.0, 0.1),
            },
        ];
        rows.extend(traffic);
        rows
    }

    fn day_rows(&self) -> Vec<Row> {
        let house = &self.house;
        let hour = (house.clock / HOUR) as f32;
        let mut rows = vec![
            Row::Facts(vec![
                ("Day", (house.day + 1).to_string()),
                ("Time", clock(house.clock)),
            ]),
            Row::Pick {
                id: PACE,
                label: "",
                options: SPEEDS.iter().map(|speed| format!("{speed}×")).collect(),
                on: self.speed,
            },
            Row::Note(if SPEEDS[self.speed] <= super::SLOW {
                "The physics engine moves the cars. Above 2× they follow their plan exactly.".into()
            } else {
                "Too fast for the physics engine, so the cars follow their plan exactly.".into()
            }),
        ];
        if self.level.goal.is_none() {
            rows.insert(
                1,
                Row::Slide {
                    id: CLOCK,
                    label: "Time of day",
                    shown: clock(house.clock),
                    value: hour,
                    range: (4.0, 28.0, 0.25),
                },
            );
        }
        rows
    }

    fn event_rows(&self) -> Vec<Row> {
        let house = &self.house;
        let k = self.car();
        let keys = Event::ALL.iter().enumerate().map(|(at, (label, event))| {
            let (label, on) = match event {
                Event::Fire => (*label, house.alarm.is_some()),
                Event::Outage => (*label, house.outage.is_some()),
                _ => (*label, false),
            };
            let mut key = Key::new(EVENTS + at, label);
            key.on = on;
            key.live = !self.waiting;
            key
        });
        vec![
            Row::Keys(keys.collect()),
            Row::Pick {
                id: CAR,
                label: "Car",
                options: (0..house.lifts.len())
                    .map(|k| name(k).to_string())
                    .collect(),
                on: k,
            },
            Row::Note(
                "Stuck, cut and drop happen to this car. Tap an alarm or a power cut again to end \
                 it. The drop test, without safety gear, needs an empty car."
                    .into(),
            ),
        ]
    }

    fn view_rows(&self) -> Vec<Row> {
        vec![
            Row::Pick {
                id: VIEW,
                label: "",
                options: names(&View::ALL),
                on: self.eye.view as usize,
            },
            Row::Note(
                "Drag to turn, pinch to come nearer. Tap a car, a floor or a person to pick it."
                    .into(),
            ),
        ]
    }

    fn report_rows(&self) -> Vec<Row> {
        let house = &self.house;
        let tally = &house.tally;
        let mut rows = vec![Row::Title(format!("Today: grade {}", tally.grade()))];
        rows.push(Row::Facts(figures(tally)));
        let most =
            |of: fn(&super::tally::Bin) -> f32| tally.bins.iter().map(of).fold(1.0_f32, f32::max);
        let people = most(|bin| bin.boarded as f32);
        let mean = |bin: &super::tally::Bin| bin.waited / bin.boarded.max(1) as f32;
        let first = BINS / 6;
        let bars = (0..BINS)
            .map(|k| {
                let bin = &tally.bins[(k + first) % BINS];
                (bin.boarded as f32 / people, mean(bin) / 90.0)
            })
            .collect();
        rows.push(Row::Chart {
            label: format!(
                "Blue: people who got in; the top is {people:.0} in {} min. Yellow: their wait; the top is 90 s.",
                24 * 60 / BINS
            ),
            bars,
            marks: vec!["04:00", "10:00", "16:00", "22:00", "04:00"],
        });
        if let Some(before) = &house.before {
            rows.push(Row::Title(format!("Yesterday: grade {}", before.grade())));
            rows.push(Row::Facts(figures(before)));
        }
        rows
    }

    /// A control of the panel moved.
    pub fn set(&mut self, dial: usize, value: f32, field: &mut Field) {
        let at = value.round().max(0.0) as usize;
        let mut dials = self.house.dials.clone();
        match dial {
            TAB => {
                self.tab = at.min(TABS.len() - 1);
                return;
            }
            CLOSE => {
                self.open = false;
                return;
            }
            CAR => {
                self.choose(Target::Car(at));
                return;
            }
            PACE => {
                self.speed = at.min(SPEEDS.len() - 1);
                return;
            }
            VIEW => {
                self.look(View::ALL[at.min(View::ALL.len() - 1)].1);
                return;
            }
            CLOCK => {
                if (value * 4.0).round() != (self.house.clock / HOUR * 4.0).round() as f32 {
                    self.settle(dials, Some(value));
                }
                return;
            }
            SPEED => dials.speed = value,
            PUSH => dials.push = value,
            JERK => dials.jerk = value,
            PLACES => dials.places = at,
            DWELL => dials.dwell = value,
            DOORS => dials.doors = value,
            RULE => dials.rule = Rule::ALL[at.min(Rule::ALL.len() - 1)].1,
            PARKING => dials.parking = Parking::ALL[at.min(Parking::ALL.len() - 1)].1,
            REGAIN => dials.regain = value > 0.5,
            USAGE => dials.usage = Usage::ALL[at.min(Usage::ALL.len() - 1)].1,
            FLOORS_DIAL => dials.floors = at.clamp(FLOORS.0, FLOORS.1),
            SHAFTS_DIAL => dials.shafts = at.clamp(SHAFTS.0, SHAFTS.1),
            CROWD => dials.crowd = value,
            PATIENCE => dials.patience = value,
            TRAFFIC => dials.traffic = Traffic::ALL[at.min(Traffic::ALL.len() - 1)].1,
            _ => return,
        }
        self.adjust(dials, field);
    }

    /// Takes on new settings, if they are paid for.
    fn adjust(&mut self, dials: Dials, _field: &mut Field) {
        let old = &self.house.dials;
        if dials == *old {
            return;
        }
        if let Some(goal) = &self.level.goal {
            let cost = levels::cost(&self.level.dials, &dials);
            if cost > goal.budget + 0.01 && cost > levels::cost(&self.level.dials, old) {
                self.say("That is over the budget.".into());
                return;
            }
        }
        // Another building, other cars or other people.
        let anew = (old.usage, old.floors, old.shafts, old.places, old.crowd)
            != (
                dials.usage,
                dials.floors,
                dials.shafts,
                dials.places,
                dials.crowd,
            );
        if anew {
            self.settle(dials, None);
            return;
        }
        if dials.rule != old.rule {
            for one in &mut self.house.people {
                one.told = None;
            }
            for call in self.house.calls.iter_mut().flatten() {
                *call = None;
            }
        }
        if dials.traffic != old.traffic && dials.traffic == Traffic::Day {
            // Back to their plans, from wherever a rush left them.
            self.settle(dials, None);
            return;
        }
        self.house.dials = dials;
    }

    /// A button was tapped.
    pub fn tap(&mut self, key: usize, _field: &mut Field) {
        let k = self.car();
        match key {
            OPEN => {
                self.open = true;
                self.learned = self.learned.max(3);
                if let Target::Car(_) = self.target {
                    self.tab = 0;
                } else if self.waiting {
                    self.tab = 1;
                }
            }
            PACES => (self.open, self.tab) = (true, 3),
            SLOWER => self.speed = self.speed.saturating_sub(1),
            FASTER => {
                self.speed = (self.speed + 1).min(SPEEDS.len() - 1);
                self.learned = self.learned.max(4);
            }
            SHIFT => {
                self.waiting = false;
                self.open = false;
            }
            HOLD => {
                let lift = &mut self.house.lifts[k];
                lift.hold = !lift.hold;
                if lift.hold && lift.level(&self.house.plan) {
                    self.house.open(k);
                }
            }
            OUT => {
                let lift = &mut self.house.lifts[k];
                lift.duty = match lift.duty {
                    Duty::Service => Duty::Out,
                    Duty::Out => Duty::Service,
                    other => other,
                };
            }
            HAND => {
                let lift = &mut self.house.lifts[k];
                lift.duty = match lift.duty {
                    Duty::Service | Duty::Out => Duty::Manual,
                    Duty::Manual => Duty::Service,
                    other => other,
                };
                lift.handle = 0.0;
                self.target = Target::Car(k);
            }
            RIDE => {
                let view = if self.eye.view == View::Inside {
                    View::Car
                } else {
                    View::Inside
                };
                self.car = k;
                self.look(view);
            }
            WHOLE => {
                self.target = Target::Nothing;
                self.look(View::Building);
            }
            _ if (EVENTS..EVENTS + Event::ALL.len()).contains(&key) => {
                let (label, event) = Event::ALL[key - EVENTS];
                if !self.house.strike(event, k) {
                    let car = name(k);
                    self.say(match event {
                        Event::Stuck => format!("{label}: car {car} has to be on its way"),
                        Event::Drop => format!("{label}: car {car} has to be empty and shut"),
                        _ => format!("{label}: the doors of car {car} have to be shut"),
                    });
                } else if matches!(event, Event::Cut | Event::Drop) {
                    self.target = Target::Car(k);
                    self.car = k;
                    self.look(View::Car);
                }
            }
            _ if key >= SEND && key - SEND < self.house.plan.floors() => {
                self.house.lifts[k].sent ^= 1 << (key - SEND);
                self.learned = self.learned.max(2);
            }
            _ => {}
        }
    }
}

pub fn figures(tally: &Tally) -> Vec<(&'static str, String)> {
    vec![
        ("Average wait", format!("{:.0} s", tally.wait())),
        ("Longest", format!("{:.0} s", tally.longest)),
        ("Whole trip", format!("{:.0} s", tally.whole_trip())),
        ("Carried", tally.served.to_string()),
        ("Gave up", tally.fled.to_string()),
        ("Took stairs", tally.walked.to_string()),
        ("Most in 5 min", tally.peak.to_string()),
        ("Lobby interval", format!("{:.0} s", tally.interval())),
        ("Energy", format!("{:.1} kWh", tally.used)),
        ("Given back", format!("{:.1} kWh", tally.regained)),
        ("Starts", tally.starts.to_string()),
        ("Doors reopened", tally.reopened.to_string()),
    ]
}
