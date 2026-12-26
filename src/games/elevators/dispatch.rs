//! Which car goes to whom. All rules but one are used in real buildings; the first is what a car
//! does that knows nothing of the others.

use super::{
    house::House,
    lift::{Floors, Lift, above, below, has},
    plan::STOREY,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Every car answers every call on its way.
    Collective,
    /// A call goes to the car that is nearest when the button is pressed, for good.
    Nearest,
    /// All calls are given out afresh every second, to whoever can be there first.
    Quickest,
    /// Each car looks after floors of its own.
    Zones,
    /// Like the quickest, but empty cars return to the lobby and wait there to fill.
    UpPeak,
    /// People say where they want to go before they get in, and those with the same goal ride
    /// together.
    Destination,
}

impl Rule {
    pub const ALL: [(&'static str, Self); 6] = [
        ("Collective", Self::Collective),
        ("Nearest", Self::Nearest),
        ("Quickest", Self::Quickest),
        ("Zones", Self::Zones),
        ("Up-peak", Self::UpPeak),
        ("Destination", Self::Destination),
    ];

    pub fn about(self) -> &'static str {
        match self {
            Self::Collective => "Every car stops for every call on its way. Cars tend to bunch.",
            Self::Nearest => "A call goes to the car nearest at that moment, and stays with it.",
            Self::Quickest => "Every second, each call goes to whichever car can be there first.",
            Self::Zones => "Each car serves floors of its own. People queue at the car for theirs.",
            Self::UpPeak => "Empty cars hurry back to the lobby and wait there to fill.",
            Self::Destination => "People name their floor in the hall and are grouped by it.",
        }
    }

    /// Whether people are told in the hall which car to take.
    pub fn personal(self) -> bool {
        matches!(self, Self::Zones | Self::Destination)
    }
}

/// Where cars wait that have nothing to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parking {
    Stay,
    Lobby,
    Spread,
}

impl Parking {
    pub const ALL: [(&'static str, Self); 3] = [
        ("Where it is", Self::Stay),
        ("Lobby", Self::Lobby),
        ("Spread out", Self::Spread),
    ];
}

/// A button that is lit in a hall.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub since: f64,
    /// The car that is to answer it.
    pub lift: Option<usize>,
}

/// The way from one floor to another: 0 up and 1 down, the order of the buttons.
pub fn way(from: usize, to: usize) -> usize {
    usize::from(to < from)
}

/// A call that waited this long goes before all else, in seconds.
const OLD: f64 = 75.0;

fn count(floors: Floors) -> f32 {
    floors.count_ones() as f32
}

impl House {
    /// What one more stop costs a car, in seconds.
    fn delay(&self) -> f32 {
        let dials = &self.dials;
        dials.doors * 2.2 + dials.dwell * 0.6 + dials.speed / dials.push + 1.0
    }

    /// About how many seconds until a car can open at `floor` for people who go `way`.
    pub fn eta(&self, lift: &Lift, floor: usize, way: usize) -> f32 {
        let at = lift.motion.at;
        let hop = 1.0 / self.dials.speed;
        let to = self.plan.level(floor);
        let delay = self.delay();
        let mut time = if lift.gap > 0.0 { delay * 0.5 } else { 0.0 };
        let up = way == 0;
        let ahead = match lift.heading {
            1 => to >= at - 0.05,
            -1 => to <= at + 0.05,
            _ => true,
        };
        let stops = lift.stops();
        let from = self.plan.nearest(at);
        let between = |a: usize, b: usize| {
            let (low, high) = (a.min(b), a.max(b));
            count(above(stops, low) & below(stops, high))
        };
        if lift.heading == 0 || ahead && (lift.heading == 1) == up {
            return time + (to - at).abs() * hop + between(from, floor) * delay;
        }
        // It goes on to the last stop on its way before it turns, and perhaps on to the other end.
        let level = |floor: usize| self.plan.level(floor);
        let last = if lift.heading == 1 {
            (31 - (above(stops, from) | 1 << from).leading_zeros()) as usize
        } else {
            (below(stops, from) | 1 << from).trailing_zeros() as usize
        };
        time += (level(last) - at).abs() * hop + (between(from, last) + 1.0) * delay;
        if (lift.heading == 1) != up {
            return time + (to - level(last)).abs() * hop + between(last, floor) * delay * 0.6;
        }
        let end = if lift.heading == 1 {
            (stops | 1 << floor).trailing_zeros() as usize
        } else {
            (31 - (stops | 1 << floor).leading_zeros()) as usize
        };
        time + (level(end) - level(last)).abs() * hop
            + (to - level(end)).abs() * hop
            + (between(last, end) + between(end, floor)) * delay * 0.6
    }

    /// Gives every call to a car, or every car its calls.
    pub fn dispatch(&mut self, dt: f32) {
        for lift in &mut self.lifts {
            (lift.up, lift.down) = (0, 0);
        }
        if self.dials.rule.personal() {
            self.tell();
            return;
        }
        self.review -= dt;
        let review = self.review <= 0.0;
        if review {
            self.review = 1.0;
        }
        let mut order: Vec<(f64, usize, usize)> = Vec::new();
        for (floor, pair) in self.calls.iter().enumerate() {
            for (way, call) in pair.iter().enumerate() {
                if let Some(call) = call {
                    order.push((call.since, floor, way));
                }
            }
        }
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (since, floor, way) in order {
            let old = self.clock - since > OLD;
            let now = self.calls[floor][way].and_then(|call| call.lift);
            let kept = now.filter(|&k| self.lifts[k].serves());
            let lift = match self.dials.rule {
                Rule::Collective => self.nominate(floor, way),
                Rule::Nearest if !old || !review => kept.or_else(|| self.nearest(floor, way)),
                _ if !review && kept.is_some() => kept,
                _ => self.quickest(floor, way, kept),
            };
            if let Some(call) = &mut self.calls[floor][way] {
                call.lift = lift;
            }
            let everybody = self.dials.rule == Rule::Collective;
            for (k, one) in self.lifts.iter_mut().enumerate() {
                // Those on their way take it along, whoever was sent.
                let passes = everybody && one.heading != 0;
                if one.serves() && (Some(k) == lift || passes) {
                    let calls = if way == 0 { &mut one.up } else { &mut one.down };
                    *calls |= 1 << floor;
                }
            }
        }
    }

    /// The idle car that sets out for a call, unless one is on its way there already.
    fn nominate(&self, floor: usize, way: usize) -> Option<usize> {
        let to = self.plan.level(floor);
        let comes = |lift: &Lift| match lift.heading {
            1 => way == 0 && lift.motion.at <= to,
            -1 => way == 1 && lift.motion.at >= to,
            _ => false,
        };
        let serving = || {
            self.lifts
                .iter()
                .enumerate()
                .filter(|(_, lift)| lift.serves())
        };
        if let Some((k, _)) = serving().find(|(_, lift)| comes(lift) && !self.full(lift)) {
            return Some(k);
        }
        serving()
            .filter(|(_, lift)| lift.heading == 0)
            .min_by(|a, b| {
                let far = |lift: &Lift| (lift.motion.at - to).abs();
                far(a.1).total_cmp(&far(b.1))
            })
            .map(|(k, _)| k)
    }

    /// By floors alone: cars that come this way first, then those that stand, then the rest.
    fn nearest(&self, floor: usize, way: usize) -> Option<usize> {
        let floors = self.plan.floors() as f32;
        let to = self.plan.level(floor);
        let score = |lift: &Lift| {
            let far = (lift.motion.at - to).abs() / STOREY;
            let toward = match lift.heading {
                1 => lift.motion.at <= to,
                -1 => lift.motion.at >= to,
                _ => return floors + 1.0 - far,
            };
            match (toward, (lift.heading == 1) == (way == 0)) {
                (true, true) => floors + 2.0 - far,
                (true, false) => floors + 1.0 - far,
                _ => 1.0 - far * 0.01,
            }
        };
        let serving = self
            .lifts
            .iter()
            .enumerate()
            .filter(|(_, lift)| lift.serves());
        serving
            .max_by(|a, b| score(a.1).total_cmp(&score(b.1)))
            .map(|(k, _)| k)
    }

    fn quickest(&self, floor: usize, way: usize, now: Option<usize>) -> Option<usize> {
        let cost = |k: usize, lift: &Lift| {
            let full = if self.full(lift) { 45.0 } else { 0.0 };
            // Changing its mind for a second or two would only confuse people.
            let kept = if now == Some(k) { -4.0 } else { 0.0 };
            self.eta(lift, floor, way) + full + kept
        };
        let serving = self
            .lifts
            .iter()
            .enumerate()
            .filter(|(_, lift)| lift.serves());
        serving
            .min_by(|a, b| cost(a.0, a.1).total_cmp(&cost(b.0, b.1)))
            .map(|(k, _)| k)
    }

    /// The car whose floors include `floor`.
    fn zone(&self, floor: usize) -> Option<usize> {
        let serving: Vec<usize> = (0..self.lifts.len())
            .filter(|&k| self.lifts[k].serves())
            .collect();
        let share = (floor.max(1) - 1) * serving.len() / self.plan.top().max(1);
        serving
            .get(share.min(serving.len().saturating_sub(1)))
            .copied()
    }

    /// Tells those in the halls which car to take, and the cars who waits for them.
    fn tell(&mut self) {
        for floor in 0..self.plan.floors() {
            for at in 0..self.queues[floor].len() {
                let who = self.queues[floor][at];
                let Some(journey) = self.people[who].journey else {
                    continue;
                };
                let to = journey.floor();
                let way = way(floor, to);
                let kept = self.people[who].told.filter(|&k| self.lifts[k].serves());
                let told = kept.or_else(|| match self.dials.rule {
                    Rule::Zones => self.zone(floor.max(to)),
                    _ => self.grouped(floor, to),
                });
                self.people[who].told = told;
                if let Some(k) = told {
                    self.people[who].shaft = k;
                    let lift = &mut self.lifts[k];
                    let calls = if way == 0 {
                        &mut lift.up
                    } else {
                        &mut lift.down
                    };
                    *calls |= 1 << floor;
                }
            }
        }
        // The buttons are not used, but the lanterns of the halls show the same.
        for (floor, pair) in self.calls.iter_mut().enumerate() {
            for (way, call) in pair.iter_mut().enumerate() {
                let lift = self
                    .lifts
                    .iter()
                    .position(|lift| has(if way == 0 { lift.up } else { lift.down }, floor));
                *call = lift.map(|k| Call {
                    since: call.map_or(self.clock, |call| call.since),
                    lift: Some(k),
                });
            }
        }
    }

    /// The car that takes somebody from `floor` to `to` with the least bother to all.
    fn grouped(&self, floor: usize, to: usize) -> Option<usize> {
        let way = way(floor, to);
        let delay = self.delay();
        let cost = |k: usize| {
            let lift = &self.lifts[k];
            let (mut waiting, mut goals) = (0, 0);
            for &who in &self.queues[floor] {
                let one = &self.people[who];
                if let (Some(told), Some(journey)) = (one.told, one.journey)
                    && told == k
                    && self::way(floor, journey.floor()) == way
                {
                    waiting += one.room();
                    goals |= 1 << journey.floor();
                }
            }
            // Those who do not fit in take the next trip.
            let trips = waiting / (self.dials.places * 4 / 5).max(1);
            let new = !has(goals | lift.inside, to);
            let bother = if new {
                delay * (0.8 + 0.07 * waiting as f32)
            } else {
                0.0
            };
            // Each stop on the way there costs this one time too.
            let ride = count(goals) * delay * 0.35;
            let full = if self.full(lift) { 20.0 } else { 0.0 };
            self.eta(lift, floor, way) + bother + ride + full + trips as f32 * 60.0
        };
        (0..self.lifts.len())
            .filter(|&k| self.lifts[k].serves())
            .min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
    }

    /// Where a car that has nothing to do should wait, if not where it is.
    pub fn park(&self, k: usize) -> Option<usize> {
        let policy = match self.dials.rule {
            Rule::UpPeak => Parking::Lobby,
            _ => self.dials.parking,
        };
        let idle = |lift: &Lift| lift.serves() && lift.heading == 0;
        let at = self.lifts[k].target;
        match policy {
            Parking::Stay => None,
            Parking::Lobby => (at != 0).then_some(0),
            Parking::Spread => {
                let idle: Vec<usize> = (0..self.lifts.len())
                    .filter(|&k| idle(&self.lifts[k]))
                    .collect();
                // Those that are lowest take the lowest places, so that no two cross.
                let mut order = idle.clone();
                order.sort_by_key(|&k| (self.lifts[k].target, k));
                let place = order.iter().position(|&one| one == k)?;
                let gap = self.plan.floors() / order.len();
                let to = place * gap + gap / 3;
                // Near enough is good enough, or they would never rest.
                (to.abs_diff(at) > gap / 2).then_some(to)
            }
        }
    }
}
