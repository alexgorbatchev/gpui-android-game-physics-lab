//! Tower: drop swinging blocks on top of each other. The higher it gets, the less it takes to
//! bring it down.

use bevy::math::{Quat, Vec3};

use super::{Field, Game, Hud, Reach, Verdict};
use crate::{
    camera::Orbit,
    scene::{Body, COLORS, FLOOR_HALF, Recipe, STONE, Shape},
};

/// Half the size of the first blocks, and of the smallest.
const BLOCK: Vec3 = Vec3::new(1.2, 0.36, 1.2);
const LEAST: f32 = 0.6;
/// The top of what the tower stands on.
const BASE: f32 = 1.0;
/// How far a block hangs over the tower, and how far it swings to either side.
const DROP: f32 = 1.5;
const SWING: f32 = 2.9;
/// How many blocks may miss.
const LIVES: u32 = 3;
/// A block that lands this close to the middle of the last one counts twice.
const PERFECT: f32 = 0.14;

struct Block {
    body: usize,
    /// Where it lay when it came to rest.
    lay: f32,
}

enum Crane {
    /// A block hangs from it.
    Holds(usize),
    /// It let go of one, this long ago, which has been still for so long.
    Waits(usize, f32, f32),
    /// The next one comes after this long.
    Empty(f32),
}

struct Tower {
    crane: Crane,
    stack: Vec<Block>,
    /// The top of the tower.
    top: f32,
    /// The highest it ever was, in blocks.
    tallest: usize,
    /// The middle of the topmost block.
    middle: Vec3,
    /// How far the swing has come, in radians.
    phase: f32,
    dropped: u32,
    points: u32,
    lives: u32,
    /// Perfect ones in a row.
    streak: u32,
    note: Option<(String, f32)>,
    /// Where the hanging block is.
    hangs: Option<Vec3>,
    drop: bool,
    verdict: Option<Verdict>,
}

pub fn build() -> (Recipe, Box<dyn Game>) {
    let mut recipe = Recipe::default();
    recipe.bodies.push(Body::wall(
        Shape::Cuboid(Vec3::new(FLOOR_HALF, 0.5, FLOOR_HALF)),
        Vec3::new(0.0, -0.5, 0.0),
    ));
    let mut base = Body::wall(
        Shape::Cuboid(Vec3::new(1.45, BASE / 2.0, 1.45)),
        Vec3::Y * BASE / 2.0,
    );
    base.color = STONE;
    recipe.bodies.push(base);
    let game = Tower {
        crane: Crane::Empty(0.0),
        stack: Vec::new(),
        top: BASE,
        tallest: 0,
        middle: Vec3::ZERO,
        phase: 0.0,
        dropped: 0,
        points: 0,
        lives: LIVES,
        streak: 0,
        note: None,
        hangs: None,
        drop: false,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl Tower {
    fn half(&self) -> Vec3 {
        let wide = (BLOCK.x - 0.03 * self.dropped as f32).max(LEAST);
        Vec3::new(wide, BLOCK.y, wide)
    }

    /// Where the next block hangs now. Every other one swings the other way.
    fn swing(&self) -> Vec3 {
        let off = self.phase.sin() * SWING;
        let side = if self.dropped.is_multiple_of(2) {
            Vec3::X
        } else {
            Vec3::Z
        };
        side * off + Vec3::Y * (self.top + DROP + BLOCK.y)
    }

    fn say(&mut self, note: impl Into<String>) {
        self.note = Some((note.into(), 2.4));
    }

    fn lose(&mut self, count: u32) {
        self.lives = self.lives.saturating_sub(count);
        self.streak = 0;
        if self.lives == 0 {
            self.verdict = Some(Verdict {
                title: match self.points {
                    1 => "One point".into(),
                    k => format!("{k} points"),
                },
                text: match self.tallest {
                    1 => "The tower was one block tall.".into(),
                    k => format!("The tower was {k} blocks tall."),
                },
                stars: None,
                score: Some(self.points),
            });
        }
    }

    /// Takes off the list what fell from the tower. Gives how many did.
    fn check(&mut self, field: &Field) -> u32 {
        let before = self.stack.len();
        self.stack
            .retain(|block| field.at(block.body).y > block.lay - BLOCK.y);
        let last = self.stack.last().map(|block| field.at(block.body));
        self.top = last.map_or(BASE, |at| at.y + BLOCK.y);
        self.middle = last.unwrap_or_default().with_y(0.0);
        (before - self.stack.len()) as u32
    }

    /// The block that was dropped lies still.
    fn landed(&mut self, body: usize, field: &Field) {
        let at = field.at(body);
        let off = (at - self.middle).with_y(0.0).length();
        let on = at.y > self.top;
        let toppled = self.check(field);
        if !on || toppled > 0 {
            self.say(match toppled {
                0 => "Missed".into(),
                1 => "One fell off".to_owned(),
                k => format!("{k} fell off"),
            });
            return self.lose(1);
        }
        self.stack.push(Block { body, lay: at.y });
        self.check(field);
        self.tallest = self.tallest.max(self.stack.len());
        if off < PERFECT {
            self.streak += 1;
            self.points += 2;
            self.say(match self.streak {
                1 => "Perfect! Two points".into(),
                k => format!("Perfect, {k} in a row"),
            });
        } else {
            self.streak = 0;
            self.points += 1;
        }
    }
}

impl Game for Tower {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        if let Some((_, left)) = &mut self.note {
            *left -= dt;
            if *left < 0.0 {
                self.note = None;
            }
        }
        // Later blocks swing faster.
        self.phase += dt * (1.25 + 0.045 * self.dropped as f32).min(2.6);
        self.hangs = None;
        let drop = std::mem::take(&mut self.drop);
        match self.crane {
            _ if self.verdict.is_some() => {}
            Crane::Empty(left) if left > 0.0 => self.crane = Crane::Empty(left - dt),
            Crane::Empty(_) => {
                self.check(field);
                // It comes in from the side.
                self.phase = -std::f32::consts::FRAC_PI_2;
                let mut block = Body::new(Shape::Cuboid(self.half()), self.swing());
                block.color = (self.dropped % u32::from(COLORS)) as u8;
                block.bounce = Some(0.0);
                self.crane = Crane::Holds(field.add(block));
            }
            Crane::Holds(body) if drop => {
                self.dropped += 1;
                field.world.push(body, Vec3::ZERO);
                self.crane = Crane::Waits(body, 0.0, 0.0);
            }
            Crane::Holds(body) => {
                let at = self.swing();
                field.world.place(body, at, Quat::IDENTITY);
                self.hangs = Some(at);
            }
            Crane::Waits(body, since, still) => {
                let still = if field.speed(body) < 0.15 {
                    still + dt
                } else {
                    0.0
                };
                let gone = field.at(body).y < self.top - 1.5;
                self.crane = Crane::Waits(body, since + dt, still);
                if since > 0.3 && (still > 0.35 || since > 5.0 || gone) {
                    self.landed(body, field);
                    self.crane = Crane::Empty(0.15);
                }
            }
        }
    }

    fn reach(&self) -> Reach {
        match self.crane {
            _ if self.verdict.is_some() => Reach::Nowhere,
            Crane::Holds(_) => Reach::Anywhere,
            _ => Reach::Nowhere,
        }
    }

    fn press(&mut self) {
        self.drop = true;
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::Y * (self.top + 0.6), 0.66)
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            yaw: std::f32::consts::FRAC_PI_4,
            pitch: 0.42,
            ..Orbit::default()
        }
    }

    fn ropes(&self) -> Vec<[Vec3; 2]> {
        let half = self.half();
        self.hangs.map_or(Vec::new(), |at| {
            let hook = at + Vec3::Y * 1.6;
            let mut ropes = vec![[hook, hook + Vec3::Y * 9.0]];
            for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                ropes.push([hook, at + half * Vec3::new(x * 0.8, 1.0, z * 0.8)]);
            }
            ropes
        })
    }

    fn hud(&self) -> Hud {
        let hint = match &self.note {
            Some((note, _)) => Some(note.clone()),
            None if self.dropped == 0 => Some("Tap to drop the block.".into()),
            None => None,
        };
        Hud {
            facts: vec![
                ("Points", self.points.to_string()),
                ("Lives", self.lives.to_string()),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
