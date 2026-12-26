//! Elevators: a building with its lifts, and everybody who lives and works there.
//!
//! `house` is the building at work: people with a day of their own, doors, buttons and the
//! dispatcher. It runs alone at any speed. While time runs slowly enough, `shaft` gives the
//! cars to the physics engine, which pulls them along with motors, and holds up the people in
//! the car that is looked at.

mod crowd;
mod desk;
mod dispatch;
mod events;
mod eye;
mod house;
mod levels;
mod lift;
mod luck;
mod motion;
mod plan;
mod shaft;
mod tally;

pub use crowd::{Cargo, Doing, Look, Person, Role, pose};
pub use desk::{CAR, CLOCK, DWELL, JERK, OPEN, PACE, PARKING, PLACES, RULE, SEND, SHIFT, VIEW};
pub use eye::View;
pub use house::{House, name};
pub use lift::{Door, Duty, Lift, has};
pub use plan::{
    AISLE, BACK, CAR_HALF, CAR_HIGH, DOOR, FIRST, FRONT, GATE, HEADROOM, PIT, PITCH, Plan, Pose,
    Room, SILL, SLAB, STAIRS, STOREY, STREET, Spot, WING, depth, middle,
};
pub use shaft::{BEHIND, WEIGHT};

use bevy::math::{Quat, Vec2, Vec3};

use super::{Field, Game, Hud, Key, Reach, Sight, Sign, Tip, Touch, Verdict};
use crate::{camera::Orbit, panel::Panel, scene::Recipe};
use crowd::HOUR;
use eye::{Eye, Target};
use house::{Dials, TICK};
use levels::Level;
pub use levels::NAMES;
use shaft::Shafts;

/// How many times faster than real time it can go.
const SPEEDS: [u32; 6] = [1, 2, 5, 15, 60, 300];
/// Up to this fast, the engine moves the cars.
const SLOW: u32 = 2;
/// How far a finger may move and still tap, in points.
const TAP: f32 = 9.0;
/// How far the handle of a car reaches, in points.
const HANDLE: f32 = 58.0;
/// How long news stays on the screen, in seconds.
const NEWS: f32 = 5.0;

/// What the finger is doing.
#[derive(Clone, Copy)]
enum Hold {
    Nothing,
    /// From where it landed, where it is, and whether it went far enough to be no tap.
    Scene(Vec2, Vec2, bool),
    Handle(Vec2),
}

pub struct Elevators {
    pub house: House,
    shafts: Shafts,
    eye: Eye,
    level: Level,
    /// Which of `SPEEDS`.
    speed: usize,
    /// Before a shift, while the player chooses what to improve.
    waiting: bool,
    target: Target,
    /// The car that commands go to.
    car: usize,
    /// Whether the panel is open, and at which tab.
    open: bool,
    tab: usize,
    hold: Hold,
    /// What the player already found out in the open house.
    learned: u8,
    news: Option<(String, f32)>,
    /// Seconds into the shift, and which of the things that happen did.
    played: f32,
    happened: usize,
    verdict: Option<Verdict>,
    /// The building is another one, so the bodies and the picture of it must change.
    fresh: bool,
    /// Counts the buildings that were made.
    pub edition: u32,
    /// How far each pulley turned.
    pub turned: Vec<f32>,
    /// Seconds since it began, for what blinks.
    pub time: f32,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = levels::level(level);
    let mut house = House::new(level.dials.clone(), level.hour, 11);
    if let Some(k) = level.broken {
        house.lifts[k].duty = Duty::Out;
    }
    let mut recipe = Recipe::default();
    let shafts = Shafts::lay(&mut recipe, &house);
    let mut game = Elevators {
        turned: vec![0.0; house.lifts.len()],
        speed: if level.goal.is_some() { 3 } else { 1 },
        waiting: level.goal.is_some(),
        house,
        shafts,
        eye: Eye::new(),
        level,
        target: Target::Nothing,
        car: 0,
        open: false,
        tab: 1,
        hold: Hold::Nothing,
        learned: 0,
        news: None,
        played: 0.0,
        happened: 0,
        verdict: None,
        fresh: false,
        edition: 0,
        time: 0.0,
    };
    game.eye.follow(&game.house, Vec3::ZERO, false, 1.0);
    (recipe, Box::new(game))
}

impl Elevators {
    /// How many times faster than real time it goes now. A car that falls or that somebody
    /// steers by hand is worth watching.
    pub fn pace(&self) -> u32 {
        let any = |of: fn(&Duty) -> bool| self.house.lifts.iter().any(|lift| of(&lift.duty));
        let most = if any(|duty| *duty == Duty::Falling) {
            1
        } else if any(|duty| *duty == Duty::Manual) {
            2
        } else {
            u32::MAX
        };
        SPEEDS[self.speed].min(most)
    }

    /// Makes the building again with other settings, at this hour or the same one.
    fn settle(&mut self, dials: Dials, hour: Option<f32>) {
        let same = (dials.floors, dials.shafts, dials.usage) == {
            let old = &self.house.dials;
            (old.floors, old.shafts, old.usage)
        };
        let old = &mut self.house;
        let mut house = House::new(
            dials,
            hour.unwrap_or((old.clock / HOUR) as f32),
            11 + u64::from(self.edition),
        );
        house.day = old.day;
        house.before = old.before.take();
        if hour.is_none() && same {
            house.tally = std::mem::take(&mut old.tally);
        }
        if let Some(k) = self.level.broken {
            house.lifts[k].duty = Duty::Out;
        }
        self.turned = vec![0.0; house.lifts.len()];
        self.house = house;
        self.car = self.car();
        if !same {
            self.target = Target::Nothing;
            if !matches!(self.eye.view, View::Building | View::Lobby | View::Machine) {
                self.eye.look(View::Building);
            }
        }
        self.fresh = true;
    }

    fn say(&mut self, news: String) {
        self.news = Some((news, NEWS));
    }

    fn look(&mut self, view: View) {
        match (view, self.target) {
            (View::Car | View::Inside, _) => self.target = Target::Car(self.car()),
            (View::Person, Target::Person(_)) => {}
            (View::Person, _) => {
                // Somebody who is on the way somewhere, if there is anybody.
                let people = &self.house.people;
                let goes = |of: fn(&Doing) -> bool| people.iter().position(|one| of(&one.doing));
                let who = goes(|doing| matches!(doing, Doing::Wait | Doing::Ride(_)))
                    .or_else(|| goes(|doing| matches!(doing, Doing::Walk(_))))
                    .or_else(|| goes(|doing| *doing != Doing::Away));
                match who {
                    Some(who) => self.target = Target::Person(who),
                    None => return,
                }
            }
            _ => {}
        }
        self.eye.look(view);
    }

    fn choose(&mut self, target: Target) {
        self.target = target;
        match target {
            Target::Car(k) => {
                self.car = k.min(self.house.lifts.len() - 1);
                self.target = Target::Car(self.car);
                self.learned = self.learned.max(1);
                if self.eye.view == View::Person {
                    self.eye.look(View::Car);
                }
            }
            Target::Person(_) => self.eye.look(View::Person),
            _ => {}
        }
    }

    /// A finger tapped the scene.
    fn point(&mut self, tip: Tip) {
        if self.eye.view == View::Inside {
            return;
        }
        let found = self.eye.pick(tip.ray, &self.house, |who| self.stands(who));
        match found {
            Target::Floor(floor) if !self.waiting => {
                if let Target::Car(k) = self.target {
                    let lift = &mut self.house.lifts[k];
                    if matches!(lift.duty, Duty::Service | Duty::Out | Duty::Manual) {
                        lift.sent |= 1 << floor;
                        self.learned = self.learned.max(2);
                        self.say(format!("Car {} goes to {}", name(k), desk::floor(floor)));
                    }
                } else if let Some(k) = self.house.summon(floor) {
                    self.say(format!("Car {} comes to {}", name(k), desk::floor(floor)));
                }
            }
            Target::Floor(_) | Target::Nothing => self.target = Target::Nothing,
            Target::Car(k) if self.target == found && self.eye.view == View::Building => {
                self.choose(found);
                self.car = k;
                self.look(View::Car);
            }
            _ => self.choose(found),
        }
    }

    /// Where the feet of somebody are who can be seen.
    pub fn stands(&self, who: usize) -> Option<Vec3> {
        let one = self.house.people.get(who).filter(|one| one.here())?;
        let Some(k) = one.riding() else {
            return Some(one.feet(&self.house.plan));
        };
        if let Some((_, at)) = self.shafts.seen.iter().find(|(other, _)| *other == who) {
            return Some(*at);
        }
        let lift = self.house.lifts.get(k)?;
        let middle = middle(self.house.dials.places);
        Some(Vec3::new(
            self.house.plan.shaft(k) + one.at.x,
            lift.high(),
            middle + one.at.y,
        ))
    }

    /// The suitcases that the engine moves, and whose they are.
    pub fn bags(&self) -> &[(usize, Vec3, Quat)] {
        &self.shafts.bags
    }

    /// Where the counterweight of a car hangs, and the top of the buffer below it.
    pub fn hangs(&self, k: usize) -> (f32, f32) {
        (self.shafts.hung[k], self.shafts.sprung[k])
    }

    /// The car that the player looks at or has chosen.
    pub fn chosen(&self) -> Option<usize> {
        match self.target {
            Target::Car(k) => Some(k),
            _ => None,
        }
    }

    /// How far the eye is from what it looks at, and whether it is in a car.
    pub fn distance(&self) -> (f32, Option<usize>) {
        let inside = (self.eye.view == View::Inside).then(|| self.car());
        (self.eye.distance(), inside)
    }

    /// Where the eye goes: to the car or the person.
    fn place(&self) -> Vec3 {
        let k = self.car();
        let x = self.house.plan.shaft(k);
        let high = self.house.lifts[k].high();
        let deep = depth(self.house.dials.places);
        match (self.eye.view, self.target) {
            (View::Person, Target::Person(who)) => {
                self.stands(who)
                    .unwrap_or(Vec3::new(self.house.plan.half() + STREET, 0.0, AISLE))
            }
            // In a corner at the back, with a view of the doors and of the buttons beside them.
            (View::Inside, _) => Vec3::new(
                x - 0.55,
                high + 1.68,
                middle(self.house.dials.places) - deep / 2.0 + 0.16,
            ),
            _ => Vec3::new(x, high, -0.8),
        }
    }

    /// The middle of the handle, on the right above the buttons.
    fn handle(&self) -> Option<Vec2> {
        let Target::Car(k) = self.target else {
            return None;
        };
        let area = self.eye.area;
        let cover = if self.open {
            crate::panel::cover(area)
        } else {
            Vec2::new(0.0, 112.0)
        };
        let at = area - cover - Vec2::splat(HANDLE + 14.0);
        (self.house.lifts.get(k)?.duty == Duty::Manual).then_some(at)
    }

    /// Lets the building go on by a step of the engine.
    fn run(&mut self, field: &mut Field, dt: f32) {
        let pace = self.pace();
        let was: Vec<f32> = self.house.lifts.iter().map(Lift::high).collect();
        if pace <= SLOW {
            let falls = self
                .house
                .lifts
                .iter()
                .position(|lift| lift.duty == Duty::Falling);
            let k = falls.unwrap_or(self.car());
            self.shafts.watch(k, field);
            self.shafts.sense(&mut self.house, field);
            self.house.tick(dt);
            self.shafts.pull(&self.house, field);
            self.shafts.read(field);
            self.played += dt;
        } else {
            for lift in &mut self.house.lifts {
                lift.sensed = None;
            }
            let mut left = dt * pace as f32;
            self.played += left;
            while left > 1e-4 {
                let part = left.min(TICK);
                self.house.tick(part);
                left -= part;
            }
            self.shafts.put(&self.house, field);
        }
        for ((turned, lift), was) in self.turned.iter_mut().zip(&self.house.lifts).zip(was) {
            *turned = (*turned + (lift.high() - was) / 0.42).rem_euclid(std::f32::consts::TAU);
        }
        while let Some((at, event)) = self.level.happens.get(self.happened)
            && self.played > at * 60.0
        {
            let mut cars = 0..self.house.lifts.len();
            // A car can only get stuck on its way, so whichever is.
            let done = match event {
                events::Event::Stuck => cars.any(|k| self.house.strike(*event, k)),
                _ => self.house.strike(*event, 0),
            };
            if !done {
                break;
            }
            self.happened += 1;
        }
        self.judge();
    }

    fn judge(&mut self) {
        let Some(goal) = &self.level.goal else { return };
        if self.played < goal.minutes * 60.0 {
            return;
        }
        let tally = &self.house.tally;
        let points = tally.points();
        let stars = goal.need.iter().filter(|need| points >= **need).count() as u8;
        let text = format!(
            "{points} points. {} people waited {:.0} s on average and {:.0} s at most, and {} gave \
             up. {}",
            tally.boarded,
            tally.wait(),
            tally.longest,
            tally.fled,
            match stars {
                0 => format!("The first star takes {} points.", goal.need[0]),
                3 => "Nobody could ask for more.".into(),
                k => format!("The next star takes {} points.", goal.need[usize::from(k)]),
            }
        );
        self.open = false;
        self.verdict = Some(Verdict {
            title: match stars {
                0 => "The tenants complain".into(),
                1 => "It will do".into(),
                2 => "Good service".into(),
                _ => "Excellent service".into(),
            },
            text,
            stars: Some(stars),
            score: (stars > 0).then_some(points),
        });
    }
}

impl Game for Elevators {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        let pace = self.pace();
        // As long as it takes on the screen.
        let real = dt / if pace <= SLOW { pace as f32 } else { 1.0 };
        self.time += real;
        if !self.waiting && self.verdict.is_none() {
            self.run(field, dt);
        }
        for (at, strength) in self.house.bangs.drain(..) {
            field.bangs.push((at, 1.0 + 3.0 * strength));
            field.thump(strength);
        }
        if let Some(news) = self.house.news.drain(..).next_back() {
            self.news = Some((news, NEWS));
        }
        if let Some((_, left)) = &mut self.news {
            *left -= real;
            if *left < 0.0 {
                self.news = None;
            }
        }
        if let Target::Person(who) = self.target
            && self.stands(who).is_none()
        {
            self.target = Target::Nothing;
        }
        let place = self.place();
        self.eye.follow(&self.house, place, self.open, real);
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn finger(&mut self, tip: Tip, touch: Touch, _field: &mut Field) -> bool {
        self.eye.area = tip.area;
        match touch {
            Touch::Press => {
                let handle = self
                    .handle()
                    .filter(|at| at.distance(tip.at) < HANDLE * 1.2);
                self.hold = match handle {
                    Some(at) => Hold::Handle(at),
                    None => Hold::Scene(tip.at, tip.at, false),
                };
            }
            Touch::Move => match self.hold {
                Hold::Scene(from, last, far) => {
                    let far = far || from.distance(tip.at) > TAP;
                    if far {
                        self.eye.drag(tip.at - last, &self.house);
                    }
                    self.hold = Hold::Scene(from, tip.at, far);
                }
                Hold::Handle(at) => {
                    let push = ((at.y - tip.at.y) / (HANDLE * 0.8)).clamp(-1.0, 1.0);
                    let k = self.car();
                    self.house.lifts[k].handle = if push.abs() < 0.12 { 0.0 } else { push };
                }
                Hold::Nothing => {}
            },
            Touch::Lift | Touch::Cancel => {
                if let (Hold::Scene(.., false), Touch::Lift) = (self.hold, touch) {
                    self.point(tip);
                }
                if let Hold::Handle(_) = self.hold {
                    let k = self.car();
                    self.house.lifts[k].handle = 0.0;
                }
                self.hold = Hold::Nothing;
            }
        }
        true
    }

    fn fingers(&mut self, at: &[Vec2], area: Vec2) {
        self.eye.area = area;
        if !matches!(self.hold, Hold::Handle(_)) && self.eye.pinch(at) {
            self.hold = Hold::Nothing;
        }
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        self.deck()
    }

    fn strike(&mut self, key: usize, field: &mut Field) {
        self.tap(key, field);
    }

    fn panel(&self) -> Option<Panel> {
        self.open.then(|| self.sheet())
    }

    fn turn(&mut self, dial: usize, value: f32, field: &mut Field) {
        self.set(dial, value, field);
    }

    fn haste(&self) -> u32 {
        let pace = self.pace();
        if pace <= SLOW { pace } else { 1 }
    }

    fn knob(&self) -> Option<(Vec2, Vec2)> {
        let at = self.handle()?;
        let push = self.house.lifts[self.car()].handle;
        Some((at, Vec2::new(0.0, -push)))
    }

    fn tower(&self) -> Option<&Elevators> {
        Some(self)
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        self.edition += 1;
        let mut recipe = Recipe::default();
        self.shafts = Shafts::lay(&mut recipe, &self.house);
        Some(recipe)
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn sight(&self) -> Option<Sight> {
        Some(self.eye.sight())
    }

    fn signs(&self) -> Vec<Sign> {
        let (at, size) = match self.target {
            _ if matches!(self.eye.view, View::Inside | View::Person) => return Vec::new(),
            Target::Car(k) if self.eye.view != View::Car => {
                let x = self.house.plan.shaft(k);
                let high = self.house.lifts[k].high();
                (Vec3::new(x, high + CAR_HIGH / 2.0, 0.0), 1.7)
            }
            Target::Person(who) => match self.stands(who) {
                Some(at) => (at + Vec3::Y * 0.9, 1.1),
                None => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        vec![Sign {
            at,
            size,
            color: 0xffd24a,
        }]
    }

    fn hud(&self) -> Hud {
        let tally = &self.house.tally;
        let wait = ("Wait", format!("{:.0} s", tally.wait()));
        let mut facts = Vec::new();
        if let Some(goal) = &self.level.goal {
            let left = (goal.minutes - self.played / 60.0).max(0.0).ceil();
            // The best score stands here as well, so there is no room for the time of day.
            if left > 0.0 {
                facts.push(("Left", format!("{left:.0} min")));
            }
            facts.push(wait);
            facts.push(("Points", tally.points().to_string()));
        } else {
            facts.push(("", desk::clock(self.house.clock)));
            facts.push(wait);
            facts.push(("Carried", tally.served.to_string()));
            facts.push(("Grade", tally.grade().into()));
        }
        let hint = match (&self.news, &self.level.goal) {
            (Some((news, _)), _) => Some(news.clone()),
            (_, Some(goal)) if self.waiting => Some(format!(
                "{} {} points earn a star.",
                goal.text, goal.need[0]
            )),
            (_, Some(_)) => None,
            _ if self.eye.view == View::Inside => None,
            _ => self.who().or_else(|| {
                let lesson = match self.learned {
                    // The cars and the speed are out of sight now.
                    0 | 1 if !matches!(self.eye.view, View::Building | View::Car) => return None,
                    3 if self.open => return None,
                    0 => "Tap a car to take charge of it.",
                    1 => "Now tap a floor to send the car there.",
                    2 => "Controls holds the lifts, the building, the day and more.",
                    3 => "Tap + to let the day go by faster.",
                    _ => return None,
                };
                Some(lesson.into())
            }),
        };
        Hud { facts, hint }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}

impl Elevators {
    /// Who the player follows, and what they are up to.
    fn who(&self) -> Option<String> {
        let Target::Person(who) = self.target else {
            return None;
        };
        let one = self.house.people.get(who)?;
        let to = one.journey.map(|journey| match journey.to {
            None => "the street".to_owned(),
            Some(spot) => format!(
                "{} on {}",
                self.house.plan.room(spot).name().to_lowercase(),
                desk::floor(spot.floor)
            ),
        });
        let to = to.unwrap_or_default();
        let waited = one
            .journey
            .and_then(|journey| journey.called)
            .map_or(0.0, |called| self.house.clock - called);
        let doing = match one.doing {
            Doing::Away => return None,
            Doing::Rest => self
                .house
                .plan
                .rooms
                .get(one.floor)
                .zip(one.spot)
                .map_or("here".into(), |(rooms, spot)| {
                    format!("in the {}", rooms[spot.side].name().to_lowercase())
                }),
            Doing::Walk(_) => format!("walking to {to}"),
            Doing::Wait => format!("waiting for a car to {to}, {waited:.0} s so far"),
            Doing::Board(k) => format!("getting into car {}", name(k)),
            Doing::Ride(k) => format!("in car {} to {to}", name(k)),
            Doing::Alight(k) => format!("getting out of car {}", name(k)),
            Doing::Climb { .. } => format!("taking the stairs to {to}"),
        };
        Some(format!("{}, {doing}", one.role.name()))
    }
}
