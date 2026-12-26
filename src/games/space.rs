//! Space: fly a ship built of bricks between two planets, shoot rocks to pieces, and bring the
//! gold that comes out to the planet that asks for it.
//!
//! Everything that moves does so in the plane z = 0. Planets, launch pads and signs stand
//! behind it, so ships and rocks pass in front of them.

use std::collections::VecDeque;

use bevy::math::{Quat, Vec2, Vec3};

use super::{Field, Game, Halo, Hud, Reach, Shine, Streak, Verdict};
use crate::{
    camera::{FIELD_OF_VIEW, Orbit},
    scene::{
        BRASS, Body, Dice, GLOW, HULL, KEG, LAMP, ORE, PALE, PINK, RED, ROCK, RUBBER, RUBBLE,
        Recipe, STEEL, Shape, Trim, WOOD,
    },
};

/// Half of what the screen shows, multiplied, in square meters.
const ROOM: f32 = 174.0;
/// How far past the edge things go before they come in from the other side.
const EDGE: f32 = 1.3;
/// Where bodies wait that are not in play.
const DOCK: Vec3 = Vec3::new(0.0, -500.0, 0.0);

/// How hard a ship is driven, in m/s², and the share of its speed that it loses in a second
/// while it is and while it drifts.
const THRUST: f32 = 14.0;
const HOLD: f32 = 1.6;
const COAST: f32 = 0.45;
/// How hard planets pull, in m/s². About a third of it acts at their edge.
const PULL: f32 = 3.2;
/// A knock that changes a ship's speed by this much breaks it, in m/s.
const HARD: f32 = 6.5;
const SHIPS: u32 = 3;
/// The most that a ship leans into a turn, in radians.
const BANK: f32 = 1.05;
/// How long a new ship cannot break, in seconds.
const SAFE: f32 = 2.5;
/// Seconds between shots, and how fast and how long they fly.
const RELOAD: f32 = 0.26;
const SHOT: f32 = 21.0;
const REACH: f32 = 0.95;
/// Seconds until a ship on a pad takes off, and until it is on its own.
const COUNTDOWN: f32 = 1.0;
const ASCENT: f32 = 1.75;
/// How far below the edge a pad waits, and how far it comes up.
const DOWN: f32 = -4.6;
const RISE: f32 = 6.7;

/// How far rocks reach, big ones first.
const SIZES: [f32; 2] = [1.15, 0.66];
/// How many of each there are to go round.
const STOCK: [usize; 2] = [12, 30];
pub(super) const KINDS: u8 = 5;
/// What a planet pays for a piece of gold.
pub(super) const PRICE: u32 = 5;
pub(super) const SAUCER: u32 = 10;

struct Planet {
    /// Where it seems to be from the front, and how far it reaches there.
    at: Vec2,
    radius: f32,
    /// Where its sign hangs.
    sign: Vec3,
}

/// A tower that comes up from below with a ship on top.
struct Pad {
    body: usize,
    x: f32,
    /// How far out it is, up to 1.
    up: f32,
    lamps: Vec<Vec3>,
}

enum State {
    /// Broken, and the next one comes after this long.
    Lost(f32),
    /// On its way up, for so long.
    Rising(f32),
    Flying,
}

/// A ship and who flies it.
struct Ship {
    body: usize,
    pad: Pad,
    state: State,
    at: Vec3,
    /// Which way it points.
    nose: Vec3,
    velocity: Vec3,
    /// How far it leans into its turn, in radians, to the left.
    bank: f32,
    /// What it was told to do: which way to fly, as fast as this is long, up to 1.
    lean: Vec2,
    /// Until the next shot.
    reload: f32,
    safe: f32,
    trail: VecDeque<Vec3>,
    color: [f32; 3],
}

struct Rock {
    body: usize,
    size: usize,
    /// Hits it takes.
    left: u32,
    gold: bool,
    live: bool,
}

/// Something small that goes away by itself.
pub(super) struct Bit {
    pub(super) body: usize,
    pub(super) left: f32,
}

struct Saucer {
    body: usize,
    /// Until it comes, if it is away.
    away: f32,
    way: f32,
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

pub(super) struct Flash {
    pub(super) at: Vec3,
    pub(super) size: f32,
    pub(super) age: f32,
    pub(super) life: f32,
    pub(super) color: [f32; 3],
}

struct Space {
    /// Half of what the screen shows.
    half: Vec2,
    planets: [Planet; 2],
    /// Which planet asks for gold.
    wants: usize,
    /// The player's, and one that flies itself.
    ships: [Ship; 2],
    rocks: Vec<Rock>,
    bits: Vec<Bit>,
    gold: Vec<Bit>,
    shots: Vec<(Bit, bool)>,
    saucer: Saucer,
    comet: Comet,
    flashes: Vec<Flash>,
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

pub(super) const FIRE: [f32; 3] = [3.0, 1.1, 0.18];
pub(super) const WHITE: [f32; 3] = [2.4, 2.2, 1.6];
const LIME: [f32; 3] = [0.75, 1.5, 0.08];
pub(super) const YELLOW: [f32; 3] = [2.8, 1.9, 0.3];

/// Bricks that make a body look like a ship, seen from above with its nose along y.
pub(super) fn bricks(recipe: &mut Recipe, body: usize, wings: u8, stripes: [u8; 2], nose: u8) {
    let mut brick = |x: f32, y: f32, z: f32, half: [f32; 3], color: u8| {
        let half = Vec3::from_array(half);
        recipe
            .trims
            .push(Trim::new(body, Vec3::new(x, y, z), half, color));
    };
    for side in [-1.0, 1.0] {
        brick(side * 0.78, -0.2, 0.0, [0.5, 0.2, 0.08], wings);
        brick(side * 1.22, -0.12, 0.06, [0.07, 0.38, 0.1], wings);
        brick(side * 0.56, 0.02, 0.1, [0.2, 0.1, 0.08], stripes[1]);
        brick(side * 0.2, -0.95, 0.0, [0.12, 0.14, 0.12], STEEL);
    }
    brick(0.0, -0.12, 0.26, [0.27, 0.14, 0.1], stripes[0]);
    brick(0.0, -0.42, 0.26, [0.27, 0.14, 0.1], stripes[1]);
    brick(0.0, -0.76, 0.3, [0.06, 0.2, 0.18], wings);
    brick(0.0, 0.9, 0.0, [0.17, 0.16, 0.15], nose);
    let mut round = |x: f32, y: f32, z: f32, half: [f32; 3], color: u8| {
        let mut knob = Trim::new(body, Vec3::new(x, y, z), Vec3::from_array(half), color);
        knob.round = true;
        recipe.trims.push(knob);
    };
    round(0.0, 0.38, 0.2, [0.2, 0.3, 0.2], STEEL);
    for side in [-1.0, 1.0] {
        for x in [0.62, 0.94] {
            round(side * x, -0.2, 0.08, [0.09, 0.09, 0.06], wings);
        }
        round(side * 0.13, -0.12, 0.36, [0.08, 0.08, 0.05], stripes[0]);
        round(side * 0.13, -0.42, 0.36, [0.08, 0.08, 0.05], stripes[1]);
    }
}

/// What makes a body look like a saucer, so many times the usual size.
pub(super) fn dome(recipe: &mut Recipe, body: usize, scale: f32) {
    let mut part = |at: [f32; 3], half: [f32; 3], color: u8| {
        let [at, half] = [at, half].map(|side| Vec3::from_array(side) * scale);
        let mut part = Trim::new(body, at, half, color);
        part.round = true;
        recipe.trims.push(part);
    };
    part([0.0, 0.0, 0.0], [1.3, 0.3, 0.8], PINK);
    part([0.0, 0.3, 0.0], [0.52, 0.42, 0.45], PALE);
    part([0.0, -0.28, 0.0], [0.5, 0.24, 0.4], PINK);
    for k in -2..=2_i8 {
        let x = f32::from(k) * 0.42;
        part(
            [x, 0.0, 0.78 - x * x * 0.3],
            [0.11, 0.1, 0.09],
            if k % 2 == 0 { LAMP } else { PALE },
        );
    }
}

/// How pads and ships lean toward the eye, which shows a second side of them.
fn lean() -> Quat {
    Quat::from_rotation_x(0.42)
}

fn pad(recipe: &mut Recipe, x: f32, color: u8, rim: u8) -> Pad {
    let mut body = Body::new(
        Shape::Cuboid(Vec3::new(1.15, 1.9, 0.95)),
        DOCK + Vec3::new(x, 0.0, -3.0),
    );
    body.color = color;
    body.afloat = true;
    body.density = 50.0;
    body.turn = lean();
    recipe.bodies.push(body);
    let body = recipe.bodies.len() - 1;
    let mut part = |at: [f32; 3], half: [f32; 3], color: u8, round: bool| {
        let mut part = Trim::new(body, Vec3::from_array(at), Vec3::from_array(half), color);
        part.round = round;
        recipe.trims.push(part);
    };
    part([0.0, 1.9, 0.0], [1.25, 0.16, 1.05], rim, false);
    part([0.0, 2.05, 0.0], [0.95, 0.14, 0.85], RUBBER, true);
    part([0.0, 2.15, 0.0], [0.62, 0.42, 0.56], STEEL, true);
    part([0.0, 0.2, 0.96], [0.5, 0.75, 0.06], RUBBER, false);
    part([0.0, 1.05, 0.98], [0.3, 0.12, 0.1], rim, false);
    let mut lamps = Vec::new();
    for side in [-1.0, 1.0] {
        part([side * 1.3, 0.1, 0.35], [0.24, 0.5, 0.42], rim, false);
        part([side * 1.2, -1.0, 0.5], [0.16, 0.9, 0.5], color, false);
        part([side * 1.2, 2.4, 0.0], [0.045, 0.85, 0.045], rim, false);
        let top = Vec3::new(side * 1.2, 3.3, 0.0);
        part(top.to_array(), [0.13, 0.13, 0.13], LAMP, true);
        lamps.push(top);
        for k in 0..3 {
            let k = k as f32;
            let lamp = Vec3::new(side * (0.42 + 0.3 * k), 1.38 + 0.1 * k, 1.02 - 0.1 * k);
            part(lamp.to_array(), [0.11, 0.11, 0.09], LAMP, true);
            lamps.push(lamp);
        }
    }
    Pad {
        body,
        x,
        up: 0.0,
        lamps,
    }
}

/// The planet that seems to be at `at` with this radius, seen from the front.
fn planet(recipe: &mut Recipe, half: Vec2, kind: u8, at: Vec2, radius: f32, side: f32) -> Planet {
    let far = half.y / (FIELD_OF_VIEW / 2.0).tan();
    // It stands clear of the plane that all else moves in, and is as much bigger and further out
    // as that makes it look smaller.
    let depth = 2.2 * radius + 2.0;
    let grow = 1.0 + depth / far;
    let wide = radius * grow;
    let center = (at * grow).extend(-depth);
    let globe = Body::wall(Shape::Globe(kind, wide), center);
    recipe.bodies.push(globe);
    let body = recipe.bodies.len() - 1;
    let out = Vec3::new(side, 0.42, 0.0).normalize();
    let mut arm = Trim::new(
        body,
        out * wide * 1.3,
        Vec3::new(wide * 0.42, 0.05, 0.05),
        WOOD,
    );
    arm.turn = Quat::from_rotation_z(out.y.atan2(out.x));
    recipe.trims.push(arm);
    let hook = out * wide * 1.68;
    let plate = hook - Vec3::Y * 0.62;
    let mut board = Trim::new(body, plate, Vec3::new(0.56, 0.62, 0.07), WOOD);
    board.turn = Quat::from_rotation_z(-side * 0.1);
    recipe.trims.push(board);
    let coin = plate + Vec3::Z * 0.1;
    let mut face = Trim::new(body, coin, Vec3::new(0.3, 0.3, 0.1), GLOW);
    face.round = true;
    // A lamp of its own would light the planet, and there is one lamp only.
    face.color = ORE;
    recipe.trims.push(face);
    let mut ring = Trim::new(body, coin, Vec3::new(0.48, 0.05, 0.14), PALE);
    ring.round = true;
    ring.turn = Quat::from_rotation_z(0.5);
    recipe.trims.push(ring);
    Planet {
        at,
        radius,
        sign: center + plate,
    }
}

/// `height` is how tall a scene ten meters wide would be on this screen.
pub fn build(height: f32) -> (Recipe, Box<dyn Game>) {
    let tall = height / 10.0;
    let wide = (ROOM / tall).sqrt();
    let half = Vec2::new(wide, wide * tall);
    let short = half.min_element();
    let mut recipe = Recipe::default();
    let planets = [
        planet(
            &mut recipe,
            half,
            0,
            half * Vec2::new(-0.2, 0.1),
            short * 0.29,
            -1.0,
        ),
        planet(
            &mut recipe,
            half,
            1,
            half * Vec2::new(0.52, 0.58),
            short * 0.19,
            -1.0,
        ),
    ];
    let mut ship = |x: f32, own: bool| {
        let mut hull = Body::new(
            Shape::Cuboid(Vec3::new(0.32, 0.85, 0.2)),
            DOCK + Vec3::new(x, 20.0, 0.0),
        );
        hull.color = if own { RUBBER } else { PALE };
        hull.afloat = true;
        hull.level = true;
        hull.density = 1.2;
        hull.bounce = Some(0.35);
        recipe.bodies.push(hull);
        let body = recipe.bodies.len() - 1;
        let pad = if own {
            bricks(&mut recipe, body, PALE, [0, RED], KEG);
            pad(&mut recipe, x, HULL, STEEL)
        } else {
            bricks(&mut recipe, body, RED, [RED, STEEL], RED);
            pad(&mut recipe, x, BRASS, ORE)
        };
        Ship {
            body,
            pad,
            state: State::Lost(if own { 0.2 } else { 2.6 }),
            at: DOCK,
            nose: Vec3::Y,
            velocity: Vec3::ZERO,
            bank: 0.0,
            lean: Vec2::ZERO,
            reload: 0.0,
            safe: 0.0,
            trail: VecDeque::new(),
            color: if own {
                [0.35, 0.5, 1.5]
            } else {
                [1.5, 0.42, 0.42]
            },
        }
    };
    // The player's takes off from the right, for the stick hides the left.
    let ships = [ship(0.62 * half.x, true), ship(-0.66 * half.x, false)];
    let mut spare = 0;
    let mut store = |shape: Shape, color: u8, density: f32| {
        spare += 1;
        let mut body = Body::new(shape, DOCK + Vec3::new(4.0 * spare as f32, -40.0, 0.0));
        body.color = color;
        body.afloat = true;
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
                body: store(Shape::Rock(kind, SIZES[size]), ROCK, 1.6),
                size,
                left: 0,
                gold: false,
                live: false,
            });
        }
    }
    let mut bits = |count: usize, half: Vec3, color: u8, density: f32| -> Vec<Bit> {
        let all = 0..count;
        all.map(|_| Bit {
            body: store(Shape::Cuboid(half), color, density),
            left: 0.0,
        })
        .collect()
    };
    let rubble = bits(44, Vec3::new(0.15, 0.12, 0.12), RUBBLE, 0.5);
    let gold = bits(16, Vec3::new(0.34, 0.2, 0.18), ORE, 0.3);
    let shots = (0..14)
        .map(|_| {
            let body = store(Shape::Ball(0.13), GLOW, 1.0);
            (Bit { body, left: 0.0 }, false)
        })
        .collect();
    let saucer = store(Shape::Cuboid(Vec3::new(0.95, 0.2, 0.5)), PINK, 1.0);
    let comet = store(Shape::Ball(0.62), GLOW, 9.0);
    dome(&mut recipe, saucer, 1.0);
    let game = Space {
        half,
        planets,
        wants: 0,
        ships,
        rocks,
        bits: rubble,
        gold,
        shots,
        saucer: Saucer {
            body: saucer,
            away: 5.0,
            way: 1.0,
            left: 0,
            gold: 0,
            age: 0.0,
            at: DOCK,
        },
        comet: Comet {
            body: comet,
            away: 13.0,
            from: DOCK,
            velocity: Vec3::ZERO,
            at: DOCK,
            flies: false,
            light: 0.0,
        },
        flashes: Vec::new(),
        wave: 0,
        lull: 1.0,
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

fn way(angle: f32) -> Vec3 {
    Vec2::from_angle(angle).extend(0.0)
}

pub(super) fn random_turn(dice: &mut Dice) -> Quat {
    Quat::from_rotation_x(dice.spread(3.0)) * Quat::from_rotation_z(dice.spread(3.0))
}

impl Space {
    fn say(&mut self, note: impl Into<String>) {
        self.note = Some((note.into(), 2.6));
    }

    fn flash(&mut self, at: Vec3, size: f32, life: f32, color: [f32; 3]) {
        self.flashes.push(Flash {
            at: at.with_z(1.0),
            size,
            age: 0.0,
            life,
            color,
        });
    }

    /// How the planets draw what is at `at`, in m/s², and how fast it must be to get away from
    /// them, squared. They pull softer near the middle, because things pass in front of them.
    fn pull(&self, at: Vec3, gravity: f32) -> (Vec3, f32) {
        let (mut pull, mut escape) = (Vec2::ZERO, 0.0);
        for planet in &self.planets {
            let to = planet.at - at.truncate();
            let soft = to.length_squared() + planet.radius * planet.radius;
            let strength = planet.radius * planet.radius * PULL * gravity / 9.8;
            pull += to * strength / (soft * soft.sqrt());
            escape += 2.0 * strength / soft.sqrt();
        }
        (pull.extend(0.0), escape.max(0.0))
    }

    /// Where something belongs that left: on the other side, or back in the plane that all
    /// moves in, which a hard knock can push it out of.
    fn around(&self, at: Vec3) -> Option<Vec3> {
        let edge = self.half + Vec2::splat(EDGE);
        let mut to = at;
        if at.x.abs() > edge.x {
            to.x = -at.x.signum() * (edge.x - 0.05);
        }
        if at.y.abs() > edge.y {
            to.y = -at.y.signum() * (edge.y - 0.05);
        }
        if at.z.abs() > 0.15 {
            to.z = 0.0;
        }
        (to != at).then_some(to)
    }

    /// Lets the planets and the edges act on a body that drifts.
    fn drift(&self, field: &mut Field, body: usize, dt: f32, gravity: f32, most: f32) {
        let at = field.at(body);
        let (pull, escape) = self.pull(at, gravity);
        let mut velocity = field.world.velocity(body) + pull * dt;
        // Knocks slow things down until they would gather at a planet for good.
        if velocity.length_squared() < escape + 1.0 {
            velocity += velocity.normalize_or(Vec3::X) * 0.9 * dt;
        }
        field.world.push(body, velocity.clamp_length_max(most));
        if let Some(to) = self.around(at) {
            field.world.shift(body, to);
        }
    }

    fn launch_rock(
        &mut self,
        field: &mut Field,
        size: usize,
        at: Vec3,
        velocity: Vec3,
        gold: bool,
    ) {
        let kind = self.dice.unit();
        let free: Vec<usize> = (0..self.rocks.len())
            .filter(|&k| self.rocks[k].size == size && !self.rocks[k].live)
            .collect();
        let Some(&k) = free.get((kind * free.len() as f32) as usize) else {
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
        let mut rate = || self.dice.spread(1.3);
        field
            .world
            .spin(rock.body, Vec3::new(rate(), rate(), rate()));
    }

    fn next_wave(&mut self, field: &mut Field) {
        self.wave += 1;
        let count = (3 + self.wave as usize).min(STOCK[0] - 2);
        for k in 0..count {
            // Around the edges, away from where ships start.
            let angle = 0.25 + (k as f32 + self.dice.unit() * 0.6) / count as f32 * 5.0 - 0.9;
            let edge = self.half + Vec2::splat(0.9);
            let out = Vec2::from_angle(angle);
            let share = (edge / out.abs().max(Vec2::splat(0.01))).min_element();
            let at = (out * share).extend(0.0);
            let aim = way(self.dice.spread(std::f32::consts::PI)) * self.half.min_element() * 0.7;
            let speed = 1.3 + self.dice.unit() * (1.0 + 0.15 * self.wave.min(8) as f32);
            let velocity = (aim - at).normalize_or(Vec3::Y) * speed;
            self.launch_rock(field, 0, at, velocity, k % 5 < 2);
        }
        for k in 0..self.wave.min(5) + 2 {
            let x = self.dice.spread(self.half.x);
            let at = Vec3::new(x, self.half.y + 0.8, 0.0);
            let velocity = Vec3::new(self.dice.spread(1.6), -1.0 - self.dice.unit() * 1.4, 0.0);
            self.launch_rock(field, 1, at, velocity, k == 0);
        }
        if self.wave > 1 {
            self.say(format!("Wave {}", self.wave));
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
        let start = self.dice.spread(3.0);
        if size == 0 {
            for part in 0..3 {
                let out = way(start + part as f32 * 2.09);
                let speed = 1.6 + self.dice.unit() * 1.2;
                let velocity = velocity + out * speed + blow * 0.05;
                self.launch_rock(field, 1, at + out * reach * 0.72, velocity, gold);
            }
        } else if gold {
            let out = way(start) * 0.8;
            let life = 16.0;
            if let Some(piece) = take(&mut self.gold, life) {
                field
                    .world
                    .place(piece, at, Quat::from_rotation_z(self.dice.spread(3.0)));
                field.world.push(piece, velocity * 0.4 + out);
                field.world.spin(piece, Vec3::new(1.0, 2.0, 1.4));
            }
        }
        let count = if size == 0 { 7 } else { 5 };
        for part in 0..count {
            let out = way(start + 0.5 + part as f32 / count as f32 * std::f32::consts::TAU);
            let life = 2.2 + self.dice.unit() * 2.0;
            if let Some(piece) = take(&mut self.bits, life) {
                field.bodies[piece].color = RUBBLE;
                let turn = random_turn(&mut self.dice);
                field
                    .world
                    .place(piece, at + out * (reach * 0.5 + 0.2), turn);
                let speed = 2.5 + self.dice.unit() * 4.0;
                field.world.push(piece, velocity * 0.5 + out * speed);
                field.world.spin(
                    piece,
                    Vec3::new(self.dice.spread(9.0), self.dice.spread(9.0), 4.0),
                );
            }
        }
        self.flash(at, reach * 2.6, 0.42, WHITE);
        self.flash(at, reach * 1.5, 0.7, FIRE);
        field.bangs.push((at, reach * 1.7));
    }

    /// Puts a body where nothing sees it.
    fn park(&self, field: &mut Field, body: usize) {
        let spot = field.bodies[body].at;
        field.world.place(body, spot, Quat::IDENTITY);
    }

    /// The rock that the ship that flies itself goes after: one near it, and rather not near
    /// the player. Where it is and how it moves.
    fn prey(&self, field: &Field) -> Option<(Vec3, Vec3)> {
        let [other, own] = [0, 1].map(|who| self.ships[who].at);
        let cost = |at: Vec3| at.distance(own) - 0.6 * at.distance(other);
        let rocks = self.rocks.iter().filter(|rock| rock.live);
        rocks
            .map(|rock| (field.at(rock.body), field.world.velocity(rock.body)))
            .filter(|(rock, _)| rock.truncate().abs().cmple(self.half).all())
            .min_by(|a, b| cost(a.0).total_cmp(&cost(b.0)))
    }

    /// What the ship that flies itself does: it goes after rocks and keeps off them.
    fn pilot(&self, field: &Field) -> Vec2 {
        let ship = &self.ships[1];
        let Some((rock, velocity)) = self.prey(field) else {
            let home = Vec3::new(0.5 * self.half.x, 0.0, 0.0);
            return ((home - ship.at) * 0.08).truncate().clamp_length_max(0.35);
        };
        let far = ship.at.distance(rock);
        let ahead = rock + (velocity - ship.velocity * 0.4) * (far / SHOT);
        let to = (ahead - ship.at).truncate().normalize_or(Vec2::Y);
        if far < 3.2 {
            return -to * 0.9;
        }
        // Just enough to turn there, once it is near.
        to * if far > 7.5 { 0.62 } else { 0.16 }
    }

    fn lose(&mut self, field: &mut Field, who: usize) {
        let at = self.ships[who].at;
        self.flash(at, 5.5, 0.6, WHITE);
        self.flash(at, 3.4, 1.1, FIRE);
        field.bangs.push((at, 3.0));
        for part in 0..8 {
            let out = way(part as f32 * 0.785 + 0.3);
            if let Some(piece) = take(&mut self.bits, 3.0) {
                field.bodies[piece].color = [PALE, RED, RUBBER, STEEL][part % 4];
                field.world.place(piece, at + out * 0.5, Quat::IDENTITY);
                let speed = 3.0 + self.dice.unit() * 4.0;
                field.world.push(piece, out * speed);
                field.world.spin(piece, Vec3::new(5.0, 3.0, 6.0));
            }
        }
        let body = self.ships[who].body;
        self.park(field, body);
        let ship = &mut self.ships[who];
        ship.state = State::Lost(if who == 0 { 1.1 } else { 6.0 });
        ship.bank = 0.0;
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

    fn fly(&mut self, field: &mut Field, who: usize, dt: f32, gravity: f32) {
        let over = self.verdict.is_some();
        let bottom = -self.half.y;
        let ship = &mut self.ships[who];
        // The pad comes up for a launch and goes down after it.
        let out = match ship.state {
            State::Rising(since) => since < ASCENT,
            _ => false,
        };
        let before = ship.pad.up;
        ship.pad.up = (before + if out { dt / 0.7 } else { -dt / 0.9 }).clamp(0.0, 1.0);
        let ease = ship.pad.up * ship.pad.up * (3.0 - 2.0 * ship.pad.up);
        let top = bottom + DOWN + ease * RISE;
        if ship.pad.up != before {
            let at = Vec3::new(ship.pad.x * 1.08, top - 1.0, -3.0);
            field.world.place(ship.pad.body, at, lean());
        }
        match &mut ship.state {
            State::Lost(left) => {
                *left -= dt;
                if *left <= 0.0 && !over {
                    ship.state = State::Rising(0.0);
                }
                return;
            }
            State::Rising(since) => {
                *since += dt;
                let since = *since;
                ship.nose = Vec3::Y;
                if since < COUNTDOWN {
                    let at = Vec3::new(ship.pad.x, top + 2.5, 0.0);
                    field.world.place(ship.body, at, Quat::IDENTITY);
                    ship.at = at;
                    return;
                }
                if since > ASCENT {
                    ship.state = State::Flying;
                    ship.safe = SAFE;
                }
                let up = (since - COUNTDOWN) / (ASCENT - COUNTDOWN);
                ship.velocity = Vec3::Y * 10.0 * (0.25 + 0.75 * up.min(1.0));
                field.world.push(ship.body, ship.velocity);
                ship.at = field.at(ship.body);
            }
            State::Flying => {
                let (at, turn) = field.world.pose(ship.body);
                let velocity = field.world.velocity(ship.body);
                let knock = velocity.distance(ship.velocity);
                ship.at = at;
                ship.nose = (turn * Vec3::Y).with_z(0.0).normalize_or(Vec3::Y);
                ship.velocity = velocity;
                if knock > HARD && ship.safe <= 0.0 {
                    return self.lose(field, who);
                }
            }
        }
        let ship = &self.ships[who];
        let lean = match who {
            _ if over || !matches!(ship.state, State::Flying) => Vec2::ZERO,
            0 => ship.lean,
            _ => self.pilot(field),
        };
        let pull = self.pull(ship.at, gravity).0;
        let to = self.around(ship.at);
        let ship = &mut self.ships[who];
        ship.safe -= dt;
        ship.reload -= dt;
        let mut fires = false;
        if matches!(ship.state, State::Flying) {
            let push = lean.length().min(1.0);
            let mut rate = 0.0;
            if push > 0.05 {
                let off = ship.nose.truncate().angle_to(lean);
                rate = (off * 9.0).clamp(-7.0, 7.0);
                fires = off.abs() < 0.4;
            }
            field.world.spin(ship.body, Vec3::Z * rate);
            // It rolls in at once and levels out slowly, or short turns would not show.
            let bank = rate / 7.0 * BANK;
            let haste = if bank.abs() > ship.bank.abs() {
                9.0
            } else {
                2.6
            };
            ship.bank += (bank - ship.bank) * (dt * haste).min(1.0);
            let brake = COAST + (HOLD - COAST) * push;
            ship.velocity += (ship.nose * push * THRUST + pull - ship.velocity * brake) * dt;
            field.world.push(ship.body, ship.velocity);
        }
        if let Some(to) = to {
            field.world.shift(ship.body, to);
            if ship.at.distance(to) > 5.0 {
                ship.trail.clear();
            }
            ship.at = to;
        }
        let tail = ship.at - ship.nose * 1.0;
        if ship
            .trail
            .back()
            .is_none_or(|last| last.distance(tail) > 0.22)
        {
            ship.trail.push_back(tail);
        }
        if ship.trail.len() > 30 {
            ship.trail.pop_front();
        }
        if fires && ship.reload <= 0.0 {
            ship.reload = if who == 0 { RELOAD } else { 1.1 };
            self.fire(field, who);
        }
    }

    /// Shoots ahead, or at a rock that is nearly there.
    fn fire(&mut self, field: &mut Field, who: usize) {
        let ship = &self.ships[who];
        let from = ship.at + ship.nose * 1.35;
        let own = ship.velocity * 0.4;
        let targets = self.rocks.iter().filter(|rock| rock.live);
        let targets = targets
            .map(|rock| rock.body)
            .chain((self.saucer.away <= 0.0).then_some(self.saucer.body));
        let aim = targets
            .filter_map(|body| {
                let at = field.at(body);
                let far = at.distance(from);
                let to = at + (field.world.velocity(body) - own) * (far / SHOT) - from;
                let off = ship.nose.truncate().angle_to(to.truncate()).abs();
                (off < 0.17 && far < SHOT * REACH).then_some((off, to.with_z(0.0).normalize()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(ship.nose, |(_, to)| to);
        let Some((shot, own_shot)) = self.shots.iter_mut().find(|(shot, _)| shot.left <= 0.0)
        else {
            return;
        };
        shot.left = REACH;
        *own_shot = who == 0;
        let body = shot.body;
        field.world.place(body, from, Quat::IDENTITY);
        field.world.push(body, aim * SHOT + own);
        self.flash(from, 0.7, 0.1, YELLOW);
    }

    /// Finds what the shots hit.
    fn hits(&mut self, field: &mut Field, dt: f32) {
        for k in 0..self.shots.len() {
            let (shot, own) = &mut self.shots[k];
            if shot.left <= 0.0 {
                continue;
            }
            shot.left -= dt;
            let (body, own, spent) = (shot.body, *own, shot.left <= 0.0);
            let at = field.at(body);
            if at.z.abs() > 0.15 {
                field.world.shift(body, at.with_z(0.0));
            }
            let blow = field.world.velocity(body);
            let near = |other: usize, reach: f32| field.at(other).distance(at) < reach;
            let rock = self
                .rocks
                .iter()
                .position(|rock| rock.live && near(rock.body, SIZES[rock.size] + 0.3));
            let saucer = self.saucer.away <= 0.0 && near(self.saucer.body, 1.45);
            if spent || rock.is_some() || saucer {
                self.shots[k].0.left = 0.0;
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
                    let velocity = field.world.velocity(hit) + blow * 0.04;
                    field.world.push(hit, velocity);
                    self.flash(at, 1.2, 0.2, YELLOW);
                }
            } else if saucer {
                self.saucer.left = self.saucer.left.saturating_sub(1);
                self.flash(at, 1.6, 0.25, [2.2, 0.8, 2.2]);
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
        let count = 2 + std::mem::take(&mut self.saucer.gold);
        for k in 0..count {
            let out = way(k as f32 / count as f32 * std::f32::consts::TAU);
            if let Some(piece) = take(&mut self.gold, 16.0) {
                field.world.place(piece, at + out * 0.8, Quat::IDENTITY);
                field.world.push(piece, out * 1.5);
                field.world.spin(piece, Vec3::new(1.0, 2.0, 1.4));
            }
        }
        self.flash(at, 5.0, 0.6, [2.6, 1.0, 2.6]);
        self.flash(at, 3.0, 1.0, FIRE);
        field.bangs.push((at, 2.6));
        self.park(field, self.saucer.body);
        self.saucer.away = 16.0;
    }

    fn hover(&mut self, field: &mut Field, dt: f32) {
        let edge = self.half.x + EDGE;
        if self.saucer.away > 0.0 {
            self.saucer.away -= dt;
            if self.saucer.away <= 0.0 {
                self.saucer.way = if self.dice.unit() < 0.5 { 1.0 } else { -1.0 };
                self.saucer.left = 3;
                self.saucer.age = 0.0;
                let y = self.half.y * (0.1 + self.dice.unit() * 0.7);
                let at = Vec3::new(-self.saucer.way * edge, y, 0.0);
                self.saucer.at = at;
                field.world.place(self.saucer.body, at, Quat::IDENTITY);
            }
            return;
        }
        let saucer = &mut self.saucer;
        saucer.age += dt;
        let (at, turn) = field.world.pose(saucer.body);
        saucer.at = at;
        if at.z.abs() > 0.15 {
            field.world.shift(saucer.body, at.with_z(0.0));
        }
        // It steers back to its course and upright, however it was knocked.
        let goal = Vec3::new(saucer.way * 2.3, (saucer.age * 1.7).sin() * 1.1, 0.0);
        let velocity = field.world.velocity(saucer.body);
        field
            .world
            .push(saucer.body, velocity.lerp(goal, (dt * 2.0).min(1.0)));
        let sway = Quat::from_rotation_z((saucer.age * 1.7).cos() * -0.12 * saucer.way);
        let (axis, angle) = (sway * turn.inverse()).to_axis_angle();
        let angle = if angle > std::f32::consts::PI {
            angle - std::f32::consts::TAU
        } else {
            angle
        };
        field.world.spin(saucer.body, axis * angle * 3.0);
        if at.x * saucer.way > edge {
            saucer.away = 9.0 + self.dice.unit() * 6.0;
            self.park(field, self.saucer.body);
        }
    }

    fn blaze(&mut self, field: &mut Field, dt: f32) {
        let comet = &mut self.comet;
        comet.light = (comet.light - dt * 1.4).max(0.0);
        if comet.flies {
            comet.light = 1.0;
            comet.at = field.at(comet.body);
            // Nothing it meets turns it aside for long.
            field.world.push(comet.body, comet.velocity);
            let edge = self.half + Vec2::splat(3.0);
            let (at, body) = (comet.at, comet.body);
            if at.truncate().abs().cmpgt(edge).any() {
                comet.flies = false;
                comet.away = 18.0 + self.dice.unit() * 12.0;
                self.park(field, body);
                return;
            }
            for k in 0..self.rocks.len() {
                let Rock {
                    live, size, body, ..
                } = self.rocks[k];
                if live && field.at(body).distance(at) < SIZES[size] + 0.8 {
                    self.shatter(field, k, Vec3::ZERO);
                }
            }
            return;
        }
        let waited = comet.away;
        comet.away -= dt;
        // It shines at the edge before it comes.
        if waited > 1.5 && comet.away <= 1.5 {
            let side = if self.dice.unit() < 0.5 { -1.0 } else { 1.0 };
            let high = self.half.y * (0.55 + self.dice.unit() * 0.4);
            let low = self.half.y * self.dice.spread(0.5);
            let from = Vec3::new(side * (self.half.x + 1.2), high, 0.0);
            let to = Vec3::new(-side * self.half.x, low, 0.0);
            self.comet.from = from;
            self.comet.velocity = (to - from).normalize() * 13.0;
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
        let flying = matches!(self.ships[0].state, State::Flying);
        for k in 0..self.gold.len() {
            let Bit { body, left } = self.gold[k];
            if left <= 0.0 {
                continue;
            }
            self.gold[k].left -= dt;
            self.drift(field, body, dt, gravity, 4.0);
            let at = field.at(body);
            let to = self.ships[0].at - at;
            let caught = flying && to.length() < 1.35;
            let stolen = self.saucer.away <= 0.0 && self.saucer.at.distance(at) < 1.5;
            if caught {
                self.carried += 1;
                self.flash(at, 1.6, 0.3, YELLOW);
                if !self.caught {
                    self.caught = true;
                    self.say("Gold! Fly it to the planet whose sign shines.");
                }
            } else if stolen {
                self.saucer.gold += 1;
            } else if flying && to.length() < 3.4 {
                let velocity = field.world.velocity(body) + to.normalize_or_zero() * 22.0 * dt;
                field.world.push(body, velocity);
            }
            if caught || stolen || self.gold[k].left <= 0.0 {
                self.gold[k].left = 0.0;
                self.park(field, body);
            }
        }
        let Planet { at, radius, .. } = self.planets[self.wants];
        let there = self.ships[0].at.truncate().distance(at) < radius * 0.95;
        if flying && there && self.carried > 0 {
            let count = std::mem::take(&mut self.carried);
            let paid = count * PRICE;
            self.points += paid;
            self.flash(at.extend(1.0), radius * 3.0, 0.8, YELLOW);
            field.bangs.push((at.extend(0.0), radius * 1.5));
            self.wants = 1 - self.wants;
            self.say(format!("{count} gold delivered: {paid} points"));
        }
    }
}

/// The first of `all` that is not in use, for `life` seconds.
pub(super) fn take(all: &mut [Bit], life: f32) -> Option<usize> {
    let bit = all.iter_mut().find(|bit| bit.left <= 0.0)?;
    bit.left = life;
    Some(bit.body)
}

impl Game for Space {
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
                self.drift(field, self.rocks[k].body, dt, gravity, 5.5);
            }
        }
        for k in 0..self.bits.len() {
            let Bit { body, left } = self.bits[k];
            if left > 0.0 {
                self.bits[k].left -= dt;
                if left - dt <= 0.0 {
                    self.park(field, body);
                } else {
                    self.drift(field, body, dt, gravity, 9.0);
                }
            }
        }
        for who in 0..2 {
            self.fly(field, who, dt, gravity);
        }
        self.hits(field, dt);
        self.hover(field, dt);
        self.blaze(field, dt);
        self.collect(field, dt, gravity);
    }

    fn reach(&self) -> Reach {
        if self.verdict.is_some() {
            Reach::Nowhere
        } else {
            Reach::Anywhere
        }
    }

    fn aim(&mut self, by: Vec2, _yaw: f32) {
        let by = by * Vec2::new(1.0, -1.0);
        // A finger that rests has not chosen a way yet.
        self.ships[0].lean = if by.length() < 0.13 {
            Vec2::ZERO
        } else {
            self.flown = true;
            by.clamp_length_max(1.0)
        };
    }

    fn release(&mut self, _field: &mut Field) {
        self.cancel();
    }

    fn cancel(&mut self) {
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

    fn frame(&self) -> Option<Vec2> {
        Some(self.half)
    }

    /// Ships move in a plane but are drawn as if they had depth to turn in.
    fn shown(&self, body: usize, turn: Quat) -> Quat {
        let ship = self.ships.iter().find(|ship| ship.body == body);
        ship.map_or(turn, |ship| {
            lean() * turn * Quat::from_rotation_y(-ship.bank)
        })
    }

    fn shine(&self) -> Option<Shine> {
        let mut shine = Shine::default();
        let mut halo = |at: Vec3, size: f32, color: [f32; 3], light: f32| {
            let color = color.map(|part| part * light);
            shine.halos.push(Halo { at, size, color });
        };
        let pulse = 0.5 + 0.5 * (self.clock * 4.0).sin();
        for (k, planet) in self.planets.iter().enumerate() {
            let asked = self.wants == k;
            let light = if asked && self.carried > 0 {
                0.9 + 1.1 * pulse
            } else if asked {
                0.55
            } else {
                0.0
            };
            if light > 0.0 {
                halo(planet.sign - Vec3::Z * 0.2, 2.3, [1.6, 0.8, 0.12], light);
            }
        }
        for (who, ship) in self.ships.iter().enumerate() {
            if ship.pad.up > 0.0 {
                let ease = ship.pad.up * ship.pad.up * (3.0 - 2.0 * ship.pad.up);
                let middle = Vec3::new(
                    ship.pad.x * 1.08,
                    -self.half.y + DOWN - 1.0 + ease * RISE,
                    -3.0,
                );
                for lamp in &ship.pad.lamps {
                    let at = middle + lean() * *lamp + Vec3::Z * 0.3;
                    halo(at, 0.62, LIME, 0.9);
                }
            }
            if matches!(ship.state, State::Flying) {
                let push = ship.lean.length().min(1.0);
                halo(ship.at - ship.nose * 1.15, 0.6, ship.color, 1.2 + push);
                if who == 0 {
                    // So that the player finds it among the others.
                    halo(ship.at.with_z(-0.6), 2.5, [0.3, 0.75, 2.2], 1.0);
                }
                if ship.safe > 0.0 {
                    halo(ship.at.with_z(0.8), 2.3, ship.color, 0.25 + 0.4 * pulse);
                }
            }
        }
        for k in 0..12 {
            let x = (k as f32 / 11.0 * 2.0 - 1.0) * self.half.x * 0.97;
            let at = Vec3::new(x, 0.45 - self.half.y, 0.5);
            halo(at, 0.85, LIME, 0.9);
            halo(at, 0.3, [2.0, 2.4, 0.9], 3.0);
        }
        for bit in self.gold.iter().filter(|bit| bit.left > 0.0) {
            // It blinks before it goes.
            let light = if bit.left < 4.0 { pulse } else { 1.0 };
            shine
                .near
                .push((bit.body, 1.3, [1.3, 0.8, 0.1].map(|part: f32| part * light)));
        }
        for (shot, _) in self.shots.iter().filter(|(shot, _)| shot.left > 0.0) {
            shine.near.push((shot.body, 0.55, YELLOW));
            shine.tails.push((shot.body, 0.085, FIRE));
        }
        let mut halo = |at: Vec3, size: f32, color: [f32; 3], light: f32| {
            let color = color.map(|part| part * light);
            shine.halos.push(Halo { at, size, color });
        };
        if self.saucer.away <= 0.0 {
            halo(self.saucer.at.with_z(-1.0), 2.6, [1.6, 0.5, 1.5], 0.9);
        }
        let comet = &self.comet;
        if comet.flies {
            halo(comet.at.with_z(0.9), 3.6, YELLOW, 1.0);
            halo(comet.at.with_z(1.0), 1.5, WHITE, 2.0);
        } else if (0.0..1.5).contains(&comet.away) {
            halo(comet.from, 9.0 * (1.5 - comet.away), YELLOW, 0.8);
        }
        for flash in &self.flashes {
            let age = flash.age / flash.life;
            let light = (1.0 - age) * (1.0 - age);
            let size = flash.size * (0.55 + 0.45 * age);
            halo(flash.at, size, flash.color, light);
        }
        for ship in &self.ships {
            let count = ship.trail.len().max(2) as f32;
            let points = ship.trail.iter().enumerate().map(|(k, at)| {
                let share = k as f32 / (count - 1.0);
                (at.with_z(-0.3), 0.02 + 0.11 * share, share * 0.9)
            });
            shine.streaks.push(Streak {
                points: points.collect(),
                color: ship.color,
            });
            // The beam that carries it up.
            if let State::Rising(since) = ship.state
                && since > COUNTDOWN * 0.6
            {
                let light = ((since - COUNTDOWN * 0.6) * 4.0).min((ASCENT - since) * 4.0);
                let foot = Vec3::new(ship.pad.x, -self.half.y + 1.6, -0.3);
                shine.streaks.push(Streak {
                    points: vec![
                        (foot, 0.55, light.clamp(0.0, 1.0) * 1.3),
                        (foot + Vec3::Y * 9.0, 0.4, 0.0),
                    ],
                    color: ship.color,
                });
            }
        }
        if comet.light > 0.0 {
            // Thin where it began and wide behind the head.
            let points = (0..=12).map(|k| {
                let share = k as f32 / 12.0;
                let at = comet.from.lerp(comet.at, share).with_z(0.4);
                let wide = 0.1 + 0.62 * share * (1.0 - 0.45 * share.powi(6));
                (at, wide, comet.light * (0.35 + 0.65 * share))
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
            None if !self.flown && self.clock > 1.5 => {
                Some("Fly with the stick. It shoots by itself.".into())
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
