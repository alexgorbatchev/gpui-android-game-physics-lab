//! RC race: laps of a dirt track against other trucks. All of them are built, driven and
//! simulated alike. The rivals hold a stick of their own, and only what it does moves them.

mod driver;
mod track;

use std::f32::consts::FRAC_PI_2;

use bevy::math::{Mat3, Quat, Vec2, Vec3};

use self::{
    driver::{Driver, Place, follow, pass},
    track::{GANTRY, HALF, PLANS, POST, Track, track},
};
use super::{Field, Game, Hud, Key, Reach, Verdict};
use crate::{
    camera::Orbit,
    scene::{
        Body, GRASS, LAMP, PALE, RED, RUBBER, Recipe, Rig, STEEL, Shape, Trim,
        truck::{self, Truck},
    },
    sim::Sim,
};

pub const NAMES: [&str; PLANS.len()] = {
    let mut names = [""; PLANS.len()];
    let mut k = 0;
    while k < names.len() {
        names[k] = PLANS[k].name;
        k += 1;
    }
    names
};

/// How far behind the line the first row of the grid stands, how far apart the rows are, and how
/// far to a side their places, in meters.
const FRONT: f32 = 4.0;
const ROW: f32 = 5.6;
const LEAN: f32 = 2.8;
/// The start lamps come on one after the other, this far apart in seconds.
const BEAT: f32 = 0.7;
const LAMPS: usize = 4;
/// When the beam over the line swings up out of the player's sight, and how long that takes.
const LIFT: f32 = 0.8;
const SWING: f32 = 1.2;
/// How far outside of the lane the middle of a truck may be and still count as on it.
const SLOPPY: f32 = 0.9;
/// How long a truck may lie on its side or roof, or a rival may get nowhere, in seconds.
const ROLLED: f32 = 1.3;
const LOST: f32 = 5.0;
/// How long the player's truck may stand with the stick pushed until it is brought back.
const HELD: f32 = 3.0;
/// How long off the track until the player's truck is brought back.
const ASTRAY: f32 = 5.0;
/// The button.
const RETURN: usize = 0;

struct Racer {
    truck: Truck,
    place: Place,
    /// How it is told to drive.
    driver: Driver,
    /// How far it got at most, and how long ago.
    best: f32,
    since: f32,
    /// How long it has been over, off the lane, and going the wrong way.
    rolled: f32,
    off: f32,
    wrong: f32,
    /// How many laps are behind it, when it began the one it is in, its quickest, and when it
    /// finished.
    laps: u32,
    lap: f32,
    quickest: Option<f32>,
    done: Option<f32>,
}

struct Race {
    track: &'static Track,
    level: usize,
    /// The player's first.
    racers: Vec<Racer>,
    /// Seconds since the start, below 0 until then.
    clock: f32,
    /// Where the start lamps are among the trims, and the beam with them, as it lies at first.
    lamps: usize,
    beam: Vec<Trim>,
    /// What the beam swings on, and around which way.
    hinge: (Vec3, Vec3),
    /// How the player's truck is told to drive once the race is over.
    coast: Vec3,
    drove: bool,
    /// How long it stands although the stick is pushed.
    stuck: f32,
    pushed: bool,
    focus: Vec3,
    /// How fast the player goes of late, in m/s.
    haste: f32,
    /// The place the player had when it was last told.
    rank: usize,
    note: Option<(String, f32)>,
    verdict: Option<Verdict>,
}

/// Minutes and seconds.
pub fn clock(seconds: f32) -> String {
    let tenths = (seconds * 10.0).max(0.0) as u32;
    let (minutes, rest) = (tenths / 600, tenths % 600);
    format!("{minutes}:{:02}.{}", rest / 10, rest % 10)
}

fn ordinal(rank: usize) -> &'static str {
    ["1st", "2nd", "3rd", "4th"][rank.min(3)]
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let plan = &PLANS[level % PLANS.len()];
    let track = track(level);
    let mut recipe = Recipe::default();
    let middle = (track.low + track.high) / 2.0;
    // The truck is found by its place in the list, so the ground may come first.
    let mut grass = Body::wall(
        Shape::Cuboid(Vec3::new(230.0, 0.5, 230.0)),
        Vec3::new(middle.x, -0.59, middle.y),
    );
    grass.color = GRASS;
    recipe.bodies.push(grass);
    for (land, grip) in [
        (&track.lane, 1.0),
        (&track.yard, 0.7),
        // A tire that climbs the pipe would throw the truck over.
        (&track.pipes, 0.15),
        (&track.props, 0.3),
    ] {
        let mut ground = Body::wall(Shape::Land(land), Vec3::ZERO);
        ground.grip = grip;
        ground.bounce = Some(0.0);
        recipe.bodies.push(ground);
    }
    let start = track.stations[0];
    let across = Vec3::new(start.left().x, 0.0, start.left().y);
    let lamps = recipe.trims.len();
    for k in 0..LAMPS {
        let side = (k as f32 - (LAMPS - 1) as f32 / 2.0) * 1.15;
        let back = Vec3::new(start.along.x, 0.0, start.along.y) * -0.3;
        let at = Vec3::new(start.at.x, GANTRY + 0.12, start.at.y) + across * side + back;
        for (half, color) in [(0.42, RUBBER), (0.56, STEEL)] {
            let mut lamp = Trim::new(0, at - recipe.bodies[0].at, Vec3::splat(half), color);
            lamp.round = true;
            if color == STEEL {
                // The rim behind it.
                lamp.at -= back * 1.1;
            }
            recipe.trims.push(lamp);
        }
    }
    // The beam that the lamps hang on, with checkers.
    let root = recipe.bodies[0].at;
    let turn = Quat::from_mat3(&Mat3::from_cols(across, Vec3::Y, across.cross(Vec3::Y)));
    let middle = Vec3::new(start.at.x, GANTRY, start.at.y) - root;
    let mut bar = |side: f32, y: f32, half: Vec3, color: u8| {
        let mut trim = Trim::new(0, middle + across * side + Vec3::Y * y, half, color);
        trim.turn = turn;
        recipe.trims.push(trim);
    };
    bar(0.0, 0.12, Vec3::new(POST, 0.74, 0.16), RUBBER);
    for k in 0..24 {
        let side = ((k as f32 + 0.5) / 12.0 - 1.0) * POST;
        let y = if k % 2 == 0 { 0.74 } else { 0.5 };
        bar(side, y, Vec3::new(POST / 24.0, 0.12, 0.17), PALE);
    }
    let beam = recipe.trims[lamps..].to_vec();
    let mut racers = Vec::new();
    // The player starts last.
    let slots = [3, 0, 1, 2];
    for (order, slot) in slots.into_iter().enumerate() {
        let gone = -FRONT - ROW * slot as f32;
        let station = track.on(0, (gone / track.step) as isize);
        let side = if slot % 2 == 0 { LEAN } else { -LEAN };
        let (at, turn) = track.stand(station, side);
        let truck = truck::enter(&mut recipe, at, turn, order);
        let body = recipe.bodies[truck.chassis];
        let pace = match order {
            0 => 0.7,
            order => plan.pace[order - 1],
        };
        racers.push(Racer {
            place: Place {
                at: body.at,
                turn: body.turn,
                velocity: Vec3::ZERO,
                station,
                side,
                gone,
            },
            driver: Driver::new(order, pace),
            truck,
            best: gone,
            since: 0.0,
            rolled: 0.0,
            off: 0.0,
            wrong: 0.0,
            laps: 0,
            lap: 0.0,
            quickest: None,
            done: None,
        });
    }
    recipe.rig = Some(Rig::Car(Box::new(racers[0].truck.clone())));
    recipe.rivals = racers[1..]
        .iter()
        .map(|racer| racer.truck.clone())
        .collect();
    for &at in &track.cones {
        let mut cone = Body::new(Shape::Land(track::cone()), at);
        cone.density = 1.2;
        recipe.bodies.push(cone);
    }
    let mut race = Race {
        track,
        level,
        racers,
        clock: -(LAMPS as f32 + 1.0) * BEAT,
        lamps,
        beam,
        hinge: (middle - across * POST, across.cross(Vec3::Y)),
        coast: Vec3::ZERO,
        drove: false,
        stuck: 0.0,
        pushed: false,
        focus: Vec3::ZERO,
        haste: 0.0,
        rank: 3,
        note: None,
        verdict: None,
    };
    race.focus = race.look();
    (recipe, Box::new(race))
}

/// How to push the stick to drive the player's truck around well, which is what the scripts that
/// photograph the game do. `pace` is a share of the best speed.
pub fn lean(sim: &Sim, pace: f32) -> Vec2 {
    let Some(truck) = sim.car() else {
        return Vec2::ZERO;
    };
    let track = track(sim.level);
    let place = |truck: &Truck| {
        let (at, turn) = sim.pose(truck.chassis);
        let station = track.nearest(at, 0, track.stations.len());
        Place {
            at,
            turn,
            velocity: sim.velocity(truck.chassis),
            station,
            side: track.side(at, station),
            gone: station as f32 * track.step,
        }
    };
    let own = place(truck);
    let others: Vec<Place> = sim.cars().skip(1).map(place).collect();
    let line = track.stations[own.station].line;
    let to = match pass(track, &own, &others) {
        Some((side, most)) => follow(track, &own, side - line, pace.min(most)),
        None => follow(track, &own, 0.0, pace),
    };
    Vec2::new(-to.x, -to.z)
}

impl Race {
    fn say(&mut self, note: impl Into<String>, seconds: f32) {
        self.note = Some((note.into(), seconds));
    }

    fn laps(&self) -> u32 {
        PLANS[self.level % PLANS.len()].laps
    }

    /// How many are ahead of racer `k`.
    fn ahead(&self, k: usize) -> usize {
        let key = |racer: &Racer| (racer.done.unwrap_or(f32::MAX), -racer.place.gone);
        let own = key(&self.racers[k]);
        let others = self.racers.iter().enumerate();
        others
            .filter(|(other, racer)| *other != k && key(racer) < own)
            .count()
    }

    /// 1 on the grid, 0 once the race is on, and in between while it sets off.
    fn grid(&self) -> f32 {
        let grid = (1.0 - self.clock / 1.5).clamp(0.0, 1.0);
        grid * grid * (3.0 - 2.0 * grid)
    }

    /// What the eye looks at: a spot between the truck and the lane ahead of it.
    fn look(&self) -> Vec3 {
        let own = &self.racers[0].place;
        let station = self.track.stations[own.station];
        let past = (Vec2::new(own.at.x, own.at.z) - station.at).dot(station.along);
        // The stations are too far apart to go from one to the next.
        let far = (6.0 + own.speed().max(0.0) * 0.7 + past) / self.track.step;
        let spot = |by: f32| self.track.stations[self.track.on(own.station, by as isize)].at;
        let ahead = spot(far.floor()).lerp(spot(far.floor() + 1.0), far - far.floor());
        let ahead = Vec3::new(ahead.x, own.at.y, ahead.y);
        let lead = (ahead - own.at).clamp_length_max(18.0);
        // Off the lane there is nothing to see ahead but the truck.
        let lead = lead * (1.0 - self.racers[0].off).max(0.0);
        own.at + lead * (0.45 + 0.15 * self.grid()) + Vec3::Y * 0.6
    }

    /// Follows where racer `k` is. Only the lane counts, and only in order, so nobody gets on by
    /// cutting across.
    fn watch(&mut self, k: usize, field: &Field, dt: f32) {
        let (track, clock) = (self.track, self.clock);
        let length = track.length();
        let racer = &mut self.racers[k];
        let body = racer.truck.chassis;
        let ((at, turn), velocity) = (field.world.pose(body), field.world.velocity(body));
        let place = &mut racer.place;
        (place.at, place.turn, place.velocity) = (at, turn, velocity);
        let station = track.nearest(at, place.station, 5);
        let side = track.side(at, station);
        let middle = track.stations[station].at;
        let far = Vec2::new(at.x, at.z).distance(middle);
        racer.off = if far < HALF + SLOPPY {
            let count = track.stations.len() as isize;
            let by = (station as isize - place.station as isize + count * 3 / 2) % count;
            place.gone += (by - count / 2) as f32 * track.step;
            (place.station, place.side) = (station, side);
            // Going back over the line does not begin the lap again.
            if place.gone > (racer.laps + 1) as f32 * length {
                let took = clock - racer.lap;
                racer.quickest = Some(racer.quickest.map_or(took, |best| best.min(took)));
                (racer.laps, racer.lap) = (racer.laps + 1, clock);
            }
            0.0
        } else {
            racer.off + dt
        };
        racer.since += dt;
        if racer.place.gone > racer.best + 1.0 {
            racer.best = racer.place.gone;
            racer.since = 0.0;
        }
        let over = (turn * Vec3::Y).y < 0.35 && velocity.length() < 2.0;
        racer.rolled = if over { racer.rolled + dt } else { 0.0 };
        let along = track.stations[racer.place.station].along;
        let back = velocity.x * along.x + velocity.z * along.y < -2.5;
        let faces = turn * Vec3::Z;
        let back = back && faces.x * along.x + faces.z * along.y < 0.0;
        racer.wrong = if back { racer.wrong + dt } else { 0.0 };
    }

    /// Sets a truck back on the lane where it last was, or further back if another is there.
    fn rescue(&mut self, k: usize, field: &mut Field) {
        let mut station = self.racers[k].place.station;
        for _ in 0..12 {
            let spot = self
                .track
                .stand(station, self.track.stations[station].line)
                .0;
            let mut others = self.racers.iter().enumerate();
            if others.all(|(other, racer)| other == k || racer.place.at.distance(spot) > 5.5) {
                break;
            }
            station = self.track.on(station, -(3.0 / self.track.step) as isize);
        }
        let (at, turn) = self.track.stand(station, self.track.stations[station].line);
        let truck = &self.racers[k].truck;
        let frame = field.bodies[truck.chassis];
        // It began standing on the grid, a truck's height above the ground.
        let lift = truck::RADIUS - truck::seat(0).y + 0.12;
        let to = at + turn * Vec3::Y * lift;
        let turned = turn * frame.turn.inverse();
        for body in truck.bodies() {
            let part = field.bodies[body];
            field
                .world
                .place(body, to + turned * (part.at - frame.at), turned * part.turn);
        }
        if k == 0 {
            self.stuck = 0.0;
        }
        let racer = &mut self.racers[k];
        (racer.rolled, racer.off, racer.since, racer.wrong) = (0.0, 0.0, 0.0, 0.0);
        let count = self.track.stations.len() as isize;
        let by = (station as isize - racer.place.station as isize + count * 3 / 2) % count;
        racer.place.gone += (by - count / 2) as f32 * self.track.step;
        racer.place.station = station;
        (racer.place.at, racer.place.turn, racer.place.velocity) = (to, turn, Vec3::ZERO);
    }

    /// Ends the race for whoever went all the way.
    fn finish(&mut self) {
        let laps = self.laps();
        for racer in &mut self.racers {
            if racer.done.is_none() && racer.laps >= laps {
                racer.done = Some(self.clock);
            }
        }
        let own = &self.racers[0];
        let (Some(time), None) = (own.done, &self.verdict) else {
            return;
        };
        let quickest = own.quickest.unwrap_or(time);
        let rank = self.ahead(0);
        let text = format!("Race {}, quickest lap {}.", clock(time), clock(quickest));
        self.verdict = Some(Verdict {
            title: match rank {
                0 => "You won".into(),
                3 => "You came last".into(),
                rank => format!("You came {}", ordinal(rank)),
            },
            text: match rank {
                0 => text,
                _ => format!("{text} Win for three stars."),
            },
            stars: Some(3 - rank as u8),
            // The last one's time is no record.
            score: (rank < 3).then_some((time * 100.0).round() as u32),
        });
    }

    /// Shows the start on the lamps over the line.
    fn light(&self, field: &mut Field) {
        let lit = ((self.clock / BEAT + LAMPS as f32 + 1.0) as usize).min(LAMPS);
        for k in 0..LAMPS {
            field.trims[self.lamps + 2 * k].color = match self.clock {
                clock if clock > 4.0 => RUBBER,
                clock if clock >= 0.0 => LAMP,
                _ if k < lit => RED,
                _ => RUBBER,
            };
        }
    }

    /// Swings the beam up once the race is on, or it would hide the truck on every lap.
    fn lift(&self, field: &mut Field) {
        let share = ((self.clock - LIFT) / SWING).clamp(0.0, 1.0);
        let share = share * share * (3.0 - 2.0 * share);
        let (hinge, axis) = self.hinge;
        let turn = Quat::from_axis_angle(axis, share * FRAC_PI_2);
        for (trim, rest) in field.trims[self.lamps..].iter_mut().zip(&self.beam) {
            trim.at = hinge + turn * (rest.at - hinge);
            trim.turn = turn * rest.turn;
        }
    }

    /// Tells the player what matters now.
    fn tell(&mut self, before: f32) {
        let own = &self.racers[0];
        let (lap, rank) = (own.laps, self.ahead(0));
        let last = self.laps() > 1 && lap + 1 == self.laps();
        let fresh = own.lap == self.clock && lap > 0;
        let took = own.quickest;
        if before < 0.0 && self.clock >= 0.0 {
            self.say("Go!", 1.2);
        } else if fresh && self.verdict.is_none() {
            let took = took.map(clock).unwrap_or_default();
            self.say(
                match last {
                    true => "Last lap".to_owned(),
                    false => format!("Lap {}, best {took}", lap + 1),
                },
                2.4,
            );
        } else if rank != self.rank && self.clock > 2.0 && self.note.is_none() {
            let up = rank < self.rank;
            self.say(
                match up {
                    true => format!("Up to {}", ordinal(rank)),
                    false => format!("Down to {}", ordinal(rank)),
                },
                1.4,
            );
        }
        if self.clock <= 2.0 || self.note.is_some() {
            self.rank = rank;
        }
    }
}

impl Game for Race {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        let before = self.clock;
        self.clock += dt;
        if let Some((_, left)) = &mut self.note {
            *left -= dt;
            if *left < 0.0 {
                self.note = None;
            }
        }
        for k in 0..self.racers.len() {
            let speed = self.racers[k].place.velocity;
            self.watch(k, field, dt);
            if k == 0 {
                // The hand feels a hard landing and a hit.
                let jolt = (self.racers[0].place.velocity - speed).length();
                if jolt > 2.2 {
                    field.thump(jolt / 9.0);
                }
            }
        }
        if self.clock >= 0.0 {
            self.finish();
        }
        let stands = self.pushed && self.racers[0].place.velocity.length() < 0.7;
        self.stuck = if stands { self.stuck + dt } else { 0.0 };
        for k in 0..self.racers.len() {
            let racer = &self.racers[k];
            // A driver that is not the player gives up on a place sooner.
            let rival = k > 0 || racer.done.is_some();
            let lost = match rival {
                true => self.clock > 0.0 && racer.since > LOST,
                false => self.stuck > HELD,
            };
            let off = racer.off > if rival { 1.5 } else { ASTRAY };
            if racer.rolled > ROLLED || off || lost || racer.place.at.y < -3.0 {
                self.rescue(k, field);
            }
        }
        let places: Vec<Place> = self.racers.iter().map(|racer| racer.place).collect();
        for (k, racer) in self.racers.iter_mut().enumerate() {
            let over = racer.done.is_some();
            if k == 0 && !over {
                continue;
            }
            let others: Vec<Place> = places
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != k)
                .map(|(_, place)| *place)
                .collect();
            let to = match self.clock {
                clock if clock < 0.0 => Vec3::ZERO,
                _ => racer.driver.drive(self.track, &racer.place, &others, dt),
            };
            match k {
                0 => self.coast = to,
                k => field.world.urge(k - 1, to),
            }
        }
        self.light(field);
        self.lift(field);
        self.tell(before);
        self.focus = self.look();
        let speed = self.racers[0].place.velocity.length();
        self.haste += (speed - self.haste) * (dt * 1.2).min(1.0);
    }

    fn drives(&mut self, stick: Vec3) -> Vec3 {
        if self.clock < 0.0 {
            return Vec3::ZERO;
        }
        self.drove |= stick.z > 0.3;
        self.pushed = stick.length() > 0.3;
        match self.racers[0].done {
            Some(_) => self.coast,
            None => stick,
        }
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        if self.clock < 0.0 {
            return Vec::new();
        }
        let own = &self.racers[0];
        let mut key = Key::new(RETURN, "Put back on track");
        key.main = own.off > 0.5 || own.rolled > 0.2 || self.stuck > 0.8;
        vec![vec![key]]
    }

    fn strike(&mut self, _key: usize, field: &mut Field) {
        if self.racers[0].done.is_none() {
            self.rescue(0, field);
        }
    }

    fn view(&self) -> (Vec3, f32) {
        // On the grid it stands back, so that the lamps are clear of the hint. At speed it
        // stands back to show more of what comes.
        (self.focus, 0.66 + 0.2 * self.grid() + 0.006 * self.haste)
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            pitch: 0.4,
            ..Orbit::default()
        }
    }

    fn hud(&self) -> Hud {
        let own = &self.racers[0];
        let laps = self.laps();
        let time = own.done.unwrap_or(self.clock).max(0.0);
        let hint = if own.wrong > 0.7 {
            Some("Wrong way. Turn around.".to_owned())
        } else if own.off > 0.5 {
            Some("Off the track. Go back to where you left it.".into())
        } else if self.clock < 0.0 || !self.drove {
            Some("Push the stick up to drive, and to a side to steer.".into())
        } else {
            self.note.as_ref().map(|(note, _)| note.clone())
        };
        Hud {
            facts: vec![
                (
                    "Place",
                    format!("{}/{}", self.ahead(0) + 1, self.racers.len()),
                ),
                ("Lap", format!("{}/{laps}", (own.laps + 1).min(laps))),
                ("Time", clock(time)),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
