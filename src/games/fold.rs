//! Fold: marbles on two leaves that move as the halves of the phone do. Fold it a little,
//! fast, to toss them at a star.

use std::f32::consts::FRAC_PI_4;

use bevy::math::{Quat, Vec3};

use super::{Field, Game, Hud, Reach, Verdict, tray::Ear};
use crate::{
    camera::Orbit,
    scene::{
        Body, COLORS, Dice, FLOOR_HALF, GLOW, RUBBER, Recipe, STONE, Shape, Trim, UNSEEN, WOOD,
    },
};

/// Half the size of a leaf: from the fold to its edge, how thick it is, and along the fold.
const LEAF: Vec3 = Vec3::new(2.7, 0.22, 3.4);
/// How high the fold is over the floor.
const HINGE: f32 = 1.1;
/// Half the size of the rim that keeps marbles on a leaf.
const RIM: Vec3 = Vec3::new(0.12, 0.4, 3.4);
const MARBLES: usize = 20;
const MARBLE: f32 = 0.34;
/// How many times as far as the phone's halves the leaves move, and how far at most.
const GAIN: f32 = 1.6;
const STEEPEST: f32 = 1.1;
/// How far a finger lifts them, and how fast, in radians a second.
const FLAP: f32 = 0.75;
const LIFT: f32 = 5.0;
const FASTEST: f32 = 6.5;
/// A hinge tells its angle in steps. This evens them out, a second.
const EVEN: f32 = 24.0;
/// The fastest a marble flies up, in m/s, so that it stays in sight.
const THROW: f32 = 12.5;
/// How long a round takes, in seconds.
const ROUND: f32 = 45.0;
const STAR: f32 = 0.5;
/// How long a new star takes to grow, in seconds. Only a grown one can be hit.
const GROW: f32 = 0.6;

struct Fold {
    /// Each leaf with its rim, left and right.
    leaves: [[usize; 2]; 2],
    marbles: Vec<usize>,
    /// How far the leaves are up, in radians.
    lift: f32,
    luck: Dice,
    ear: Ear,
    star: Vec3,
    /// How long it has hung there.
    age: f32,
    /// Whether the phone tells how far it is folded, and whether a finger is down.
    folds: bool,
    finger: bool,
    /// How far the phone was folded when the scene began.
    began: Option<f32>,
    left: f32,
    running: bool,
    points: u32,
    verdict: Option<Verdict>,
}

/// Where a leaf and its rim are with the leaves up by `lift`. `side` is -1 or 1.
fn places(side: f32, lift: f32) -> [(Vec3, Quat); 2] {
    let turn = Quat::from_rotation_z(side * lift);
    let hinge = Vec3::Y * HINGE;
    let leaf = Vec3::new(side * LEAF.x, -LEAF.y, 0.0);
    let rim = Vec3::new(side * (LEAF.x * 2.0 - RIM.x), RIM.y, 0.0);
    [(hinge + turn * leaf, turn), (hinge + turn * rim, turn)]
}

pub fn build() -> (Recipe, Box<dyn Game>) {
    let mut recipe = Recipe::default();
    recipe.bodies.push(Body::wall(
        Shape::Cuboid(Vec3::new(FLOOR_HALF, 0.5, FLOOR_HALF)),
        Vec3::new(0.0, -0.5, 0.0),
    ));
    let mut wall = |half: Vec3, at: Vec3, color: u8| {
        let mut wall = Body::wall(Shape::Cuboid(half), at);
        wall.color = color;
        recipe.bodies.push(wall);
    };
    // Nothing leaves the leaves, as high as a marble gets.
    let (wide, deep, tall) = (LEAF.x * 2.0 + 0.15, LEAF.z + 0.1, 8.0);
    for side in [-1.0, 1.0] {
        let end = Vec3::new(wide + 0.1, tall, 0.1);
        wall(end, Vec3::new(0.0, tall, side * (deep + 0.1)), UNSEEN);
        let flank = Vec3::new(0.1, tall, deep + 0.2);
        wall(flank, Vec3::new(side * (wide + 0.1), tall, 0.0), UNSEEN);
    }
    wall(
        Vec3::new(0.35, HINGE / 2.0 - LEAF.y, LEAF.z),
        Vec3::Y * (HINGE / 2.0 - LEAF.y),
        STONE,
    );
    let leaves = [-1.0, 1.0].map(|side| {
        let mut one = 0;
        places(side, 0.0).map(|(at, turn)| {
            let mut part = Body::mover(Shape::Cuboid([LEAF, RIM][one]), at);
            part.turn = turn;
            part.color = [WOOD, RUBBER][one].max(STONE);
            one += 1;
            recipe.bodies.push(part);
            recipe.bodies.len() - 1
        })
    });
    let mut luck = Dice(0x00F0_1DED);
    let marbles = (0..MARBLES)
        .map(|k| {
            let at = Vec3::new(
                (k % 5) as f32 * 1.7 - 3.4 + luck.spread(0.2),
                HINGE + 0.6 + (k / 5) as f32 * 0.1,
                (k / 5) as f32 * 1.4 - 2.1 + luck.spread(0.2),
            );
            let mut marble = Body::new(Shape::Ball(MARBLE), at);
            marble.color = (k % COLORS as usize) as u8;
            marble.bounce = Some(0.3);
            recipe.bodies.push(marble);
            recipe.bodies.len() - 1
        })
        .collect();
    let mut game = Fold {
        leaves,
        marbles,
        lift: 0.0,
        star: Vec3::ZERO,
        age: GROW,
        luck,
        ear: Ear::default(),
        folds: false,
        finger: false,
        began: None,
        left: ROUND,
        running: false,
        points: 0,
        verdict: None,
    };
    game.hang();
    let mut core = Trim::new(0, game.star - recipe.bodies[0].at, Vec3::splat(STAR), GLOW);
    // Two squares across each other make eight points. The ball hidden in the middle gives the
    // light.
    recipe.trims.extend([core, core]);
    core.round = true;
    recipe.trims.push(core);
    game.shape_star(&mut recipe.trims, recipe.bodies[0].at);
    (recipe, Box::new(game))
}

impl Fold {
    /// Hangs the star somewhere else, higher as the player gets better, and always over the
    /// edges of the leaves.
    fn hang(&mut self) {
        let high = 5.6 + (self.points as f32 * 0.12).min(2.0);
        self.star = Vec3::new(
            self.luck.spread(2.8),
            high + self.luck.spread(0.5),
            self.luck.spread(2.0),
        );
    }

    /// Shows the star where it hangs, as big as it has grown, and turns it. `from` is where the
    /// body is that wears it.
    fn shape_star(&self, trims: &mut [Trim], from: Vec3) {
        let size = STAR * (self.age / GROW).min(1.0);
        for (k, part) in trims.iter_mut().enumerate() {
            part.at = self.star - from;
            part.turn = Quat::from_rotation_z(self.age * 0.9 + k as f32 * FRAC_PI_4);
            part.half = match part.round {
                true => Vec3::splat(size * 0.2),
                false => Vec3::new(size, size, size * 0.22),
            };
        }
    }

    /// How far up the leaves should be.
    fn goal(&mut self, fold: Option<f32>) -> f32 {
        let folded = fold.map_or(0.0, |angle| (180.0 - angle).max(0.0).to_radians() / 2.0);
        let up = if self.finger { FLAP } else { 0.0 };
        (folded * GAIN + up).min(STEEPEST)
    }
}

impl Game for Fold {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        self.folds = field.feel.fold.is_some();
        let goal = self.goal(field.feel.fold);
        let fastest = if self.finger { LIFT } else { FASTEST };
        let by = (goal - self.lift) * (1.0 - (-dt * EVEN).exp());
        self.lift += by.clamp(-fastest * dt, fastest * dt);
        for (side, parts) in [-1.0, 1.0].into_iter().zip(self.leaves) {
            for (part, (at, turn)) in parts.into_iter().zip(places(side, self.lift)) {
                field.world.swing(part, at, turn, dt);
            }
        }
        if by.abs() > 1e-4 {
            field.world.rouse();
        }
        for &k in &self.marbles {
            let at = field.at(k);
            let speed = field.world.velocity(k);
            if speed.y > THROW {
                field.world.push(k, speed * THROW / speed.y);
            }
            // Under a leaf, or out over the walls.
            if at.y < MARBLE * 1.6 || at.y > 16.0 {
                let to = Vec3::new(self.luck.spread(1.5), 5.0, self.luck.spread(2.4));
                field.world.place(k, to, Quat::IDENTITY);
            }
        }
        let knock = self
            .ear
            .listen(field, &self.marbles, Vec3::NEG_Y * gravity, dt);
        if knock > 3.0 {
            field.thump(knock / 28.0);
        }
        let began = *self.began.get_or_insert(goal);
        self.running |= (goal - began).abs() > 0.12;
        if !self.running || self.verdict.is_some() {
            return;
        }
        self.left -= dt;
        self.age += dt;
        self.shape_star(field.trims, field.bodies[0].at);
        let mut near = self
            .marbles
            .iter()
            .map(|&k| field.at(k).distance(self.star));
        if self.age >= GROW && near.any(|far| far < STAR + MARBLE + 0.12) {
            self.points += 1;
            self.age = 0.0;
            field.bangs.push((self.star, 1.4));
            field.thump(1.0);
            self.hang();
        }
        if self.left <= 0.0 {
            self.left = 0.0;
            self.verdict = Some(Verdict {
                title: match self.points {
                    1 => "One star".into(),
                    k => format!("{k} stars"),
                },
                text: format!("In {ROUND:.0} seconds, with {MARBLES} marbles."),
                stars: None,
                score: Some(self.points),
            });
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
        self.finger = true;
    }

    fn release(&mut self, _field: &mut Field) {
        self.finger = false;
    }

    fn cancel(&mut self) {
        self.finger = false;
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::Y * 3.4, 0.84)
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            yaw: 0.0,
            pitch: 0.5,
            ..Orbit::default()
        }
    }

    fn hud(&self) -> Hud {
        let hint = match self.running {
            true => None,
            false if self.folds => {
                Some("Fold the phone a little, fast, to toss marbles at the star.".into())
            }
            false => Some("Tap to toss marbles at the star.".into()),
        };
        Hud {
            facts: vec![
                ("Stars", self.points.to_string()),
                ("Time", format!("{:.0}", self.left.ceil())),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
