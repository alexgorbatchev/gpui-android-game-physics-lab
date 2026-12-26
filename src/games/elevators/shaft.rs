//! What the physics engine has of the building: the cars and their counterweights on rails, the
//! buffers in the pit, and the people and suitcases in one of the cars.
//!
//! A motor on each rail pulls a car along the way the building worked out for it, against its
//! weight and all that stands in it. When a rope is cut, that motor lets go, and the safety
//! gear, the buffer and the floor of the pit do the rest.

use bevy::math::{Quat, Vec3};

use super::{
    crowd::{Cargo, Doing},
    house::{BALANCE, EARTH, House, STROKE},
    lift::Duty,
    plan::{self, CAR_HALF, CAR_HIGH, PIT, Plan},
};
use crate::{
    games::Field,
    scene::{Body, Joint, Recipe, SHELL, Shape, UNSEEN},
};

/// How many people in a car the engine holds up, and how many suitcases.
const RIDERS: usize = 21;
const CASES: usize = 6;
/// A rider, as a capsule: half its straight part and its radius.
const TALL: (f32, f32) = (0.66, 0.16);
const CASE: Vec3 = Vec3::new(0.2, 0.3, 0.13);
/// Where those wait that nobody needs now.
const DOCK: Vec3 = Vec3::new(0.0, -40.0, 0.0);
/// Half the size of a counterweight, and how far back it hangs.
pub const WEIGHT: Vec3 = Vec3::new(0.6, 1.5, 0.1);
pub const BEHIND: f32 = -2.62;
/// Half the size of the head of a buffer's plunger, low enough to go down all the way.
pub const PLUNGER: Vec3 = Vec3::new(0.2, 0.18, 0.2);
/// About as long as a step of the engine takes, in seconds.
const STEP: f32 = 1.0 / 120.0;
/// How fast a motor makes up for being off, per second.
const CATCH: f32 = 9.0;

/// The bodies of the engine, by number.
pub struct Shafts {
    count: usize,
    cars: usize,
    weights: usize,
    buffers: usize,
    riders: usize,
    cases: usize,
    /// Who each rider is, and whose each suitcase is.
    who: Vec<Option<usize>>,
    whose: Vec<Option<usize>>,
    /// The car that they are in.
    pub inside: usize,
    /// Whether the engine moved it all in the last step.
    pub runs: bool,
    /// Where the bodies were after it: the riders and suitcases with who they belong to.
    pub seen: Vec<(usize, Vec3)>,
    pub bags: Vec<(usize, Vec3, Quat)>,
    /// Where the counterweights and the tops of the buffers are.
    pub hung: Vec<f32>,
    pub sprung: Vec<f32>,
    deep: f32,
}

/// Where the top of a buffer is while nothing rests on it.
pub fn rest() -> f32 {
    STROKE * 0.4 + STROKE - PIT
}

/// How high a counterweight hangs when the floor of its car is at `at`.
pub fn opposite(plan: &Plan, at: f32) -> f32 {
    plan.level(plan.top()) - at + 0.6
}

impl Shafts {
    pub fn lay(recipe: &mut Recipe, house: &House) -> Self {
        let plan = &house.plan;
        let count = house.lifts.len();
        let deep = plan::depth(house.dials.places);
        let hide = |mut body: Body| {
            body.color = UNSEEN;
            body.bounce = Some(0.0);
            body
        };
        let wide = plan.hall() / 2.0 + 2.0;
        let bodies = &mut recipe.bodies;
        // The floor of the pit, the beam that all rails hang from, and the dock.
        for (half, at) in [
            (Vec3::new(wide, 0.5, 3.0), Vec3::new(0.0, -PIT - 0.5, -1.5)),
            (Vec3::splat(0.2), Vec3::new(0.0, plan.roof() + 9.0, -9.0)),
            (Vec3::new(14.0, 0.5, 4.0), DOCK - Vec3::Y * 0.5),
        ] {
            bodies.push(hide(Body::wall(Shape::Cuboid(half), at)));
        }
        let half = Vec3::new(CAR_HALF, CAR_HIGH / 2.0, deep / 2.0);
        let thick: f32 = {
            let (x, y, z) = (half.x * 2.0, half.y * 2.0, half.z * 2.0);
            2.0 * SHELL * (x * z + y * z + x * y)
        };
        let empty = house.dials.empty();
        let weigh = empty + BALANCE * house.dials.rated();
        let middle = plan::middle(house.dials.places);
        let cars = bodies.len();
        for (k, lift) in house.lifts.iter().enumerate() {
            let at = Vec3::new(plan.shaft(k), lift.motion.at, middle);
            bodies.push(hide(Body::new(Shape::Cab(half), at).density(empty / thick)));
        }
        let weights = bodies.len();
        for (k, lift) in house.lifts.iter().enumerate() {
            let at = Vec3::new(plan.shaft(k), opposite(plan, lift.motion.at), BEHIND);
            let body = Body::new(Shape::Cuboid(WEIGHT), at);
            bodies.push(hide(body.density(weigh / (8.0 * WEIGHT.element_product()))));
        }
        let buffers = bodies.len();
        for k in 0..count {
            let at = Vec3::new(plan.shaft(k), rest() - PLUNGER.y, middle);
            bodies.push(hide(Body::new(Shape::Cuboid(PLUNGER), at).density(300.0)));
        }
        for (k, body) in bodies.iter().enumerate().skip(cars) {
            recipe.joints.push(Joint {
                a: 1,
                b: k,
                anchor: body.at,
                limits: (k >= buffers).then_some((-STROKE, 0.05)),
                slide: Some(Vec3::Y),
                axis: None,
                hold: 60_000.0,
            });
        }
        let riders = bodies.len();
        for k in 0..RIDERS {
            let mut body = Body::new(Shape::Capsule(TALL.0, TALL.1), parked(k));
            body.grip = 0.4;
            bodies.push(hide(body.density(560.0)));
        }
        let cases = bodies.len();
        for k in 0..CASES {
            bodies.push(hide(
                Body::new(Shape::Cuboid(CASE), parked(RIDERS + k)).density(150.0),
            ));
        }
        Self {
            count,
            cars,
            weights,
            buffers,
            riders,
            cases,
            who: vec![None; RIDERS],
            whose: vec![None; CASES],
            inside: 0,
            runs: false,
            seen: Vec::new(),
            bags: Vec::new(),
            hung: vec![0.0; count],
            sprung: vec![rest(); count],
            deep,
        }
    }

    /// Tells the building where the engine has the cars.
    pub fn sense(&mut self, house: &mut House, field: &Field) {
        for (k, lift) in house.lifts.iter_mut().enumerate() {
            lift.sensed = self.runs.then(|| {
                let car = self.cars + k;
                (field.world.pose(car).0.y, field.world.velocity(car).y)
            });
        }
    }

    /// Pulls every car to where the building wants it, for the next step.
    pub fn pull(&mut self, house: &House, field: &mut Field) {
        if !self.runs {
            // It takes over from where the building got to without it.
            self.put(house, field);
            for (k, lift) in house.lifts.iter().enumerate() {
                let speed = lift.motion.speed;
                field.world.push(self.cars + k, Vec3::Y * speed);
                field.world.push(self.weights + k, Vec3::Y * -speed);
            }
            self.runs = true;
        }
        let empty = house.dials.empty();
        let weigh = empty + BALANCE * house.dials.rated();
        for (k, lift) in house.lifts.iter().enumerate() {
            let at = field.world.pose(self.cars + k).0.y;
            let hung = field.world.pose(self.weights + k).0.y;
            let whole = empty + lift.load;
            let falls = matches!(lift.duty, Duty::Falling | Duty::Caught(_));
            let sinking = field.world.velocity(self.cars + k).y;
            // How much of the buffer is left below the car.
            let left = at - SHELL - (rest() - STROKE);
            let (speed, force) = match lift.duty {
                // The safety gear holds on to the rails.
                Duty::Falling if lift.braked => (0.0, whole * EARTH * 1.7),
                // It stays where it came to rest.
                Duty::Caught(_) => {
                    let off = (lift.motion.at - at) * CATCH;
                    (off.clamp(-0.3, 0.3), whole * EARTH * 5.0)
                }
                // The oil in the buffer resists as hard as it takes to stop within what is left.
                // The engine cannot do it by contact alone: at this speed a car is through the
                // plunger in a few steps, and would be thrown back.
                _ if falls && left < STROKE && sinking < -0.05 => {
                    let stop = sinking * sinking / (2.0 * left.max(0.08));
                    let slower = (sinking + stop * STEP).min(-0.04);
                    (slower, whole * (EARTH + stop) * 1.5)
                }
                _ if falls => (0.0, 0.0),
                _ => {
                    let off = (lift.motion.at - at) * CATCH;
                    let most = house.dials.speed + 1.0;
                    let speed = (lift.motion.speed + off).clamp(-most, most);
                    (speed, whole * EARTH * 6.0)
                }
            };
            field.world.drive(k, speed, force);
            // The weight hangs on the same rope, and falls with it.
            let off = (opposite(&house.plan, at) - hung) * CATCH;
            let follow = (off - lift.motion.speed).clamp(-12.0, 12.0);
            let force = if falls { 0.0 } else { weigh * EARTH * 6.0 };
            field.world.drive(self.count + k, follow, force);
            // Oil is pressed out of the buffer on the way down, and a spring brings it back up.
            let plunger = self.buffers + k;
            let top = field.world.pose(plunger).0.y + PLUNGER.y;
            let sinks = field.world.velocity(plunger).y < -0.2;
            let meets = falls && sinking < -0.5 && at - SHELL < top + 0.4;
            let force = if meets || matches!(lift.duty, Duty::Caught(_)) {
                whole * EARTH * 60.0
            } else if sinks {
                whole * EARTH * 3.2
            } else {
                whole * EARTH * 0.45
            };
            let back = ((rest().min(at - SHELL) - top) * 4.0).clamp(-1.0, 0.5);
            // A car that hits it takes it along at once.
            let speed = match sinks {
                _ if meets => sinking,
                true => 0.0,
                false => back,
            };
            field.world.drive(self.count * 2 + k, speed, force);
        }
        self.carry(house, field);
    }

    /// Hands the people in the car that is looked at to the engine, and takes back those that
    /// get out.
    fn carry(&mut self, house: &House, field: &mut Field) {
        let Some(lift) = house.lifts.get(self.inside) else {
            return;
        };
        let middle = plan::middle(house.dials.places);
        let x = house.plan.shaft(self.inside);
        let car = field.world.pose(self.cars + self.inside).0.y;
        let rides = |who: usize| {
            house
                .people
                .get(who)
                .is_some_and(|one| one.doing == Doing::Ride(self.inside))
                && lift.riders.contains(&who)
        };
        let up = TALL.0 + TALL.1;
        for k in 0..RIDERS {
            if self.who[k].is_some_and(|who| !rides(who)) {
                self.who[k] = None;
                field
                    .world
                    .place(self.riders + k, parked(k), Quat::IDENTITY);
            }
        }
        for k in 0..CASES {
            if self.whose[k].is_some_and(|who| !rides(who)) {
                self.whose[k] = None;
                field
                    .world
                    .place(self.cases + k, parked(RIDERS + k), Quat::IDENTITY);
            }
        }
        for &who in lift.riders.iter().filter(|&&who| rides(who)) {
            if self.who.contains(&Some(who)) {
                continue;
            }
            let one = &house.people[who];
            let near = |v: f32, half: f32| v.clamp(-half, half);
            let at = Vec3::new(
                x + near(one.at.x, CAR_HALF - TALL.1 - 0.02),
                car,
                middle + near(one.at.y, self.deep / 2.0 - TALL.1 - 0.02),
            );
            if let Some(k) = self.who.iter().position(Option::is_none) {
                self.who[k] = Some(who);
                let body = self.riders + k;
                field
                    .world
                    .place(body, at + Vec3::Y * (up + 0.01), Quat::IDENTITY);
                field.world.push(body, Vec3::Y * lift.motion.speed);
            }
            if one.cargo == Cargo::Suitcase
                && let Some(k) = self.whose.iter().position(Option::is_none)
            {
                self.whose[k] = Some(who);
                let side = if at.x > x { -0.42 } else { 0.42 };
                let at = at + Vec3::new(side, CASE.y + 0.02, 0.0);
                field.world.place(self.cases + k, at, Quat::IDENTITY);
                field
                    .world
                    .push(self.cases + k, Vec3::Y * lift.motion.speed);
            }
        }
        // They keep their feet: each walks to its place, and leans against being pushed over.
        for k in 0..RIDERS {
            let Some(who) = self.who[k] else { continue };
            let body = self.riders + k;
            let one = &house.people[who];
            let (at, turn) = field.world.pose(body);
            let off = Vec3::new(x + one.at.x - at.x, 0.0, middle + one.at.y - at.z);
            let mut speed = (off * 6.0).clamp_length_max(1.5);
            speed.y = field.world.velocity(body).y;
            field.world.push(body, speed);
            let lean = (turn * Vec3::Y).cross(Vec3::Y);
            field.world.spin(body, lean * 9.0);
        }
    }

    /// Reads where everything is after a step.
    pub fn read(&mut self, field: &Field) {
        self.seen.clear();
        self.bags.clear();
        for k in 0..RIDERS {
            if let Some(who) = self.who[k] {
                let at = field.world.pose(self.riders + k).0;
                self.seen.push((who, at - Vec3::Y * (TALL.0 + TALL.1)));
            }
        }
        for k in 0..CASES {
            if let Some(who) = self.whose[k] {
                let (at, turn) = field.world.pose(self.cases + k);
                self.bags.push((who, at, turn));
            }
        }
        for k in 0..self.count {
            self.hung[k] = field.world.pose(self.weights + k).0.y;
            self.sprung[k] = field.world.pose(self.buffers + k).0.y + PLUNGER.y;
        }
    }

    /// Looks after the people in car `k` from now on.
    pub fn watch(&mut self, k: usize, field: &mut Field) {
        if k != self.inside {
            self.dock(field);
            self.inside = k;
        }
    }

    fn dock(&mut self, field: &mut Field) {
        for k in 0..RIDERS {
            if self.who[k].take().is_some() {
                field
                    .world
                    .place(self.riders + k, parked(k), Quat::IDENTITY);
            }
        }
        for k in 0..CASES {
            if self.whose[k].take().is_some() {
                field
                    .world
                    .place(self.cases + k, parked(RIDERS + k), Quat::IDENTITY);
            }
        }
    }

    /// Puts everything where the building has it, while time runs too fast for the engine.
    pub fn put(&mut self, house: &House, field: &mut Field) {
        let middle = plan::middle(house.dials.places);
        self.dock(field);
        for (k, lift) in house.lifts.iter().enumerate() {
            let x = house.plan.shaft(k);
            let at = lift.motion.at;
            let hung = opposite(&house.plan, at);
            let still = Quat::IDENTITY;
            field
                .world
                .place(self.cars + k, Vec3::new(x, at, middle), still);
            field
                .world
                .place(self.weights + k, Vec3::new(x, hung, BEHIND), still);
            let top = rest().min(at - SHELL);
            field.world.place(
                self.buffers + k,
                Vec3::new(x, top - PLUNGER.y, middle),
                still,
            );
            (self.hung[k], self.sprung[k]) = (hung, top);
        }
        self.runs = false;
        self.seen.clear();
        self.bags.clear();
    }
}

fn parked(k: usize) -> Vec3 {
    let (row, column) = (k / 9, k % 9);
    let up = if k < RIDERS { TALL.0 + TALL.1 } else { CASE.y };
    DOCK + Vec3::new(column as f32 - 4.0, up + 0.01, row as f32 - 1.0)
}
