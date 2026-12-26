//! What happens to a building now and then, and rushes that never end.

use super::{
    crowd::{Cargo, Doing, Errand, Goal, Person, Role},
    house::{House, name},
    lift::{Door, Duty},
    plan::{Room, Spot, Usage},
};

/// Where people want to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Traffic {
    /// What they do on an ordinary day.
    Day,
    Morning,
    Lunch,
    Evening,
    Between,
    Quiet,
}

impl Traffic {
    pub const ALL: [(&'static str, Self); 6] = [
        ("Day", Self::Day),
        ("Morning", Self::Morning),
        ("Lunch", Self::Lunch),
        ("Evening", Self::Evening),
        ("Between", Self::Between),
        ("Quiet", Self::Quiet),
    ];

    pub fn about(self) -> &'static str {
        match self {
            Self::Day => "People follow their plans for the day.",
            Self::Morning => "A morning rush without end: up from the lobby.",
            Self::Lunch => "Down to the street and back up, all at once.",
            Self::Evening => "An evening rush without end: down to the street.",
            Self::Between => "From floor to floor, as in a busy office.",
            Self::Quiet => "A few people now and then.",
        }
    }
}

/// The part of all who fit in the building that sets out in five minutes of a rush.
const RUSH: f32 = 0.12;
/// How long after an alarm the building is safe again, and how long the power stays away, in
/// seconds.
const SAFE: f32 = 480.0;
const BLACKOUT: f32 = 900.0;
/// How long the generator takes to start.
const START: f32 = 12.0;

/// Something the player can set off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Fire,
    Outage,
    Stuck,
    Cut,
    Drop,
    Conference,
    Move,
}

impl Event {
    pub const ALL: [(&'static str, Self); 7] = [
        ("Fire alarm", Self::Fire),
        ("Power cut", Self::Outage),
        ("Car stuck", Self::Stuck),
        ("Cut the rope", Self::Cut),
        ("Drop test", Self::Drop),
        ("Conference ends", Self::Conference),
        ("Move-in", Self::Move),
    ];
}

impl House {
    /// How many people the rooms are made for.
    pub fn capacity(&self) -> usize {
        let above = self.plan.rooms.iter().skip(1).flatten();
        above.map(|room| room.seats().len()).sum()
    }

    pub fn happen(&mut self, dt: f32) {
        if let Some(time) = &mut self.alarm {
            *time += dt;
            if *time > SAFE {
                self.all_clear();
            }
        }
        if self.outage.is_some() {
            self.on_generator(dt);
        }
        if self.dials.traffic != Traffic::Day && self.alarm.is_none() {
            self.rush(dt);
        }
    }

    /// Sets off `event`. Car `k` is the one it happens to, if it happens to one. Says no if it
    /// cannot happen now.
    pub fn strike(&mut self, event: Event, k: usize) -> bool {
        match event {
            Event::Fire if self.alarm.is_some() => self.all_clear(),
            Event::Fire => self.fire(),
            Event::Outage if self.outage.is_some() => self.power(),
            Event::Outage => self.go_dark(),
            Event::Stuck => return self.jam(k),
            Event::Cut => return self.cut(k, true),
            Event::Drop => return self.cut(k, false),
            Event::Conference => self.conference(),
            Event::Move => self.move_in(),
        }
        true
    }

    /// Everybody out by the stairs, and all cars to the lobby.
    fn fire(&mut self) {
        self.alarm = Some(0.0);
        self.news
            .push("Fire alarm. Cars go to the lobby, people take the stairs.".into());
        for lift in &mut self.lifts {
            if matches!(lift.duty, Duty::Service | Duty::Manual | Duty::Out) {
                lift.duty = Duty::Recall;
                lift.handle = 0.0;
                lift.motion.push = lift.motion.push.max(0.0) * f32::from(lift.trip.is_some());
            }
            lift.sent = 1;
            lift.hold = false;
            if lift.door == Door::Open && lift.target != 0 {
                lift.linger = 0.0;
            }
        }
        for who in 0..self.people.len() {
            self.evacuate(who);
        }
        for queue in &mut self.queues {
            queue.clear();
        }
    }

    fn evacuate(&mut self, who: usize) {
        let gate = |lifts: &[super::lift::Lift], k: usize| lifts[k].gate == Some(who);
        if matches!(
            self.people[who].doing,
            Doing::Away | Doing::Walk(Goal::Leave)
        ) {
            return;
        }
        let spot = self.people[who].spot;
        self.people[who].back = spot;
        let called = self.people[who].journey.and_then(|journey| journey.called);
        let doing = self.people[who].doing.clone();
        // Furniture and trolleys are left where they are.
        let cargo = match self.people[who].cargo {
            Cargo::Bag => Cargo::Bag,
            _ => Cargo::Nothing,
        };
        match doing {
            Doing::Ride(_) | Doing::Alight(_) => self.redirect(who, None),
            Doing::Board(k) if gate(&self.lifts, k) => self.redirect(who, None),
            Doing::Climb { storey, along, up } => {
                self.redirect(who, None);
                if up {
                    let way = self.plan.climb(storey);
                    let whole: f32 = way.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
                    self.people[who].doing = Doing::Climb {
                        storey,
                        along: (whole - along).max(0.0),
                        up: false,
                    };
                }
            }
            _ => {
                self.redirect(who, None);
                if let Some(journey) = &mut self.people[who].journey {
                    journey.called = called;
                }
                self.people[who].cargo = cargo;
                self.head(who);
            }
        }
    }

    /// Gives somebody another goal without moving them.
    fn redirect(&mut self, who: usize, to: Option<Spot>) {
        let (doing, cargo) = (self.people[who].doing.clone(), self.people[who].cargo);
        let (way, called) = (
            self.people[who].way.clone(),
            self.people[who].journey.and_then(|journey| journey.called),
        );
        self.send(who, to, cargo);
        let one = &mut self.people[who];
        one.doing = doing;
        one.way = way;
        if let Some(journey) = &mut one.journey {
            journey.called = called;
        }
    }

    fn all_clear(&mut self) {
        self.alarm = None;
        self.news.push("All clear. People come back in.".into());
        for lift in &mut self.lifts {
            if lift.duty == Duty::Recall {
                lift.duty = if self.outage.is_some() {
                    Duty::Dark(0.0)
                } else {
                    Duty::Service
                };
                lift.sent = 0;
                lift.linger = 0.0;
            }
        }
        for who in 0..self.people.len() {
            let Some(back) = self.people[who].back.take() else {
                continue;
            };
            // Back to work, unless there is something else to do by now.
            let late = |errand: &Errand| errand.at <= self.clock;
            if self.people[who].errands.last().is_some_and(late) {
                continue;
            }
            let at = self.clock + f64::from(self.luck.within(5.0, 420.0));
            self.people[who].errands.push(Errand {
                at,
                to: Some(back),
                cargo: Cargo::Nothing,
            });
            // What comes next must not come before that.
            self.people[who]
                .errands
                .sort_by(|a, b| b.at.total_cmp(&a.at));
        }
    }

    fn go_dark(&mut self) {
        self.outage = Some(0.0);
        self.weak = 0.5;
        self.news
            .push("Power cut. The generator starts in 12 seconds.".into());
        for lift in &mut self.lifts {
            if matches!(
                lift.duty,
                Duty::Service | Duty::Manual | Duty::Recall | Duty::Out
            ) {
                lift.duty = Duty::Dark(0.0);
                lift.handle = 0.0;
                if lift.door != Door::Shut {
                    lift.door = Door::Opening;
                }
            }
        }
    }

    /// One car after the other is brought to the lobby, and then the first one runs alone.
    fn on_generator(&mut self, dt: f32) {
        let Some(time) = &mut self.outage else { return };
        *time += dt;
        if *time > BLACKOUT {
            self.power();
            return;
        }
        if *time < START || self.alarm.is_some() {
            return;
        }
        let home = |lift: &super::lift::Lift| {
            lift.target == 0 && lift.riders.is_empty() && lift.door != Door::Shut
        };
        if let Some(k) = self.lifts.iter().position(|lift| lift.duty == Duty::Recall) {
            if home(&self.lifts[k]) && self.lifts[k].gate.is_none() && self.lifts[k].open > 6.0 {
                self.lifts[k].duty = Duty::Dark(1000.0);
            }
            return;
        }
        // Those that already were there wait at the lobby with 1000 seconds and more.
        let next = self
            .lifts
            .iter()
            .position(|lift| matches!(lift.duty, Duty::Dark(time) if time < 1000.0));
        if let Some(k) = next {
            self.lifts[k].duty = Duty::Recall;
            self.lifts[k].sent = 1;
            self.lifts[k].linger = 0.0;
        } else if !self.lifts.iter().any(|lift| lift.duty == Duty::Service)
            && let Some(lift) = self
                .lifts
                .iter_mut()
                .find(|lift| matches!(lift.duty, Duty::Dark(_)))
        {
            lift.duty = Duty::Service;
            lift.linger = 0.0;
        }
    }

    fn power(&mut self) {
        self.outage = None;
        self.weak = 1.0;
        self.news.push("The power is back.".into());
        for lift in &mut self.lifts {
            if matches!(lift.duty, Duty::Dark(_) | Duty::Recall) && self.alarm.is_none() {
                lift.duty = Duty::Service;
                lift.sent = 0;
                lift.linger = 0.0;
            }
        }
    }

    /// Stops a car between two floors.
    fn jam(&mut self, k: usize) -> bool {
        let lift = &mut self.lifts[k];
        if lift.door != Door::Shut || lift.motion.speed.abs() < 0.3 || !lift.serves() {
            return false;
        }
        lift.duty = Duty::Stuck(240.0);
        self.news.push(format!(
            "Car {} is stuck. Help comes in 4 minutes.",
            name(k)
        ));
        true
    }

    /// Cuts the rope of a car. Without its safety gear only if nobody is inside.
    fn cut(&mut self, k: usize, gear: bool) -> bool {
        let lift = &mut self.lifts[k];
        let ready = matches!(
            lift.duty,
            Duty::Service | Duty::Out | Duty::Stuck(_) | Duty::Manual
        );
        if lift.door != Door::Shut || !ready || !gear && !lift.riders.is_empty() {
            return false;
        }
        lift.duty = Duty::Falling;
        lift.trip = None;
        lift.gear = gear;
        lift.braked = false;
        lift.handle = 0.0;
        (lift.jolt, lift.rest) = (0.0, 0.0);
        true
    }

    /// Fills a floor with people who all leave within two minutes.
    fn conference(&mut self) {
        let floors = self.plan.floors();
        let floor = (1..floors)
            .find(|&floor| self.plan.rooms[floor].contains(&Room::Conference))
            .unwrap_or(floors / 2);
        let mut count = 0;
        for side in 0..2 {
            for seat in 0..self.plan.rooms[floor][side].seats().len() {
                for _ in 0..2 {
                    let spot = Spot { floor, side, seat };
                    let mut one = Person::new(Role::Visitor, &mut self.luck);
                    one.errands.push(Errand {
                        at: self.clock + f64::from(self.luck.within(2.0, 110.0)),
                        to: None,
                        cargo: Cargo::Bag,
                    });
                    self.people.push(one);
                    let who = self.people.len() - 1;
                    match self.reserve(who, spot) {
                        Some(spot) if spot.floor == floor => self.seat(who, spot),
                        other => {
                            // They stand between the chairs.
                            if let Some(spot) = other {
                                self.free_seat(spot);
                            }
                            self.seat(who, spot);
                            self.people[who].spot = None;
                            let aside = self.luck.within(-0.4, 0.4);
                            self.people[who].at.x += aside;
                            self.people[who].at.y = super::plan::AISLE + aside;
                        }
                    }
                    count += 1;
                }
            }
        }
        self.news.push(format!(
            "{count} people leave a conference on floor {floor}"
        ));
    }

    /// Four movers bring furniture from the street to a flat, twice each.
    fn move_in(&mut self) {
        let homes: Vec<usize> = (1..self.plan.floors())
            .filter(|&floor| self.plan.rooms[floor][0] == Room::Flat)
            .collect();
        let floor = match homes.len() {
            0 => self.plan.top(),
            count => homes[self.luck.pick(count)],
        };
        for k in 0..4 {
            let mut one = Person::new(Role::Mover, &mut self.luck);
            one.patience = 1e6;
            let mut at = self.clock + 2.0 + 15.0 * f64::from(k);
            for trip in 0..2 {
                let spot = Spot {
                    floor,
                    side: usize::from(k > 1),
                    seat: k as usize,
                };
                for (to, cargo) in [
                    (Some(spot), Cargo::Furniture((k * 2 + trip) as u8)),
                    (None, Cargo::Nothing),
                ] {
                    one.errands.push(Errand { at, to, cargo });
                    at += 240.0;
                }
            }
            one.errands.reverse();
            self.people.push(one);
        }
        self.news
            .push(format!("A family moves in on floor {floor}"));
    }

    /// Starts trips for a rush, by whoever has been still the longest.
    fn rush(&mut self, dt: f32) {
        let share = match self.dials.traffic {
            Traffic::Quiet => 0.1,
            _ => 1.0,
        };
        let rate = RUSH * share * self.dials.crowd * self.capacity() as f32 / 300.0;
        self.next -= dt;
        while self.next < 0.0 {
            // People come one by one, at any time.
            self.next -= (1.0 - self.luck.unit()).max(1e-6).ln() / rate.max(1e-4);
            let odds = self.luck.unit();
            let (inward, outward) = match self.dials.traffic {
                Traffic::Morning => (0.92, 0.0),
                Traffic::Evening => (0.0, 0.92),
                Traffic::Lunch => (0.42, 0.42),
                Traffic::Between => (0.0, 0.0),
                _ => (0.35, 0.35),
            };
            let from = if odds < inward {
                None
            } else {
                Some(self.anywhere(0))
            };
            let to = if odds >= inward && odds < inward + outward {
                None
            } else {
                Some(self.anywhere(from.map_or(0, |spot| spot.floor)))
            };
            self.trip(from, to);
        }
    }

    /// A seat above the lobby, on another floor than `not`.
    fn anywhere(&mut self, not: usize) -> Spot {
        loop {
            let floor = 1 + self.luck.pick(self.plan.top());
            if floor != not || self.plan.top() == 1 {
                let side = self.luck.pick(2);
                let seat = self.luck.pick(self.plan.rooms[floor][side].seats().len());
                return Spot { floor, side, seat };
            }
        }
    }

    /// Somebody goes from one place to another. In a rush without end there is not always
    /// somebody in the right place, so whoever sat there longest starts over where one is
    /// needed.
    fn trip(&mut self, from: Option<Spot>, to: Option<Spot>) {
        let still = |one: &Person, clock: f64| {
            matches!(one.doing, Doing::Rest | Doing::Away)
                && matches!(
                    one.role,
                    Role::Worker | Role::Resident | Role::Guest | Role::Visitor
                )
                && clock - one.since > 45.0
        };
        let fits = |one: &Person| match from {
            None => !one.here(),
            Some(from) => one.here() && one.floor == from.floor,
        };
        let clock = self.clock;
        let all = self.people.iter().enumerate();
        let all: Vec<(usize, f64, bool)> = all
            .filter(|(_, one)| still(one, clock))
            .map(|(who, one)| (who, one.since, fits(one)))
            .collect();
        let best = all.iter().min_by(|a, b| {
            (!a.2, a.1)
                .partial_cmp(&(!b.2, b.1))
                .expect("no time is NaN")
        });
        let who = match best {
            Some(&(who, _, fits)) => {
                if !fits {
                    self.whisk(who, from);
                }
                who
            }
            None => {
                self.people.push(Person::new(Role::Visitor, &mut self.luck));
                let who = self.people.len() - 1;
                self.whisk(who, from);
                who
            }
        };
        let guest = self.dials.usage == Usage::Hotel && (from.is_none() || to.is_none());
        let bag = if guest && self.luck.chance(0.6) {
            Cargo::Suitcase
        } else if self.luck.chance(0.5) {
            Cargo::Bag
        } else {
            Cargo::Nothing
        };
        self.people[who].errands.clear();
        if let Some(to) = to {
            self.clear(who, to);
        }
        self.send(who, to, bag);
    }

    /// Makes a place free for somebody. Who sat there still is taken out of the building, for in
    /// an endless rush every place fills up.
    fn clear(&mut self, who: usize, spot: Spot) {
        self.disown(spot);
        let sits = |one: &Person| one.spot == Some(spot) && one.doing == Doing::Rest;
        if let Some(other) = self.people.iter().position(sits)
            && other != who
        {
            self.whisk(other, None);
        }
    }

    /// Takes somebody who sits still out of one place and puts them in another.
    fn whisk(&mut self, who: usize, to: Option<Spot>) {
        if let Some(spot) = self.people[who].spot.take() {
            self.free_seat(spot);
        }
        self.people[who].own = None;
        self.people[who].doing = Doing::Away;
        if let Some(spot) = to.and_then(|spot| self.reserve(who, spot)) {
            self.seat(who, spot);
        }
    }
}
