//! Pinball: a thumb on either half of the screen lifts the flipper on that side. Shove the
//! phone to nudge the table.

use bevy::math::{Quat, Vec2, Vec3};

use super::{Field, Game, Hud, Reach, Verdict, tray::Hold};
use crate::{
    camera::Orbit,
    scene::{
        Body, Dice, FLAT_HALF_WIDTH, GLOW, KEG, Layer, PALE, RED, ROCK, Recipe, STEEL, STONE, Shape,
    },
};

const BALLS: u32 = 3;
/// All sizes are those of a table this far to either side, and shrink with it.
const HALF: f32 = 4.75;
const BALL: f32 = 0.3;
/// How long a flipper is from its pivot, half how thick, and how far the pivot is to the side.
const FLIPPER: f32 = 1.72;
const THICK: f32 = 0.17;
const PIVOT: f32 = 2.12;
/// How far it hangs and how far it lifts, in radians, and how fast, in radians a second.
const HANGS: f32 = -0.48;
const LIFTS: f32 = 0.52;
const FLIP: f32 = 14.0;
/// The most a ball gets to, in m/s.
const FASTEST: f32 = 25.0;
/// How fast a bumper throws it back.
const KICK: f32 = 13.0;
/// Where the right one of the slings is, over the pivots of the flippers.
const SLING: [Vec2; 2] = [Vec2::new(2.45, 1.75), Vec2::new(3.35, 3.4)];
/// How long a bumper shines after a hit, in seconds.
const SHINE: f32 = 0.16;
/// How many times a shove counts, and how soon the table forgets how the phone was held.
const NUDGE: f32 = 1.6;
const FORGET: f32 = 0.4;

struct Bumper {
    body: usize,
    /// The line in its middle, which is a point for a round one.
    line: [Vec2; 2],
    radius: f32,
    /// The only side that kicks, unless all do.
    facing: Option<Vec2>,
    points: u32,
    color: u8,
    shines: f32,
}

struct Lamp {
    body: usize,
    lit: bool,
}

struct Pinball {
    /// How much smaller it is than it should be, and how tall.
    scale: f32,
    tall: f32,
    ball: usize,
    flippers: [usize; 2],
    /// How far each is up, in radians.
    lifts: [f32; 2],
    thumbs: [bool; 2],
    bumpers: Vec<Bumper>,
    lamps: Vec<Lamp>,
    hold: Hold,
    luck: Dice,
    launch: bool,
    /// Whether the ball waits to be launched.
    waits: bool,
    /// How long it has been still with both flippers down.
    stuck: f32,
    points: u32,
    left: u32,
    note: Option<(String, f32)>,
    verdict: Option<Verdict>,
}

/// Where a flipper is when it is up by `lift`. `side` is -1 or 1.
fn flipper(side: f32, lift: f32, scale: f32, tall: f32) -> (Vec3, Quat) {
    let pivot = Vec2::new(side * PIVOT * scale, base(scale, tall));
    // It points at the middle of the table.
    let way = Vec2::new(-side * lift.cos(), lift.sin());
    let at = pivot + way * FLIPPER * scale / 2.0;
    let turn = Quat::from_rotation_z(way.y.atan2(way.x) - std::f32::consts::FRAC_PI_2);
    (at.extend(0.0), turn)
}

/// The point of a line that is nearest to `at`.
fn nearest([from, to]: [Vec2; 2], at: Vec2) -> Vec2 {
    let along = to - from;
    let share = (at - from).dot(along) / along.length_squared().max(1e-6);
    from + along * share.clamp(0.0, 1.0)
}

/// How high the pivots of the flippers are.
fn base(scale: f32, tall: f32) -> f32 {
    (tall * 0.12).max(1.25 * scale)
}

pub fn build(height: f32) -> (Recipe, Box<dyn Game>) {
    let mut recipe = Recipe::default();
    let tall = (height - 1.3).min(17.0);
    let half = (tall * 0.46).min(HALF);
    let scale = half / HALF;
    let mut wall = |from: Vec2, to: Vec2, thick: f32, color: u8| {
        let along = to - from;
        let shape = Shape::Capsule(along.length() / 2.0, thick * scale);
        let mut wall = Body::wall(shape, ((from + to) / 2.0).extend(0.0))
            .angle(along.y.atan2(along.x) - std::f32::consts::FRAC_PI_2);
        wall.color = color;
        wall.grip = 0.2;
        recipe.bodies.push(wall);
    };
    let low = base(scale, tall);
    let corner = 1.7 * scale;
    let shoulder = low + 1.9 * scale;
    for side in [-1.0, 1.0] {
        let x = side * half;
        // The side, the two halves of a round corner, and the way down to the flipper.
        wall(
            Vec2::new(x, shoulder),
            Vec2::new(x, tall - corner),
            0.16,
            STONE,
        );
        let bend = Vec2::new(x - side * corner * 0.3, tall - corner * 0.3);
        wall(Vec2::new(x, tall - corner), bend, 0.16, STONE);
        wall(bend, Vec2::new(x - side * corner, tall), 0.16, STONE);
        let pivot = Vec2::new(side * (PIVOT + 0.22) * scale, low + 0.12 * scale);
        wall(Vec2::new(x, shoulder), pivot, 0.16, STONE);
    }
    wall(
        Vec2::new(corner - half, tall),
        Vec2::new(half - corner, tall),
        0.16,
        STONE,
    );
    // Between the lamps.
    let row = tall - 1.75 * scale;
    for x in [-0.75, 0.75] {
        let at = Vec2::new(x * 1.5 * scale, row);
        let reach = Vec2::Y * 0.3 * scale;
        wall(at - reach, at + reach, 0.1, STEEL);
    }
    let mut bumpers = Vec::new();
    let mut bumper = |x: f32, y: f32, radius: f32, points: u32, color: u8| {
        let radius = radius * scale;
        let at = Vec2::new(x * scale, low + (row - low) * y);
        let mut body = Body::wall(Shape::Ball(radius), at.extend(0.0));
        body.color = color;
        body.bounce = Some(0.8);
        recipe.bodies.push(body);
        bumpers.push(Bumper {
            body: recipe.bodies.len() - 1,
            line: [at; 2],
            radius,
            facing: None,
            points,
            color,
            shines: 0.0,
        });
    };
    bumper(0.0, 0.8, 0.66, 100, RED);
    bumper(-1.95, 0.64, 0.66, 100, RED);
    bumper(1.95, 0.64, 0.66, 100, RED);
    bumper(0.0, 0.47, 0.42, 50, KEG);
    // A low table has no room for these over its slings.
    if (row - low) * 0.46 > (SLING[1].y + 1.0) * scale {
        bumper(-3.0, 0.46, 0.36, 25, KEG);
        bumper(3.0, 0.46, 0.36, 25, KEG);
    }
    // Slings over the flippers throw the ball back up to the middle.
    for side in [-1.0, 1.0] {
        let line = SLING.map(|at| Vec2::new(side * at.x, at.y) * scale + Vec2::Y * low);
        let along = line[1] - line[0];
        let shape = Shape::Capsule(along.length() / 2.0, 0.14 * scale);
        let mut body = Body::wall(shape, ((line[0] + line[1]) / 2.0).extend(0.0))
            .angle(along.y.atan2(along.x) - std::f32::consts::FRAC_PI_2);
        body.color = KEG;
        recipe.bodies.push(body);
        bumpers.push(Bumper {
            body: recipe.bodies.len() - 1,
            line,
            radius: 0.14 * scale,
            facing: Some((along.perp() * side).normalize()),
            points: 10,
            color: KEG,
            shines: 0.0,
        });
    }
    let lamps = [-1.0, 0.0, 1.0].map(|x| {
        let at = Vec3::new(x * 2.25 * scale, row, 0.0);
        let mut lamp = Body::wall(Shape::Ball(0.3 * scale), at);
        lamp.color = ROCK;
        lamp.layer = Layer::Ghost;
        recipe.bodies.push(lamp);
        Lamp {
            body: recipe.bodies.len() - 1,
            lit: false,
        }
    });
    let flippers = [-1.0, 1.0].map(|side| {
        let (at, turn) = flipper(side, HANGS, scale, tall);
        let straight = (FLIPPER / 2.0 - THICK) * scale;
        let mut body = Body::mover(Shape::Capsule(straight, THICK * scale), at);
        body.turn = turn;
        body.color = GLOW;
        body.bounce = Some(0.25);
        recipe.bodies.push(body);
        recipe.bodies.len() - 1
    });
    let mut ball = Body::new(Shape::Ball(BALL * scale), Vec3::ZERO);
    ball.color = PALE;
    ball.bounce = Some(0.35);
    ball.grip = 0.4;
    ball.density = 2.0;
    recipe.bodies.push(ball);
    let game = Pinball {
        scale,
        tall,
        ball: recipe.bodies.len() - 1,
        flippers,
        lifts: [HANGS; 2],
        thumbs: [false; 2],
        bumpers,
        lamps: lamps.into(),
        hold: Hold::default(),
        luck: Dice(0x0BA1_1000),
        launch: false,
        waits: true,
        stuck: 0.0,
        points: 0,
        left: BALLS,
        note: None,
        verdict: None,
    };
    recipe.bodies.last_mut().expect("the ball is there").at = game.ramp();
    (recipe, Box::new(game))
}

impl Pinball {
    /// Where the ball waits, by the right side.
    fn ramp(&self) -> Vec3 {
        let x = (HALF - 0.16 - BALL - 0.12) * self.scale;
        Vec3::new(x, base(self.scale, self.tall) + 2.6 * self.scale, 0.0)
    }

    fn score(&mut self, points: u32) {
        self.points += points;
    }

    fn say(&mut self, note: impl Into<String>) {
        self.note = Some((note.into(), 1.8));
    }

    /// Moves the flippers. A sharp move is felt.
    fn flip(&mut self, field: &mut Field, dt: f32) {
        for (k, side) in [(0, -1.0), (1, 1.0)] {
            let goal = if self.thumbs[k] && self.verdict.is_none() {
                LIFTS
            } else {
                HANGS
            };
            let by = (goal - self.lifts[k]).clamp(-FLIP * dt, FLIP * dt);
            if by > 0.0 && self.lifts[k] == HANGS {
                field.thump(0.35);
            }
            self.lifts[k] += by;
            let (at, turn) = flipper(side, self.lifts[k], self.scale, self.tall);
            field.world.swing(self.flippers[k], at, turn, dt);
        }
    }

    /// Lets bumpers throw the ball back and lamps light up.
    fn play(&mut self, field: &mut Field, dt: f32) {
        let (at, speed) = (field.at(self.ball), field.world.velocity(self.ball));
        let reach = BALL * self.scale;
        let mut hit = None;
        for (k, bumper) in self.bumpers.iter_mut().enumerate() {
            let from = nearest(bumper.line, at.truncate()).extend(0.0);
            let away = at - from;
            let kicks = bumper
                .facing
                .is_none_or(|facing| away.truncate().dot(facing) > bumper.radius);
            let near = away.length() < bumper.radius + reach + 0.06;
            if near && kicks && bumper.shines <= SHINE * 0.5 {
                bumper.shines = SHINE;
                hit = Some((k, from, away.normalize_or(Vec3::Y)));
            }
            bumper.shines -= dt;
            let shines = bumper.shines > 0.0;
            field.bodies[bumper.body].color = if shines { GLOW } else { bumper.color };
        }
        if let Some((k, from, away)) = hit {
            let kick = KICK * self.scale.sqrt();
            let along = speed - away * speed.dot(away);
            field.world.push(self.ball, along * 0.8 + away * kick);
            field
                .bangs
                .push((from, self.bumpers[k].radius.max(0.36) * 1.9));
            field.thump(0.75);
            self.score(self.bumpers[k].points);
        }
        for k in 0..self.lamps.len() {
            let lamp = &mut self.lamps[k];
            if !lamp.lit && field.at(lamp.body).distance(at) < reach + 0.35 * self.scale {
                lamp.lit = true;
                field.bodies[lamp.body].color = GLOW;
                field.thump(0.3);
                self.score(50);
            }
        }
        if self.lamps.iter().all(|lamp| lamp.lit) {
            for lamp in &mut self.lamps {
                lamp.lit = false;
                field.bodies[lamp.body].color = ROCK;
            }
            self.score(1000);
            self.say("All three lamps! 1000 points");
            field.thump(1.0);
        }
    }

    fn drain(&mut self, field: &mut Field) {
        self.left -= 1;
        self.waits = true;
        self.launch = false;
        field.thump(1.0);
        if self.left == 0 {
            self.verdict = Some(Verdict {
                title: format!("{} points", self.points),
                text: format!("With {BALLS} balls."),
                stars: None,
                score: Some(self.points),
            });
        } else {
            self.say(match self.left {
                1 => "Last ball. Tap to launch it.".into(),
                k => format!("{k} balls left. Tap to launch."),
            });
        }
    }
}

impl Game for Pinball {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        if let Some((_, left)) = &mut self.note {
            // A ball that waits needs its note.
            *left -= if self.waits { 0.0 } else { dt };
            if *left < 0.0 {
                self.note = None;
            }
        }
        // A small table is played as fast as a tall one.
        let down = Vec3::NEG_Y * gravity * self.tall / 16.0;
        let shove = field.feel.pull.map_or(Vec3::ZERO, |pull| {
            // However the phone is held, that is level. What is left is a shove.
            let level = self.hold.level(pull, Some(FORGET), dt);
            level.with_z(0.0) * NUDGE
        });
        field.world.tilt(down + shove);
        self.flip(field, dt);
        let ball = self.ball;
        if self.waits {
            field.world.place(ball, self.ramp(), Quat::IDENTITY);
            if std::mem::take(&mut self.launch) && self.verdict.is_none() {
                self.waits = false;
                self.note = None;
                // Enough to get around the top.
                let climb = self.tall - self.ramp().y + self.luck.spread(0.4) + 1.2;
                let up = (2.0 * -down.y * climb).sqrt();
                field.world.push(ball, Vec3::Y * up);
                field.thump(0.8);
            }
            return;
        }
        field
            .world
            .push(ball, field.world.velocity(ball).clamp_length_max(FASTEST));
        self.play(field, dt);
        let (at, speed) = (field.at(ball), field.speed(ball));
        let idle = speed < 0.15 && self.thumbs == [false; 2];
        self.stuck = if idle { self.stuck + dt } else { 0.0 };
        if self.stuck > 1.2 {
            self.stuck = 0.0;
            let to = Vec3::new(self.luck.spread(3.0), 5.0, 0.0);
            field.world.push(ball, to);
        }
        let out = at.x.abs() > FLAT_HALF_WIDTH + 1.0 || at.y > self.tall + 1.0;
        if at.y < -0.6 {
            self.drain(field);
        } else if out {
            // It got through a wall, which is not the player's fault.
            self.waits = true;
            self.launch = true;
        }
    }

    fn thumbs(&mut self, down: [bool; 2]) {
        self.thumbs = down;
    }

    fn reach(&self) -> Reach {
        if self.verdict.is_some() {
            Reach::Nowhere
        } else {
            Reach::Anywhere
        }
    }

    fn press(&mut self) {
        self.launch = self.waits;
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn hud(&self) -> Hud {
        let hint = match &self.note {
            Some((note, _)) => Some(note.clone()),
            None if self.waits && self.verdict.is_none() => {
                Some("Tap to launch. Left and right thumb work the flippers.".into())
            }
            None => None,
        };
        Hud {
            facts: vec![
                ("Points", self.points.to_string()),
                ("Balls", self.left.to_string()),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
