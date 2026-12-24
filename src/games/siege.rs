//! Siege: knock every pawn off its feet with a cannon and a few balls.

use bevy::math::{Quat, Vec2, Vec3};

use super::{Field, Game, Hud, Reach, Verdict};
use crate::{
    camera::Orbit,
    scene::{Body, KEG, PALE, RED, RUBBER, Recipe, STEEL, STONE, Shape, Trim, WOOD},
};

pub const NAMES: [&str; 8] = [
    "Table for three",
    "Two storeys",
    "The gate",
    "Over the wall",
    "Powder",
    "Pyramid",
    "Twin towers",
    "The keep",
];

/// The shots a good player needs. There are three more.
const PARS: [u32; 8] = [1, 2, 3, 3, 1, 2, 3, 4];
const SPARE: u32 = 3;

/// Where the cannon turns, and how far its muzzle is from there.
const PIVOT: Vec3 = Vec3::new(0.0, 1.0, 7.0);
const BARREL: f32 = 1.5;
const BALL: f32 = 0.34;
/// How fast a ball leaves, in m/s.
const MUZZLE: f32 = 16.0;
/// How far the cannon turns for a finger that moves one point.
const TURN: f32 = 0.0032;
const TILT: f32 = 0.0042;
/// The least and greatest angle over the ground.
const TILTS: (f32, f32) = (-0.06, 1.15);
/// A pull shorter than this fires nothing.
const SLACK: f32 = 12.0;
/// Half as wide as the ground. Its edge looks like a crooked horizon from any closer.
const GROUND: f32 = 90.0;
/// The middle of what stands on the yard, along z.
const YARD: f32 = -3.0;
/// A keg that is knocked this fast goes off, in m/s.
const FUSE: f32 = 2.2;
/// How long that takes, in seconds, and how much longer for each further keg, so that they go
/// off one by one.
const BURN: (f32, f32) = (0.05, 0.09);
/// How far it reaches, and how fast it throws what is next to it.
const BANG: f32 = 3.6;
const THROW: f32 = 11.0;
/// Several kegs together throw nothing faster than this, or all of it would be out of sight.
const FASTEST: f32 = 4.2;
/// How long the last ball may take, in seconds.
const PATIENCE: f32 = 9.0;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Puts things on top of each other. Heights are of their undersides.
struct Yard {
    recipe: Recipe,
    pawns: Vec<Pawn>,
    kegs: Vec<Keg>,
}

impl Yard {
    fn put(&mut self, at: Vec3, half: Vec3, color: u8, density: f32) -> usize {
        let at = at + v(0.0, half.y, YARD);
        let mut body = Body::new(Shape::Cuboid(half), at);
        body.color = color;
        body.density = density;
        body.bounce = Some(0.05);
        self.recipe.bodies.push(body);
        self.recipe.bodies.len() - 1
    }

    fn wood(&mut self, x: f32, y: f32, z: f32, half: Vec3) -> f32 {
        self.put(v(x, y, z), half, WOOD, 0.6);
        y + half.y * 2.0
    }

    fn stone(&mut self, x: f32, y: f32, z: f32, half: Vec3) -> f32 {
        self.put(v(x, y, z), half, STONE, 1.6);
        y + half.y * 2.0
    }

    /// Two posts and a plank over them. Gives the height of its top.
    fn frame(&mut self, x: f32, y: f32, z: f32, span: f32, high: f32) -> f32 {
        for side in [-1.0, 1.0] {
            self.wood(x + side * span / 2.0, y, z, v(0.2, high / 2.0, 0.42));
        }
        self.wood(x, y + high, z, v(span / 2.0 + 0.32, 0.12, 0.5))
    }

    fn pawn(&mut self, x: f32, y: f32, z: f32) {
        let half = v(0.24, 0.4, 0.24);
        let body = self.put(v(x, y, z), half, RED, 0.7);
        let mut head = Trim::new(body, v(0.0, 0.58, 0.0), Vec3::splat(0.23), PALE);
        head.round = true;
        self.recipe.trims.push(head);
        let from = self.recipe.bodies[body].at;
        self.pawns.push(Pawn {
            body,
            from,
            down: false,
        });
    }

    fn keg(&mut self, x: f32, y: f32, z: f32) -> f32 {
        let half = v(0.36, 0.42, 0.36);
        let body = self.put(v(x, y, z), half, KEG, 0.8);
        for level in [-0.24, 0.24] {
            self.recipe.trims.push(Trim::new(
                body,
                Vec3::Y * level,
                v(0.375, 0.05, 0.375),
                RUBBER,
            ));
        }
        self.kegs.push(Keg {
            body,
            burn: BURN.0 + BURN.1 * self.kegs.len() as f32,
            lit: None,
        });
        y + half.y * 2.0
    }
}

fn raise(yard: &mut Yard, level: usize) {
    match level {
        0 => {
            let top = yard.frame(0.0, 0.0, 0.0, 3.4, 1.8);
            for x in [-1.3, 0.0, 1.3] {
                yard.pawn(x, top, 0.0);
            }
        }
        1 => {
            yard.pawn(0.0, 0.0, 0.0);
            let first = yard.frame(0.0, 0.0, 0.0, 3.6, 1.7);
            for x in [-1.3, 1.3] {
                yard.pawn(x, first, 0.0);
            }
            let second = yard.frame(0.0, first, 0.0, 1.6, 1.6);
            yard.pawn(0.0, second, 0.0);
        }
        2 => {
            for x in [-2.0, 2.0] {
                let mut top = 0.0;
                for _ in 0..3 {
                    top = yard.stone(x, top, 0.0, v(0.6, 0.5, 0.6));
                }
            }
            let top = yard.wood(0.0, 3.0, 0.0, v(2.7, 0.15, 0.5));
            for x in [-2.0, 0.0, 2.0] {
                yard.pawn(x, top, 0.0);
            }
            yard.pawn(0.0, 0.0, -2.0);
        }
        3 => {
            for row in 0..3 {
                let y = row as f32 * 0.9;
                // Every other row begins and ends with half a block.
                let whole = if row == 1 { 3 } else { 4 };
                for k in 0..whole {
                    let x = (k as f32 - (whole - 1) as f32 / 2.0) * 1.8;
                    yard.stone(x, y, 1.6, v(0.89, 0.45, 0.45));
                }
                for side in [-1.0, 1.0] {
                    if row == 1 {
                        yard.stone(side * 3.15, y, 1.6, v(0.44, 0.45, 0.45));
                    }
                }
            }
            for x in [-1.6, 0.0, 1.6] {
                let top = yard.stone(x, 0.0, -1.2, v(0.5, 0.95, 0.5));
                yard.pawn(x, top, -1.2);
            }
        }
        4 => {
            for x in [-2.6, 2.6] {
                let top = yard.frame(x, 0.0, 0.0, 1.8, 1.9);
                yard.pawn(x, 0.0, 0.0);
                yard.pawn(x, top, 0.0);
            }
            for (x, y) in [
                (-0.8, 0.0),
                (0.0, 0.0),
                (0.8, 0.0),
                (-0.4, 0.84),
                (0.4, 0.84),
            ] {
                yard.keg(x, y, 0.0);
            }
        }
        5 => {
            for row in 0..5 {
                let count = 5 - row;
                for k in 0..count {
                    let x = (k as f32 - (count - 1) as f32 / 2.0) * 1.12;
                    let y = row as f32 * 0.84;
                    if row == 1 && (k == 1 || k == 2) {
                        yard.keg(x, y, 0.0);
                    } else {
                        yard.wood(x, y, 0.0, v(0.54, 0.42, 0.54));
                    }
                }
            }
            yard.pawn(0.0, 4.2, 0.0);
            for side in [-1.0, 1.0] {
                yard.pawn(side * 2.5, 0.84, 0.0);
                yard.pawn(side * 3.6, 0.0, 0.0);
            }
        }
        6 => {
            for x in [-1.9, 1.9] {
                let mut top = 0.0;
                for k in 0..6 {
                    let half = v(0.55, 0.42, 0.55);
                    top = if k < 2 {
                        yard.stone(x, top, 0.0, half)
                    } else {
                        yard.wood(x, top, 0.0, half)
                    };
                }
                yard.pawn(x, top, 0.0);
            }
            let top = yard.stone(0.0, 0.0, -2.4, v(0.8, 0.8, 0.6));
            yard.pawn(0.0, top, -2.4);
        }
        _ => {
            for (x, z) in [(-2.4, 1.4), (2.4, 1.4), (-2.4, -1.8), (2.4, -1.8)] {
                let mut top = 0.0;
                for _ in 0..4 {
                    top = yard.stone(x, top, z, v(0.55, 0.45, 0.55));
                }
                yard.pawn(x, top, z);
            }
            let mut top = 0.0;
            for _ in 0..2 {
                for x in [-1.2, 0.0, 1.2] {
                    yard.stone(x, top, 1.4, v(0.59, 0.4, 0.3));
                }
                top += 0.8;
            }
            let top = yard.frame(0.0, 0.0, -0.4, 2.0, 2.2);
            yard.keg(-0.4, 0.0, -0.4);
            yard.keg(0.4, 0.0, -0.4);
            let top = yard.frame(0.0, top, -0.4, 1.4, 1.3);
            yard.pawn(0.0, top, -0.4);
        }
    }
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % NAMES.len();
    let mut recipe = Recipe::default();
    let mut ground = Body::wall(Shape::Cuboid(v(GROUND, 0.5, GROUND)), v(0.0, -0.5, 0.0));
    ground.color = crate::scene::GRASS;
    recipe.bodies.push(ground);
    // The carriage. Its barrel is for show, because it turns.
    let fixed = [
        (
            Shape::Cuboid(v(0.42, 0.2, 0.75)),
            PIVOT - Vec3::Y * 0.5,
            WOOD,
        ),
        (
            Shape::Wheel(0.1, 0.55),
            v(-0.56, 0.55, PIVOT.z),
            RUBBER_WHEEL,
        ),
        (
            Shape::Wheel(0.1, 0.55),
            v(0.56, 0.55, PIVOT.z),
            RUBBER_WHEEL,
        ),
    ];
    for (shape, at, color) in fixed {
        let mut body = Body::wall(shape, at);
        body.color = color;
        recipe.bodies.push(body);
    }
    for (half, color) in [(v(0.3, 0.3, 0.95), STEEL), (v(0.37, 0.37, 0.12), RUBBER)] {
        recipe.trims.push(Trim::new(0, Vec3::ZERO, half, color));
    }
    let mut yard = Yard {
        recipe,
        pawns: Vec::new(),
        kegs: Vec::new(),
    };
    raise(&mut yard, level);
    let Yard {
        mut recipe,
        pawns,
        kegs,
    } = yard;
    let par = PARS[level];
    let game = Siege {
        par,
        left: par + SPARE,
        fired: 0,
        pawns,
        kegs,
        balls: Vec::new(),
        aim: (0.0, 0.14),
        from: (0.0, 0.14),
        pulled: false,
        since: 0.0,
        over: None,
        verdict: None,
    };
    game.point(&mut recipe.trims, &recipe.bodies);
    (recipe, Box::new(game))
}

/// Wood would not stand out from the carriage.
const RUBBER_WHEEL: u8 = STONE;

struct Pawn {
    body: usize,
    /// Where it stood.
    from: Vec3,
    down: bool,
}

struct Keg {
    body: usize,
    /// How long it burns, and how long it has.
    burn: f32,
    lit: Option<f32>,
}

struct Siege {
    par: u32,
    left: u32,
    fired: u32,
    pawns: Vec<Pawn>,
    kegs: Vec<Keg>,
    balls: Vec<usize>,
    /// How far the cannon turns to the left, and its angle over the ground.
    aim: (f32, f32),
    /// The same when the finger landed.
    from: (f32, f32),
    /// Whether the finger went far enough to fire.
    pulled: bool,
    /// Seconds since the last shot.
    since: f32,
    /// Seconds since it was decided.
    over: Option<f32>,
    verdict: Option<Verdict>,
}

impl Siege {
    fn way(&self) -> Vec3 {
        let (turn, tilt) = self.aim;
        Quat::from_rotation_y(turn) * Quat::from_rotation_x(tilt) * Vec3::NEG_Z
    }

    /// Turns the barrel, which is the first two trims.
    fn point(&self, trims: &mut [Trim], bodies: &[Body]) {
        let (turn, tilt) = self.aim;
        let turn = Quat::from_rotation_y(turn) * Quat::from_rotation_x(tilt);
        for (trim, along) in trims.iter_mut().zip([0.55, BARREL - 0.05]) {
            trim.at = PIVOT + self.way() * along - bodies[0].at;
            trim.turn = turn;
        }
    }

    /// Kegs that were knocked about go off.
    fn burst(&mut self, field: &mut Field, dt: f32) {
        for keg in &mut self.kegs {
            match &mut keg.lit {
                Some(since) => *since += dt,
                None if field.speed(keg.body) > FUSE => keg.lit = Some(0.0),
                None => {}
            }
        }
        let burnt = |keg: &Keg| keg.lit.is_some_and(|since| since > keg.burn);
        let Some(k) = self.kegs.iter().position(burnt) else {
            return;
        };
        let keg = self.kegs.swap_remove(k).body;
        let center = field.at(keg);
        field.remove(keg);
        field.bangs.push((center, BANG));
        for k in 0..field.bodies.len() {
            let away = field.at(k) - center;
            let distance = away.length();
            if field.bodies[k].fixed || k == keg || distance > BANG {
                continue;
            }
            let out = (away / distance.max(0.1) + Vec3::Y * 0.5) * THROW;
            let share = (1.0 - distance / BANG) / field.bodies[k].density.max(0.5);
            let before = field.world.velocity(k);
            let most = before.length().max(FASTEST);
            let after = (before + out * share).clamp_length_max(most);
            field.world.push(k, after);
        }
    }

    fn decide(&mut self) {
        let down = self.pawns.iter().filter(|pawn| pawn.down).count();
        let won = down == self.pawns.len();
        let over = self.fired.saturating_sub(self.par);
        self.verdict = Some(if won {
            Verdict {
                title: if over == 0 {
                    "Flattened!".into()
                } else {
                    "All down".into()
                },
                text: match self.fired {
                    1 => "With a single shot.".into(),
                    k if over == 0 => format!("With {k} shots."),
                    k => format!("With {k} shots. {} would earn three stars.", self.par),
                },
                stars: Some(3 - over.min(2) as u8),
                score: Some(self.fired),
            }
        } else {
            Verdict {
                title: "Out of shots".into(),
                text: match self.pawns.len() - down {
                    1 => "One pawn still stands.".into(),
                    k => format!("{k} pawns still stand."),
                },
                stars: Some(0),
                score: None,
            }
        });
    }
}

impl Game for Siege {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        self.since += dt;
        self.point(field.trims, field.bodies);
        self.burst(field, dt);
        for pawn in &mut self.pawns {
            if pawn.down {
                continue;
            }
            let (at, turn) = field.world.pose(pawn.body);
            let fell = (turn * Vec3::Y).y < 0.55 || at.y < pawn.from.y - 0.45;
            if fell || at.distance(pawn.from) > 2.5 {
                pawn.down = true;
                field.bodies[pawn.body].color = ASLEEP;
            }
        }
        if self.verdict.is_some() {
            return;
        }
        if let Some(since) = &mut self.over {
            *since += dt;
            if *since > 1.6 {
                self.decide();
            }
            return;
        }
        let won = self.pawns.iter().all(|pawn| pawn.down);
        let spent = self.left == 0 && {
            let moving = |k: usize| !field.bodies[k].fixed && field.speed(k) > 0.25;
            let calm = self.since > 2.0 && !(0..field.bodies.len()).any(moving);
            calm || self.since > PATIENCE
        };
        if won || spent {
            self.over = Some(if won { 0.0 } else { 1.0 });
        }
    }

    fn reach(&self) -> Reach {
        if self.left > 0 && self.over.is_none() && self.verdict.is_none() {
            Reach::Anywhere
        } else {
            Reach::Nowhere
        }
    }

    fn press(&mut self) {
        self.from = self.aim;
        self.pulled = false;
    }

    fn aim(&mut self, by: Vec2, _yaw: f32) {
        self.pulled = by.length() > SLACK;
        if self.pulled {
            // The muzzle goes the other way, as with a slingshot.
            self.aim = (
                (self.from.0 + by.x * TURN).clamp(-0.6, 0.6),
                (self.from.1 + by.y * TILT).clamp(TILTS.0, TILTS.1),
            );
        }
    }

    fn release(&mut self, field: &mut Field) {
        if !std::mem::take(&mut self.pulled) || self.left == 0 || self.over.is_some() {
            return;
        }
        let way = self.way();
        let mut ball = Body::new(Shape::Ball(BALL), PIVOT + way * BARREL);
        ball.color = RUBBER;
        ball.density = 7.0;
        ball.velocity = way * MUZZLE;
        ball.bounce = Some(0.1);
        self.balls.push(field.add(ball));
        self.left -= 1;
        self.fired += 1;
        self.since = 0.0;
    }

    fn cancel(&mut self) {
        self.pulled = false;
        self.aim = self.from;
    }

    fn view(&self) -> (Vec3, f32) {
        (v(0.0, 2.0, 0.4), 0.57)
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            yaw: 0.12,
            pitch: 0.33,
            ..Orbit::default()
        }
    }

    fn trace(&self, gravity: f32) -> Vec<Vec3> {
        if !self.pulled {
            return Vec::new();
        }
        let (from, way) = (PIVOT + self.way() * BARREL, self.way() * MUZZLE);
        (1..=14)
            .map(|k| k as f32 * 0.055)
            .map(|t| from + way * t + Vec3::NEG_Y * gravity * t * t / 2.0)
            .take_while(|at| at.y > 0.05)
            .collect()
    }

    fn hud(&self) -> Hud {
        let standing = self.pawns.iter().filter(|pawn| !pawn.down).count();
        Hud {
            facts: vec![
                ("Pawns", standing.to_string()),
                ("Shots left", self.left.to_string()),
            ],
            hint: (self.fired == 0)
                .then(|| "Pull back to aim, let go to fire. Knock over every pawn.".into()),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}

/// What a pawn wears once it is down.
const ASLEEP: u8 = 15;
