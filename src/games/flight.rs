//! Flight: Space with depth. The eye follows a ship that flies any way between two planets,
//! shoots rocks to pieces and brings the gold that comes out to the planet that asks for it.
//!
//! A ship is told where to head, and the engine turns and moves it there. So what it bumps into
//! shows.

use std::collections::VecDeque;

use bevy::math::{EulerRot, Quat, Vec2, Vec3};

use super::{
    Field, Game, Halo, Hud, Reach, Shine, Sight, Sign, Streak, Verdict,
    space::{
        self, Bit, FIRE, Flash, KINDS, PRICE, SAUCER, WHITE, YELLOW, bricks, random_turn, take,
    },
};
use crate::{
    camera::Orbit,
    scene::{
        Body, Dice, GLOW, KEG, ORE, PALE, PINK, RED, ROCK, RUBBER, RUBBLE, Recipe, STEEL, Shape,
    },
};

/// How far from the middle a ship gets before it turns back.
const RANGE: f32 = 46.0;
/// Where bodies wait that are not in play.
const DOCK: Vec3 = Vec3::new(0.0, -500.0, 0.0);

/// How fast a ship flies while the player steers and while not, in m/s.
const CRUISE: f32 = 12.5;
const DRIFT: f32 = 7.0;
/// How fast it turns to a side and up or down, in radians a second, and how steep it gets.
const TURN: f32 = 1.75;
const CLIMB: f32 = 1.35;
const STEEP: f32 = 1.2;
/// How far it leans into a turn for each radian a second of it.
const BANK: f32 = 0.5;
/// A knock that changes a ship's speed by this much breaks it, in m/s.
const HARD: f32 = 7.5;
const SHIPS: u32 = 3;
/// How long a new ship cannot break, in seconds.
const SAFE: f32 = 2.5;
/// Seconds between shots, how fast and how long they fly, and how far off its nose a ship aims,
/// in radians.
const RELOAD: f32 = 0.22;
const SHOT: f32 = 46.0;
const REACH: f32 = 0.95;
const AIM: f32 = 0.17;
/// How hard planets pull at their surface, in m/s².
const PULL: f32 = 3.0;
/// Their air pushes back what comes this near, in meters, so hard for each meter.
const AIR: f32 = 3.5;
const LIFT: f32 = 14.0;
/// How near to a planet a ship begins to steer clear of it, in meters.
const SHY: f32 = 11.0;
/// How near to a planet gold is handed over.
const PORT: f32 = 7.0;

/// How far rocks reach, big ones first, and how many of each there are to go round.
const SIZES: [f32; 2] = [2.3, 1.25];
const STOCK: [usize; 2] = [12, 34];

const GREEN: u32 = 0x9d_ff_5a;
const GOLD: u32 = 0xff_d2_4a;
const ORANGE: u32 = 0xff_9a_5c;
const VIOLET: u32 = 0xff_a8_f4;

struct Planet {
    at: Vec3,
    radius: f32,
}

struct Ship {
    body: usize,
    /// Until the next one comes, if this one is lost.
    away: f32,
    at: Vec3,
    /// Where it heads: how far to the left of -z, and how far up.
    yaw: f32,
    pitch: f32,
    /// How fast both change.
    rates: Vec2,
    nose: Vec3,
    velocity: Vec3,
    /// What it was told to do: right and up, up to 1.
    lean: Vec2,
    reload: f32,
    safe: f32,
    /// On its way back from the edge.
    back: bool,
    trail: VecDeque<Vec3>,
    color: [f32; 3],
}

impl Ship {
    fn flies(&self) -> bool {
        self.away <= 0.0
    }

    /// How an eye that looks where it heads is turned.
    fn heading(&self) -> Quat {
        heading(self.yaw, self.pitch)
    }

    /// How to steer clear of a planet close ahead, the more the closer it is.
    fn shy(&self, planets: &[Planet]) -> Vec2 {
        let turns = planets.iter().map(|planet| {
            let to = self.heading().inverse() * (planet.at - self.at);
            let gap = to.length() - planet.radius;
            let ahead = -to.z / to.length().max(0.1);
            // Over the top, if it is dead ahead.
            let away = (-to.truncate()).normalize_or(Vec2::Y);
            away * (1.0 - gap / SHY).clamp(0.0, 1.0) * (ahead * 6.0).clamp(0.0, 3.5)
        });
        turns.sum()
    }

    /// How to steer toward `to`.
    fn toward(&self, to: Vec3) -> Vec2 {
        let to = (to - self.at).normalize_or(Vec3::NEG_Z);
        // It cannot loop, so what is behind it is to a side.
        let round = Vec2::from_angle(self.yaw).angle_to(Vec2::from_angle((-to.x).atan2(-to.z)));
        let up = to.y.asin().clamp(-STEEP, STEEP) - self.pitch;
        (Vec2::new(-round, up) * 3.0).clamp_length_max(1.0)
    }
}

struct Rock {
    body: usize,
    size: usize,
    /// Hits it takes.
    left: u32,
    gold: bool,
    live: bool,
}

struct Shot {
    bit: Bit,
    own: bool,
}

struct Saucer {
    body: usize,
    /// Until it comes, if it is away.
    away: f32,
    left: u32,
    gold: u32,
    age: f32,
    at: Vec3,
}

struct Comet {
    body: usize,
    /// Until it comes.
    away: f32,
    from: Vec3,
    velocity: Vec3,
    at: Vec3,
    flies: bool,
    /// What is left of the light of its tail.
    light: f32,
}

struct Flight {
    planets: [Planet; 2],
    /// Which planet asks for gold.
    wants: usize,
    /// The player's, and one that flies itself.
    ships: [Ship; 2],
    rocks: Vec<Rock>,
    bits: Vec<Bit>,
    gold: Vec<Bit>,
    shots: Vec<Shot>,
    saucer: Saucer,
    comet: Comet,
    flashes: Vec<Flash>,
    signs: Vec<Sign>,
    /// The rock that is pointed out.
    prey: Option<usize>,
    /// Whether a finger steers.
    held: bool,
    /// Where the eye heads. It follows the ship a little later.
    eye: Vec2,
    wave: u32,
    /// Until the next wave comes.
    lull: f32,
    points: u32,
    carried: u32,
    lives: u32,
    flown: bool,
    caught: bool,
    note: Option<(String, f32)>,
    clock: f32,
    dice: Dice,
    verdict: Option<Verdict>,
}

fn heading(yaw: f32, pitch: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)
}

/// How a ship's body is turned that heads there: its nose is along y and its top along z.
fn posture(yaw: f32, pitch: f32) -> Quat {
    heading(yaw, pitch) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

/// How fast to turn from `now` to `goal`.
fn swing(now: Quat, goal: Quat, haste: f32) -> Vec3 {
    let (axis, angle) = (goal * now.inverse()).to_axis_angle();
    let angle = if angle > std::f32::consts::PI {
        angle - std::f32::consts::TAU
    } else {
        angle
    };
    (axis * angle * haste).clamp_length_max(14.0)
}

pub fn build() -> (Recipe, Box<dyn Game>) {
    let mut recipe = Recipe::default();
    let planets = [
        Planet {
            at: Vec3::new(-10.0, 2.0, -9.0),
            radius: 8.0,
        },
        Planet {
            at: Vec3::new(15.0, 13.0, -25.0),
            radius: 5.5,
        },
    ];
    for (kind, planet) in planets.iter().enumerate() {
        let globe = Shape::Globe(kind as u8, planet.radius);
        recipe.bodies.push(Body::wall(globe, planet.at));
    }
    let mut ship = |own: bool| {
        let mut hull = Body::new(
            Shape::Cuboid(Vec3::new(0.32, 0.85, 0.2)),
            DOCK + Vec3::new(if own { -8.0 } else { 8.0 }, 20.0, 0.0),
        );
        hull.color = if own { RUBBER } else { PALE };
        hull.afloat = true;
        hull.roams = true;
        hull.density = 1.2;
        hull.bounce = Some(0.35);
        recipe.bodies.push(hull);
        let body = recipe.bodies.len() - 1;
        if own {
            bricks(&mut recipe, body, PALE, [0, RED], KEG);
        } else {
            bricks(&mut recipe, body, RED, [RED, STEEL], RED);
        }
        Ship {
            body,
            away: if own { 0.05 } else { 2.0 },
            at: Vec3::Z * 36.0,
            yaw: 0.0,
            pitch: 0.0,
            rates: Vec2::ZERO,
            nose: Vec3::NEG_Z,
            velocity: Vec3::ZERO,
            lean: Vec2::ZERO,
            reload: 0.0,
            safe: 0.0,
            back: false,
            trail: VecDeque::new(),
            color: if own {
                [0.35, 0.5, 1.5]
            } else {
                [1.5, 0.42, 0.42]
            },
        }
    };
    let ships = [ship(true), ship(false)];
    let mut spare = 0;
    let mut store = |shape: Shape, color: u8, density: f32| {
        spare += 1;
        let mut body = Body::new(shape, DOCK + Vec3::new(6.0 * spare as f32, -40.0, 0.0));
        body.color = color;
        body.afloat = true;
        body.roams = true;
        body.density = density;
        body.bounce = Some(0.5);
        recipe.bodies.push(body);
        recipe.bodies.len() - 1
    };
    let mut rocks = Vec::new();
    for (size, count) in STOCK.into_iter().enumerate() {
        for k in 0..count {
            let kind = (k % usize::from(KINDS)) as u8;
            rocks.push(Rock {
                body: store(Shape::Rock(kind, SIZES[size]), ROCK, 1.0),
                size,
                left: 0,
                gold: false,
                live: false,
            });
        }
    }
    let mut bits = |count: usize, shape: Shape, color: u8, density: f32| -> Vec<Bit> {
        let all = 0..count;
        all.map(|_| Bit {
            body: store(shape, color, density),
            left: 0.0,
        })
        .collect()
    };
    let rubble = Shape::Cuboid(Vec3::new(0.26, 0.2, 0.2));
    let rubble = bits(44, rubble, RUBBLE, 0.2);
    let gold = Shape::Cuboid(Vec3::new(0.55, 0.32, 0.3));
    let gold = bits(16, gold, ORE, 0.1);
    let shots = bits(16, Shape::Ball(0.15), GLOW, 0.6).into_iter();
    let shots = shots.map(|bit| Shot { bit, own: false }).collect();
    let saucer = store(Shape::Cuboid(Vec3::new(1.9, 0.4, 1.0)), PINK, 0.5);
    let comet = store(Shape::Ball(1.0), GLOW, 9.0);
    space::dome(&mut recipe, saucer, 2.0);
    let game = Flight {
        planets,
        wants: 1,
        ships,
        rocks,
        bits: rubble,
        gold,
        shots,
        saucer: Saucer {
            body: saucer,
            away: 9.0,
            left: 0,
            gold: 0,
            age: 0.0,
            at: DOCK,
        },
        comet: Comet {
            body: comet,
            away: 15.0,
            from: DOCK,
            velocity: Vec3::ZERO,
            at: DOCK,
            flies: false,
            light: 0.0,
        },
        flashes: Vec::new(),
        signs: Vec::new(),
        prey: None,
        held: false,
        eye: Vec2::ZERO,
        wave: 0,
        lull: 0.1,
        points: 0,
        carried: 0,
        lives: SHIPS,
        flown: false,
        caught: false,
        note: None,
        clock: 0.0,
        dice: Dice(0x02F6_E2B1),
        verdict: None,
    };
    (recipe, Box::new(game))
}

/// A direction, any as likely as another.
fn anywhere(dice: &mut Dice) -> Vec3 {
    let up = dice.spread(1.0);
    let side = Vec2::from_angle(dice.spread(std::f32::consts::PI)) * (1.0 - up * up).sqrt();
    Vec3::new(side.x, up, side.y)
}

/// How near a point gets to `middle` on its way from `from` to `to`.
fn passes(from: Vec3, to: Vec3, middle: Vec3) -> f32 {
    let way = to - from;
    let share = (middle - from).dot(way) / way.length_squared().max(1e-6);
    (from + way * share.clamp(0.0, 1.0)).distance(middle)
}

impl Flight {
    fn say(&mut self, note: impl Into<String>) {
        self.note = Some((note.into(), 2.8));
    }

    fn flash(&mut self, at: Vec3, size: f32, life: f32, color: [f32; 3]) {
        self.flashes.push(Flash {
            at,
            size,
            age: 0.0,
            life,
            color,
        });
    }

    /// Puts a body where nothing sees it.
    fn park(&self, field: &mut Field, body: usize) {
        let spot = field.bodies[body].at;
        field.world.place(body, spot, Quat::IDENTITY);
    }

    /// How the air of the planets pushes out what is at `at` and reaches `size` far, in m/s².
    fn air(&self, at: Vec3, size: f32) -> Vec3 {
        let push = self.planets.iter().map(|planet| {
            let out = at - planet.at;
            let depth = planet.radius + AIR + size - out.length();
            out.normalize_or(Vec3::Y) * depth.max(0.0) * LIFT
        });
        push.sum()
    }

    /// Lets the planets and the edge act on a body that drifts, at `least` to `most` m/s.
    fn drift(
        &self,
        field: &mut Field,
        body: usize,
        dt: f32,
        gravity: f32,
        [least, most]: [f32; 2],
    ) {
        let at = field.at(body);
        let mut velocity = field.world.velocity(body) + self.air(at, 0.5) * dt;
        for planet in &self.planets {
            let to = planet.at - at;
            let far = to.length().max(planet.radius);
            let strength = planet.radius * planet.radius * PULL * gravity / 9.8;
            velocity += to * strength / (far * far * far) * dt;
        }
        if at.length() > RANGE {
            velocity -= at.normalize_or(Vec3::Y) * 5.0 * dt;
        }
        let speed = velocity.length();
        if speed < least {
            velocity += velocity.normalize_or(Vec3::X) * 1.2 * dt;
        }
        field.world.push(body, velocity.clamp_length_max(most));
    }

    /// A place for a rock that is clear of the planets and the ships.
    fn spot(&mut self, ahead: bool) -> Vec3 {
        let ship = &self.ships[0];
        let (from, nose) = (ship.at, ship.nose);
        let mut at = Vec3::ZERO;
        for _ in 0..24 {
            let out = anywhere(&mut self.dice);
            at = if ahead {
                from + nose * 27.0 + out * 9.0
            } else {
                out * (14.0 + self.dice.unit() * 26.0)
            };
            let clear = self
                .planets
                .iter()
                .all(|planet| planet.at.distance(at) > planet.radius + AIR + 3.0);
            let far = self.ships.iter().all(|ship| ship.at.distance(at) > 17.0);
            if clear && far && at.length() < RANGE {
                break;
            }
        }
        at
    }

    fn launch_rock(
        &mut self,
        field: &mut Field,
        size: usize,
        at: Vec3,
        velocity: Vec3,
        gold: bool,
    ) {
        let pick = self.dice.unit();
        let free: Vec<usize> = (0..self.rocks.len())
            .filter(|&k| self.rocks[k].size == size && !self.rocks[k].live)
            .collect();
        let Some(&k) = free.get((pick * free.len() as f32) as usize) else {
            return;
        };
        let rock = &mut self.rocks[k];
        rock.live = true;
        rock.gold = gold;
        rock.left = if size == 0 { 2 } else { 1 };
        field.bodies[rock.body].color = if gold { ORE } else { ROCK };
        let turn = random_turn(&mut self.dice);
        field.world.place(rock.body, at, turn);
        field.world.push(rock.body, velocity);
        let rate = anywhere(&mut self.dice) * (0.4 + self.dice.unit());
        field.world.spin(rock.body, rate);
    }

    fn next_wave(&mut self, field: &mut Field) {
        self.wave += 1;
        let big = (5 + self.wave as usize).min(STOCK[0] - 1);
        let small = (4 + self.wave as usize * 2).min(14);
        for k in 0..big + small {
            // Some come into view, so that the player need not search for the first.
            let at = self.spot(k % 4 == 0);
            let speed = 1.2 + self.dice.unit() * (1.4 + 0.2 * self.wave.min(8) as f32);
            let velocity = anywhere(&mut self.dice) * speed;
            let size = usize::from(k >= big);
            self.launch_rock(field, size, at, velocity, k % 5 < 2);
        }
        if self.wave > 1 {
            self.say(format!("Wave {}", self.wave));
        }
    }

    /// Lets a piece of gold go.
    fn spill(&mut self, field: &mut Field, at: Vec3, velocity: Vec3) {
        if let Some(piece) = take(&mut self.gold, 26.0) {
            let turn = random_turn(&mut self.dice);
            field.world.place(piece, at, turn);
            field.world.push(piece, velocity);
            field.world.spin(piece, Vec3::new(1.0, 2.0, 1.4));
        }
    }

    /// Throws pieces every way.
    fn burst(&mut self, field: &mut Field, at: Vec3, velocity: Vec3, reach: f32, colors: &[u8]) {
        for &color in colors {
            let life = 1.6 + self.dice.unit() * 1.6;
            let Some(piece) = take(&mut self.bits, life) else {
                return;
            };
            field.bodies[piece].color = color;
            let out = anywhere(&mut self.dice);
            let turn = random_turn(&mut self.dice);
            field.world.place(piece, at + out * reach, turn);
            let speed = 4.0 + self.dice.unit() * 7.0;
            field.world.push(piece, velocity * 0.5 + out * speed);
            field.world.spin(piece, anywhere(&mut self.dice) * 9.0);
        }
    }

    /// Breaks a rock to pieces that fly on as it did.
    fn shatter(&mut self, field: &mut Field, k: usize, blow: Vec3) {
        let Rock {
            body, size, gold, ..
        } = self.rocks[k];
        let at = field.at(body);
        let velocity = field.world.velocity(body);
        self.rocks[k].live = false;
        self.park(field, body);
        let reach = SIZES[size];
        if size == 0 {
            // Off to the sides, out of the way of the ship that shot it.
            let along = blow.normalize_or(Vec3::Z);
            let (right, up) = along.any_orthonormal_pair();
            let start = self.dice.spread(3.0);
            for part in 0..3 {
                let way = Vec2::from_angle(start + part as f32 * 2.09);
                let out = right * way.x + up * way.y;
                let speed = 2.6 + self.dice.unit() * 1.6;
                let velocity = velocity + out * speed + along * 1.5;
                self.launch_rock(field, 1, at + out * reach * 0.75, velocity, gold);
            }
        } else if gold {
            let velocity = velocity * 0.3 + anywhere(&mut self.dice) * 0.6;
            self.spill(field, at, velocity);
        }
        let colors = [RUBBLE; 8];
        let colors = &colors[..if size == 0 { 8 } else { 5 }];
        self.burst(field, at, velocity, reach * 0.6, colors);
        self.flash(at, reach * 2.6, 0.42, WHITE);
        self.flash(at, reach * 1.6, 0.7, FIRE);
    }

    /// What the ship that flies itself does: it goes after rocks and keeps off them.
    fn pilot(&self, field: &Field) -> Vec2 {
        let [own, ship] = &self.ships;
        let rocks = self.rocks.iter().filter(|rock| rock.live);
        let near = rocks
            .map(|rock| (field.at(rock.body), field.world.velocity(rock.body)))
            .min_by(|a, b| {
                let cost = |at: Vec3| at.distance(ship.at) - 0.5 * at.distance(own.at);
                cost(a.0).total_cmp(&cost(b.0))
            });
        let Some((rock, velocity)) = near else {
            return ship.toward(Vec3::ZERO) * 0.5;
        };
        let far = ship.at.distance(rock);
        if far < 9.0 {
            return -ship.toward(rock);
        }
        ship.toward(rock + velocity * (far / SHOT))
    }

    /// Sends a new ship from the edge toward the middle, where the fewest rocks are.
    fn launch(&mut self, field: &mut Field, who: usize) {
        let other = &self.ships[1 - who];
        let room = |at: Vec3| {
            let rocks = self.rocks.iter().filter(|rock| rock.live);
            let near = rocks.map(|rock| field.at(rock.body).distance(at));
            let near = near.fold(f32::INFINITY, f32::min);
            near.min(if other.flies() {
                other.at.distance(at)
            } else {
                f32::INFINITY
            })
        };
        let first = Vec3::new(0.0, 1.0, 36.0);
        let at = if who == 0 && self.lives == SHIPS {
            first
        } else {
            let all = (0..12)
                .map(|k| Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_6) * first);
            all.max_by(|a, b| room(*a).total_cmp(&room(*b)))
                .unwrap_or(first)
        };
        let ship = &mut self.ships[who];
        ship.away = 0.0;
        ship.at = at;
        ship.yaw = at.x.atan2(at.z);
        ship.pitch = 0.0;
        ship.rates = Vec2::ZERO;
        ship.lean = Vec2::ZERO;
        ship.safe = SAFE;
        ship.back = false;
        ship.nose = ship.heading() * Vec3::NEG_Z;
        ship.velocity = ship.nose * DRIFT;
        field
            .world
            .place(ship.body, at, posture(ship.yaw, ship.pitch));
        field.world.push(ship.body, ship.velocity);
        if who == 0 {
            self.eye = Vec2::new(ship.yaw, ship.pitch);
        }
    }

    fn lose(&mut self, field: &mut Field, who: usize) {
        let Ship {
            at, velocity, body, ..
        } = self.ships[who];
        self.flash(at, 6.0, 0.6, WHITE);
        self.flash(at, 3.8, 1.1, FIRE);
        let colors = [PALE, RED, RUBBER, STEEL, PALE, RED, STEEL, PALE];
        self.burst(field, at, velocity, 0.6, &colors);
        self.park(field, body);
        let ship = &mut self.ships[who];
        ship.away = if who == 0 { 1.6 } else { 7.0 };
        ship.trail.clear();
        if who == 1 {
            return;
        }
        self.lives -= 1;
        let lost = std::mem::take(&mut self.carried);
        if self.lives == 0 {
            self.verdict = Some(Verdict {
                title: match self.points {
                    1 => "One point".into(),
                    k => format!("{k} points"),
                },
                text: match self.wave {
                    1 => "Your last ship broke in the first wave.".into(),
                    k => format!("Your last ship broke in wave {k}."),
                },
                stars: None,
                score: Some(self.points),
            });
        } else if lost > 0 {
            self.say(format!("Ship lost, and {lost} gold with it"));
        } else {
            self.say("Too hard! Ships survive only gentle bumps.");
        }
    }

    fn fly(&mut self, field: &mut Field, who: usize, dt: f32) {
        let over = self.verdict.is_some();
        if !self.ships[who].flies() {
            self.ships[who].away -= dt;
            if self.ships[who].flies() {
                if over && who == 0 {
                    self.ships[who].away = f32::INFINITY;
                } else {
                    self.launch(field, who);
                }
            }
            return;
        }
        let ship = &mut self.ships[who];
        let (at, turn) = field.world.pose(ship.body);
        let velocity = field.world.velocity(ship.body);
        let knock = velocity.distance(ship.velocity);
        ship.at = at;
        ship.nose = turn * Vec3::Y;
        ship.velocity = velocity;
        if knock > HARD && ship.safe <= 0.0 {
            return self.lose(field, who);
        }
        let steers = who == 1 || self.held;
        let lean = if who == 0 {
            self.ships[0].lean
        } else {
            self.pilot(field)
        };
        let air = self.air(at, 0.0);
        let ship = &mut self.ships[who];
        // One that already heads home is left to its pilot, or it would turn back over and over.
        let turned = !ship.back && at.length() > RANGE && ship.nose.dot(at) > 0.0;
        if turned {
            ship.back = true;
        } else if ship.back && (at.length() < RANGE * 0.8 || ship.nose.dot(-at.normalize()) > 0.8) {
            ship.back = false;
        }
        let lean = if ship.back {
            ship.toward(Vec3::ZERO)
        } else {
            lean
        };
        let lean = (lean + ship.shy(&self.planets)).clamp_length_max(1.0);
        let want = Vec2::new(-lean.x * TURN, lean.y * CLIMB);
        ship.rates += (want - ship.rates) * (dt * 7.0).min(1.0);
        ship.yaw += ship.rates.x * dt;
        ship.pitch = (ship.pitch + ship.rates.y * dt).clamp(-STEEP, STEEP);
        if !steers {
            // Left alone, it levels out.
            ship.pitch -= ship.pitch * (dt * 0.6).min(1.0);
        }
        let goal = posture(ship.yaw, ship.pitch);
        field.world.spin(ship.body, swing(turn, goal, 12.0));
        let speed = match who {
            _ if ship.back => CRUISE,
            0 if self.held => CRUISE,
            0 => DRIFT,
            _ => CRUISE * 0.7,
        };
        let gain = (ship.nose * speed - ship.velocity) * (dt * 3.2).min(1.0);
        ship.velocity += gain + air * dt;
        field.world.push(ship.body, ship.velocity);
        ship.safe -= dt;
        ship.reload -= dt;
        let tail = at - ship.nose;
        let last = ship.trail.back();
        if last.is_none_or(|last| last.distance(tail) > 0.5) {
            ship.trail.push_back(tail);
        }
        if ship.trail.len() > if who == 0 { 12 } else { 26 } {
            ship.trail.pop_front();
        }
        let ready = ship.reload <= 0.0;
        if turned && who == 0 {
            self.say("Nothing out there. Turning back.");
        }
        if ready && let Some(way) = self.target(field, who) {
            self.fire(field, who, way);
        }
    }

    /// Which way to shoot at what is nearly ahead, a little before it, for it moves.
    fn target(&self, field: &Field, who: usize) -> Option<Vec3> {
        let ship = &self.ships[who];
        let own = ship.velocity * 0.4;
        let rocks = self.rocks.iter().filter(|rock| rock.live);
        rocks
            .map(|rock| rock.body)
            .chain((self.saucer.away <= 0.0).then_some(self.saucer.body))
            .filter_map(|body| {
                let at = field.at(body);
                let far = at.distance(ship.at);
                let to = at + (field.world.velocity(body) - own) * (far / SHOT) - ship.at;
                let off = ship.nose.angle_between(to);
                let hidden = self
                    .planets
                    .iter()
                    .any(|planet| passes(ship.at, at, planet.at) < planet.radius);
                // Near by, a rock fills more of the view.
                let wide = AIM + (1.5 / far).atan() * 0.6;
                (off < wide && far < SHOT * REACH * 0.9 && !hidden).then_some((off, to))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, to)| to.normalize())
    }

    fn fire(&mut self, field: &mut Field, who: usize, way: Vec3) {
        let Some(shot) = self.shots.iter_mut().find(|shot| shot.bit.left <= 0.0) else {
            return;
        };
        let ship = &mut self.ships[who];
        ship.reload = if who == 0 { RELOAD } else { 1.1 };
        let from = ship.at + ship.nose * 1.5;
        shot.bit.left = REACH;
        shot.own = who == 0;
        field.world.place(shot.bit.body, from, Quat::IDENTITY);
        field
            .world
            .push(shot.bit.body, way * SHOT + ship.velocity * 0.4);
        self.flash(from, 0.7, 0.1, YELLOW);
    }

    /// Finds what the shots hit.
    fn hits(&mut self, field: &mut Field, dt: f32) {
        for k in 0..self.shots.len() {
            let Shot { bit, own } = &mut self.shots[k];
            if bit.left <= 0.0 {
                continue;
            }
            bit.left -= dt;
            let (body, own, spent) = (bit.body, *own, bit.left <= 0.0);
            let at = field.at(body);
            let blow = field.world.velocity(body);
            // It goes most of a meter in a step.
            let from = at - blow * dt;
            let near = |other: usize, reach: f32| passes(from, at, field.at(other)) < reach;
            let rock = self
                .rocks
                .iter()
                .position(|rock| rock.live && near(rock.body, SIZES[rock.size] + 0.35));
            let saucer = self.saucer.away <= 0.0 && near(self.saucer.body, 2.6);
            let ground = self
                .planets
                .iter()
                .any(|planet| planet.at.distance(at) < planet.radius + 0.3);
            if spent || ground || rock.is_some() || saucer {
                self.shots[k].bit.left = 0.0;
                self.park(field, body);
            }
            if let Some(rock) = rock {
                self.rocks[rock].left -= 1;
                if self.rocks[rock].left == 0 {
                    if own {
                        self.points += if self.rocks[rock].size == 0 { 1 } else { 2 };
                    }
                    self.shatter(field, rock, blow);
                } else {
                    let hit = self.rocks[rock].body;
                    let velocity = field.world.velocity(hit) + blow * 0.02;
                    field.world.push(hit, velocity);
                    self.flash(at, 1.8, 0.2, YELLOW);
                }
            } else if saucer {
                self.saucer.left = self.saucer.left.saturating_sub(1);
                self.flash(at, 2.4, 0.25, [2.2, 0.8, 2.2]);
                if self.saucer.left == 0 {
                    self.down(field, own);
                }
            }
        }
    }

    /// The saucer falls apart and gives back what it took.
    fn down(&mut self, field: &mut Field, own: bool) {
        let at = self.saucer.at;
        if own {
            self.points += SAUCER;
            self.say(format!("Saucer down! {SAUCER} points"));
        }
        for _ in 0..2 + std::mem::take(&mut self.saucer.gold) {
            let out = anywhere(&mut self.dice);
            self.spill(field, at + out * 1.4, out * 1.5);
        }
        self.burst(field, at, Vec3::ZERO, 1.2, &[PINK, PALE, PINK, PALE, PINK]);
        self.flash(at, 7.0, 0.6, [2.6, 1.0, 2.6]);
        self.flash(at, 4.0, 1.0, FIRE);
        self.park(field, self.saucer.body);
        self.saucer.away = 18.0;
    }

    /// The saucer circles the middle for a while.
    fn hover(&mut self, field: &mut Field, dt: f32) {
        if self.saucer.away > 0.0 {
            self.saucer.away -= dt;
            if self.saucer.away <= 0.0 {
                self.saucer.left = 4;
                self.saucer.age = 0.0;
                let around = Quat::from_rotation_y(self.dice.spread(3.0));
                let at = around * Vec3::new(0.0, 4.0, RANGE + 12.0);
                self.saucer.at = at;
                field.world.place(self.saucer.body, at, Quat::IDENTITY);
            }
            return;
        }
        let saucer = &mut self.saucer;
        saucer.age += dt;
        let (at, turn) = field.world.pose(saucer.body);
        saucer.at = at;
        let leaves = saucer.age > 40.0;
        let out = at.with_y(0.0);
        let ring = if leaves { 200.0 } else { 27.0 };
        let inward = -out.normalize_or(Vec3::Z) * ((out.length() - ring) * 0.35).clamp(-5.0, 5.0);
        let round = Vec3::Y.cross(out).normalize_or(Vec3::X) * 4.0;
        let up = Vec3::Y * ((saucer.age * 0.5).sin() * 8.0 - at.y).clamp(-2.5, 2.5);
        let (body, age) = (saucer.body, saucer.age);
        let goal = inward + round + up;
        let velocity = field.world.velocity(body);
        let velocity = velocity.lerp(goal, (dt * 2.0).min(1.0)) + self.air(at, 2.0) * dt;
        field.world.push(body, velocity);
        let sway = Quat::from_rotation_z((age * 1.7).cos() * 0.14);
        field.world.spin(body, swing(turn, sway, 3.0));
        if leaves && at.length() > RANGE + 14.0 {
            self.saucer.away = 12.0 + self.dice.unit() * 8.0;
            self.park(field, body);
        }
    }

    fn blaze(&mut self, field: &mut Field, dt: f32) {
        let comet = &mut self.comet;
        comet.light = (comet.light - dt * 1.2).max(0.0);
        if comet.flies {
            comet.light = 1.0;
            comet.at = field.at(comet.body);
            // Nothing it meets turns it aside for long.
            field.world.push(comet.body, comet.velocity);
            let (at, body) = (comet.at, comet.body);
            if at.distance(comet.from) > RANGE * 2.8 {
                comet.flies = false;
                comet.away = 16.0 + self.dice.unit() * 12.0;
                self.park(field, body);
                return;
            }
            for k in 0..self.rocks.len() {
                let Rock {
                    live, size, body, ..
                } = self.rocks[k];
                if live && field.at(body).distance(at) < SIZES[size] + 1.4 {
                    self.shatter(field, k, Vec3::ZERO);
                }
            }
            return;
        }
        let waited = comet.away;
        comet.away -= dt;
        // It shines far away before it comes.
        if waited > 1.5 && comet.away <= 1.5 {
            let ship = &self.ships[0];
            let (at, nose) = (ship.at, ship.nose);
            for _ in 0..16 {
                // Across what the player sees, and not too near.
                let side = nose.any_orthonormal_vector();
                let side = Quat::from_axis_angle(nose, self.dice.spread(3.1)) * side;
                let goal = at + nose * 30.0 + side.cross(nose) * 7.0;
                let from = goal + (side + nose * 0.5).normalize() * RANGE * 1.4;
                let to = goal * 2.0 - from;
                self.comet.from = from;
                self.comet.velocity = (to - from).normalize() * 26.0;
                let clear = self
                    .planets
                    .iter()
                    .all(|planet| passes(from, to, planet.at) > planet.radius + 3.0);
                if clear {
                    break;
                }
            }
        }
        if self.comet.away <= 0.0 {
            let comet = &mut self.comet;
            comet.flies = true;
            comet.at = comet.from;
            field.world.place(comet.body, comet.from, Quat::IDENTITY);
            field.world.push(comet.body, comet.velocity);
        }
    }

    /// Gold drifts until someone takes it.
    fn collect(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        let flying = self.ships[0].flies();
        for k in 0..self.gold.len() {
            let Bit { body, left } = self.gold[k];
            if left <= 0.0 {
                continue;
            }
            self.gold[k].left -= dt;
            let at = field.at(body);
            let to = self.ships[0].at - at;
            let caught = flying && to.length() < 2.4;
            let stolen = self.saucer.away <= 0.0 && self.saucer.at.distance(at) < 3.0;
            if caught {
                self.carried += 1;
                self.flash(at, 2.4, 0.3, YELLOW);
                if !self.caught {
                    self.caught = true;
                    self.say("Gold! Take it to the planet marked in green.");
                }
            } else if stolen {
                self.saucer.gold += 1;
            } else if flying && to.length() < 11.0 {
                // The nearer the ship, the harder it draws.
                let goal = self.ships[0].velocity + to.normalize_or_zero() * 12.0;
                let velocity = field.world.velocity(body);
                let share = (dt * 40.0 / to.length().max(1.0)).min(1.0);
                field.world.push(body, velocity.lerp(goal, share));
            } else {
                self.drift(field, body, dt, gravity, [0.0, 2.0]);
            }
            if caught || stolen || self.gold[k].left <= 0.0 {
                self.gold[k].left = 0.0;
                self.park(field, body);
            }
        }
        let Planet { at, radius } = self.planets[self.wants];
        let there = self.ships[0].at.distance(at) < radius + PORT;
        if flying && there && self.carried > 0 {
            let count = std::mem::take(&mut self.carried);
            let paid = count * PRICE;
            self.points += paid;
            let ship = self.ships[0].at;
            self.flash(ship, 5.0, 0.8, YELLOW);
            self.flash(ship.lerp(at, 0.5), 7.0, 0.9, [0.8, 2.2, 0.4]);
            self.wants = 1 - self.wants;
            self.say(format!("{count} gold delivered: {paid} points"));
        }
    }

    /// Points out the nearest rock, the nearest gold, the saucer, and the planet to bring gold to.
    fn look(&mut self, field: &Field) {
        self.signs.clear();
        let ship = &self.ships[0];
        if !ship.flies() {
            return;
        }
        let far = |body: usize| field.at(body).distance(ship.at);
        let live = |k: &usize| self.rocks[*k].live;
        let near = (0..self.rocks.len())
            .filter(live)
            .min_by(|&a, &b| far(self.rocks[a].body).total_cmp(&far(self.rocks[b].body)));
        // It stays with one until another is clearly nearer.
        let kept = self.prey.filter(live).filter(|&old| {
            near.is_none_or(|new| far(self.rocks[old].body) < far(self.rocks[new].body) + 5.0)
        });
        self.prey = kept.or(near);
        let rock = self.prey.map(|k| &self.rocks[k]);
        let rock = rock.map(|rock| (rock.body, SIZES[rock.size], ORANGE));
        let gold = self.gold.iter().filter(|bit| bit.left > 0.0);
        let gold = gold
            .map(|bit| (bit.body, 0.9, GOLD))
            .min_by(|a, b| far(a.0).total_cmp(&far(b.0)));
        let saucer = (self.saucer.away <= 0.0).then_some((self.saucer.body, 2.8, VIOLET));
        let found = [rock, saucer, gold].into_iter().flatten();
        self.signs.extend(found.map(|(body, size, color)| Sign {
            at: field.at(body),
            size,
            color,
        }));
        if self.carried > 0 {
            let Planet { at, radius } = self.planets[self.wants];
            self.signs.push(Sign {
                at,
                size: radius * 1.12,
                color: GREEN,
            });
        }
    }

    /// Specks that hang in space, which show how fast the ship goes.
    fn dust(&self, shine: &mut Shine) {
        const BOX: f32 = 34.0;
        let ship = &self.ships[0];
        let middle = ship.at + heading(self.eye.x, self.eye.y) * Vec3::NEG_Z * 10.0;
        let trace = if ship.flies() {
            ship.velocity * 0.05
        } else {
            Vec3::X * 0.1
        };
        let mut dice = Dice(0x0D05_7A11);
        for _ in 0..70 {
            let spot = Vec3::new(dice.unit(), dice.unit(), dice.unit()) * BOX;
            let off = (spot - middle).rem_euclid(Vec3::splat(BOX)) - BOX / 2.0;
            let light = 1.0 - (off.length() / (BOX / 2.0)).min(1.0);
            if light > 0.0 {
                let at = middle + off;
                shine.streaks.push(Streak {
                    points: vec![(at, 0.03, light), (at - trace, 0.03, 0.0)],
                    color: [1.2, 1.1, 1.6],
                });
            }
        }
    }
}

impl Game for Flight {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        self.clock += dt;
        if let Some((_, left)) = &mut self.note {
            *left -= dt;
            if *left < 0.0 {
                self.note = None;
            }
        }
        for flash in &mut self.flashes {
            flash.age += dt;
        }
        self.flashes.retain(|flash| flash.age < flash.life);
        if self.rocks.iter().any(|rock| rock.live) {
            self.lull = 1.6;
        } else {
            self.lull -= dt;
            if self.lull <= 0.0 {
                self.next_wave(field);
            }
        }
        for k in 0..self.rocks.len() {
            if self.rocks[k].live {
                self.drift(field, self.rocks[k].body, dt, gravity, [1.0, 5.0]);
            }
        }
        for k in 0..self.bits.len() {
            let Bit { body, left } = self.bits[k];
            if left > 0.0 {
                self.bits[k].left -= dt;
                if left - dt <= 0.0 {
                    self.park(field, body);
                }
            }
        }
        for who in 0..2 {
            self.fly(field, who, dt);
        }
        self.hits(field, dt);
        self.hover(field, dt);
        self.blaze(field, dt);
        self.collect(field, dt, gravity);
        self.look(field);
        let ship = &self.ships[0];
        if ship.flies() {
            let to = Vec2::new(ship.yaw, ship.pitch);
            self.eye += (to - self.eye) * (dt * 4.0).min(1.0);
        }
    }

    fn reach(&self) -> Reach {
        if self.verdict.is_some() {
            Reach::Nowhere
        } else {
            Reach::Anywhere
        }
    }

    fn press(&mut self) {
        self.held = true;
    }

    fn aim(&mut self, by: Vec2, _yaw: f32) {
        let by = by * Vec2::new(1.0, -1.0);
        // A finger that rests flies straight on, and a small push turns a little.
        let far = ((by.length() - 6.0) / 44.0).clamp(0.0, 1.0);
        self.ships[0].lean = by.normalize_or_zero() * far;
        if far > 0.0 && !self.flown {
            self.flown = true;
            self.note = Some((
                "Arrows: orange rocks, yellow gold, pink saucer.".into(),
                5.0,
            ));
        }
    }

    fn release(&mut self, _field: &mut Field) {
        self.cancel();
    }

    fn cancel(&mut self) {
        self.held = false;
        self.ships[0].lean = Vec2::ZERO;
    }

    fn steers(&self) -> bool {
        true
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    /// Behind the ship and above it.
    fn sight(&self) -> Option<Sight> {
        let ship = &self.ships[0];
        let turn = heading(self.eye.x, self.eye.y);
        let mut at = ship.at + turn * Vec3::new(0.0, 3.3, 10.5);
        for planet in &self.planets {
            let out = at - planet.at;
            let least = planet.radius + 1.0;
            if out.length() < least {
                at = planet.at + out.normalize_or(Vec3::Y) * least;
            }
        }
        // It leans a little with the ship.
        let roll = Quat::from_rotation_z(ship.rates.x * 0.09);
        Some(Sight {
            at,
            // Down a little, which lifts the ship clear of the thumb that steers it.
            turn: turn * Quat::from_rotation_x(-0.11) * roll,
            field: 1.2,
        })
    }

    fn shown(&self, body: usize, turn: Quat) -> Quat {
        let ship = self.ships.iter().find(|ship| ship.body == body);
        ship.map_or(turn, |ship| {
            turn * Quat::from_rotation_y(-ship.rates.x * BANK)
        })
    }

    fn signs(&self) -> Vec<Sign> {
        self.signs.clone()
    }

    fn trace(&self, _gravity: f32) -> Vec<Vec3> {
        let ship = &self.ships[0];
        if !ship.flies() || self.verdict.is_some() {
            return Vec::new();
        }
        let dots = [9.0, 14.0, 20.0, 27.0];
        dots.map(|far| ship.at + ship.nose * far).to_vec()
    }

    fn shine(&self) -> Option<Shine> {
        let mut shine = Shine::default();
        self.dust(&mut shine);
        let pulse = 0.5 + 0.5 * (self.clock * 4.0).sin();
        let mut halo = |at: Vec3, size: f32, color: [f32; 3], light: f32| {
            let color = color.map(|part| part * light);
            shine.halos.push(Halo { at, size, color });
        };
        for (who, ship) in self.ships.iter().enumerate() {
            if !ship.flies() {
                continue;
            }
            let push = if who == 1 || self.held { 1.0 } else { 0.0 };
            halo(ship.at - ship.nose * 1.2, 0.75, ship.color, 1.2 + push);
            if ship.safe > 0.0 {
                halo(ship.at, 2.5, ship.color, 0.2 + 0.3 * pulse);
            }
        }
        for flash in &self.flashes {
            let age = flash.age / flash.life;
            let light = (1.0 - age) * (1.0 - age);
            let size = flash.size * (0.55 + 0.45 * age);
            halo(flash.at, size, flash.color, light);
        }
        let comet = &self.comet;
        if comet.flies {
            halo(comet.at, 6.0, YELLOW, 1.0);
            halo(comet.at, 2.6, WHITE, 2.0);
        } else if (0.0..1.5).contains(&comet.away) {
            halo(comet.from, 16.0 * (1.5 - comet.away), YELLOW, 0.8);
        }
        if self.saucer.away <= 0.0 {
            shine.near.push((self.saucer.body, 4.6, [0.7, 0.2, 0.65]));
        }
        for bit in self.gold.iter().filter(|bit| bit.left > 0.0) {
            // It blinks before it goes.
            let light = if bit.left < 5.0 { pulse } else { 1.0 };
            let color = [1.3, 0.8, 0.1].map(|part: f32| part * light);
            shine.near.push((bit.body, 2.0, color));
        }
        for shot in self.shots.iter().filter(|shot| shot.bit.left > 0.0) {
            shine.near.push((shot.bit.body, 0.7, YELLOW));
            shine.tails.push((shot.bit.body, 0.12, FIRE));
        }
        for ship in &self.ships {
            let count = ship.trail.len().max(2) as f32;
            let points = ship.trail.iter().enumerate().map(|(k, at)| {
                let share = k as f32 / (count - 1.0);
                (*at, 0.03 + 0.13 * share, share * 0.8)
            });
            shine.streaks.push(Streak {
                points: points.collect(),
                color: ship.color,
            });
        }
        if comet.light > 0.0 {
            // Thin where it began and wide behind the head.
            let points = (0..=12).map(|k| {
                let share = k as f32 / 12.0;
                let at = comet.from.lerp(comet.at, share);
                let wide = 0.2 + 1.2 * share * (1.0 - 0.45 * share.powi(6));
                (at, wide, comet.light * (0.25 + 0.75 * share))
            });
            shine.streaks.push(Streak {
                points: points.collect(),
                color: YELLOW,
            });
        }
        Some(shine)
    }

    fn hud(&self) -> Hud {
        let hint = match &self.note {
            Some((note, _)) => Some(note.clone()),
            None if !self.flown => {
                Some("Hold anywhere and drag to steer. It shoots by itself.".into())
            }
            None => None,
        };
        Hud {
            facts: vec![
                ("Points", self.points.to_string()),
                ("Gold", self.carried.to_string()),
                ("Ships", self.lives.to_string()),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
