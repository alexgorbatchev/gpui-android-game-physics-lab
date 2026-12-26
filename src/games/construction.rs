//! Construction: build something out of parts, and see whether it stands up to what comes.

use bevy::math::{Quat, Vec2, Vec3};

use super::{
    Field, Game, Hud, Key, Reach, Tip, Touch, Verdict,
    kit::{self, Bench, GRID, Kind, Laid, Part, Stuff},
};
use crate::{
    camera::Orbit,
    saves,
    scene::{
        BRASS, Body, GLASS, HULL, LAMP, PALE, RED, ROCK, RUBBER, RUBBLE, Recipe, STEEL, Scene,
        Shape, Trim, WOOD,
    },
};

pub const NAMES: [&str; 10] = [
    "First tower",
    "Heavy load",
    "Hail",
    "Lookout",
    "Under fire",
    "Earthquake",
    "Wrecking ball",
    "Rockslide",
    "Shaky ground",
    "The bunker",
];

/// What comes once the player lets go.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Trial {
    /// A crane sets down this many tonnes.
    Load(f32),
    /// So many stones fall from the sky.
    Hail(usize),
    /// Wind that pushes this hard at its worst, in kilonewtons a square meter.
    Storm(f32),
    /// So many shots.
    Cannon(usize),
    /// The ground shakes this far to either side, in meters.
    Quake(f32),
    /// An iron ball of so many tonnes swings through.
    Ball(f32),
    /// So many boulders.
    Slide(usize),
}

struct Level {
    /// What to do, and what must not happen.
    goal: &'static str,
    budget: u32,
    /// The most that three stars and two may cost.
    stars: (u32, u32),
    /// How high something must reach, in meters: what is built, the load, or what must be kept
    /// from harm.
    line: Option<f32>,
    ward: Option<(Kind, bool)>,
    trials: &'static [Trial],
    /// How long all must hold after the last of them, in seconds.
    hold: f32,
}

const LEVELS: [Level; NAMES.len()] = [
    Level {
        goal: "Build past the line at 3 m. It must stand for 10 seconds.",
        budget: 90,
        stars: (20, 40),
        line: Some(3.0),
        ward: None,
        trials: &[],
        hold: 10.0,
    },
    Level {
        goal: "The crane sets down 3 tonnes. Hold them above the line at 2 m.",
        budget: 90,
        stars: (36, 60),
        line: Some(2.0),
        ward: None,
        trials: &[Trial::Load(3.0)],
        hold: 5.0,
    },
    Level {
        goal: "Stones are about to fall. Put a roof over the figure.",
        budget: 90,
        stars: (30, 50),
        line: None,
        ward: Some((Kind::Figure, true)),
        trials: &[Trial::Hail(14)],
        hold: 2.0,
    },
    Level {
        goal: "Take the figure up to the line at 3 m, safe from the storm.",
        budget: 120,
        stars: (56, 85),
        line: Some(3.0),
        ward: Some((Kind::Figure, false)),
        trials: &[Trial::Storm(2.2)],
        hold: 3.0,
    },
    Level {
        goal: "Shield the globe from four shots of the cannon.",
        budget: 90,
        stars: (50, 75),
        line: None,
        ward: Some((Kind::Globe, true)),
        trials: &[Trial::Cannon(4)],
        hold: 2.0,
    },
    Level {
        goal: "Reach the line at 4.5 m with a tower that outlasts an earthquake.",
        budget: 130,
        stars: (45, 80),
        line: Some(4.5),
        ward: None,
        trials: &[Trial::Quake(0.1)],
        hold: 3.0,
    },
    Level {
        goal: "Two tonnes of iron swing at the figure. Stop them.",
        budget: 130,
        stars: (60, 95),
        line: None,
        ward: Some((Kind::Figure, true)),
        trials: &[Trial::Ball(2.0)],
        hold: 2.0,
    },
    Level {
        goal: "Boulders roll down the hill. Keep them off the globe.",
        budget: 130,
        stars: (60, 95),
        line: None,
        ward: Some((Kind::Globe, true)),
        trials: &[Trial::Slide(6)],
        hold: 2.0,
    },
    Level {
        goal: "Hold 4 tonnes above the line at 4 m while the ground shakes.",
        budget: 160,
        stars: (70, 110),
        line: Some(4.0),
        ward: None,
        trials: &[Trial::Load(4.0), Trial::Quake(0.085)],
        hold: 3.0,
    },
    Level {
        goal: "Keep the globe above 1 m through shots, hail and a quake.",
        budget: 200,
        stars: (130, 165),
        line: Some(1.0),
        ward: Some((Kind::Globe, false)),
        trials: &[Trial::Cannon(4), Trial::Hail(12), Trial::Quake(0.07)],
        hold: 3.0,
    },
];

/// Half as wide and as deep as the ground to build on, in grid steps.
const PLOT: (i32, i32) = (12, 12);
/// How far something may sink below the line, in meters.
const SLACK: f32 = 0.12;
/// The knock that hurts, as a change of speed in m/s.
const FRAIL: f32 = 2.4;
const TOUGH: f32 = 3.4;
/// The same for what hits them where they stand, in tonnes times m/s.
const BLOW: f32 = 0.3;
/// The load, by half its size, and where it hangs at first.
const CRATE: Vec3 = Vec3::new(0.75, 0.45, 0.75);
const HUNG: f32 = 7.0;
/// How fast the crane lets it down, in m/s.
const LOWER: f32 = 1.5;
/// Where hail hangs, and how heavy a stone is.
const CLOUD: f32 = 7.4;
const HAIL: f32 = 0.2;
/// Where the cannon stands, and how fast a ball leaves it.
const CANNON: Vec3 = Vec3::new(0.0, 0.8, -6.8);
const MUZZLE: f32 = 19.0;
const BALL: f32 = 0.19;
/// What the wrecking ball hangs from, how long its chain is, and how far it is pulled back.
const PIVOT: Vec3 = Vec3::new(0.0, 8.5, 0.0);
const CHAIN: f32 = 7.4;
const PULLED: f32 = 0.92;
const IRON: f32 = 0.5;
/// Where the fan turns.
const FAN: Vec3 = Vec3::new(0.0, 3.4, -8.0);
/// The hill, by where it ends and how steep it is.
const FOOT: Vec3 = Vec3::new(0.0, -0.1, -4.0);
const STEEP: f32 = 0.5;
const SLOPE: f32 = 7.5;

const TEST: usize = 1;
const EDIT: usize = 2;
/// Clear of the buttons that the kit has.
const OWN: usize = 1000;

/// What a level sets up besides the parts.
#[derive(Default)]
struct Set {
    plate: usize,
    hook: usize,
    crate_: usize,
    /// The joint between them.
    chain: usize,
    stones: Vec<(usize, usize)>,
    cannon: usize,
    fan: usize,
    ball: usize,
    /// The joint that holds the ball back.
    catch: usize,
    gate: usize,
    rocks: Vec<usize>,
    /// The first of the trims that show the line.
    line: usize,
}

/// A run of the plan.
struct Run {
    /// Which trial is on, and for how long.
    trial: usize,
    since: f32,
    /// How long all held since the last one.
    held: f32,
    /// Seconds since the start.
    clock: f32,
    fired: usize,
    /// How far down the crane is, and how long the load has stood by itself.
    down: f32,
    eased: f32,
    let_go: bool,
    /// How exposed each part is to the wind, up to 1.
    bare: Vec<f32>,
    /// How fast what must not be harmed went of late.
    pace: [Vec3; 3],
    /// How fast every body went one step ago.
    before: Vec<Vec3>,
    failed: Option<&'static str>,
}

struct Construction {
    level: usize,
    bench: Bench,
    set: Set,
    laid: Laid,
    run: Option<Run>,
    /// Where the plan broke first the last time.
    weak: Option<Vec3>,
    note: Option<(&'static str, f32)>,
    /// Whether the player moved a part yet.
    moved: bool,
    wide: bool,
    /// What things hang from now.
    ropes: Vec<[Vec3; 2]>,
    verdict: Option<Verdict>,
}

fn name(level: usize) -> String {
    format!("construction-{level}")
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let level = level % LEVELS.len();
    let Level { budget, ward, .. } = LEVELS[level];
    let ward = ward.map(|(kind, pinned)| {
        let (x, z) = if pinned { (-1, -1) } else { (-1, 8) };
        (Part::new(kind, Stuff::Wood, [x, 0, z]), pinned)
    });
    let mut parts: Vec<Part> = ward.iter().map(|(part, _)| *part).collect();
    if let Some(kept) = saves::load(&name(level)) {
        parts.retain(|part| kept.lines().all(|line| !line.starts_with(part.kind.name())));
        parts.extend(kit::read(&kept));
    }
    let mut bench = Bench::new(parts, PLOT);
    bench.limit = Some(budget);
    bench.pinned = ward.is_some_and(|(_, pinned)| pinned);
    let mut game = Construction {
        level,
        bench,
        set: Set::default(),
        laid: Laid::default(),
        run: None,
        weak: None,
        note: None,
        moved: false,
        wide: false,
        ropes: Vec::new(),
        verdict: None,
    };
    let recipe = game.lay();
    (recipe, Box::new(game))
}

/// Something that takes no part while the player builds.
fn prop(recipe: &mut Recipe, loose: bool, mut body: Body) -> usize {
    body.fixed |= !loose;
    recipe.bodies.push(body);
    recipe.bodies.len() - 1
}

fn painted(mut body: Body, color: u8) -> Body {
    body.color = color;
    body
}

/// How far the wrecking ball is from its pivot at first.
fn pulled() -> Vec3 {
    Vec3::new(0.0, -PULLED.cos(), -PULLED.sin()) * CHAIN
}

/// Where each stone hangs.
fn hail(k: usize) -> Vec3 {
    // A sunflower fills a disk evenly, in no order that shows.
    let turn = k as f32 * 2.4;
    let far = 0.15 + 0.36 * (k as f32).sqrt();
    let high = CLOUD + 0.3 * (k as f32 * 1.7).sin();
    Vec3::new(turn.cos() * far, high, turn.sin() * far)
}

impl Construction {
    fn rules(&self) -> &'static Level {
        &LEVELS[self.level]
    }

    /// The whole scene, as the plan is now: at rest, or let loose.
    fn lay(&mut self) -> Recipe {
        let loose = self.run.is_some();
        let mut recipe = Recipe::default();
        self.set = Set {
            plate: kit::ground(PLOT, 0.12, &mut recipe),
            ..Set::default()
        };
        self.set.line = recipe.trims.len();
        if let Some(line) = self.rules().line {
            let half = Vec3::new(PLOT.0 as f32, 0.0, PLOT.1 as f32) * GRID + Vec3::splat(0.2);
            let from = recipe.bodies[0].at;
            for (x, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let at = Vec3::new(x * half.x, line, z * half.z) - from;
                let mut long = half * Vec3::new(1.0 - f32::abs(x), 0.0, 1.0 - f32::abs(z));
                long += Vec3::splat(0.03);
                recipe.trims.push(Trim::new(0, at, long, RED));
            }
            for (x, z) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                let at = Vec3::new(x * half.x, line / 2.0, z * half.z) - from;
                let long = Vec3::new(0.03, line / 2.0, 0.03);
                recipe.trims.push(Trim::new(0, at, long, PALE));
            }
        }
        for trial in self.rules().trials {
            self.stage(*trial, loose, &mut recipe);
        }
        self.laid = kit::lay(&self.bench.parts, &mut recipe, loose);
        if let Some(at) = self.weak.filter(|_| !loose) {
            let from = recipe.bodies[0].at;
            for axis in 0..3 {
                let mut half = Vec3::splat(0.03);
                half[axis] = 0.75;
                recipe.trims.push(Trim::new(0, at - from, half, RED));
            }
        }
        if !loose {
            // Nothing moves, so nothing needs to hang.
            recipe.joints.clear();
        }
        recipe
    }

    /// Sets up what a trial needs, which can be seen from the start.
    fn stage(&mut self, trial: Trial, loose: bool, recipe: &mut Recipe) {
        let set = &mut self.set;
        match trial {
            Trial::Load(weight) => {
                let at = Vec3::Y * HUNG;
                let hook = Body::mover(Shape::Cuboid(Vec3::splat(0.12)), at + Vec3::Y * 1.3);
                set.hook = prop(recipe, true, painted(hook, STEEL));
                let mut load = Body::new(Shape::Cuboid(CRATE), at);
                load.density = weight / (CRATE.element_product() * 8.0);
                load.bounce = Some(0.0);
                load.drag = 0.4;
                set.crate_ = prop(recipe, loose, painted(load, STEEL));
                for side in [-1.0, 1.0] {
                    let at = Vec3::X * side * 0.45;
                    let half = Vec3::new(0.07, CRATE.y + 0.012, CRATE.z + 0.012);
                    let trim = Trim::new(set.crate_, at, half, LAMP);
                    recipe.trims.push(trim);
                }
                set.chain = recipe.joints.len();
                let top = at + Vec3::Y * CRATE.y;
                recipe.joints.push(kit::plain(set.hook, set.crate_, top));
            }
            Trial::Hail(count) => {
                for k in 0..count {
                    let mut stone = Body::new(Shape::Ball(HAIL), hail(k));
                    stone.density = 3.0;
                    stone.bounce = Some(0.1);
                    let body = prop(recipe, loose, painted(stone, ROCK));
                    set.stones.push((body, recipe.joints.len()));
                    let from = hail(k) + Vec3::Y * 0.6;
                    recipe.joints.push(kit::plain(0, body, from));
                }
            }
            Trial::Storm(_) => {
                let hub = Body::mover(Shape::Cuboid(Vec3::new(0.22, 0.22, 0.3)), FAN);
                set.fan = prop(recipe, true, painted(hub, BRASS));
                for k in 0..5 {
                    let turn = Quat::from_rotation_z(k as f32 * std::f32::consts::TAU / 5.0);
                    let mut blade = Trim::new(
                        set.fan,
                        turn * Vec3::Y * 1.1,
                        Vec3::new(0.3, 0.95, 0.03),
                        PALE,
                    );
                    blade.turn = turn * Quat::from_rotation_y(0.5);
                    recipe.trims.push(blade);
                }
                let high = FAN.y / 2.0;
                let mast = Shape::Cuboid(Vec3::new(0.14, high, 0.14));
                let at = FAN.with_y(high) - Vec3::Z * 0.5;
                prop(recipe, true, Body::stone(mast, at));
            }
            Trial::Cannon(_) => {
                let quarter = std::f32::consts::FRAC_PI_2;
                let barrel = Shape::Cuboid(Vec3::new(0.24, 0.24, 0.85));
                let mut barrel = painted(Body::wall(barrel, CANNON + Vec3::Y * 0.1), STEEL);
                barrel.turn = Quat::from_rotation_x(-0.06);
                set.cannon = prop(recipe, true, barrel);
                for (z, half) in [(0.82, 0.3), (-0.75, 0.29)] {
                    let half = Vec3::new(half, half, 0.1);
                    let ring = Trim::new(set.cannon, Vec3::Z * z, half, RUBBER);
                    recipe.trims.push(ring);
                }
                let bed = Shape::Cuboid(Vec3::new(0.3, 0.16, 0.7));
                let at = CANNON - Vec3::new(0.0, 0.32, 0.25);
                prop(recipe, true, painted(Body::wall(bed, at), WOOD));
                for x in [-0.45, 0.45] {
                    let at = CANNON.with_y(0.4) + Vec3::X * x;
                    let mut wheel = Body::wall(Shape::Drum(0.09, 0.52), at);
                    wheel.turn = Quat::from_rotation_y(quarter);
                    prop(recipe, true, painted(wheel, HULL));
                }
            }
            Trial::Quake(_) => {
                // Striped along its edge, as anything is that moves by itself.
                let half = recipe.bodies[set.plate].shape.half_extents();
                for k in 0..26 {
                    let across = (k as f32 / 12.5 - 1.0) * half.x;
                    let color = if k % 2 == 0 { LAMP } else { RUBBER };
                    for side in [-1.0, 1.0] {
                        let long = Vec3::new(half.x / 26.0, 0.09, 0.02);
                        let at = Vec3::new(across * 25.0 / 26.0, 0.1, side * half.z);
                        recipe.trims.push(Trim::new(set.plate, at, long, color));
                        let (at, long) = (
                            Vec3::new(at.z, at.y, at.x),
                            Vec3::new(long.z, long.y, long.x),
                        );
                        recipe.trims.push(Trim::new(set.plate, at, long, color));
                    }
                }
            }
            Trial::Ball(weight) => {
                let at = PIVOT + pulled();
                let mut ball = Body::new(Shape::Ball(IRON), at);
                ball.density = weight / (4.19 * IRON.powi(3));
                ball.bounce = Some(0.0);
                set.ball = prop(recipe, loose, painted(ball, HULL));
                recipe.joints.push(kit::plain(0, set.ball, PIVOT));
                set.catch = recipe.joints.len();
                recipe.joints.push(kit::plain(0, set.ball, at));
            }
            Trial::Slide(count) => {
                let turn = Quat::from_rotation_x(STEEP);
                let half = Vec3::new(2.6, 0.2, SLOPE / 2.0);
                let hill = |x: f32, y: f32, z: f32| FOOT + turn * Vec3::new(x, y, z);
                let mut slab = Body::stone(Shape::Cuboid(half), hill(0.0, -0.2, -half.z));
                slab.turn = turn;
                prop(recipe, true, slab);
                for x in [-2.6, 2.6] {
                    let rail = Shape::Cuboid(Vec3::new(0.12, 0.45, half.z));
                    let mut rail = Body::stone(rail, hill(x, 0.1, -half.z));
                    rail.turn = turn;
                    prop(recipe, true, rail);
                }
                let gate = Shape::Cuboid(Vec3::new(2.4, 0.5, 0.08));
                let mut gate = Body::mover(gate, hill(0.0, 0.5, -4.6));
                gate.turn = turn;
                set.gate = prop(recipe, true, painted(gate, WOOD));
                for k in 0..count {
                    let (x, row) = ((k % 3) as f32 - 1.0, (k / 3) as f32);
                    let at = hill(x * 1.25 + row * 0.2, 0.62, -5.4 - row * 1.25);
                    let mut rock = Body::new(Shape::Ball(0.52), at);
                    rock.density = 1.9;
                    rock.bounce = Some(0.1);
                    rock.turn = Quat::from_rotation_y(k as f32);
                    let color = if k % 2 == 0 { ROCK } else { RUBBLE };
                    set.rocks.push(prop(recipe, loose, painted(rock, color)));
                }
            }
        }
    }

    /// The ropes and chains that nothing has let go of yet.
    fn hang(&self, field: &Field) -> Vec<[Vec3; 2]> {
        let (set, run) = (&self.set, self.run.as_ref());
        let sky = Vec3::Y * 14.0;
        let mut ropes = Vec::new();
        for (k, trial) in self.rules().trials.iter().enumerate() {
            // What is over has let go of everything.
            let gone = run.is_some_and(|run| run.trial > k);
            let on = run.filter(|run| run.trial == k && run.since >= 0.0);
            match trial {
                Trial::Load(_) => {
                    let hook = field.at(set.hook);
                    ropes.push([hook, hook + sky]);
                    if !run.is_some_and(|run| run.let_go) {
                        let (at, turn) = field.world.pose(set.crate_);
                        for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                            let corner = CRATE * Vec3::new(x * 0.6, 1.0, z);
                            ropes.push([hook, at + turn * corner]);
                        }
                    }
                }
                Trial::Hail(_) if !gone => {
                    let cut = on.map_or(0, |run| run.fired);
                    for (body, _) in &set.stones[cut..] {
                        let at = field.at(*body);
                        ropes.push([at, at + sky]);
                    }
                }
                Trial::Ball(_) => {
                    let at = field.at(set.ball);
                    ropes.push([at, PIVOT]);
                    ropes.push([PIVOT, PIVOT + sky]);
                    if on.is_none() && !gone {
                        ropes.push([at, at + Vec3::new(0.0, 7.0, -9.0)]);
                    }
                }
                // Streaks of air, which show where it blows.
                Trial::Storm(_) => {
                    let Some(t) = on.map(|run| run.since) else {
                        continue;
                    };
                    for k in 0..12 {
                        let k = k as f32;
                        let (x, y) = ((k * 2.4).sin() * 3.2, 0.5 + (k * 1.7) % 4.6);
                        let z = (t * 13.0 + k * 3.1) % 15.0 - 7.0;
                        let from = Vec3::new(x, y, z);
                        ropes.push([from, from + Vec3::Z * 1.1]);
                    }
                }
                _ => {}
            }
        }
        ropes
    }

    fn ward(&self) -> Option<usize> {
        let mut parts = self.bench.parts.iter();
        parts.position(|part| part.kind.ward())
    }

    /// Whether the plan reaches the line as the level asks. The load is not there yet.
    fn reaches(&self) -> bool {
        let Some(line) = self.rules().line else {
            return true;
        };
        match self.ward() {
            Some(ward) => self.bench.parts[ward].low.y as f32 * GRID > line - 0.01,
            None => self.bench.height() > line - 0.01,
        }
    }

    /// Lets the plan loose.
    fn test(&mut self) {
        if self.bench.bare() && self.rules().ward.is_none() {
            return self.say("Build something first.");
        }
        if !self.reaches() {
            return self.say(match self.ward() {
                Some(_) => "Put it above the line first.",
                None => "It has to reach the line first.",
            });
        }
        self.keep();
        self.bench.chosen = None;
        self.bench.changed = true;
        self.weak = None;
        self.run = Some(Run {
            trial: 0,
            since: -1.0,
            held: 0.0,
            clock: 0.0,
            fired: 0,
            down: 0.0,
            eased: 0.0,
            let_go: false,
            bare: self.bare(),
            pace: [Vec3::ZERO; 3],
            before: Vec::new(),
            failed: None,
        });
    }

    /// Goes back to the plan.
    fn edit(&mut self) {
        self.weak = self.laid.first;
        self.run = None;
        self.bench.changed = true;
    }

    fn say(&mut self, note: &'static str) {
        self.note = Some((note, 2.6));
    }

    fn keep(&mut self) {
        if std::mem::take(&mut self.bench.fresh) {
            saves::keep(&name(self.level), self.bench.text());
        }
    }

    /// How much of each part the wind meets, before anything moves.
    fn bare(&self) -> Vec<f32> {
        let parts = &self.bench.parts;
        let blown = |part: &Part| {
            const ACROSS: usize = 4;
            let (low, high) = (part.low.as_vec3() * GRID, part.high().as_vec3() * GRID);
            let free = (0..ACROSS * ACROSS).filter(|k| {
                let share = Vec2::new((k % ACROSS) as f32, (k / ACROSS) as f32);
                let share = (share + 0.5) / ACROSS as f32;
                let at = low.truncate() + (high - low).truncate() * share;
                !parts.iter().any(|other| {
                    let (a, b) = (other.low.as_vec3() * GRID, other.high().as_vec3() * GRID);
                    b.z < low.z + 0.01
                        && at.cmpgt(a.truncate()).all()
                        && at.cmplt(b.truncate()).all()
                })
            });
            free.count() as f32 / (ACROSS * ACROSS) as f32
        };
        parts.iter().map(blown).collect()
    }

    /// One step of the trial that is on. True once it is over.
    fn try_out(&mut self, trial: Trial, field: &mut Field, dt: f32, gravity: f32) -> bool {
        let Some(run) = &mut self.run else {
            return true;
        };
        let (set, t) = (&self.set, run.since);
        match trial {
            Trial::Load(_) => {
                if run.let_go {
                    run.eased += dt;
                    let up = Vec3::Y * (HUNG + 1.3 - run.down + run.eased * 4.0);
                    field.world.swing(set.hook, up, Quat::IDENTITY, dt);
                    return run.eased > 3.0;
                }
                run.down += LOWER * dt;
                let at = Vec3::Y * (HUNG + 1.3 - run.down);
                field.world.swing(set.hook, at, Quat::IDENTITY, dt);
                // It lets go once the load stands on something.
                if field.world.touched(set.crate_, 0.0) || run.down > HUNG {
                    field.world.cut(set.chain);
                    run.let_go = true;
                    field.thump(0.6);
                }
                false
            }
            Trial::Hail(_) => {
                let due = ((t / 0.32) as usize + 1).min(set.stones.len());
                while run.fired < due {
                    field.world.cut(set.stones[run.fired].1);
                    run.fired += 1;
                }
                t > set.stones.len() as f32 * 0.32 + 2.5
            }
            Trial::Storm(most) => {
                let turn = Quat::from_rotation_z(t * 9.0);
                field.world.swing(set.fan, FAN, turn, dt);
                let gust = 0.8 + 0.2 * (t * 2.3).sin();
                let push = most * gust * (t / 2.0).min(1.0) * ((14.0 - t) / 1.0).clamp(0.0, 1.0);
                for (k, (body, count)) in self.laid.bodies.iter().enumerate() {
                    let half = self.bench.parts[k].size().as_vec3() * GRID / 2.0;
                    let force = push * run.bare[k] * half.x * half.y * 4.0;
                    for body in *body..body + count {
                        let by = force / kit::weight(&field.bodies[body]) * dt;
                        let now = field.world.velocity(body);
                        // Nothing goes faster than the wind.
                        if now.z < 14.0 {
                            field.world.push(body, now + Vec3::Z * by);
                        }
                    }
                }
                t > 14.0
            }
            Trial::Cannon(count) => {
                let due = ((t / 2.4) as usize + 1).min(count);
                if run.fired < due {
                    let k = run.fired;
                    run.fired += 1;
                    // At the middle, over it, and at both sides.
                    let to = [(0.0, 0.45), (0.1, 1.1), (-0.5, 0.5), (0.45, 0.7)][k % 4];
                    let up = if self.level == NAMES.len() - 1 {
                        1.0
                    } else {
                        0.0
                    };
                    let from = CANNON + Vec3::new(0.0, 0.1, 0.95);
                    let to = Vec3::new(to.0, to.1 + up, 0.0);
                    let time = (to - from).length() / MUZZLE;
                    let mut shot = Body::new(Shape::Ball(BALL), from);
                    shot.velocity = (to - from) / time + Vec3::Y * gravity * time / 2.0;
                    shot.density = 7.8;
                    shot.bounce = Some(0.1);
                    shot.color = HULL;
                    field.add(shot);
                    field.bangs.push((from, 0.9));
                    field.thump(0.5);
                }
                t > count as f32 * 2.4 + 1.5
            }
            Trial::Quake(far) => {
                let most = far * (t / 1.5).min(1.0) * ((14.0 - t) / 1.0).clamp(0.0, 1.0);
                let at = Vec3::new((t * 7.3).sin() * most, -0.25, (t * 6.1).sin() * most * 0.8);
                field.world.swing(set.plate, at, Quat::IDENTITY, dt);
                if (t * 7.3 / std::f32::consts::PI).fract() < 0.12 {
                    field.thump(0.12 * most / far);
                }
                t > 14.0
            }
            Trial::Ball(_) => {
                if run.fired == 0 {
                    run.fired = 1;
                    field.world.cut(set.catch);
                }
                t > 14.0
            }
            Trial::Slide(_) => {
                let turn = Quat::from_rotation_x(STEEP);
                let sunk = (t * 3.0).min(1.3);
                let at = field.bodies[set.gate].at - turn * Vec3::Y * sunk;
                field.world.swing(set.gate, at, turn, dt);
                t > 11.0
            }
        }
    }

    /// Why the plan failed, if it did.
    fn fault(&mut self, field: &mut Field, dt: f32, gravity: f32) -> Option<&'static str> {
        let ward = self.ward();
        let run = self.run.as_mut()?;
        let line = LEVELS[self.level].line;
        if let Some(ward) = ward {
            let body = self.laid.bodies[ward].0;
            let kind = self.bench.parts[ward].kind;
            let (at, turn) = field.world.pose(body);
            let now = field.world.velocity(body);
            // Falling freely is no knock.
            let fall = Vec3::NEG_Y * gravity * dt;
            let fell = fall * run.pace.len() as f32;
            let blow = kit::blow(field, body, &run.before, fall);
            let all = 0..field.bodies.len();
            run.before = all.map(|k| field.world.velocity(k)).collect();
            let [first, second, last] = run.pace;
            run.pace = [now, first, second];
            let knock = (now - last).length().min((now - last - fell).length());
            let (limit, globe) = match kind {
                Kind::Globe => (FRAIL, true),
                _ => (TOUGH, false),
            };
            if run.clock > 0.2 && (knock > limit || blow > BLOW) {
                if globe {
                    shatter(field, at);
                    field.remove(body);
                } else {
                    for trim in field.trims.iter_mut().filter(|trim| trim.body == body) {
                        trim.color = ASLEEP;
                    }
                }
                return Some(if globe {
                    "The globe broke."
                } else {
                    "The figure got hurt."
                });
            }
            if (turn * Vec3::Y).y < 0.5 {
                return Some(if globe {
                    "The globe toppled over."
                } else {
                    "The figure was thrown off its feet."
                });
            }
            let low = at.y - field.bodies[body].shape.half_extents().y;
            return (line.is_some_and(|line| low < line - 0.3)).then_some("It came down.");
        }
        let line = line?;
        if let Some(Trial::Load(_)) = LEVELS[self.level].trials.first() {
            let low = field.at(self.set.crate_).y - CRATE.y;
            return (run.let_go && low < line - SLACK).then_some("The load came down.");
        }
        let tops = self.laid.bodies.iter().map(|&(body, _)| {
            let (at, turn) = field.world.pose(body);
            let half = field.bodies[body].shape.half_extents();
            let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| (turn * axis).y.abs());
            at.y + half.dot(Vec3::from(axes))
        });
        let top = tops.fold(0.0, f32::max);
        (top < line - SLACK).then_some("It no longer reaches the line.")
    }

    fn win(&mut self) {
        let cost = self.bench.cost();
        let (three, two) = self.rules().stars;
        let stars = match cost {
            cost if cost <= three => 3,
            cost if cost <= two => 2,
            _ => 1,
        };
        self.verdict = Some(Verdict {
            title: "It stands!".into(),
            text: match stars {
                3 => format!("For {cost}, which is a bargain."),
                2 => format!("For {cost}. {three} or less would earn three stars."),
                _ => format!("For {cost}. {two} or less would earn two stars, and {three} three."),
            },
            stars: Some(stars),
            score: Some(cost),
        });
    }

    fn told(&self) -> String {
        if let Some((note, _)) = self.note {
            return note.into();
        }
        let level = self.rules();
        if let Some(run) = &self.run {
            if let Some(why) = run.failed {
                return match self.laid.first {
                    Some(_) => format!("{why} Tap Edit: a red cross marks what broke first."),
                    None => format!("{why} Tap Edit to change the plan."),
                };
            }
            if run.since < 0.0 && run.trial == 0 {
                return "Letting go…".into();
            }
            let left = |word: &str| format!("{word} Hold on!");
            return match level.trials.get(run.trial) {
                Some(Trial::Load(_)) if !run.let_go => "Here comes the load.".into(),
                Some(Trial::Load(_)) => "It is let go.".into(),
                Some(Trial::Hail(_)) => left("Hail!"),
                Some(Trial::Storm(_)) => left("Storm!"),
                Some(Trial::Cannon(_)) => left("Fire!"),
                Some(Trial::Quake(_)) => left("Earthquake!"),
                Some(Trial::Ball(_)) => left("There it swings!"),
                Some(Trial::Slide(_)) => left("Rocks!"),
                None => format!("{}…", (level.hold - run.held).ceil().max(1.0)),
            };
        }
        if self.weak.is_some() && self.bench.chosen.is_none() {
            return "The red cross marks the joint that broke first.".into();
        }
        if self.level == 0 {
            let some = !self.bench.bare();
            return match self.bench.chosen {
                _ if some && self.reaches() => "It reaches the line. Tap Test to let it stand.",
                None if !some => "Build past the line at 3 m. Tap Post to get the first part.",
                Some(_) if !self.moved => {
                    "Drag the post. It snaps to the grid, and on top of other parts."
                }
                None if !self.moved => "Tap the post to pick it up, then drag it.",
                Some(_) => "Add more and drag them on top. Drag beside them to look around.",
                None => "Tap a part to pick it up again. Drag beside them to look around.",
            }
            .into();
        }
        level.goal.into()
    }
}

/// What a globe leaves.
fn shatter(field: &mut Field, at: Vec3) {
    for k in 0..8 {
        let turn = k as f32 * 2.4;
        let way = Vec3::new(turn.cos(), 0.3 + (k % 3) as f32 * 0.4, turn.sin());
        let mut shard = Body::new(Shape::Cuboid(Vec3::new(0.07, 0.02, 0.05)), at + way * 0.15);
        shard.turn = Quat::from_rotation_y(turn);
        shard.velocity = way * 2.0;
        shard.density = 2.0;
        shard.color = if k % 2 == 0 { GLASS } else { PALE };
        field.add(shard);
    }
    field.bangs.push((at, 0.7));
    field.thump(0.8);
}

/// What the line wears once something is above it.
const CYAN: u8 = 5;
/// What someone wears who got hurt.
const ASLEEP: u8 = 15;

impl Game for Construction {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        // Two seconds pass in one that the player watches.
        let seen = dt / Scene::Construction.pace();
        if let Some((_, left)) = &mut self.note {
            *left -= seen;
            if *left < 0.0 {
                self.note = None;
            }
        }
        self.bench.draw(field);
        self.ropes = self.hang(field);
        if self.rules().line.is_some() {
            let below = match &self.run {
                Some(run) => run.failed.is_some(),
                None => !self.reaches(),
            };
            for trim in &mut field.trims[self.set.line..self.set.line + 4] {
                trim.color = if below { RED } else { CYAN };
            }
        }
        if self.run.is_none() {
            self.bench.step(&self.laid, field, seen);
            if !self.bench.dragging() {
                self.keep();
            }
            return;
        }
        for at in self.laid.strain(field, dt) {
            field.bangs.push((at, 0.45));
            field.thump(0.45);
        }
        let trials = self.rules().trials;
        if let Some(run) = &mut self.run {
            run.since += dt;
            run.clock += dt;
        }
        let Some((trial, since)) = self.run.as_ref().map(|run| (run.trial, run.since)) else {
            return;
        };
        if since >= 0.0
            && let Some(trial) = trials.get(trial)
            && self.try_out(*trial, field, dt, gravity)
            && let Some(run) = &mut self.run
        {
            (run.trial, run.since, run.fired) = (run.trial + 1, -0.6, 0);
        }
        if self.verdict.is_some() || self.run.as_ref().is_some_and(|run| run.failed.is_some()) {
            return;
        }
        let fault = self.fault(field, dt, gravity);
        let hold = self.rules().hold;
        let Some(run) = &mut self.run else { return };
        if fault.is_some() {
            run.failed = fault;
            field.thump(1.0);
        } else if run.trial == trials.len() && run.since >= 0.0 {
            run.held += seen;
            if run.held >= hold {
                self.win();
            }
        }
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn finger(&mut self, tip: Tip, touch: Touch, _field: &mut Field) -> bool {
        let ours = self.run.is_none() && self.bench.finger(tip, touch);
        self.moved |= ours && touch == Touch::Lift;
        ours
    }

    fn tap(&mut self, tip: Tip, _field: &mut Field) {
        if self.run.is_none() {
            self.bench.tap(tip);
        }
    }

    fn fingers(&mut self, at: &[Vec2], area: Vec2) {
        self.wide = area.x > 640.0;
        self.bench.pinch(at);
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        if let Some(run) = &self.run {
            return vec![vec![Key {
                main: run.failed.is_some(),
                ..Key::new(OWN + EDIT, "Edit")
            }]];
        }
        let shapes = Kind::SHAPES.map(|kind| self.bench.adds(kind));
        let test = Key {
            main: !self.bench.bare() && self.reaches(),
            live: !self.bench.bare(),
            apart: true,
            ..Key::new(OWN + TEST, "Test")
        };
        let ends = self.bench.stuffs().into_iter().chain([test]);
        let mut rows = vec![self.bench.edits(false)];
        if self.wide {
            rows.push(shapes.into_iter().chain(ends).collect());
        } else {
            let [rest @ .., wedge] = shapes;
            rows.push(rest.to_vec());
            rows.push([wedge].into_iter().chain(ends).collect());
        }
        rows
    }

    fn strike(&mut self, key: usize, _field: &mut Field) {
        match key {
            _ if key == OWN + TEST && self.run.is_none() => self.test(),
            _ if key == OWN + EDIT && self.run.is_some() => self.edit(),
            _ if self.run.is_none() => {
                self.weak = None;
                self.bench.strike(key);
            }
            _ => {}
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        std::mem::take(&mut self.bench.changed).then(|| self.lay())
    }

    fn view(&self) -> (Vec3, f32) {
        // A load that hangs from the crane has to be in sight as well.
        let load = matches!(self.rules().trials.first(), Some(Trial::Load(_)));
        let (up, back) = match (load, self.wide) {
            (false, _) => (0.0, 1.0),
            (true, false) => (0.7, 1.12),
            (true, true) => (1.2, 1.35),
        };
        (
            Vec3::Y * (self.bench.look() + up),
            0.64 * back * self.bench.near,
        )
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            yaw: 0.45,
            pitch: 0.4,
            ..Orbit::default()
        }
    }

    fn ropes(&self) -> Vec<[Vec3; 2]> {
        self.ropes.clone()
    }

    fn again(&self) -> &'static str {
        "Edit"
    }

    fn hud(&self) -> Hud {
        let budget = self.rules().budget;
        let mut facts = Vec::new();
        if let Some(told) = self.bench.told().filter(|_| self.run.is_none()) {
            facts.push(("", told));
        }
        facts.push(("Cost", format!("{}/{budget}", self.bench.cost())));
        Hud {
            facts,
            hint: Some(self.told()),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
