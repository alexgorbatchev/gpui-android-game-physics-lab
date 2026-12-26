//! How a car gets from floor to floor: as fast as its limits on speed, acceleration and jerk
//! allow, and to a stop at exactly the right height.
//!
//! A trip is a few stretches of constant jerk that are worked out ahead, so where the car is does
//! not depend on how finely time is cut.

/// What a car may do to those inside, in m/s, m/s² and m/s³.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub speed: f32,
    pub push: f32,
    pub jerk: f32,
}

/// Where something is on a line, how fast it goes and how its speed changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub at: f32,
    pub speed: f32,
    pub push: f32,
}

impl State {
    pub fn still(at: f32) -> Self {
        Self {
            at,
            ..Self::default()
        }
    }

    /// The same after `time` seconds of steady `jerk`.
    fn after(self, time: f32, jerk: f32) -> Self {
        Self {
            at: self.at + time * (self.speed + time * (self.push / 2.0 + time * jerk / 6.0)),
            speed: self.speed + time * (self.push + time * jerk / 2.0),
            push: self.push + time * jerk,
        }
    }

    /// Seen from the other end of the line.
    fn mirrored(self) -> Self {
        Self {
            at: -self.at,
            speed: -self.speed,
            push: -self.push,
        }
    }
}

/// How long, and with what jerk.
type Stretch = (f32, f32);

/// A trip that ends at rest.
#[derive(Clone, Debug)]
pub struct Trip {
    from: State,
    stretches: [Stretch; 7],
    /// Seconds since it began, and how many there are.
    time: f32,
    length: f32,
    /// When it starts to brake.
    brakes: f32,
    pub to: f32,
}

/// The stretches that take a car from `speed` and `push` to a steady `goal`, which is at least as
/// fast as it would get by easing off now.
fn quicken(speed: f32, push: f32, goal: f32, limits: Limits) -> [Stretch; 3] {
    let Limits {
        push: most, jerk, ..
    } = limits;
    let gain = (goal - speed).max(push * push / (2.0 * jerk));
    let peak = (jerk * gain + push * push / 2.0).sqrt().max(push);
    if peak <= most {
        return [
            ((peak - push) / jerk, jerk),
            (0.0, 0.0),
            (peak / jerk, -jerk),
        ];
    }
    let most = most.max(push);
    let ramps = (2.0 * most * most - push * push) / (2.0 * jerk);
    [
        ((most - push) / jerk, jerk),
        ((gain - ramps).max(0.0) / most, 0.0),
        (most / jerk, -jerk),
    ]
}

/// The stretches from a steady `speed` to rest.
fn brake(speed: f32, limits: Limits) -> [Stretch; 3] {
    quicken(0.0, 0.0, speed, limits).map(|(time, jerk)| (time, -jerk))
}

fn run(from: State, stretches: &[Stretch]) -> State {
    stretches
        .iter()
        .fold(from, |at, &(time, jerk)| at.after(time, jerk))
}

impl Trip {
    /// The quickest trip to `to` from where the car is. `None` if it cannot stop there any more
    /// without turning around, or is braking.
    pub fn plan(from: State, to: f32, limits: Limits) -> Option<Self> {
        if to < from.at || (to == from.at && from.speed < 0.0) {
            let trip = Self::up(from.mirrored(), -to, limits)?;
            return Some(Self {
                from,
                stretches: trip.stretches.map(|(time, jerk)| (time, -jerk)),
                to,
                ..trip
            });
        }
        Self::up(from, to, limits)
    }

    fn up(from: State, to: f32, limits: Limits) -> Option<Self> {
        if from.speed < -1e-3 || from.push < -1e-3 {
            return None;
        }
        let start = State {
            at: 0.0,
            speed: from.speed.max(0.0),
            push: from.push.max(0.0),
        };
        let far = to - from.at;
        let least = start.speed + start.push * start.push / (2.0 * limits.jerk);
        let travel = |top: f32| {
            let up = quicken(start.speed, start.push, top, limits);
            let down = brake(top, limits);
            let end = run(run(start, &up), &down);
            (end.at, up, down)
        };
        // Rounding must not keep a car from a floor that it is just reaching.
        if travel(least).0 > far + 2e-3 {
            return None;
        }
        let most = limits.speed.max(least);
        let (reached, mut up, mut down) = travel(most);
        let mut cruise = (0.0, 0.0);
        if reached <= far {
            cruise = ((far - reached) / most.max(1e-6), 0.0);
        } else {
            let (mut low, mut high) = (least, most);
            for _ in 0..30 {
                let middle = (low + high) / 2.0;
                if travel(middle).0 > far {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            (_, up, down) = travel(low);
        }
        let stretches = [up[0], up[1], up[2], cruise, down[0], down[1], down[2]];
        let length = |all: &[Stretch]| all.iter().map(|(time, _)| time).sum();
        Some(Self {
            from,
            stretches,
            time: 0.0,
            length: length(&stretches),
            brakes: length(&stretches[..4]),
            to,
        })
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    /// Whether it is on its last stretch, when nothing can change its mind.
    pub fn braking(&self) -> bool {
        self.time >= self.brakes
    }

    /// Goes on by `dt`, and gives where the car is then and how much of `dt` was left over when
    /// it got there.
    pub fn advance(&mut self, dt: f32) -> (State, Option<f32>) {
        self.time += dt;
        if self.time >= self.length {
            return (State::still(self.to), Some(self.time - self.length));
        }
        (self.now(), None)
    }

    pub fn now(&self) -> State {
        let mut left = self.time;
        let mut state = self.from;
        for &(time, jerk) in &self.stretches {
            state = state.after(time.min(left), jerk);
            left -= time;
            if left <= 0.0 {
                break;
            }
        }
        state
    }
}
