//! Labyrinth: tilt the phone to roll a ball through a maze. Its dead ends have holes.

use bevy::math::{Vec2, Vec3};

use super::{
    Field, Game, Hud, Reach, Sight, Verdict,
    tray::{self, Ear, Hold},
};
use crate::{
    camera::Orbit,
    feel::EARTH,
    scene::{BRASS, Body, Dice, GRASS, PALE, ROCK, Recipe, SAND, STEEL, Shape, Trim},
};

pub const NAMES: [&str; 6] = [
    "First steps",
    "Detour",
    "Dead ends",
    "Switchback",
    "Long way round",
    "Needle",
];

/// About how many cells each maze has.
const CELLS: [f32; 6] = [15.0, 24.0, 35.0, 48.0, 63.0, 80.0];
/// How far its walls stand out, and half how thick they are.
const TALL: f32 = 0.55;
const THIN: f32 = 0.07;
/// Half how thick the floor is, and how deep the holes are.
const FLOOR: f32 = 0.2;
const DEEP: f32 = 1.5;
/// How many squares the goal has to a side.
const CHECKS: usize = 4;
/// How many times as fast as it should the ball falls, so that it rolls like a small one.
const QUICK: f32 = 1.7;
/// How far a finger tilts the tray where the phone cannot tell, in points for each radian.
const REACH: f32 = 420.0;

struct Labyrinth {
    height: f32,
    ball: usize,
    start: Vec3,
    goal: Vec2,
    /// Half the size of the goal.
    near: Vec2,
    radius: f32,
    hold: Hold,
    ear: Ear,
    /// Which way a finger tilts it, as a share of gravity.
    lean: Vec2,
    /// Whether the phone tells how it is held.
    tilts: bool,
    moved: bool,
    seconds: f32,
    falls: u32,
    note: Option<f32>,
    verdict: Option<Verdict>,
}

/// Which walls of a cell are open: right and up. The others belong to its neighbors.
struct Maze {
    across: usize,
    up: usize,
    right: Vec<bool>,
    above: Vec<bool>,
    /// The way from the start to each cell, by the cell before it.
    from: Vec<usize>,
}

impl Maze {
    /// One way between any two cells. The ball starts in the top left one.
    fn new(across: usize, up: usize, dice: &mut Dice) -> Self {
        let count = across * up;
        let start = (up - 1) * across;
        let mut maze = Self {
            across,
            up,
            right: vec![false; count],
            above: vec![false; count],
            from: vec![usize::MAX; count],
        };
        maze.from[start] = start;
        let mut trail = vec![start];
        while let Some(&at) = trail.last() {
            let next: Vec<usize> = maze
                .beside(at)
                .filter(|&k| maze.from[k] == usize::MAX)
                .collect();
            if next.is_empty() {
                trail.pop();
                continue;
            }
            let to = next[(dice.unit() * next.len() as f32) as usize % next.len()];
            let low = at.min(to);
            if at.abs_diff(to) == 1 {
                maze.right[low] = true;
            } else {
                maze.above[low] = true;
            }
            maze.from[to] = at;
            trail.push(to);
        }
        maze
    }

    fn beside(&self, at: usize) -> impl Iterator<Item = usize> + use<> {
        let (across, up) = (self.across, self.up);
        let (x, y) = (at % across, at / across);
        [
            (x > 0).then(|| at - 1),
            (x + 1 < across).then_some(at + 1),
            (y > 0).then(|| at.wrapping_sub(across)),
            (y + 1 < up).then_some(at + across),
        ]
        .into_iter()
        .flatten()
    }

    /// Cells that lead nowhere, except for the start and the goal.
    fn ends(&self) -> Vec<usize> {
        let mut leads = vec![false; self.from.len()];
        for (at, &from) in self.from.iter().enumerate() {
            if at != from {
                leads[from] = true;
            }
        }
        let goal = self.across - 1;
        (0..leads.len())
            .filter(|&at| !leads[at] && at != goal)
            .collect()
    }
}

/// The stretches of `count` places where `there` holds.
fn runs(count: usize, there: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut from = None;
    for k in 0..=count {
        match (from, k < count && there(k)) {
            (None, true) => from = Some(k),
            (Some(first), false) => {
                runs.push((first, k));
                from = None;
            }
            _ => {}
        }
    }
    runs
}

pub fn build(level: usize, height: f32) -> (Recipe, Box<dyn Game>) {
    let mut recipe = Recipe::default();
    let (low, high) = tray::inside(height);
    let room = high - low;
    let cell = (room.x * room.y / CELLS[level]).sqrt();
    let (across, up) = (
        (room.x / cell).round().max(3.0) as usize,
        (room.y / cell).round().max(3.0) as usize,
    );
    let cell = room / Vec2::new(across as f32, up as f32);
    let mut dice = Dice(0x02F6_E2B1 + level as u32 * 7919);
    let maze = Maze::new(across, up, &mut dice);
    let middle = |at: usize| {
        low + cell * (Vec2::new((at % across) as f32, (at / across) as f32) + Vec2::splat(0.5))
    };

    let radius = (cell.min_element() * 0.21).min(0.42);
    let hole = (cell.min_element() / 2.0 - THIN - 0.05).min(radius * 1.55);
    let ends = maze.ends();
    // The bottom of the holes.
    let half = (room / 2.0 + Vec2::splat(0.5)).extend(0.2);
    let mut bottom = Body::wall(
        Shape::Cuboid(half),
        ((low + high) / 2.0).extend(-DEEP - 0.2),
    );
    bottom.color = ROCK;
    recipe.bodies.push(bottom);
    recipe.bodies.extend(tray::sides(low, high, TALL));
    let mut floor = |shape: Shape, at: Vec2| {
        let mut slab = Body::wall(shape, at.extend(-FLOOR));
        slab.color = SAND;
        recipe.bodies.push(slab);
    };
    for y in 0..up {
        for (from, to) in runs(across, |x| !ends.contains(&(y * across + x))) {
            let at = (middle(y * across + from) + middle(y * across + to - 1)) / 2.0;
            let half = cell / 2.0 * Vec2::new((to - from) as f32, 1.0);
            floor(Shape::Cuboid(half.extend(FLOOR)), at);
        }
    }
    for &end in &ends {
        floor(Shape::Tile((cell / 2.0).extend(FLOOR), hole), middle(end));
    }
    let mut wall = |from: Vec2, to: Vec2| {
        // Its ends fill the corners, but stop at the sides of the tray.
        let from = (from - Vec2::splat(THIN)).max(low);
        let to = (to + Vec2::splat(THIN)).min(high);
        let shape = Shape::Cuboid(((to - from) / 2.0).extend(TALL / 2.0));
        let mut wall = Body::wall(shape, ((from + to) / 2.0).extend(TALL / 2.0));
        wall.color = BRASS;
        recipe.bodies.push(wall);
    };
    for y in 0..up - 1 {
        for (from, to) in runs(across, |x| !maze.above[y * across + x]) {
            let spot = |x: usize| low + cell * Vec2::new(x as f32, y as f32 + 1.0);
            wall(spot(from), spot(to));
        }
    }
    for x in 0..across - 1 {
        for (from, to) in runs(up, |y| !maze.right[y * across + x]) {
            let spot = |y: usize| low + cell * Vec2::new(x as f32 + 1.0, y as f32);
            wall(spot(from), spot(to));
        }
    }
    let goal = middle(across - 1);
    // Checkered, like a finish line.
    let square = (cell - Vec2::splat(THIN * 2.0)) / CHECKS as f32;
    for k in 0..CHECKS * CHECKS {
        let (x, y) = ((k % CHECKS) as f32, (k / CHECKS) as f32);
        let off = square * (Vec2::new(x, y) - Vec2::splat((CHECKS - 1) as f32 / 2.0));
        recipe.trims.push(Trim::new(
            0,
            (goal + off).extend(0.0) - recipe.bodies[0].at,
            (square / 2.0).extend(0.03),
            [PALE, GRASS][(k % CHECKS + k / CHECKS) % 2],
        ));
    }

    let start = middle((up - 1) * across).extend(radius + 0.02);
    let mut ball = Body::new(Shape::Ball(radius), start);
    ball.color = STEEL;
    ball.drag = 0.15;
    ball.bounce = Some(0.25);
    recipe.bodies.push(ball);
    let game = Labyrinth {
        height,
        ball: recipe.bodies.len() - 1,
        start,
        goal,
        near: cell / 2.0 - Vec2::splat(THIN),
        radius,
        hold: Hold::default(),
        ear: Ear::default(),
        lean: Vec2::ZERO,
        tilts: false,
        moved: false,
        seconds: 0.0,
        falls: 0,
        note: None,
        verdict: None,
    };
    (recipe, Box::new(game))
}

impl Labyrinth {
    fn win(&mut self) {
        let seconds = self.seconds.ceil() as u32;
        self.verdict = Some(Verdict {
            title: match self.falls {
                0 => "Clean run".into(),
                _ => "Out of the maze".into(),
            },
            text: match self.falls {
                0 => format!("{seconds} seconds, and no hole got the ball."),
                1 => format!("{seconds} seconds and one fall."),
                k => format!("{seconds} seconds and {k} falls."),
            },
            stars: Some(match self.falls {
                0 => 3,
                1 | 2 => 2,
                _ => 1,
            }),
            score: Some(seconds),
        });
    }
}

impl Game for Labyrinth {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        self.tilts = field.feel.pull.is_some();
        let pull = match field.feel.pull {
            Some(pull) => self.hold.level(pull, None, dt),
            None => self.lean.extend(-1.0).normalize() * EARTH,
        };
        let pull = pull * QUICK * gravity / EARTH;
        self.hold.look(pull, dt);
        // Shoves may lift the ball, but not over a wall.
        let pull = pull.with_z(pull.z.min(-2.0));
        self.hold.tilt(field, pull);
        let knock = self.ear.listen(field, &[self.ball], pull, dt);
        if knock > 0.9 {
            field.thump(knock / 9.0);
        }
        if let Some(left) = &mut self.note {
            *left -= dt;
            if *left < 0.0 {
                self.note = None;
            }
        }
        if self.verdict.is_some() {
            return;
        }
        let at = field.at(self.ball);
        self.moved |= at.distance(self.start) > self.radius * 1.5;
        if self.moved {
            self.seconds += dt;
        }
        if at.z > TALL {
            let speed = field.world.velocity(self.ball);
            field
                .world
                .push(self.ball, speed.with_z(speed.z.min(0.0) - 0.5));
        }
        if at.z < self.radius - DEEP * 0.75 || at.z > 3.0 {
            self.falls += 1;
            self.note = Some(2.4);
            field.thump(1.0);
            field.world.place(self.ball, self.start, Default::default());
        } else if (at.truncate() - self.goal).abs().cmplt(self.near).all() {
            field.thump(1.0);
            self.win();
        }
    }

    fn reach(&self) -> Reach {
        if self.tilts || self.verdict.is_some() {
            Reach::Nowhere
        } else {
            Reach::Anywhere
        }
    }

    fn aim(&mut self, by: Vec2, _yaw: f32) {
        self.lean = (by * Vec2::new(1.0, -1.0) / REACH).clamp_length_max(0.5);
    }

    fn release(&mut self, _field: &mut Field) {
        self.lean = Vec2::ZERO;
    }

    fn cancel(&mut self) {
        self.lean = Vec2::ZERO;
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::ZERO, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn sight(&self) -> Option<Sight> {
        Some(self.hold.sight(tray::screen(self.height)))
    }

    fn sun(&self) -> Option<Vec3> {
        Some(tray::SUN)
    }

    fn hud(&self) -> Hud {
        let hint = match self.note {
            Some(_) => Some("Down the hole. Back to the start.".into()),
            None if self.moved => None,
            None if self.tilts => {
                Some("Tilt the phone to roll the ball. As you hold it now is level.".into())
            }
            None => Some("Drag to tilt the maze.".into()),
        };
        Hud {
            facts: vec![
                ("Time", format!("{:.0}", self.seconds)),
                ("Falls", self.falls.to_string()),
            ],
            hint,
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
