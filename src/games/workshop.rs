//! Free build: put parts together, let them loose and see what they do.

use bevy::math::{Quat, Vec2, Vec3};

use super::{
    Field, Game, Hud, Key, Reach, Tip, Touch, Verdict,
    kit::{self, Bench, Kind, Laid, STROKE},
};
use crate::{
    camera::Orbit,
    saves,
    scene::{Body, Recipe, STONE, Scene, Shape, WOOD},
    sim::Ray,
};

/// Builds to start from, a line for each part, as `Bench::text` writes them.
const READY: [(&str, &str); 4] = [
    (
        "Car",
        "\
Plank Wood 0 0 -6 2 -2
Drive Wood 0 0 -6 0 2
Drive Wood 0 0 2 0 2
Drive Wood 0 0 -6 0 -4
Drive Wood 0 0 2 0 -4
Block Wood 0 0 -2 3 -2
Wedge Steel 0 1 2 3 -2
Jet Wood 1 1 -6 3 -1
",
    ),
    (
        "Catapult",
        "\
Plank Steel 0 0 -6 0 -2
Block Steel 0 0 -2 1 -2
Hinge Wood 0 1 -1 5 -1
Plank Wood 0 1 -6 1 -6
Piston Wood 0 0 -4 2 -1
Beam Wood 0 0 -9 7 -1
Post Wood 1 1 -9 9 -4
Post Wood 1 1 -5 9 -4
Ball Wood 0 0 -7 9 -1
",
    ),
    (
        "Tower",
        "\
Post Wood 0 0 -4 0 -4
Post Wood 0 0 2 0 -4
Post Wood 0 0 -4 0 2
Post Wood 0 0 2 0 2
Bomb Wood 0 0 -1 0 -1
Wall Wood 1 0 -4 8 -4
Post Wood 0 0 -4 9 -4
Post Wood 0 0 2 9 -4
Post Wood 0 0 -4 9 2
Post Wood 0 0 2 9 2
Wall Wood 1 0 -4 17 -4
Wedge Stone 0 0 -2 18 -2
",
    ),
    (
        "Windmill",
        "\
Block Steel 0 0 -4 0 -4
Block Steel 0 0 0 0 -4
Block Steel 0 0 -4 0 0
Block Steel 0 0 0 0 0
Block Steel 0 0 -2 4 -2
Block Wood 0 0 -2 8 -2
Motor Wood 1 0 -1 10 2
Beam Wood 0 0 -6 10 4
Beam Wood 1 0 -1 5 6
",
    ),
];

/// How many builds are kept.
const SLOTS: usize = 4;

const MOVING: [[Kind; 5]; 2] = [
    [
        Kind::Wheel,
        Kind::Drive,
        Kind::Hinge,
        Kind::Motor,
        Kind::Bomb,
    ],
    [
        Kind::Piston,
        Kind::Spring,
        Kind::Jet,
        Kind::Balloon,
        Kind::Rope,
    ],
];

/// Half as wide and as deep as the ground to build on, in grid steps.
const PLOT: (i32, i32) = (16, 16);
/// How fast a driven wheel turns, in radians a second, and its greatest torque, in kilonewton
/// meters.
const ROLL: f32 = 11.0;
const GRUNT: f32 = 2.6;
/// How much of that a turn takes from the wheels on one side.
const VEER: f32 = 0.75;
/// The same for a motor.
const SPIN: f32 = 2.6;
const TWIST: f32 = 9.0;
/// How fast a piston moves, in m/s, and how hard, in kilonewtons.
const SHOVE: f32 = 6.0;
const FORCE: f32 = 70.0;
/// How hard a spring pushes when it is pressed together, in kilonewtons, and how fast.
const COIL: f32 = 22.0;
const SPRINGY: f32 = 5.0;
/// How hard a jet pushes and a balloon lifts, in kilonewtons.
const JET: f32 = 14.0;
const LIFT: f32 = 7.0;
/// How high the air is too thin for either, in meters.
const THIN: f32 = 24.0;
/// How far a bomb reaches, in meters, and how fast it throws what is next to it.
const BANG: f32 = 3.2;
const THROW: f32 = 11.0;
/// A bomb that is knocked this hard goes off, as a change of speed in m/s.
const FUSE: f32 = 6.0;
/// The hardest a finger pulls, in kilonewtons.
const PULL: f32 = 28.0;

/// How much more the joints bear than those of a building.
const TOUGH: f32 = 2.0;

/// Buttons, clear of those that the kit has.
const RUN: usize = 1001;
const STOP: usize = 1002;
const AHEAD: usize = 1003;
const BACK: usize = 1004;
const LEFT: usize = 1005;
const RIGHT: usize = 1006;
const MOTOR: usize = 1007;
const PUSH: usize = 1008;
const JETS: usize = 1009;
const BOMBS: usize = 1010;
const POKE: usize = 1011;
const TABS: usize = 1020;
const START: usize = 1030;
const SLOT: usize = 1040;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Shapes,
    Moving,
    Builds,
}

/// What the player makes the build do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Controls {
    /// 1 ahead, -1 back.
    drive: f32,
    /// 1 to the right.
    turn: f32,
    motor: bool,
    push: bool,
    jet: bool,
}

struct Run {
    controls: Controls,
    /// What the engine was told last.
    told: Option<Controls>,
    /// A finger on the scene sets off a blast rather than pull.
    blasts: bool,
    held: Option<Held>,
    /// Where the build is.
    middle: Vec3,
    /// How fast each bomb went one step ago. Those that are gone have none.
    bombs: Vec<(usize, Option<Vec3>)>,
    clock: f32,
}

struct Held {
    body: usize,
    /// How far along the ray it was picked up.
    far: f32,
    to: Vec3,
}

struct Workshop {
    bench: Bench,
    laid: Laid,
    slot: usize,
    tab: Tab,
    run: Option<Run>,
    ropes: Vec<[Vec3; 2]>,
    wide: bool,
    /// Whether the player let anything loose yet.
    ran: bool,
}

fn name(slot: usize) -> String {
    format!("workshop-{slot}")
}

/// What a slot holds. The first ones hold something to play with at first.
fn kept(slot: usize) -> String {
    let ready = READY.get(slot).filter(|_| slot < SLOTS - 1);
    saves::load(&name(slot)).unwrap_or_else(|| ready.map_or("", |(_, text)| *text).into())
}

pub fn build() -> (Recipe, Box<dyn Game>) {
    let slot = saves::load("workshop").and_then(|text| text.trim().parse().ok());
    let slot = slot.filter(|slot| *slot < SLOTS).unwrap_or(0);
    let mut game = Workshop {
        bench: Bench::new(kit::read(&kept(slot)), PLOT),
        laid: Laid::default(),
        slot,
        tab: Tab::Shapes,
        run: None,
        ropes: Vec::new(),
        wide: false,
        ran: false,
    };
    let recipe = game.lay();
    (recipe, Box::new(game))
}

impl Workshop {
    /// The whole scene, as the plan is now: at rest, or let loose.
    fn lay(&mut self) -> Recipe {
        let loose = self.run.is_some();
        let mut recipe = Recipe::default();
        kit::ground(PLOT, 0.02, &mut recipe);
        yard(&mut recipe, loose);
        self.laid = kit::lay(&self.bench.parts, &mut recipe, loose);
        // What moves shakes itself, and it is no fun if that alone takes it apart.
        self.laid.tough = TOUGH;
        let middle = self.middle();
        if let Some(run) = &mut self.run {
            let parts = self.bench.parts.iter().zip(&self.laid.bodies);
            let bombs = parts.filter(|(part, _)| part.kind == Kind::Bomb);
            run.bombs = bombs.map(|(_, (body, _))| (*body, None)).collect();
            run.middle = middle;
        }
        recipe
    }

    /// The middle of the plan.
    fn middle(&self) -> Vec3 {
        let all = self.bench.parts.iter().map(|part| part.middle());
        all.sum::<Vec3>() / self.bench.parts.len().max(1) as f32
    }

    fn has(&self, kind: Kind) -> bool {
        self.bench.parts.iter().any(|part| part.kind == kind)
    }

    fn keep(&mut self) {
        if std::mem::take(&mut self.bench.fresh) {
            saves::keep(&name(self.slot), self.bench.text());
        }
    }

    fn start(&mut self) {
        self.keep();
        self.ran = true;
        self.bench.chosen = None;
        self.bench.changed = true;
        self.run = Some(Run {
            controls: Controls {
                motor: true,
                ..Controls::default()
            },
            told: None,
            blasts: false,
            held: None,
            middle: Vec3::ZERO,
            bombs: Vec::new(),
            clock: 0.0,
        });
    }

    /// Opens another slot.
    fn turn_to(&mut self, slot: usize) {
        self.keep();
        self.slot = slot;
        saves::keep("workshop", slot.to_string());
        let mut bench = Bench::new(kit::read(&kept(slot)), PLOT);
        bench.near = self.bench.near;
        bench.changed = true;
        self.bench = bench;
    }

    /// Passes what the player wants on to wheels, motors and pistons.
    fn command(&mut self, field: &mut Field) {
        let Some(run) = &mut self.run else { return };
        if run.told == Some(run.controls) {
            return;
        }
        run.told = Some(run.controls);
        let Controls {
            drive, turn, motor, ..
        } = run.controls;
        let kind = |part: usize| self.bench.parts[part].kind;
        // Ahead is toward the side of the plot that the eye sees on the right or in front.
        let ahead = |axis: Vec3| {
            let way = axis.cross(Vec3::Y);
            if way.x + way.z < 0.0 { -way } else { way }
        };
        let wheels = || {
            let all = self.laid.pivots.iter();
            all.filter(|pivot| kind(pivot.part) == Kind::Drive)
        };
        let count = wheels().count().max(1) as f32;
        let middle = wheels().map(|pivot| self.bench.parts[pivot.part].middle());
        let middle = middle.sum::<Vec3>() / count;
        for pivot in wheels() {
            let way = ahead(pivot.axis);
            let off = self.bench.parts[pivot.part].middle() - middle;
            // The wheels on the side it turns to go slower.
            let right = off.dot(way.cross(Vec3::Y)).signum();
            let pace = (drive - right * turn * VEER).clamp(-1.0, 1.0);
            let sense = pivot.axis.cross(Vec3::Y).dot(way).signum();
            let torque = if pace == 0.0 { GRUNT * 0.4 } else { GRUNT };
            field.world.crank(pivot.joint, pace * sense * ROLL, torque);
        }
        for pivot in &self.laid.pivots {
            if kind(pivot.part) == Kind::Motor {
                let speed = if motor { SPIN } else { 0.0 };
                field.world.crank(pivot.joint, speed, TWIST);
            }
        }
    }

    /// Pushes with everything that pushes all the time.
    fn power(&mut self, field: &mut Field, dt: f32) {
        let Some(run) = &self.run else { return };
        let push = |field: &mut Field, body: usize, force: Vec3| {
            let by = force / kit::weight(&field.bodies[body]) * dt;
            let now = field.world.velocity(body);
            field.world.push(body, now + by);
        };
        for (part, (body, _)) in self.bench.parts.iter().zip(&self.laid.bodies) {
            let (at, turn) = field.world.pose(*body);
            let air = (1.0 - at.y / THIN).clamp(0.0, 1.0);
            match part.kind {
                Kind::Balloon => push(field, *body, Vec3::Y * LIFT * air),
                Kind::Jet if run.controls.jet => {
                    push(field, *body, turn * Vec3::Y * JET * air);
                }
                _ => {}
            }
        }
        for pivot in &self.laid.pivots {
            let kind = self.bench.parts[pivot.part].kind;
            if !matches!(kind, Kind::Piston | Kind::Spring) {
                continue;
            }
            let [still, moved] = pivot.ends;
            let (at, turn) = field.world.pose(still);
            let up = turn * self.bench.parts[pivot.part].turn().inverse() * pivot.axis;
            let apart = (field.at(moved) - at).dot(up);
            let rest = {
                let parts = &field.bodies;
                parts[moved].at.distance(parts[still].at)
            };
            let out = (apart - rest).clamp(0.0, STROKE);
            if kind == Kind::Piston {
                // Slower as it nears either end, or it would hammer at it.
                let (speed, most) = if run.controls.push {
                    (SHOVE.min((STROKE - out) * 30.0), FORCE)
                } else {
                    ((-SHOVE * 0.25).max(out * -8.0), FORCE * 0.3)
                };
                field.world.drive(pivot.joint, speed, most);
            } else {
                // It gives way to more than it can bear.
                let force = COIL * (1.0 - out / STROKE);
                field.world.drive(pivot.joint, SPRINGY, force);
            }
        }
    }

    /// Bombs that were knocked, or that `all` sets off, go off.
    fn burst(&mut self, field: &mut Field, all: bool) {
        let Some(run) = &mut self.run else { return };
        let mut lit = Vec::new();
        for (body, last) in &mut run.bombs {
            let now = field.world.velocity(*body);
            if all || last.is_some_and(|last| last.distance(now) > FUSE) {
                lit.push(*body);
            }
            *last = Some(now);
        }
        run.bombs.retain(|(body, _)| !lit.contains(body));
        for body in lit {
            let at = field.at(body);
            self.laid.seams.retain(|seam| {
                let gone = seam.ends.contains(&body);
                if gone {
                    field.world.cut(seam.joint);
                }
                !gone
            });
            field.remove(body);
            self.blast(field, at, BANG, THROW);
        }
    }

    /// Throws everything within `reach` of a place away from it, and breaks what is close.
    fn blast(&mut self, field: &mut Field, center: Vec3, reach: f32, throw: f32) {
        field.bangs.push((center, reach));
        field.thump(1.0);
        self.laid.seams.retain(|seam| {
            let near = field.at(seam.ends[0]).lerp(field.at(seam.ends[1]), 0.5);
            let bears = near.distance(center) > reach * 0.5;
            if !bears {
                field.world.cut(seam.joint);
            }
            bears
        });
        for body in 2..field.bodies.len() {
            let away = field.at(body) - center;
            let far = away.length();
            if field.bodies[body].fixed || far > reach {
                continue;
            }
            let out = away / far.max(0.1) + Vec3::Y * 0.4;
            let share = (1.0 - far / reach) / kit::weight(&field.bodies[body]).clamp(0.4, 3.0);
            let now = field.world.velocity(body);
            field.world.push(body, now + out * throw * share);
        }
    }

    /// Pulls what the finger holds, no harder than it can.
    fn tug(&mut self, field: &mut Field, dt: f32) {
        let Some(held) = self.run.as_ref().and_then(|run| run.held.as_ref()) else {
            return;
        };
        let (at, now) = (field.at(held.body), field.world.velocity(held.body));
        let wanted = ((held.to - at) * 8.0).clamp_length_max(14.0);
        let most = PULL / kit::weight(&field.bodies[held.body]) * dt;
        let by = (wanted - now).clamp_length_max(most);
        field.world.push(held.body, now + by);
    }
}

/// What stands around the plot, to drive over and to knock down.
fn yard(recipe: &mut Recipe, loose: bool) {
    // A hump, up one side and down the other.
    for side in [-1.0, 1.0] {
        let shape = Shape::Wedge(Vec3::new(2.0, 0.5, 2.5));
        let mut ramp = Body::stone(shape, Vec3::new(10.0 + side * 2.5, 0.48, -9.0));
        ramp.turn = Quat::from_rotation_y(side * std::f32::consts::FRAC_PI_2);
        recipe.bodies.push(ramp);
    }
    for row in 0..4 {
        for k in 0..4 - row {
            let half = Vec3::new(0.35, 0.35, 0.35);
            let z = (k as f32 - (3 - row) as f32 / 2.0) * 0.76;
            let at = Vec3::new(12.0, 0.33 + row as f32 * 0.7, z);
            let mut crate_ = Body::new(Shape::Cuboid(half), at);
            crate_.density = 0.3;
            crate_.color = if (row + k) % 2 == 0 { WOOD } else { STONE };
            crate_.fixed = !loose;
            recipe.bodies.push(crate_);
        }
    }
}

/// The loose body that a ray meets first, and how far away.
fn pick(field: &Field, ray: Ray) -> Option<(usize, f32)> {
    let all = field.bodies.iter().enumerate();
    all.filter(|(_, body)| !body.fixed)
        .filter_map(|(k, body)| {
            let (at, turn) = field.world.pose(k);
            let ray = Ray {
                from: turn.inverse() * (ray.from - at),
                along: turn.inverse() * ray.along,
            };
            // Fattened, for fingers.
            let half = body.shape.half_extents() + Vec3::splat(0.12);
            Some((k, kit::through(ray, -half, half)?.0))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

impl Game for Workshop {
    fn step(&mut self, field: &mut Field, dt: f32, _gravity: f32) {
        self.bench.draw(field);
        self.ropes.clear();
        if self.run.is_none() {
            self.bench
                .step(&self.laid, field, dt / Scene::Workshop.pace());
            if !self.bench.dragging() {
                self.keep();
            }
            return;
        }
        for at in self.laid.strain(field, dt) {
            field.bangs.push((at, 0.45));
            field.thump(0.45);
        }
        self.command(field);
        self.power(field, dt);
        self.burst(field, false);
        self.tug(field, dt);
        let Some(run) = &mut self.run else { return };
        run.clock += dt;
        if let Some(held) = &run.held {
            self.ropes.push([field.at(held.body), held.to]);
        }
        // The eye stays with most of the build, not with what flew off.
        let (mut sum, mut count) = (Vec3::ZERO, 0.0);
        for (body, _) in &self.laid.bodies {
            let at = field.at(*body);
            if at.distance(run.middle) < 6.0 {
                sum += at;
                count += 1.0;
            }
        }
        if count > 0.0 {
            run.middle = sum / count;
        }
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn finger(&mut self, tip: Tip, touch: Touch, field: &mut Field) -> bool {
        let Some(run) = &mut self.run else {
            return self.bench.finger(tip, touch);
        };
        match touch {
            Touch::Press if run.blasts => return false,
            Touch::Press => {
                let Some((body, _)) = pick(field, tip.ray) else {
                    return false;
                };
                let far = (field.at(body) - tip.ray.from).dot(tip.ray.along);
                run.held = Some(Held {
                    body,
                    far,
                    to: field.at(body),
                });
            }
            Touch::Move => {
                if let Some(held) = &mut run.held {
                    held.to = tip.ray.from + tip.ray.along * held.far;
                    held.to.y = held.to.y.max(0.3);
                }
            }
            Touch::Lift | Touch::Cancel => run.held = None,
        }
        true
    }

    fn tap(&mut self, tip: Tip, field: &mut Field) {
        let Some(run) = &self.run else {
            return self.bench.tap(tip);
        };
        if !run.blasts {
            return;
        }
        let floor = -tip.ray.from.y / tip.ray.along.y;
        let floor = (tip.ray.along.y < 0.0).then_some(floor);
        let hit = pick(field, tip.ray).map(|(_, far)| far);
        if let Some(far) = [floor, hit].into_iter().flatten().min_by(f32::total_cmp) {
            let at = tip.ray.from + tip.ray.along * far;
            self.blast(field, at, BANG, THROW * 0.8);
        }
    }

    fn fingers(&mut self, at: &[Vec2], area: Vec2) {
        self.wide = area.x > 640.0;
        self.bench.pinch(at);
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        if let Some(run) = &self.run {
            let Controls {
                drive,
                turn,
                motor,
                push,
                jet,
            } = run.controls;
            let lit = |id: usize, label: &str, on: bool| Key {
                on,
                ..Key::new(id, label)
            };
            let mut drives = Vec::new();
            if self.has(Kind::Drive) {
                drives.push(lit(LEFT, "Left", turn < 0.0));
                drives.push(lit(BACK, "Back", drive < 0.0));
                drives.push(lit(AHEAD, "Forward", drive > 0.0));
                drives.push(lit(RIGHT, "Right", turn > 0.0));
            }
            let mut acts = Vec::new();
            for (kind, id, label, on) in [
                (Kind::Motor, MOTOR, "Motor", motor),
                (Kind::Piston, PUSH, "Push", push),
                (Kind::Jet, JETS, "Jet", jet),
            ] {
                if self.has(kind) {
                    acts.push(lit(id, label, on));
                }
            }
            if !run.bombs.is_empty() {
                acts.push(Key::new(BOMBS, "Bang"));
            }
            acts.push(lit(POKE, "Blast", run.blasts));
            acts.push(Key {
                main: true,
                ..Key::new(STOP, "Stop")
            });
            return [drives, acts]
                .into_iter()
                .filter(|row| !row.is_empty())
                .collect();
        }
        let add = |kind: Kind| self.bench.adds(kind);
        let mut parts: Vec<Vec<Key>> = match self.tab {
            Tab::Shapes => {
                let [rest @ .., wedge] = Kind::SHAPES;
                let ends = [wedge, Kind::Ball].map(add);
                let ends = ends.into_iter().chain(self.bench.stuffs());
                vec![rest.map(add).to_vec(), ends.collect()]
            }
            Tab::Moving => MOVING.map(|row| row.map(add).to_vec()).to_vec(),
            Tab::Builds => {
                let ready = READY.iter().enumerate();
                let slots = (0..SLOTS).map(|k| Key {
                    on: k == self.slot,
                    ..Key::new(SLOT + k, format!("Slot {}", k + 1))
                });
                vec![
                    ready
                        .map(|(k, (label, _))| Key::new(START + k, *label))
                        .collect(),
                    slots.collect(),
                ]
            }
        };
        if self.wide {
            parts = vec![parts.concat()];
        }
        let tabs = [
            (Tab::Shapes, "Shapes"),
            (Tab::Moving, "Moving"),
            (Tab::Builds, "Builds"),
        ];
        let tabs = tabs.into_iter().enumerate().map(|(k, (tab, label))| Key {
            on: tab == self.tab,
            ..Key::new(TABS + k, label)
        });
        let run = Key {
            main: true,
            apart: true,
            live: !self.bench.bare(),
            ..Key::new(RUN, "Run")
        };
        let mut rows = vec![self.bench.edits(true)];
        rows.extend(parts);
        rows.push(tabs.chain([run]).collect());
        rows
    }

    fn strike(&mut self, key: usize, field: &mut Field) {
        if key == STOP {
            self.run = None;
            self.bench.changed = true;
            return;
        }
        if key == BOMBS {
            return self.burst(field, true);
        }
        if let Some(run) = &mut self.run {
            let controls = &mut run.controls;
            // Struck again, each lets go.
            let flip = |now: &mut f32, to: f32| *now = if *now == to { 0.0 } else { to };
            match key {
                AHEAD => flip(&mut controls.drive, 1.0),
                BACK => flip(&mut controls.drive, -1.0),
                LEFT => flip(&mut controls.turn, -1.0),
                RIGHT => flip(&mut controls.turn, 1.0),
                MOTOR => controls.motor = !controls.motor,
                PUSH => controls.push = !controls.push,
                JETS => controls.jet = !controls.jet,
                POKE => run.blasts = !run.blasts,
                _ => {}
            }
            return;
        }
        match key {
            RUN => self.start(),
            TABS => self.tab = Tab::Shapes,
            _ if key == TABS + 1 => self.tab = Tab::Moving,
            _ if key == TABS + 2 => self.tab = Tab::Builds,
            _ if (START..START + READY.len()).contains(&key) => {
                self.bench.replace(kit::read(READY[key - START].1));
            }
            _ if (SLOT..SLOT + SLOTS).contains(&key) => self.turn_to(key - SLOT),
            _ => {
                self.bench.strike(key);
            }
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        std::mem::take(&mut self.bench.changed).then(|| self.lay())
    }

    fn view(&self) -> (Vec3, f32) {
        let near = 0.7 * self.bench.near;
        match &self.run {
            Some(run) => (run.middle.with_y(run.middle.y.max(1.0)), near),
            None => (Vec3::Y * (self.bench.look() - 0.6), near),
        }
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            yaw: 0.5,
            pitch: 0.42,
            ..Orbit::default()
        }
    }

    fn ropes(&self) -> Vec<[Vec3; 2]> {
        self.ropes.clone()
    }

    fn hud(&self) -> Hud {
        let mut facts = Vec::new();
        if let Some(told) = self.bench.told().filter(|_| self.run.is_none()) {
            facts.push(("", told));
        }
        facts.push(("Slot", (self.slot + 1).to_string()));
        let hint = match &self.run {
            Some(run) if run.clock > 8.0 => None,
            Some(run) if run.blasts => Some("Tap anything to blow it up."),
            Some(_) => Some("Drag parts to pull at them. Stop brings the build back."),
            None if self.bench.bare() => Some("Add a part, or start from one of the builds."),
            None if !self.ran && self.bench.chosen.is_none() => {
                Some("Tap Run to let it loose, or tap a part to change it.")
            }
            None => None,
        };
        Hud {
            facts,
            hint: hint.map(Into::into),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        None
    }
}
