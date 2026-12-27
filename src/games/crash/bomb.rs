//! A hand grenade by the car, and what goes off when it does: once as in a field, and once as in
//! a movie.

use std::f32::consts::{PI, TAU};

use bevy::math::{Quat, Vec3, vec3};

use super::{
    Crash, Field, LASTS, SKIDS,
    grain::{Grain, Matter},
    plan::Prop,
    toys::{Aim, Toy},
};
use crate::{
    crumple::{
        blast::{Charge, arrival, ways},
        car::Car,
    },
    scene::{Dice, Layer, Shape},
};

/// Half of how thick it is, in meters.
pub const ROUND: f32 = 0.032;
/// How long its fuse burns, in seconds. A real one takes four.
const FUSE: f32 = 1.4;
/// How long after that the next one lies there.
const AGAIN: f32 = 3.0;
/// 180 g of what is in an M67, as TNT, less what tears its casing apart.
const CHARGE: f32 = 0.2;
const SPLINTERS: usize = 1_500;
/// How fast those fly, in m/s.
const GURNEY: f32 = 1_900.0;
/// How soon what rolls away stops.
pub(super) const ROLLS: f32 = 0.5;
/// How long a movie car burns, and how long it takes to blacken, in seconds.
const BURNS: f32 = 24.0;
const CHARS: f32 = 1.8;
/// How long time all but stands still for the flash, then goes slowly, and how slowly.
const FLASH: f32 = 0.011;
const STOPS: f32 = 0.02;
const BLOOMS: f32 = 0.2;
const FLIES: f32 = 1.95;
const GLIDES: f32 = 0.3;

/// Where it lies.
pub const NOOKS: [&str; 3] = ["Beside", "Under", "Inside"];

#[derive(Clone, Copy, Debug)]
enum State {
    Set,
    Burns(f32),
    Gone(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Bomb {
    pub body: usize,
    /// Explodes as in a movie.
    pub film: bool,
    /// One of `NOOKS`.
    pub nook: usize,
    pub at: Vec3,
    pub turn: Quat,
    state: State,
    /// What its place was worked out for.
    known: Option<(Vec3, Vec3, usize)>,
}

/// The last explosion.
#[derive(Clone, Copy, Debug)]
pub struct Boom {
    pub at: Vec3,
    pub born: f32,
    pub film: bool,
}

impl Bomb {
    pub fn new(body: usize) -> Self {
        Self {
            body,
            film: false,
            nook: 0,
            at: Vec3::ZERO,
            turn: Quat::IDENTITY,
            state: State::Set,
            known: None,
        }
    }

    /// Lies down where it belongs.
    pub fn settle(&mut self, aim: Aim, car: &Car) {
        let key = (aim.at, car.at, self.nook);
        if self.known == Some(key) {
            return;
        }
        self.known = Some(key);
        let figures = car.make.figures();
        let own = car.turn.inverse() * (aim.at - car.at);
        let lies = Quat::from_rotation_y(0.7) * Quat::from_rotation_z(1.25);
        self.turn = lies;
        self.at = match self.nook {
            0 => {
                // On top of the car, if that is what the finger met there.
                let from = aim.at.with_y(aim.top + 1.0);
                let top = car.moment.pick(from, Vec3::NEG_Y, 0.1);
                match top {
                    Some((_, top)) if aim.at.y > 0.7 && top.y - aim.at.y < 0.1 => {
                        aim.at.with_y(top.y + ROUND + 0.02)
                    }
                    _ => (aim.at - aim.way * 0.4).with_y(ROUND),
                }
            }
            1 => {
                let z = own.z.clamp(-0.75 * figures.size.z, 0.75 * figures.size.z);
                (car.at + car.turn * vec3(0.0, 0.0, z)).with_y(ROUND)
            }
            _ => {
                self.turn = car.turn * lies;
                let like = figures.shrink(own).z.clamp(-1.1, 0.35);
                car.at + car.turn * figures.grow(vec3(0.36, 0.66, like))
            }
        };
    }

    /// Pulls the pin.
    pub fn light(&mut self) {
        if self.waits() {
            self.state = State::Burns(FUSE);
        }
    }

    pub fn waits(&self) -> bool {
        matches!(self.state, State::Set)
    }

    /// How long it still burns, if it does.
    pub fn left(&self) -> Option<f32> {
        match self.state {
            State::Burns(left) => Some(left),
            _ => None,
        }
    }

    /// Where it is to be seen: far below once it is gone.
    pub fn place(&self) -> (Vec3, Quat) {
        match self.state {
            State::Gone(_) => (Vec3::NEG_Y * 400.0, self.turn),
            _ => (self.at, self.turn),
        }
    }

    /// Goes on, and tells when it goes off.
    fn step(&mut self, aim: Aim, car: &Car, dt: f32) -> bool {
        // Also where it was just told to go before somebody pulled the pin.
        if matches!(self.state, State::Set | State::Burns(FUSE)) {
            self.settle(aim, car);
        }
        match &mut self.state {
            State::Set => {}
            State::Burns(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.state = State::Gone(0.0);
                    return true;
                }
            }
            State::Gone(time) => {
                *time += dt;
                if *time > AGAIN && car.velocity.length() < 0.2 {
                    self.state = State::Set;
                    self.known = None;
                }
            }
        }
        false
    }
}

/// A spot on the unit ball.
fn anyway(dice: &mut Dice) -> Vec3 {
    let y = dice.spread(1.0);
    let (sin, cos) = (dice.unit() * TAU).sin_cos();
    let r = (1.0 - y * y).sqrt();
    vec3(cos * r, y, sin * r)
}

impl Crash {
    /// Lets the grenade go on, and what it set on fire.
    pub(super) fn smolder(&mut self, field: &mut Field, dt: f32) {
        if let Toy::Bomb(bomb) = &mut self.toy {
            let burned = bomb.left();
            let off = bomb.step(self.aim, &self.cars[0], dt);
            let (at, turn, film) = (bomb.at, bomb.turn, bomb.film);
            if burned == Some(FUSE) {
                // The lever flies off.
                let way = turn * Vec3::X * 1.2 + Vec3::Y * 3.2;
                self.exact(Matter::Plastic(0x7c_82_74), at, way, LASTS, 0.03);
            }
            if burned.is_some() && !off {
                let drift = self.anywhere(0.12) + Vec3::Y * 0.5;
                let from = at + turn * Vec3::Y * 0.05;
                self.grain(Matter::Smoke, from, drift, 0.6, 0.035);
            }
            if off {
                self.explode(field, at, film);
            }
        }
        self.fence(field);
        if let Some(boom) = self.boom.filter(|boom| boom.film) {
            let t = self.clock - boom.born;
            if t < CHARS + 0.2 {
                self.cars[0].burn((t / CHARS).min(1.0));
            }
            if t < BURNS {
                self.flames(t, dt);
            } else if self.cars[0].velocity.length() < 0.3 {
                // Torn scraps would tremble forever.
                self.cars[0].rest();
            }
        }
    }

    /// Stops what flies or rolls so far that it would fall off the edge of the ground, and what
    /// still creeps long after: Rapier lets round things roll on at a walking pace forever.
    fn fence(&self, field: &mut Field) {
        const EDGE: f32 = 90.0;
        let late = self.boom.is_some_and(|boom| self.clock - boom.born > BURNS);
        for k in 0..field.bodies.len() {
            let body = &field.bodies[k];
            if body.fixed || body.guided || body.layer == Layer::Ghost {
                continue;
            }
            let (at, turn) = field.world.pose(k);
            let pace = field.world.velocity(k);
            let far = at.x.abs().max(at.z.abs()) > EDGE && pace.length() > 0.1;
            // What is fast enough even gets through the ground.
            let below = at.y < -1.0;
            let creeps = late && pace.y.abs() < 0.05 && (0.06..0.5).contains(&pace.length());
            if far || below || creeps {
                let high = if below { 0.5 } else { at.y };
                let inside = vec3(at.x.clamp(-EDGE, EDGE), high, at.z.clamp(-EDGE, EDGE));
                field.world.place(k, inside, turn);
            }
        }
    }

    /// How fast time goes because of an explosion, if that has a say.
    pub(super) fn bloom(&self) -> Option<f32> {
        if let Toy::Bomb(bomb) = &self.toy
            && bomb.left().is_some_and(|left| left < 0.005)
        {
            return Some(STOPS);
        }
        let boom = self.boom?;
        let t = self.clock - boom.born;
        if t < FLASH {
            return Some(STOPS);
        }
        if t < BLOOMS {
            return Some(super::SLOW);
        }
        // Long enough to watch it turn over.
        (boom.film && t < FLIES).then_some(GLIDES)
    }

    /// Whether something went off a little while ago.
    pub(super) fn burst(&self) -> bool {
        self.boom.is_some_and(|boom| self.clock - boom.born < BURNS)
    }

    /// How far the ground shakes the eye.
    pub(super) fn shake(&self) -> Vec3 {
        let Some(boom) = self.boom.filter(|_| self.tape.past.is_none()) else {
            return Vec3::ZERO;
        };
        let t = (self.clock - boom.born - 0.01).max(0.0);
        let (much, fades) = if boom.film { (0.11, 3.2) } else { (0.035, 7.0) };
        let much = much * (-t * fades).exp() * (t * 60.0).min(1.0);
        vec3(
            (t * 71.0).sin(),
            (t * 93.0 + 1.0).sin(),
            (t * 57.0 + 2.0).sin(),
        ) * much
    }

    /// What shines besides the sun at `now`: from where, and how much, in lumens.
    pub fn glow(&self, now: f32, car: Vec3) -> Option<(Vec3, f32)> {
        let boom = self.boom?;
        let t = now - boom.born;
        if t < 0.0 {
            return None;
        }
        if !boom.film {
            let left = 1.0 - t / 0.022;
            return (left > 0.0).then(|| (boom.at + Vec3::Y * 0.4, 1.3e6 * left));
        }
        let left = ((BURNS + 1.0 - t) / 8.0).clamp(0.0, 1.0);
        if left <= 0.0 {
            return None;
        }
        let flicker = 1.0 + 0.22 * (t * 23.0).sin() + 0.16 * (t * 41.0 + 1.0).sin();
        let burst = 1.9e6 * (-t / 0.45).exp();
        let high = 1.2 + 2.2 * (-t / 0.8).exp();
        let at = boom.at.lerp(car, (t * 1.5).min(1.0)) + Vec3::Y * high;
        Some((at, burst + 1.6e5 * flicker * left))
    }

    fn exact(&mut self, matter: Matter, at: Vec3, velocity: Vec3, life: f32, size: f32) {
        self.later(0.0, matter, at, velocity, life, size);
        if let Some(last) = self.grains.back_mut() {
            (last.life, last.size) = (life, size);
        }
    }

    /// The same as `grain`, but it begins only `after` that many seconds.
    fn later(
        &mut self,
        after: f32,
        matter: Matter,
        at: Vec3,
        velocity: Vec3,
        life: f32,
        size: f32,
    ) {
        self.grain(matter, at, velocity, life, size);
        if let Some(last) = self.grains.back_mut() {
            last.born += after;
        }
    }

    fn explode(&mut self, field: &mut Field, at: Vec3, film: bool) {
        let charge = Charge {
            at,
            mass: CHARGE,
            splinters: SPLINTERS,
        };
        self.boom = Some(Boom {
            at,
            born: self.clock,
            film,
        });
        self.tape.knocks.push(self.tape.end());
        (self.since, self.rough) = (0.0, 0.0);
        self.wide = 0.6;
        field.thump(1.0);
        let middle = self.cars[0].at + self.cars[0].turn * Vec3::Y * 0.8;
        self.cars[0].blast(&charge);
        let mut ways = ways(charge.splinters, &mut self.dice);
        let traced: Vec<Vec3> = ways.iter().step_by(22).copied().collect();
        let struck = self.cars[0].pierce(&charge, &mut ways, &mut self.dice);
        for spot in struck.iter().step_by(3) {
            let away = (at - *spot).normalize_or(Vec3::Y);
            let after = spot.distance(at) / GURNEY;
            for _ in 0..2 {
                let throw = away * 4.0 + self.anywhere(5.0) + Vec3::Y * 1.5;
                self.later(after, Matter::Spark, *spot, throw, 0.3, 0.012);
            }
        }
        for way in traced {
            self.exact(Matter::Tracer, at, way * GURNEY, 0.0045, 0.012);
        }
        // Those that miss the car kick up dust wherever they meet the ground.
        for way in ways.iter().filter(|way| way.y < -0.004) {
            let far = at.y / -way.y;
            if far < 14.0 && self.dice.unit() < 0.5 {
                let spot = (at + *way * far).with_y(0.05);
                let up = Vec3::Y * (1.2 + self.dice.unit() * 2.0) + *way * vec3(2.5, 0.0, 2.5);
                self.later(far / GURNEY, Matter::Dirt, spot, up, 0.8, 0.075);
            }
        }
        self.sweep(field, &charge, film);
        self.exact(Matter::Shock, at, Vec3::ZERO, 0.032, 1.0);
        let low = at.y < 0.7;
        self.dust(at, low, film);
        if low {
            self.scorch(at, if film { 2.6 } else { 0.62 });
        }
        if film {
            self.fireball(at.with_y(at.y.max(0.3)));
            let flat = (middle - at).with_y(0.0);
            let car = &mut self.cars[0];
            // It goes over away from the charge, or on its nose if that was right under it.
            let over = if flat.length() > 0.7 {
                flat.normalize()
            } else {
                car.turn * Vec3::Z
            };
            let along = (car.turn * Vec3::Z).dot(over).abs();
            let spin = Vec3::Y.cross(over) * (3.3 - 1.4 * along + self.dice.spread(0.3));
            let twist = Vec3::Y * self.dice.spread(0.7);
            car.hurl(Vec3::Y * 8.6 + over * 1.7, spin + twist);
            let wheels = [self.dice.unit(), self.dice.unit()].map(|luck| (luck * 3.99) as usize);
            car.strip(at, &wheels, &mut self.dice);
        } else {
            self.crack(at);
        }
    }

    /// Pushes whatever else stands around.
    fn sweep(&mut self, field: &mut Field, charge: &Charge, film: bool) {
        for k in 0..field.bodies.len() {
            let body = &field.bodies[k];
            if body.fixed || body.guided || body.layer == Layer::Ghost {
                continue;
            }
            let half = match body.shape {
                Shape::Cuboid(half) => half,
                Shape::Wheel(half, r) => vec3(r, half, r),
                Shape::Ball(r) => Vec3::splat(r),
                _ => continue,
            };
            let at = field.at(k);
            let off = at - charge.at;
            if off.length() > 25.0 {
                continue;
            }
            let area = 4.0 * half.x.max(half.z) * half.y;
            let push = charge.push(off.length()) * area * if film { 5.0 } else { 1.0 };
            let way = (off.normalize_or(Vec3::Y) + Vec3::Y * 0.35).normalize();
            // Below its middle, so that it tumbles.
            field
                .world
                .shove(k, way * push, at - Vec3::Y * half.y * 0.3);
            if let Some(plant) = self
                .plants
                .iter()
                .find(|plant| plant.body == k && !plant.loose)
                && push < plant.bears * 0.012
            {
                field.world.push(k, Vec3::ZERO);
            }
        }
    }

    /// What a real one looks like: a flash too short to see, gray smoke, and dirt.
    fn crack(&mut self, at: Vec3) {
        self.exact(Matter::Flash, at + Vec3::Y * 0.12, Vec3::ZERO, 0.013, 0.95);
        for _ in 0..34 {
            let way = anyway(&mut self.dice);
            let way = vec3(way.x, way.y.abs() * 0.9 + 0.1, way.z);
            let fast = 3.0 + 9.0 * self.dice.unit();
            self.grain(Matter::Powder, at + way * 0.12, way * fast, 3.2, 0.42);
        }
    }

    /// Dirt that the blast tears off the ground.
    fn dust(&mut self, at: Vec3, low: bool, film: bool) {
        let ring = if film { 90 } else { 70 };
        for k in 0..ring {
            let angle = (k as f32 + self.dice.unit()) / ring as f32 * TAU;
            let way = vec3(angle.sin(), 0.0, angle.cos());
            let far = 0.5 + 1.8 * self.dice.unit();
            let spot = (at + way * far).with_y(0.06);
            let fast = (7.0 - far) * if film { 2.4 } else { 1.2 };
            let throw = way * fast + Vec3::Y * (0.4 + 0.6 * self.dice.unit());
            self.later(arrival(far), Matter::Dirt, spot, throw, 2.6, 0.42);
        }
        if !low {
            return;
        }
        // And straight up from under it.
        for _ in 0..if film { 26 } else { 22 } {
            let way = self.anywhere(1.0) * vec3(1.0, 0.0, 1.0) * 2.6;
            let fast = Vec3::Y * (4.0 + 9.0 * self.dice.unit()) * if film { 1.5 } else { 1.0 };
            self.grain(Matter::Dirt, at.with_y(0.05), way + fast, 1.7, 0.2);
        }
        for _ in 0..90 {
            let way = anyway(&mut self.dice);
            let way = vec3(way.x, way.y.abs() + 0.5, way.z) * (2.0 + 7.0 * self.dice.unit());
            self.grain(
                Matter::Plastic(0x4a_46_40),
                at.with_y(0.03),
                way,
                LASTS,
                0.009,
            );
        }
    }

    /// What a grenade looks like to people who have only seen movies.
    fn fireball(&mut self, at: Vec3) {
        self.exact(Matter::Flash, at + Vec3::Y * 0.6, Vec3::ZERO, 0.05, 4.2);
        for (after, count, fast, size) in [
            (0.0, 40, 11.0, 1.15),
            (0.05, 34, 7.0, 1.35),
            // The tank goes up a little later.
            (0.13, 40, 9.0, 1.5),
        ] {
            for _ in 0..count {
                let way = anyway(&mut self.dice);
                let way = vec3(way.x, way.y.abs() * 0.95 + 0.12, way.z);
                let pace = fast * (0.35 + 0.65 * self.dice.unit());
                let from = at + way * 0.35 + Vec3::Y * after * 5.0;
                self.later(after, Matter::Fire, from, way * pace, 2.3, size);
            }
        }
        for _ in 0..150 {
            let way = anyway(&mut self.dice);
            let way = vec3(way.x, way.y.abs() + 0.25, way.z) * (5.0 + 13.0 * self.dice.unit());
            self.grain(Matter::Ember, at, way, 1.9, 0.026);
        }
        // Burning bits that trail smoke. Each puff begins where the bit is by then.
        for _ in 0..13 {
            let way = anyway(&mut self.dice);
            let way = vec3(way.x, way.y.abs() * 0.8 + 0.6, way.z).normalize();
            let throw = way * (8.0 + 6.0 * self.dice.unit());
            let bit = Grain {
                matter: Matter::Ember,
                at,
                velocity: throw,
                born: 0.0,
                life: 2.4,
                size: 0.07,
                luck: 0.5,
            };
            self.exact(Matter::Ember, at, throw, 2.4, 0.07);
            for k in 8..44 {
                let t = k as f32 * 0.03;
                let spot = bit.place(t);
                if spot.y < 0.02 {
                    break;
                }
                let left = 1.0 - k as f32 / 50.0;
                let spot = spot + self.anywhere(0.12);
                self.later(t, Matter::Flame, spot, Vec3::Y * 0.3, 0.14, 0.15 * left);
                self.later(t, Matter::Soot, spot, Vec3::Y * 0.2, 1.3, 0.2 * left);
            }
        }
    }

    /// Fire on the car as long as there is something left to burn.
    fn flames(&mut self, t: f32, dt: f32) {
        let left = ((BURNS - t) / 9.0).min(1.0) * (t / 0.25).min(1.0);
        let count = self.cars[0].moment.count();
        let size = self.cars[0].make.figures().size;
        let (_, high) = self.cars[0].reach();
        // More where the motor and the tank are.
        for (matter, rate) in [(Matter::Flame, 95.0), (Matter::Soot, 11.0)] {
            let much = rate * left * dt + self.dice.unit();
            for _ in 0..much as usize {
                let k = (self.dice.unit() * (count - 1) as f32) as usize;
                let (at, pace) = (self.cars[0].node(k), self.cars[0].pace(k));
                if at.y < -1.0 || at.distance(self.cars[0].at) > size.z * 1.3 {
                    continue;
                }
                let drift = pace * 0.6 + self.anywhere(0.35);
                if matter == Matter::Flame {
                    let up = Vec3::Y * (0.5 + 0.8 * self.dice.unit());
                    self.grain(matter, at + Vec3::Y * 0.1, drift + up, 0.55, 0.42);
                } else {
                    let from = at.with_y(at.y + (high.y - at.y) * 0.8);
                    self.grain(matter, from, drift + Vec3::Y * 1.4, 4.6, 0.5);
                }
            }
        }
    }

    /// Blackens the ground around `at`, in rays.
    fn scorch(&mut self, at: Vec3, reach: f32) {
        const RAYS: usize = 26;
        const RINGS: [(f32, f32); 5] = [
            (0.0, 0.9),
            (0.22, 0.86),
            (0.5, 0.5),
            (0.8, 0.16),
            (1.0, 0.0),
        ];
        let long: Vec<f32> = (0..RAYS).map(|_| 0.6 + 0.6 * self.dice.unit()).collect();
        let spot = |k: usize, ring: usize| {
            let k = k % RAYS;
            let angle = k as f32 / RAYS as f32 * TAU;
            let far = reach * RINGS[ring].0 * long[k].powf(RINGS[ring].0);
            at.with_y(0.012) + vec3(angle.sin(), 0.0, angle.cos()) * far
        };
        for ring in 0..RINGS.len() - 1 {
            for k in 0..RAYS {
                let corners = [
                    spot(k, ring),
                    spot(k + 1, ring),
                    spot(k + 1, ring + 1),
                    spot(k, ring + 1),
                ];
                let (near, far) = (RINGS[ring].1, RINGS[ring + 1].1);
                self.skids.push_back((corners, [near, near, far, far]));
                self.laid += 1;
                if self.skids.len() > SKIDS {
                    self.skids.pop_front();
                }
            }
        }
    }

    /// How many holes splinters left in the car, if there was an explosion.
    pub(super) fn holes(&self) -> Option<usize> {
        self.boom
            .map(|_| self.seen(1.0).to.cars[0].wear.holes.len())
    }

    /// Whether anything still burns.
    pub(super) fn burning(&self) -> bool {
        self.burst() && self.boom.is_some_and(|boom| boom.film)
    }
}

/// What the scene has besides the car: things that a blast can throw about.
pub fn yard(plan: &mut super::plan::Plan) {
    let upright = Quat::from_rotation_z(PI / 2.0);
    for (x, z) in [(3.3, -1.6), (3.7, -0.9), (-3.6, 2.6)] {
        plan.add(
            Prop::Barrel,
            Shape::Wheel(0.44, 0.29),
            vec3(x, 0.44, z),
            upright,
        );
    }
    for (x, y, z) in [
        (-3.4, 0.4, -1.9),
        (-4.3, 0.4, -1.8),
        (-3.8, 1.2, -1.85),
        (-1.6, 0.4, -4.6),
    ] {
        let turn = Quat::from_rotation_y(x + z);
        plan.add(
            Prop::Crate,
            Shape::Cuboid(Vec3::splat(0.4)),
            vec3(x, y, z),
            turn,
        );
    }
    for k in 0..3 {
        let at = vec3(-3.3, 0.11 + k as f32 * 0.221, 0.6);
        plan.add(Prop::Tire, Shape::Wheel(0.11, 0.33), at, upright);
    }
    for body in &mut plan.recipe.bodies {
        body.drag = ROLLS;
    }
}
