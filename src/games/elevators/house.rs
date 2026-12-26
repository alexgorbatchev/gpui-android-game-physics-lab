//! The building at work: cars, doors, buttons and people, moved on a little at a time.
//!
//! None of this needs a physics engine. While the engine runs, `sensed` tells each car where
//! it really is, and the doors wait for that.

use bevy::math::{Vec2, Vec3};

use super::{
    crowd::{self, Cargo, DAWN, DAY, Doing, Goal, HOUR, Journey, Person},
    dispatch::{Call, Parking, Rule, way},
    events::Traffic,
    lift::{Aim, Door, Duty, Lift, has},
    luck::Luck,
    motion::{Limits, State, Trip},
    plan::{self, AISLE, PIT, Plan, STREET, Spot, Usage},
    tally::Tally,
};

pub const EARTH: f32 = 9.81;
/// What a car weighs without anybody in it, and what the ropes and the pulley weigh with it.
pub const FRAME: f32 = 900.0;
/// The counterweight balances the car and this share of what it may carry.
pub const BALANCE: f32 = 0.45;
/// What the rules allow for each person, in kilograms.
pub const EACH: f32 = 75.0;
/// How far a buffer gives.
pub const STROKE: f32 = 1.1;
/// Nobody should wait for longer than this, in seconds.
const AGES: f64 = 150.0;
/// The longest that time is cut into, in seconds.
pub const TICK: f32 = 0.1;

/// Everything the player can set.
#[derive(Clone, Debug, PartialEq)]
pub struct Dials {
    pub usage: Usage,
    pub floors: usize,
    pub shafts: usize,
    pub speed: f32,
    pub push: f32,
    pub jerk: f32,
    /// How many people a car holds.
    pub places: usize,
    /// How long doors stay open, and how long they take to open, in seconds.
    pub dwell: f32,
    pub doors: f32,
    pub rule: Rule,
    pub parking: Parking,
    /// Whether the drives give power back.
    pub regain: bool,
    pub traffic: Traffic,
    /// How many people there are, where 1 is usual.
    pub crowd: f32,
    /// How long they put up with waiting, where 1 is usual.
    pub patience: f32,
}

impl Default for Dials {
    fn default() -> Self {
        Self {
            usage: Usage::Mixed,
            floors: 12,
            shafts: 3,
            speed: 2.5,
            push: 1.0,
            jerk: 1.4,
            places: 10,
            dwell: 3.0,
            doors: 1.8,
            rule: Rule::Quickest,
            parking: Parking::Spread,
            regain: true,
            traffic: Traffic::Day,
            crowd: 1.0,
            patience: 1.0,
        }
    }
}

impl Dials {
    pub fn limits(&self) -> Limits {
        Limits {
            speed: self.speed,
            push: self.push,
            jerk: self.jerk,
        }
    }

    /// What a car may carry, in kilograms.
    pub fn rated(&self) -> f32 {
        self.places as f32 * EACH
    }

    /// What a car weighs with nobody in it. Bigger ones weigh more.
    pub fn empty(&self) -> f32 {
        FRAME + 45.0 * self.places as f32
    }
}

pub struct House {
    pub dials: Dials,
    pub plan: Plan,
    pub lifts: Vec<Lift>,
    pub people: Vec<Person>,
    /// The buttons lit on every floor, up and down.
    pub calls: Vec<[Option<Call>; 2]>,
    /// Who waits on every floor, the first to come first.
    pub queues: Vec<Vec<usize>>,
    /// Seconds since midnight. A day goes on until dawn, past 24 hours.
    pub clock: f64,
    /// How many days ago it all began.
    pub day: u32,
    pub tally: Tally,
    /// The figures of the day before.
    pub before: Option<Tally>,
    pub luck: Luck,
    /// Seats that are taken on every floor, as bits for each wing.
    taken: Vec<[u32; 2]>,
    /// Seats that belong to somebody.
    owned: Vec<[u32; 2]>,
    /// Seconds since the fire alarm went off, and since the power went.
    pub alarm: Option<f32>,
    pub outage: Option<f32>,
    /// How much of its speed is left to a car on emergency power.
    pub weak: f32,
    /// Seconds until calls are given out afresh.
    pub review: f32,
    /// Seconds until the next trip of a rush.
    pub next: f32,
    /// What just happened, for the player.
    pub news: Vec<String>,
    /// Where something just banged, and how hard, up to 1.
    pub bangs: Vec<(Vec3, f32)>,
    /// Everybody on foot on each floor, by who and where.
    crowds: Vec<Vec<(usize, Vec2)>>,
}

impl House {
    /// A building at `hour`, with everybody where they would be by then.
    pub fn new(dials: Dials, hour: f32, seed: u64) -> Self {
        let plan = Plan::new(dials.usage, dials.floors, dials.shafts);
        let floors = plan.floors();
        let count = plan.shafts;
        let lifts = (0..count).map(|k| Lift::new(&plan, k * floors / count));
        let mut this = Self {
            lifts: lifts.collect(),
            people: Vec::new(),
            calls: vec![[None; 2]; floors],
            queues: vec![Vec::new(); floors],
            clock: f64::from(hour) * HOUR,
            day: 0,
            tally: Tally::default(),
            before: None,
            luck: Luck::new(seed),
            taken: vec![[0; 2]; floors],
            owned: vec![[0; 2]; floors],
            alarm: None,
            outage: None,
            weak: 1.0,
            review: 0.0,
            next: 0.0,
            news: Vec::new(),
            bangs: Vec::new(),
            crowds: vec![Vec::new(); floors],
            plan,
            dials,
        };
        if this.clock < DAWN {
            this.clock += DAY;
        }
        this.wake();
        this
    }

    /// Begins a day: everybody is where they should be at this hour.
    pub fn wake(&mut self) {
        self.people = crowd::day(&self.plan, self.dials.crowd, &mut self.luck);
        self.taken = vec![[0; 2]; self.plan.floors()];
        self.owned = self.taken.clone();
        for one in &self.people {
            if let Some(Spot { floor, side, seat }) = one.own {
                self.owned[floor][side] |= 1 << seat;
            }
        }
        for who in 0..self.people.len() {
            let mut spot = self.people[who].spot.take();
            while let Some(errand) = self.people[who].errands.last().copied()
                && errand.at < self.clock
            {
                spot = errand.to;
                self.people[who].errands.pop();
            }
            if let Some(spot) = spot
                && let Some(spot) = self.reserve(who, spot)
            {
                self.seat(who, spot);
            }
        }
    }

    /// Keeps a place for somebody: this one, or another in a room of the same kind.
    pub fn reserve(&mut self, who: usize, spot: Spot) -> Option<Spot> {
        if self.people[who].own == Some(spot) {
            return Some(spot);
        }
        let room = self.plan.room(spot);
        let free = |spot: Spot| {
            let busy = self.taken[spot.floor][spot.side] | self.owned[spot.floor][spot.side];
            spot.seat >= room.staffed() && busy >> spot.seat & 1 == 0
        };
        let count = room.seats().len();
        let floors = self.plan.floors();
        let found = free(spot).then_some(spot).or_else(|| {
            // Right here if possible, or on another floor.
            (0..floors * 2)
                .map(|k| ((spot.floor + k / 2) % floors, (spot.side + k) % 2))
                .filter(|&(floor, side)| self.plan.rooms[floor][side] == room)
                .flat_map(|(floor, side)| {
                    (0..count).map(move |k| Spot {
                        floor,
                        side,
                        seat: (spot.seat + k) % count,
                    })
                })
                .find(|&spot| free(spot))
        })?;
        self.taken[found.floor][found.side] |= 1 << found.seat;
        Some(found)
    }

    /// Makes a place nobody's own.
    pub fn disown(&mut self, spot: Spot) {
        self.owned[spot.floor][spot.side] &= !(1 << spot.seat);
        for one in self.people.iter_mut().filter(|one| one.own == Some(spot)) {
            one.own = None;
        }
    }

    fn vacate(&mut self, who: usize) {
        if let Some(spot) = self.people[who].spot.take() {
            self.free_seat(spot);
        }
    }

    pub fn free_seat(&mut self, spot: Spot) {
        self.taken[spot.floor][spot.side] &= !(1 << spot.seat);
    }

    /// Puts somebody right where they mean to be.
    pub fn seat(&mut self, who: usize, spot: Spot) {
        let (at, face, _) = self.plan.seat(spot);
        let one = &mut self.people[who];
        one.spot = Some(spot);
        one.floor = spot.floor;
        (one.at, one.face, one.up) = (at, face, 0.0);
        one.doing = Doing::Rest;
        one.journey = None;
        one.going = 0.0;
        one.since = self.clock;
        one.cargo = match one.cargo {
            // The trolley stays with the cleaner, and all else is put away.
            Cargo::Trolley => Cargo::Trolley,
            _ => Cargo::Nothing,
        };
    }

    /// Sends somebody somewhere. `None` is out of the house. Says whether they set out.
    pub fn send(&mut self, who: usize, to: Option<Spot>, cargo: Cargo) -> bool {
        let here = self.people[who].here();
        let to = match to {
            Some(spot) => match self.reserve(who, spot) {
                Some(spot) => Some(spot),
                None => return false,
            },
            None if !here => return false,
            None => None,
        };
        let from = self.people[who].spot;
        if from != to {
            self.vacate(who);
        }
        if !here {
            let side = usize::from(self.luck.chance(0.4));
            let x = Plan::out(side) * (self.plan.half() + STREET);
            let z = self.luck.within(1.0, 2.4);
            let one = &mut self.people[who];
            (one.floor, one.at, one.up) = (0, Vec2::new(x, z), 0.0);
        }
        let one = &mut self.people[who];
        one.spot = to;
        one.cargo = cargo;
        one.stayed = false;
        one.journey = Some(Journey {
            to,
            began: self.clock,
            called: None,
            boarded: None,
        });
        self.head(who);
        true
    }

    /// Whether any car takes people at all.
    pub fn running(&self) -> bool {
        self.lifts
            .iter()
            .any(|lift| matches!(lift.duty, Duty::Service | Duty::Manual))
    }

    /// Sets out on what is left of a journey from where somebody stands on a floor.
    pub fn head(&mut self, who: usize) {
        let running = self.running();
        let one = &self.people[who];
        let Some(journey) = one.journey else {
            return;
        };
        let (floor, to) = (one.floor, journey.floor());
        let far = floor.abs_diff(to);
        let light = one.cargo.room() == 0;
        let odds = match far {
            1 => 0.5,
            2 if to < floor => 0.22,
            2 => 0.1,
            _ => 0.0,
        };
        let (doing, goal) = if far == 0 {
            match journey.to {
                Some(spot) => (Doing::Walk(Goal::Settle), self.plan.seat(spot).0),
                None => {
                    let side = usize::from(one.at.x > 0.0);
                    let x = Plan::out(side) * (self.plan.half() + STREET);
                    (Doing::Walk(Goal::Leave), Vec2::new(x, AISLE))
                }
            }
        } else if self.alarm.is_some()
            || !running && light
            || journey.called.is_none() && light && self.luck.chance(odds)
        {
            if journey.called.is_none() {
                self.tally.walked += 1;
            }
            (Doing::Walk(Goal::Stairs), self.foot())
        } else {
            // Somewhere among the shafts. They find their place in a queue once they are there.
            let shaft = self.luck.pick(self.lifts.len());
            self.people[who].shaft = shaft;
            let x = self.plan.shaft(shaft) + self.luck.within(-0.9, 0.9);
            (Doing::Walk(Goal::Queue), Vec2::new(x, AISLE))
        };
        let one = &mut self.people[who];
        one.doing = doing;
        one.way = self.plan.route(one.at, goal);
        one.way.reverse();
    }

    /// Where the stairs are entered.
    fn foot(&self) -> Vec2 {
        Vec2::new(self.plan.stairs()[0] + 0.5, 0.35)
    }

    /// Whether a car passes people who wait.
    pub fn full(&self, lift: &Lift) -> bool {
        lift.load > 0.85 * self.dials.rated() || self.room(lift) == 0
    }

    /// How many more would fit in.
    pub fn room(&self, lift: &Lift) -> usize {
        let used: usize = lift.riders.iter().map(|&k| self.people[k].room()).sum();
        self.dials.places.saturating_sub(used)
    }

    /// What is on `floor` for somebody who wants to go `way`: a car that takes them.
    fn offer(&self, who: usize, coming: &[usize]) -> Option<usize> {
        let one = &self.people[who];
        let floor = one.floor;
        let to = one.journey?.floor();
        let mine = if way(floor, to) == 0 { 1 } else { -1 };
        // Whoever has waited for ages takes any car, even one that goes the other way first.
        let fed_up = self.waits(who) > AGES;
        let ready = |k: &usize| {
            let lift = &self.lifts[*k];
            let wide = match lift.door {
                Door::Open | Door::Opening => true,
                Door::Closing => lift.gap > 0.35 && lift.again < 3,
                Door::Shut => false,
            };
            let takes = match lift.duty {
                Duty::Service => fed_up || lift.heading == 0 || lift.heading == mine,
                Duty::Manual => lift.handle == 0.0,
                _ => false,
            };
            // After a while only those right there still get in, and then nobody does.
            let off = (one.at.x - self.plan.shaft(*k)).abs();
            let time = lift.riders.is_empty() || lift.open < 45.0 && (lift.open < 8.0 || off < 3.0);
            wide && takes && time
                && lift.target == floor
                && lift.over.is_none()
                && one.shuns != Some(*k)
                && (fed_up || one.told.is_none() || one.told == Some(*k))
                // Those who get out come first.
                && !lift.riders.iter().any(|&k| self.leaves(k, lift))
                && self.room(lift) >= coming[*k] + one.room()
        };
        // The one they stand at, if there is a choice.
        Some(one.shaft)
            .filter(ready)
            .or_else(|| (0..self.lifts.len()).find(ready))
    }

    /// For how many seconds somebody has waited for a car.
    fn waits(&self, who: usize) -> f64 {
        let called = self.people[who].journey.and_then(|journey| journey.called);
        called.map_or(0.0, |called| self.clock - called)
    }

    /// Sends the emptiest car to whoever has waited for ages. Without it, cars that fill up on
    /// other floors could pass somebody with a suitcase again and again.
    pub fn fetch(&mut self) {
        for floor in 0..self.queues.len() {
            let here = 1 << floor;
            let late = self.queues[floor].iter().any(|&who| self.waits(who) > AGES);
            if !late
                || self
                    .lifts
                    .iter()
                    .any(|lift| lift.serves() && lift.sent & here != 0)
            {
                continue;
            }
            let serving = self
                .lifts
                .iter()
                .enumerate()
                .filter(|(_, lift)| lift.serves());
            let best = serving
                .max_by_key(|(_, lift)| self.room(lift))
                .map(|(k, _)| k);
            if let Some(k) = best {
                self.lifts[k].sent |= here;
            }
        }
    }

    /// Whether a rider gets out where the car stands.
    fn leaves(&self, who: usize, lift: &Lift) -> bool {
        lift.duty == Duty::Recall
            || lift.duty == Duty::Rescue
            || matches!(lift.duty, Duty::Dark(_))
            || self.people[who]
                .journey
                .is_none_or(|journey| journey.floor() == lift.target)
    }

    pub fn tick(&mut self, dt: f32) {
        self.clock += f64::from(dt);
        self.tally.time += f64::from(dt);
        self.turn_of_day();
        self.happen(dt);
        self.set_out();
        self.queue(dt);
        self.press();
        self.fetch();
        self.dispatch(dt);
        for k in 0..self.lifts.len() {
            self.work(k, dt);
            self.doors(k, dt);
        }
        self.walk(dt);
    }

    /// Whether anybody is on their way.
    pub fn busy(&self) -> bool {
        let still = |one: &Person| matches!(one.doing, Doing::Rest | Doing::Away);
        !self.people.iter().all(still)
    }

    fn turn_of_day(&mut self) {
        if self.clock < DAWN + DAY || self.busy() || self.alarm.is_some() {
            return;
        }
        self.clock -= DAY;
        self.day += 1;
        self.before = Some(std::mem::take(&mut self.tally));
        self.wake();
    }

    /// Starts what people meant to do by now.
    fn set_out(&mut self) {
        if self.alarm.is_some() || self.dials.traffic != Traffic::Day {
            return;
        }
        for who in 0..self.people.len() {
            let one = &self.people[who];
            if !matches!(one.doing, Doing::Rest | Doing::Away) {
                continue;
            }
            let Some(errand) = one.errands.last().copied() else {
                continue;
            };
            if errand.at > self.clock {
                continue;
            }
            // Of several things that are late, only the last matters.
            let next = one.errands.iter().rev().nth(1);
            let skip = next.is_some_and(|next| next.at <= self.clock);
            self.people[who].errands.pop();
            if !skip {
                self.send(who, errand.to, errand.cargo);
            }
        }
    }

    /// Calls people into cars that stand open, and sends those to the stairs who have had enough.
    fn queue(&mut self, _dt: f32) {
        let mut coming = vec![0; self.lifts.len()];
        for one in &self.people {
            if let Doing::Board(k) = one.doing {
                coming[k] += one.room();
            }
        }
        let running = self.running();
        for floor in 0..self.queues.len() {
            let mut at = 0;
            while at < self.queues[floor].len() {
                let who = self.queues[floor][at];
                if let Some(k) = self.offer(who, &coming) {
                    let mine = self.people[who]
                        .journey
                        .map_or(0, |journey| way(floor, journey.floor()));
                    let lift = &mut self.lifts[k];
                    if lift.heading == 0 && lift.duty == Duty::Service {
                        lift.heading = if mine == 0 { 1 } else { -1 };
                    }
                    if lift.door == Door::Closing {
                        lift.door = Door::Opening;
                        lift.again += 1;
                        self.tally.reopened += 1;
                    }
                    coming[k] += self.people[who].room();
                    self.people[who].doing = Doing::Board(k);
                    self.people[who].since = self.clock;
                    self.people[who].shaft = k;
                    self.queues[floor].remove(at);
                    continue;
                }
                let one = &self.people[who];
                let called = one.journey.and_then(|journey| journey.called);
                let waited = called.map_or(0.0, |called| self.clock - called) as f32;
                let far = one
                    .journey
                    .map_or(0, |journey| journey.floor().abs_diff(floor));
                let down = one.journey.is_some_and(|journey| journey.floor() < floor);
                let light = one.cargo.room() == 0;
                let able = light && (far <= 4 || down && far <= 8);
                let fed_up = waited > one.patience * self.dials.patience && !one.stayed;
                if fed_up && able || !running && light && waited > 25.0 {
                    let goes = !running || self.luck.chance(0.5);
                    self.people[who].stayed = true;
                    if goes {
                        self.tally.fled += 1;
                        self.queues[floor].remove(at);
                        self.take_stairs(who);
                        continue;
                    }
                }
                at += 1;
            }
        }
    }

    /// Sends somebody who stands on a floor to the stairs.
    pub fn take_stairs(&mut self, who: usize) {
        let goal = self.foot();
        let one = &mut self.people[who];
        one.told = None;
        one.doing = Doing::Walk(Goal::Stairs);
        one.way = self.plan.route(one.at, goal);
        one.way.reverse();
    }

    /// Those who wait press the button, unless a car stands there for them.
    fn press(&mut self) {
        if self.dials.rule.personal() {
            return;
        }
        for floor in 0..self.queues.len() {
            for way in 0..2 {
                let mine = if way == 0 { 1 } else { -1 };
                let there = self.lifts.iter().filter(|lift| {
                    lift.stop() == Some(floor)
                        && lift.serves()
                        && (lift.heading == 0 || lift.heading == mine)
                        && !(lift.hold && self.full(lift))
                });
                // The simple rules send no second car while one stands open. The others weigh
                // the first one, and see that it will not hold everybody.
                let simple = matches!(self.dials.rule, Rule::Collective | Rule::Nearest);
                let (cars, room) = there.fold((0, 0), |(cars, room), lift| {
                    (cars + 1, room + self.room(lift))
                });
                let line = &self.queues[floor];
                let served = cars > 0 && (simple || room >= line.len());
                let since = self.queues[floor]
                    .iter()
                    .filter_map(|&who| self.people[who].journey)
                    .filter(|journey| self::way(floor, journey.floor()) == way)
                    .filter_map(|journey| journey.called)
                    .min_by(f64::total_cmp);
                let call = &mut self.calls[floor][way];
                match (since, &call) {
                    // Nobody is left who wants it.
                    (None, _) => *call = None,
                    (Some(_), _) if served => *call = None,
                    (Some(since), None) => *call = Some(Call { since, lift: None }),
                    _ => {}
                }
            }
        }
    }

    /// Where a car really stops: the riders' floors.
    fn wishes(&self, k: usize) -> u32 {
        self.lifts[k]
            .riders
            .iter()
            .filter_map(|&who| self.people[who].journey)
            .fold(0, |all, journey| all | 1 << journey.floor())
    }

    /// Moves car `k` on, if its doors let it.
    fn work(&mut self, k: usize, dt: f32) {
        self.lifts[k].inside = self.wishes(k);
        let was = self.lifts[k].motion;
        match self.lifts[k].duty {
            Duty::Service | Duty::Out | Duty::Recall => self.run(k, dt),
            Duty::Manual => self.by_hand(k, dt),
            Duty::Dark(left) => {
                self.halt(k, dt, 2.5);
                self.lifts[k].duty = Duty::Dark(left + dt);
            }
            Duty::Stuck(left) => {
                self.halt(k, dt, 3.0);
                self.lifts[k].duty = Duty::Stuck(left - dt);
                if left <= 0.0 {
                    self.rescue(k);
                }
            }
            Duty::Falling => self.fall(k, dt),
            Duty::Caught(left) => {
                self.lifts[k].duty = Duty::Caught(left - dt);
                if left <= 0.0 {
                    self.rescue(k);
                }
            }
            Duty::Rescue => {
                if self.lifts[k].door == Door::Shut {
                    if self.go_on(k, dt) {
                        self.open(k);
                    } else if self.lifts[k].trip.is_none() && self.lifts[k].riders.is_empty() {
                        self.recovered(k);
                    }
                }
            }
        }
        self.meter(k, was);
    }

    /// Adds up what a car's motor did since `was`.
    fn meter(&mut self, k: usize, was: State) {
        let lift = &self.lifts[k];
        if lift.motion == was || matches!(lift.duty, Duty::Falling | Duty::Caught(_)) {
            return;
        }
        let empty = self.dials.empty();
        let weight = empty + BALANCE * self.dials.rated();
        let all = f64::from(empty + lift.load + weight + 350.0);
        let by = f64::from(lift.motion.at - was.at);
        let lifted = f64::from(empty + lift.load - weight) * f64::from(EARTH) * by;
        let quicker = f64::from(lift.motion.speed).powi(2) - f64::from(was.speed).powi(2);
        // Rollers on the rails, air in the shaft and rope over the pulley.
        let rubbed = 260.0 * by.abs();
        self.tally.travelled += by.abs();
        self.tally
            .spend(lifted + 0.5 * all * quicker + rubbed, self.dials.regain);
    }

    /// Stops a car wherever it is.
    fn halt(&mut self, k: usize, dt: f32, brake: f32) {
        let lift = &mut self.lifts[k];
        lift.trip = None;
        let speed = lift.motion.speed;
        let next = speed.signum() * (speed.abs() - brake * dt).max(0.0);
        lift.motion.at += (speed + next) / 2.0 * dt;
        lift.motion.speed = if speed == 0.0 { 0.0 } else { next };
        lift.motion.push = 0.0;
    }

    /// What a car may do now. On emergency power it is slow, and slower still on a winch.
    pub fn limits(&self, lift: &Lift) -> Limits {
        let usual = self.dials.limits();
        match lift.duty {
            Duty::Rescue => Limits {
                speed: 0.35,
                push: 0.3,
                jerk: 0.5,
            },
            _ => Limits {
                speed: usual.speed * self.weak,
                ..usual
            },
        }
    }

    /// Goes on with a trip. True once it is there.
    fn go_on(&mut self, k: usize, dt: f32) -> bool {
        let lift = &mut self.lifts[k];
        let Some(trip) = &mut lift.trip else {
            return false;
        };
        let (state, there) = trip.advance(dt);
        lift.motion = state;
        if there.is_some() {
            lift.trip = None;
        }
        there.is_some()
    }

    fn start(&mut self, k: usize, to: usize, parking: bool) {
        let limits = self.limits(&self.lifts[k]);
        let high = self.plan.level(to);
        let lift = &mut self.lifts[k];
        let Some(trip) = Trip::plan(lift.motion, high, limits) else {
            return;
        };
        let stood = lift.motion.speed == 0.0;
        lift.trip = Some(trip);
        lift.parking = parking;
        if !parking {
            lift.heading = if high > lift.motion.at { 1 } else { -1 };
        }
        if stood {
            self.tally.starts += 1;
            if self.lifts[k].target == 0 && !self.lifts[k].riders.is_empty() {
                self.tally.depart(self.clock);
            }
        }
        self.lifts[k].target = to;
    }

    /// What a car does in service.
    fn run(&mut self, k: usize, dt: f32) {
        if self.lifts[k].door != Door::Shut {
            return;
        }
        let full = self.full(&self.lifts[k]);
        if let Some(trip) = &self.lifts[k].trip {
            if !trip.braking() {
                let up = trip.to > self.lifts[k].motion.at;
                let next = self.lifts[k].next(&self.plan, self.limits(&self.lifts[k]));
                let to = match self.lifts[k].aim(next, if up { 1 } else { -1 }, full) {
                    Aim::Stop(floor) => Some((floor, false)),
                    Aim::Nothing if self.lifts[k].parking => None,
                    // Nobody needs it there any more.
                    _ => Some((next, self.lifts[k].parking)),
                };
                if let Some((to, parking)) = to
                    && (to, parking) != (self.lifts[k].target, self.lifts[k].parking)
                {
                    self.start(k, to, parking);
                }
            }
            if !self.go_on(k, dt) {
                return;
            }
        }
        let State { at, speed, .. } = self.lifts[k].motion;
        if speed != 0.0 || (at - self.plan.level(self.lifts[k].target)).abs() > 0.004 {
            // It was stopped on its way, and goes on with the first floor it can reach.
            let next = self.lifts[k].next(&self.plan, self.limits(&self.lifts[k]));
            self.start(k, next, false);
            return;
        }
        // A car that the engine moves gets there a little later.
        if !self.lifts[k].level(&self.plan) {
            return;
        }
        let floor = self.lifts[k].target;
        if self.lifts[k].duty == Duty::Recall && floor == 0 {
            self.lifts[k].heading = 0;
            self.lifts[k].sent = 0;
            self.open(k);
            return;
        }
        let stops = if full {
            self.lifts[k].inside | self.lifts[k].sent
        } else {
            self.lifts[k].stops()
        };
        if stops == 0 {
            let lift = &mut self.lifts[k];
            lift.heading = 0;
            lift.idle += dt;
            if lift.idle > 5.0
                && lift.duty == Duty::Service
                && let Some(to) = self.park(k)
            {
                self.start(k, to, true);
            }
            return;
        }
        self.lifts[k].idle = 0.0;
        self.lifts[k].parking = false;
        if has(stops, floor) {
            // For somebody who gets out here, or wants to go the same way.
            let heading = self.lifts[k].turn(floor);
            let lift = &mut self.lifts[k];
            let hall = match heading {
                1 => lift.up,
                -1 => lift.down,
                _ => lift.up | lift.down,
            };
            lift.heading = heading;
            if has(lift.inside | lift.sent | if full { 0 } else { hall }, floor) {
                self.open(k);
                return;
            }
        }
        for _ in 0..2 {
            let lift = &self.lifts[k];
            let way = if lift.heading == 0 {
                lift.turn(floor)
            } else {
                lift.heading
            };
            // Whoever is here wants to go the other way, and has their turn when it comes back.
            let next = floor;
            match lift.aim(next, way, full) {
                Aim::Stop(to) if to != floor => {
                    self.start(k, to, false);
                    return;
                }
                Aim::Stop(_) => {
                    self.lifts[k].heading = -way;
                    self.open(k);
                    return;
                }
                _ => self.lifts[k].heading = if way == 0 { 1 } else { -way },
            }
        }
    }

    /// Opens the doors of a car that is level with a floor.
    pub fn open(&mut self, k: usize) {
        let floor = self.lifts[k].target;
        let lift = &mut self.lifts[k];
        lift.sent &= !(1 << floor);
        if lift.door != Door::Opening {
            lift.again = 0;
            lift.open = 0.0;
        }
        lift.door = Door::Opening;
        lift.idle = 0.0;
        lift.linger = self.dials.dwell;
        // An empty car in a rush waits for more than one.
        if self.dials.rule == Rule::UpPeak && floor == 0 {
            lift.linger = lift.linger.max(9.0);
        }
        if lift.heading >= 0 {
            self.calls[floor][0] = None;
        }
        if lift.heading <= 0 {
            self.calls[floor][1] = None;
        }
    }

    fn doors(&mut self, k: usize, dt: f32) {
        if self.lifts[k].door == Door::Shut {
            return;
        }
        self.lifts[k].open += dt;
        let time = self.dials.doors.max(0.2);
        let floor = self.lifts[k].target;
        match self.lifts[k].door {
            Door::Shut => {}
            Door::Opening => {
                let lift = &mut self.lifts[k];
                lift.gap += dt / time;
                if lift.gap >= 1.0 {
                    lift.gap = 1.0;
                    lift.door = Door::Open;
                }
            }
            Door::Open => {
                let out: Vec<usize> = self.lifts[k]
                    .riders
                    .iter()
                    .copied()
                    .filter(|&who| self.leaves(who, &self.lifts[k]))
                    .collect();
                for &who in &out {
                    if self.people[who].doing == Doing::Ride(k) {
                        self.people[who].doing = Doing::Alight(k);
                    }
                }
                let coming = self.people.iter().any(|one| one.doing == Doing::Board(k));
                let full = self.full(&self.lifts[k]);
                let lift = &mut self.lifts[k];
                let stays = lift.hold
                    || lift.duty == Duty::Recall
                    || matches!(lift.duty, Duty::Dark(_))
                    || lift.duty == Duty::Manual && lift.handle == 0.0;
                if lift.gate.is_some() || lift.over.is_some() || coming || !out.is_empty() {
                    let least = if self.dials.rule == Rule::UpPeak && floor == 0 && !full {
                        6.0
                    } else {
                        0.5 + 0.35 * self.dials.dwell
                    };
                    lift.linger = lift.linger.max(least).min(12.0);
                    return;
                }
                if stays {
                    return;
                }
                if full {
                    lift.linger = lift.linger.min(0.6);
                }
                lift.linger -= dt;
                if lift.linger <= 0.0 {
                    lift.door = Door::Closing;
                }
            }
            Door::Closing => {
                // Closing is slower than opening, for safety. Whoever still comes opens them
                // again, in `queue`.
                let lift = &mut self.lifts[k];
                lift.gap -= dt / (time * 1.25);
                if lift.gap > 0.0 {
                    return;
                }
                lift.gap = 0.0;
                lift.door = Door::Shut;
                for at in 0..self.queues[floor].len() {
                    let one = &mut self.people[self.queues[floor][at]];
                    if one.shuns == Some(k) {
                        one.shuns = None;
                    }
                    // Whoever was told to take this one and did not fit in is told again.
                    let to = one.journey.map_or(0, |journey| journey.floor());
                    let mine = if way(floor, to) == 0 { 1 } else { -1 };
                    if one.told == Some(k)
                        && self.dials.rule == Rule::Destination
                        && self.lifts[k].heading == mine
                    {
                        one.told = None;
                    }
                }
                if self.lifts[k].duty == Duty::Rescue {
                    self.recovered(k);
                }
            }
        }
    }

    /// A car whose handle the player has.
    fn by_hand(&mut self, k: usize, dt: f32) {
        let handle = self.lifts[k].handle;
        let limits = self.limits(&self.lifts[k]);
        if self.lifts[k].door != Door::Shut {
            if handle != 0.0 && self.lifts[k].door == Door::Open && self.lifts[k].gate.is_none() {
                self.lifts[k].linger = 0.0;
            }
            return;
        }
        let ends = [self.plan.level(0), self.plan.level(self.plan.top())];
        if handle != 0.0 {
            let lift = &mut self.lifts[k];
            lift.trip = None;
            let State { at, speed, push } = lift.motion;
            // It slows down in time before either end of the shaft.
            let left = if handle > 0.0 {
                ends[1] - at
            } else {
                at - ends[0]
            };
            let most = (1.4 * limits.push * (left - 0.02).max(0.0)).sqrt();
            let want = (handle * limits.speed).clamp(-most, most);
            let pull = ((want - speed) * 2.5).clamp(-limits.push, limits.push);
            let push = push + (pull - push).clamp(-limits.jerk * 2.0 * dt, limits.jerk * 2.0 * dt);
            let next = speed + push * dt;
            let there = at + (speed + next) / 2.0 * dt;
            lift.motion = State {
                at: there.clamp(ends[0], ends[1]),
                speed: if (ends[0]..=ends[1]).contains(&there) {
                    next
                } else {
                    0.0
                },
                push,
            };
            lift.target = self.plan.nearest(lift.motion.at);
            return;
        }
        if self.lifts[k].trip.is_none() && !self.lifts[k].level(&self.plan) {
            if self.lifts[k].sensed.is_some()
                && self.lifts[k].motion == State::still(self.plan.level(self.lifts[k].target))
            {
                // The engine is still on its way there.
                return;
            }
            // It levels by itself at the next floor.
            self.lifts[k].motion.push = 0.0;
            let next = if self.lifts[k].motion.speed == 0.0 {
                self.plan.nearest(self.lifts[k].motion.at)
            } else {
                self.lifts[k].next(&self.plan, limits)
            };
            self.start(k, next, false);
        }
        if self.lifts[k].trip.is_some() {
            if !self.go_on(k, dt) {
                return;
            }
            self.lifts[k].heading = 0;
        }
        let floor = self.lifts[k].target;
        let wanted = has(self.lifts[k].inside | self.lifts[k].sent, floor)
            || !self.queues[floor].is_empty() && !self.full(&self.lifts[k]);
        if self.lifts[k].level(&self.plan) && wanted {
            self.lifts[k].heading = 0;
            self.open(k);
        }
    }

    /// A car without a rope, for as long as no engine says where it is.
    fn fall(&mut self, k: usize, dt: f32) {
        let most = self.dials.speed * 1.2 + 0.4;
        let lift = &mut self.lifts[k];
        lift.trip = None;
        let was = lift.motion.speed;
        match lift.sensed {
            Some((at, speed)) => {
                lift.motion = State {
                    at,
                    speed,
                    push: 0.0,
                };
            }
            None => {
                let push = if lift.braked { 0.7 * EARTH } else { -EARTH };
                let speed = was + push * dt;
                let speed = if lift.braked { speed.min(0.0) } else { speed };
                let bottom = STROKE * 0.4 - PIT;
                let at = lift.motion.at + (was + speed) / 2.0 * dt;
                let landed = at <= bottom;
                lift.motion = State {
                    at: at.max(bottom),
                    speed: if landed { 0.0 } else { speed },
                    push: 0.0,
                };
            }
        }
        if was < -2.0 && lift.motion.speed > -0.6 {
            let at = Vec3::new(self.plan.shaft(k), lift.motion.at, -1.0);
            self.bangs.push((at, (-was / 9.0).min(1.0)));
        }
        let felt = (lift.motion.speed - was) / dt.max(1e-3) / EARTH + 1.0;
        lift.jolt = lift.jolt.max(felt.clamp(0.0, 60.0));
        if lift.gear && !lift.braked && lift.motion.speed < -most {
            lift.braked = true;
            self.news
                .push(format!("The safety gear grips at {most:.1} m/s"));
        }
        let lift = &mut self.lifts[k];
        // Not every engine lets a car come to rest entirely.
        if lift.motion.speed.abs() < 0.35 {
            lift.rest += dt;
        } else {
            lift.rest = 0.0;
        }
        if lift.rest > 0.6 {
            lift.motion.speed = 0.0;
            lift.duty = Duty::Caught(75.0);
            let jolt = lift.jolt;
            self.news
                .push(format!("Car {} came to rest. At most {jolt:.1} g", name(k)));
        }
    }

    /// Sends the car that can be there first to `floor`, and says which.
    pub fn summon(&mut self, floor: usize) -> Option<usize> {
        let there = |lift: &Lift| lift.stop() == Some(floor);
        let serving = self
            .lifts
            .iter()
            .enumerate()
            .filter(|(_, lift)| lift.serves());
        let k = serving
            .min_by(|a, b| {
                let wait = |lift: &Lift| {
                    if there(lift) {
                        0.0
                    } else {
                        self.eta(lift, floor, 0)
                    }
                };
                wait(a.1).total_cmp(&wait(b.1))
            })
            .map(|(k, _)| k)?;
        self.lifts[k].sent |= 1 << floor;
        Some(k)
    }

    /// Winches a car to the nearest floor.
    pub fn rescue(&mut self, k: usize) {
        let near = self.plan.nearest(self.lifts[k].motion.at);
        let lift = &mut self.lifts[k];
        lift.duty = Duty::Rescue;
        lift.trip = None;
        lift.motion.speed = 0.0;
        lift.motion.push = 0.0;
        lift.sent = 0;
        lift.braked = false;
        lift.gear = true;
        self.start(k, near, false);
        self.lifts[k].target = near;
        self.lifts[k].heading = 0;
    }

    /// A car that was freed takes people again, and at once, for days are short.
    fn recovered(&mut self, k: usize) {
        self.lifts[k].duty = if self.outage.is_some() {
            Duty::Dark(0.0)
        } else if self.alarm.is_some() {
            Duty::Recall
        } else {
            Duty::Service
        };
        self.lifts[k].heading = 0;
        self.news
            .push(format!("Car {} is back in service", name(k)));
    }

    /// Everybody on foot, a step further.
    fn walk(&mut self, dt: f32) {
        for crowd in &mut self.crowds {
            crowd.clear();
        }
        for (who, one) in self.people.iter().enumerate() {
            if matches!(one.doing, Doing::Walk(_) | Doing::Wait | Doing::Board(_)) {
                self.crowds[one.floor].push((who, one.at));
            }
        }
        // Where each of those who wait stands, by how many came before them.
        let mut ahead = vec![0; self.lifts.len()];
        for floor in 0..self.queues.len() {
            if self.queues[floor].is_empty() {
                continue;
            }
            ahead.fill(0);
            for at in 0..self.queues[floor].len() {
                let who = self.queues[floor][at];
                let shaft = self.stand(who, floor);
                let place = self.plan.shaft(shaft);
                let spot = waiting(ahead[shaft], who);
                ahead[shaft] += 1;
                self.stroll(who, Vec2::new(place + spot.x, spot.y), dt);
            }
        }
        let mut file = vec![0; self.lifts.len()];
        for who in 0..self.people.len() {
            match self.people[who].doing.clone() {
                Doing::Away | Doing::Rest | Doing::Wait => {
                    if self.people[who].doing != Doing::Wait {
                        self.people[who].going = 0.0;
                    }
                }
                Doing::Walk(goal) => self.on_foot(who, goal, dt),
                Doing::Board(k) => {
                    file[k] += 1;
                    self.board(who, k, file[k] - 1, dt);
                }
                Doing::Ride(k) => self.ride(who, k, dt),
                Doing::Alight(k) => self.alight(who, k, dt),
                Doing::Climb { storey, along, up } => self.climb(who, storey, along, up, dt),
            }
        }
    }

    /// The shaft somebody stands at: where the next car for them comes, once that is known.
    fn stand(&mut self, who: usize, floor: usize) -> usize {
        let one = &self.people[who];
        if let Some(told) = one.told {
            return told;
        }
        let to = one.journey.map_or(0, |journey| journey.floor());
        let way = way(floor, to);
        let mine = if way == 0 { 1 } else { -1 };
        let comes = |lift: &Lift| {
            lift.serves()
                && lift.target == floor
                && (lift.heading == mine || lift.heading == 0)
                && lift.trip.as_ref().is_some_and(Trip::braking)
                && has(if way == 0 { lift.up } else { lift.down }, floor)
        };
        if let Some(k) = self.lifts.iter().position(comes) {
            self.people[who].shaft = k;
        }
        self.people[who].shaft
    }

    /// Takes a step toward a place on the same floor, around whoever is in the way. True once
    /// there.
    fn stroll(&mut self, who: usize, to: Vec2, dt: f32) -> bool {
        let one = &self.people[who];
        let by = to - one.at;
        let left = by.length();
        let hurry = if self.alarm.is_some() { 1.35 } else { 1.0 };
        let pace = one.brisk * hurry;
        let step = (pace * dt).min(left);
        let mut next = one.at + by.normalize_or_zero() * step;
        let waits = one.doing == Doing::Wait;
        let boards = matches!(one.doing, Doing::Board(_));
        let mut aside = Vec2::ZERO;
        for &(other, at) in &self.crowds[one.floor] {
            // Those who wait make way for whoever gets in.
            if boards && self.people[other].doing != one.doing {
                continue;
            }
            let off = one.at - at;
            let far = off.length_squared();
            if other != who && far < 0.2 {
                let far = far.sqrt();
                let way = if far > 0.01 {
                    off / far
                } else {
                    Vec2::from_angle(who as f32)
                };
                // Those who walk pass on the right.
                let round = if waits { Vec2::ZERO } else { way.perp() * 0.4 };
                aside += (way + round) * (0.45 - far);
            }
        }
        if !waits {
            // Only ever to the side, or nobody would get through a crowd.
            let ahead = by.normalize_or_zero();
            aside -= ahead * aside.dot(ahead).min(0.0);
        }
        next += aside.clamp_length_max(0.6) * (2.2 * dt).min(0.5);
        let next = self.plan.inside(one.floor, next);
        let one = &mut self.people[who];
        let moved = next - one.at;
        one.at = next;
        let speed = moved.length() / dt.max(1e-4);
        one.steps += moved.length();
        one.going += (speed.min(2.0) - one.going) * (dt * 8.0).min(1.0);
        if left > 0.12 && speed > 0.25 {
            turn(&mut one.face, moved.x.atan2(moved.y), dt * 9.0);
        } else if waits {
            // At the doors.
            turn(&mut one.face, std::f32::consts::PI, dt * 6.0);
        }
        left <= step + 0.02 || left < 0.25 && !waits
    }

    fn on_foot(&mut self, who: usize, goal: Goal, dt: f32) {
        if let Some(&next) = self.people[who].way.last() {
            if self.stroll(who, next, dt) {
                self.people[who].way.pop();
            }
            return;
        }
        let clock = self.clock;
        match goal {
            Goal::Settle => {
                if let Some(spot) = self.people[who].spot {
                    self.seat(who, spot);
                }
            }
            Goal::Leave => {
                let one = &mut self.people[who];
                one.doing = Doing::Away;
                one.journey = None;
                one.cargo = Cargo::Nothing;
                one.since = clock;
            }
            Goal::Queue => {
                let one = &mut self.people[who];
                one.doing = Doing::Wait;
                one.told = None;
                one.shuns = None;
                if let Some(journey) = &mut one.journey {
                    journey.called = Some(clock);
                    journey.boarded = None;
                }
                one.since = clock;
                let floor = one.floor;
                self.queues[floor].push(who);
            }
            Goal::Stairs => {
                let one = &mut self.people[who];
                let to = one.journey.map_or(0, |journey| journey.floor());
                let up = to > one.floor;
                one.doing = Doing::Climb {
                    storey: if up { one.floor } else { one.floor - 1 },
                    along: 0.0,
                    up,
                };
            }
        }
    }

    /// Walks up to the door of a car and in. `file` is how many go first.
    fn board(&mut self, who: usize, k: usize, file: usize, dt: f32) {
        let x = self.plan.shaft(k);
        let one = &self.people[who];
        let mine = self.lifts[k].gate == Some(who);
        if !mine {
            let to = Vec2::new(x, 0.5 + 0.42 * file.min(6) as f32);
            self.stroll(who, to, dt);
            let one = &self.people[who];
            let near = one.at.distance(Vec2::new(x, 0.5)) < 0.55;
            if near && self.lifts[k].gate.is_none() && self.lifts[k].gap > 0.8 {
                self.lifts[k].gate = Some(who);
            } else if self.clock - one.since > 14.0 && self.lifts[k].gate.is_none() {
                // Too far off. The car does not wait for ever.
                let floor = one.floor;
                self.people[who].shuns = Some(k);
                self.people[who].doing = Doing::Wait;
                self.queues[floor].insert(0, who);
            }
            return;
        }
        let inside = -plan::SILL - 0.25;
        let to = Vec2::new(x, inside);
        let step = one.brisk.min(1.2) * dt;
        let by = to - one.at;
        // Straight through the doorway, from right in front of it.
        let aim = if one.at.y > 0.25 && (one.at.x - x).abs() > 0.2 {
            Vec2::new(x, 0.25) - one.at
        } else {
            by
        };
        let moved = aim.clamp_length_max(step);
        let one = &mut self.people[who];
        one.at += moved;
        one.steps += moved.length();
        one.going = 1.0;
        turn(&mut one.face, moved.x.atan2(moved.y), dt * 9.0);
        if one.at.y > inside + 0.03 {
            return;
        }
        // In.
        let middle = plan::middle(self.dials.places);
        one.at = Vec2::new(one.at.x - x, one.at.y - middle);
        one.doing = Doing::Ride(k);
        let waited = one
            .journey
            .and_then(|journey| journey.called)
            .map_or(0.0, |called| self.clock - called);
        if let Some(journey) = &mut one.journey {
            journey.boarded = Some(self.clock);
        }
        one.told = None;
        let weight = one.weight();
        let room = one.room();
        self.people[who].place = self.free(k, room);
        let rated = self.dials.rated();
        let lift = &mut self.lifts[k];
        lift.gate = None;
        lift.riders.push(who);
        lift.load += weight;
        if lift.load > rated && lift.riders.len() > 1 {
            // The last one in has to get out again.
            lift.over = Some(who);
            self.people[who].doing = Doing::Alight(k);
            return;
        }
        self.tally.board(self.clock, waited as f32);
    }

    /// A free place in a car with `room` in a row, or else any.
    fn free(&self, k: usize, room: usize) -> usize {
        let mut used = 0_u64;
        for &who in &self.lifts[k].riders {
            let one = &self.people[who];
            used |= ((1 << one.room()) - 1) << one.place;
        }
        let places = self.dials.places;
        let fits = |at: usize, room: usize| used >> at & ((1 << room) - 1) == 0;
        (0..=places.saturating_sub(room))
            .find(|&at| fits(at, room))
            .or_else(|| (0..places).find(|&at| fits(at, 1)))
            .unwrap_or(0)
    }

    fn ride(&mut self, who: usize, k: usize, dt: f32) {
        let places = self.dials.places;
        let one = &mut self.people[who];
        one.floor = self.lifts[k].target;
        let mut to = plan::place(one.place, places);
        if one.cargo.room() > 0 {
            // In the middle of what they take up.
            to = (to + plan::place((one.place + one.cargo.room()).min(places - 1), places)) / 2.0;
        }
        let by = to - one.at;
        let moved = by.clamp_length_max(0.9 * dt);
        one.at += moved;
        one.steps += moved.length();
        let walks = by.length() > 0.05;
        one.going = if walks { 0.8 } else { 0.0 };
        let face = if walks { moved.x.atan2(moved.y) } else { 0.0 };
        turn(&mut one.face, face, dt * 6.0);
    }

    /// Walks to the doorway of a car that stands open, and out.
    fn alight(&mut self, who: usize, k: usize, dt: f32) {
        let deep = plan::depth(self.dials.places);
        let middle = plan::middle(self.dials.places);
        let x = self.plan.shaft(k);
        let lift = &mut self.lifts[k];
        if lift.gap < 0.8 && lift.gate != Some(who) {
            return;
        }
        let floor = lift.target;
        let sill = Vec2::new(0.0, deep / 2.0 - 0.25);
        let one = &mut self.people[who];
        let mine = lift.gate == Some(who);
        if !mine {
            let by = sill - one.at;
            // The nearest one goes first.
            let step = by.clamp_length_max(1.1 * dt);
            if by.length() > 0.3 {
                one.at += step;
                one.steps += step.length();
                one.going = 0.8;
                turn(&mut one.face, step.x.atan2(step.y), dt * 8.0);
            }
            if by.length() < 0.45 && lift.gate.is_none() {
                lift.gate = Some(who);
            }
            return;
        }
        let aim = if one.at.x.abs() > 0.2 && one.at.y < sill.y {
            sill
        } else {
            Vec2::new(0.0, 0.42 - middle)
        };
        let step = (aim - one.at).clamp_length_max(one.brisk.min(1.2) * dt);
        one.at += step;
        one.steps += step.length();
        one.going = 1.0;
        turn(&mut one.face, step.x.atan2(step.y), dt * 9.0);
        if one.at.y + middle < 0.36 {
            return;
        }
        // Out.
        one.at = Vec2::new(one.at.x + x, one.at.y + middle);
        one.floor = floor;
        one.up = 0.0;
        lift.gate = None;
        lift.riders.retain(|&other| other != who);
        lift.load = (lift.load - one.weight()).max(0.0);
        if lift.riders.is_empty() {
            lift.load = 0.0;
        }
        if lift.over == Some(who) {
            lift.over = None;
            one.shuns = Some(k);
            one.doing = Doing::Wait;
            self.queues[floor].insert(0, who);
            return;
        }
        let there = one.journey.is_some_and(|journey| journey.floor() == floor);
        if there && let Some(called) = one.journey.and_then(|journey| journey.called) {
            self.tally.arrive(self.clock - called);
        }
        self.head(who);
    }

    fn climb(&mut self, who: usize, storey: usize, along: f32, up: bool, dt: f32) {
        let way = self.plan.climb(storey);
        let lengths: Vec<f32> = way
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .collect();
        let whole: f32 = lengths.iter().sum();
        let hurry = if self.alarm.is_some() { 1.3 } else { 1.0 };
        let one = &mut self.people[who];
        let pace = one.brisk * hurry * if up { 0.5 } else { 0.62 };
        let along = along + pace * dt;
        let mut left = if up { along } else { whole - along }.clamp(0.0, whole);
        let mut at = way[4];
        let mut on = 3;
        for (k, length) in lengths.iter().enumerate() {
            if left <= *length {
                at = way[k].lerp(way[k + 1], left / length);
                on = k;
                break;
            }
            left -= length;
        }
        // Up along one side of the stairs and down along the other.
        let side = if up { 0.24 } else { -0.24 };
        let to = Vec2::new(at.x, at.z + side);
        let step = (to - one.at).clamp_length_max((pace + 1.6) * dt);
        one.at += step;
        let run = (way[on + 1] - way[on]) * if up { 1.0 } else { -1.0 };
        turn(&mut one.face, run.x.atan2(run.z), dt * 7.0);
        one.steps += pace * dt * 1.25;
        one.going = pace * 1.2;
        one.floor = storey;
        one.up = at.y;
        one.doing = Doing::Climb { storey, along, up };
        if along < whole {
            return;
        }
        // On the next floor.
        let floor = if up { storey + 1 } else { storey };
        (one.floor, one.up) = (floor, 0.0);
        let to = one.journey.map_or(0, |journey| journey.floor());
        if to != floor {
            let up = to > floor;
            one.doing = Doing::Climb {
                storey: if up { floor } else { floor - 1 },
                along: 0.0,
                up,
            };
            return;
        }
        self.head(who);
    }
}

/// Turns a face the short way, by `share` of what is left.
fn turn(face: &mut f32, to: f32, share: f32) {
    use std::f32::consts::{PI, TAU};
    let off = (to - *face + PI).rem_euclid(TAU) - PI;
    *face += off * share.min(1.0);
}

/// Where the `k`th of those who wait stands, from the middle of the doors. The way out stays
/// clear.
fn waiting(k: usize, who: usize) -> Vec2 {
    let loose = Vec2::from_angle(who as f32 * 2.4) * 0.07;
    let spot = match k {
        0 => Vec2::new(-0.85, 0.6),
        1 => Vec2::new(0.85, 0.6),
        _ => {
            let row = ((k - 2) / 4 % 6) as f32;
            let x = [-0.98, 0.98, -0.52, 0.52][(k - 2) % 4];
            Vec2::new(x, 1.1 + row * 0.5)
        }
    };
    spot + loose
}

/// What a car is called.
pub fn name(k: usize) -> char {
    (b'A' + k as u8) as char
}
