//! Bridge builder: draw a bridge from the side, then let a truck find out whether it holds.
//!
//! One drawing makes both sides of the bridge. In a test every part and every joint is a body
//! of its own, held to the next by hinges. The engine says how hard each hinge is pulled, and
//! the game takes out those that are pulled too hard.

mod model;
mod plan;

use bevy::math::{Quat, Vec2, Vec3};

use super::{Field, Game, Hud, Key, Reach, Sight, Sign, Tip, Touch, Verdict};
use crate::{
    camera::Orbit,
    saves,
    scene::{BRASS, Body, GLOW, Joint, Layer, PALE, RUBBER, Recipe, Shape, Trim, UNSEEN},
    sim::Ray,
};
use model::{SIDE, Truck, dress, place, slope, trims};
pub use plan::NAMES;
use plan::{CELL, Kind, LESSON, LEVELS, Level, Part, Spot, TOP, cells, cost};

/// What the eye that looks from the side sees from top to bottom, in radians, and how far it
/// looks down.
const FIELD: f32 = 0.4;
const TILT: f32 = 0.13;
/// What the hint and the buttons take from the height of the scene, in points.
const COVERED: f32 = 230.0;

/// How near a finger must land to a joint to draw from it, and to a part to take it out, in
/// cells.
const CATCH: f32 = 0.85;
const TOUCH: f32 = 0.42;
/// How far it must go before it draws, in cells.
const SLACK: f32 = 0.3;

/// What a point where parts meet weighs, in kilograms.
const PIN: f32 = 24.0;
/// How long a bridge settles before the truck sets off, in seconds, and how long nothing gives
/// way at first, while the load finds its way to the banks.
const SETTLE: f32 = 1.2;
const GRACE: f32 = 0.4;
/// How long a joint must be pulled too hard to break, and how long the next one then waits, in
/// seconds.
const STRAIN: f32 = 0.09;
const PAUSE: f32 = 0.12;
/// Solver passes on top of the usual ones, for a truck that weighs far more than a plank.
const PASSES: u32 = 12;
/// How long a truck may get nowhere, in seconds.
const PATIENCE: f32 = 6.0;

const ERASE: usize = 4;
const UNDO: usize = 5;
const CLEAR: usize = 6;
const LOOK: usize = 7;
const TEST: usize = 8;
const EDIT: usize = 9;
const AGAIN: usize = 10;

const GOLD: u32 = 0xff_c8_57;
const ALARM: u32 = 0xff_5a_4a;

/// What the last drawing for a level is kept under. It outlives the scene and the app.
fn name(level: usize) -> String {
    format!("wide-bridge-{level}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Drawing, seen from the side.
    Plan,
    /// The drawing, seen from anywhere.
    Look,
    Test,
}

/// What a finger is drawing.
#[derive(Clone, Copy, Debug)]
struct Draft {
    /// The joint it began at, if one was near.
    from: Option<Spot>,
    to: Option<Spot>,
    /// Where it landed, in cells.
    start: Vec2,
    moved: bool,
}

/// A part in a test.
#[derive(Clone, Debug)]
struct Member {
    part: Part,
    /// A cable has none.
    body: Option<usize>,
    /// Where its ends are.
    pins: [usize; 2],
    /// What holds each end. A cable has the same joint twice.
    joints: [usize; 2],
    /// The trims that show its load.
    shows: std::ops::Range<usize>,
    /// How hard each end is pulled of late, as a share of what it bears.
    load: [f32; 2],
    /// What the engine said a step ago.
    last: [f32; 2],
    broken: bool,
}

struct Run {
    truck: Truck,
    boat: Option<usize>,
    members: Vec<Member>,
    /// How many joints the scene began with. Cables come after them.
    joints: usize,
    /// Seconds since it began, and since a joint broke.
    time: f32,
    calm: f32,
    /// The most any part has borne, as a share of what it can.
    peak: f32,
    /// How far the truck got, and seconds since it got any further.
    furthest: f32,
    stuck: f32,
    /// Where the truck is, and which part broke first and where.
    at: Vec3,
    broke: Option<(usize, Vec3)>,
}

/// Why a test failed.
#[derive(Clone, Debug)]
struct Failure {
    text: String,
    /// The part that broke first.
    part: Option<Part>,
}

struct Span {
    number: usize,
    level: &'static Level,
    mode: Mode,
    /// What a finger draws, or nothing if it erases.
    tool: Option<Kind>,
    plan: Vec<Part>,
    /// What the plan was before each change.
    past: Vec<Vec<Part>>,
    draft: Option<Draft>,
    /// Whether the plan changed since the finger landed.
    touched: bool,
    /// How many trims do not depend on the plan.
    still: usize,
    area: Vec2,
    run: Option<Run>,
    /// Whether the scene must be laid out afresh.
    fresh: bool,
    failure: Option<Failure>,
    verdict: Option<Verdict>,
    /// Why the last touch did nothing, or what was picked.
    note: Option<String>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let number = level.min(LEVELS.len() - 1);
    let mut span = Span {
        number,
        level: &LEVELS[number],
        mode: Mode::Plan,
        tool: Some(Kind::Road),
        plan: saves::load(&name(number)).map_or_else(Vec::new, |text| plan::read(&text)),
        past: Vec::new(),
        draft: None,
        touched: false,
        still: 0,
        area: Vec2::new(412.0, 718.0),
        run: None,
        fresh: false,
        failure: None,
        verdict: None,
        note: None,
    };
    (span.lay_plan(), Box::new(span))
}

/// Where a finger points in the plane of the near side, in cells.
fn point(level: &Level, ray: Ray) -> Option<Vec2> {
    let along = (SIDE - ray.from.z) / ray.along.z;
    let at = ray.from + ray.along * along;
    let off = Vec2::new(f32::from(level.span) / 2.0, 0.0);
    (along > 0.0 && along.is_finite()).then(|| at.truncate() / CELL + off)
}

/// The trims of a part that stands still.
fn drawn(level: &Level, part: &Part, color: Option<u8>) -> impl Iterator<Item = Trim> + use<> {
    let [a, b] = part.ends.map(|at| place(level, at));
    let turn = slope(a, b);
    dress(part).into_iter().map(move |(at, half, own)| Trim {
        turn,
        ..Trim::new(0, (a + b) / 2.0 + turn * at, half, color.unwrap_or(own))
    })
}

fn count(plan: &[Part], what: impl Fn(&Part) -> bool) -> usize {
    plan.iter().filter(|part| what(part)).count()
}

impl Span {
    fn joined(&self, at: Spot) -> bool {
        self.level.holds(at) || self.plan.iter().any(|part| part.ends.contains(&at))
    }

    fn cost(&self) -> u32 {
        cost(&self.plan)
    }

    /// Everything as it is drawn, and nothing that moves.
    fn lay_plan(&mut self) -> Recipe {
        let mut recipe = Recipe::default();
        model::scenery(&mut recipe, self.level);
        model::truck(&mut recipe, self.level, true);
        // Nothing turns here.
        recipe.joints.clear();
        self.still = recipe.trims.len();
        self.sketch(&mut recipe.trims);
        recipe
    }

    /// Shows the plan as it is now.
    fn sketch(&self, trims: &mut Vec<Trim>) {
        let level = self.level;
        trims.truncate(self.still);
        trims.extend(model::frame(level));
        trims.extend(model::grid(
            level,
            |at| self.joined(at),
            self.mode == Mode::Plan,
        ));
        for part in &self.plan {
            trims.extend(drawn(level, part, None));
        }
        let mut spots: Vec<Spot> = self.plan.iter().flat_map(|part| part.ends).collect();
        spots.sort_unstable();
        spots.dedup();
        for at in spots {
            let color = if level.holds(at) { BRASS } else { PALE };
            let middle = place(level, at);
            let bar = model::crossbar(level, &self.plan, at, color).into_iter();
            trims.extend(bar.map(|(at, half, color)| Trim::new(0, middle + at, half, color)));
        }
        if let Some(part) = self.drafted() {
            trims.extend(drawn(level, &part, Some(GLOW)));
        }
    }

    /// The part that the finger is about to build.
    fn drafted(&self) -> Option<Part> {
        let draft = self.draft?;
        Some(Part::new(self.tool?, draft.from?, draft.to?))
    }

    /// Everything loose: the truck, a body for each joint and one for each part.
    fn lay_test(&mut self) -> Recipe {
        let level = self.level;
        let mut recipe = Recipe::default();
        let boat = model::scenery(&mut recipe, level);
        let truck = model::truck(&mut recipe, level, false);
        let mut pins: Vec<(Spot, usize)> = Vec::new();
        let ends = self.plan.iter().flat_map(|part| part.ends);
        for at in ends {
            if pins.iter().any(|(known, _)| *known == at) {
                continue;
            }
            let fixed = level.holds(at);
            let half = Vec3::new(0.12, 0.12, SIDE);
            pins.push((at, recipe.bodies.len()));
            let bar = model::crossbar(level, &self.plan, at, if fixed { BRASS } else { PALE });
            recipe.trims.extend(trims(recipe.bodies.len(), bar));
            recipe.bodies.push(Body {
                color: UNSEEN,
                fixed,
                layer: Layer::Ghost,
                drag: 0.6,
                ..Body::new(Shape::Cuboid(half), place(level, at))
                    .density(PIN / (8.0 * half.element_product()))
            });
        }
        let pin = |at: Spot| {
            let found = pins.iter().find(|(known, _)| *known == at);
            found.map_or(0, |(_, body)| *body)
        };
        let mut members = Vec::new();
        for part in &self.plan {
            let ends = part.ends.map(|at| place(level, at));
            let turn = slope(ends[0], ends[1]);
            let from = recipe.trims.len();
            let pins = part.ends.map(pin);
            if part.kind == Kind::Cable {
                recipe.trims.extend(drawn(level, part, None));
                members.push(Member {
                    part: *part,
                    body: None,
                    pins,
                    joints: [0; 2],
                    shows: from..recipe.trims.len(),
                    load: [0.0; 2],
                    last: [0.0; 2],
                    broken: false,
                });
                continue;
            }
            let body = recipe.bodies.len();
            let road = part.kind == Kind::Road;
            let half = Vec3::new(
                part.length() / 2.0,
                if road { model::SLAB } else { 0.12 },
                SIDE,
            );
            let mass = part.kind.weight() * part.length();
            recipe.trims.extend(trims(body, dress(part)));
            recipe.bodies.push(Body {
                color: UNSEEN,
                turn,
                layer: if road { Layer::Back } else { Layer::Ghost },
                drag: 0.3,
                bounce: Some(0.0),
                ..Body::new(Shape::Cuboid(half), (ends[0] + ends[1]) / 2.0)
                    .density(mass / (8.0 * half.element_product()))
            });
            let joints = [0, 1].map(|end| {
                recipe.joints.push(Joint {
                    a: pins[end],
                    b: body,
                    anchor: ends[end],
                    limits: None,
                    slide: None,
                    axis: Some(Vec3::Z),
                    hold: 0.0,
                });
                recipe.joints.len() - 1
            });
            let shown = if part.kind == Kind::Steel { 4 } else { 2 };
            members.push(Member {
                part: *part,
                body: Some(body),
                pins,
                joints,
                shows: from..from + shown,
                load: [0.0; 2],
                last: [0.0; 2],
                broken: false,
            });
        }
        let at = recipe.bodies[truck.chassis].at;
        self.run = Some(Run {
            truck,
            boat,
            members,
            joints: recipe.joints.len(),
            time: 0.0,
            calm: 0.0,
            peak: 0.0,
            furthest: at.x,
            stuck: 0.0,
            at,
            broke: None,
        });
        recipe
    }

    /// Remembers the plan as it is, once for each touch.
    fn note_past(&mut self) {
        if !self.touched {
            self.touched = true;
            self.past.push(self.plan.clone());
        }
    }

    /// The plan changed.
    fn changed(&mut self) {
        self.failure = None;
        saves::keep(&name(self.number), plan::text(&self.plan));
    }

    /// Builds a part in place of one between the same joints.
    fn add(&mut self, part: Part) {
        if self.plan.contains(&part) {
            return;
        }
        self.note_past();
        self.plan.retain(|old| old.ends != part.ends);
        self.plan.push(part);
        self.note = None;
        self.changed();
    }

    /// Takes out the part under a finger, away from its ends.
    fn erase(&mut self, at: Vec2) -> bool {
        let clear = |part: &Part| {
            let near = part.ends.iter().map(|end| cells(*end).distance(at));
            near.fold(f32::INFINITY, f32::min) > 0.28
        };
        let under = (0..self.plan.len())
            .map(|k| (k, self.plan[k].distance(at)))
            .filter(|&(k, distance)| distance < TOUCH && clear(&self.plan[k]))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((under, _)) = under else {
            return false;
        };
        self.note_past();
        self.plan.remove(under);
        self.changed();
        true
    }

    /// The end nearest to a finger that a part from `from` can have.
    fn goal(&self, kind: Kind, from: Spot, at: Vec2) -> Option<Spot> {
        if cells(from).distance(at) < 0.45 {
            return None;
        }
        self.level
            .spots()
            .filter(|&to| {
                let part = Part::new(kind, from, to);
                // The road stays where it is.
                let road = |old: &Part| old.kind == Kind::Road && old.ends == part.ends;
                self.level.fits(part) && (kind == Kind::Road || !self.plan.iter().any(road))
            })
            .min_by(|a, b| {
                let far = |spot: &Spot| cells(*spot).distance_squared(at);
                far(a).total_cmp(&far(b))
            })
            .filter(|&to| {
                let (way, finger) = (cells(to) - cells(from), at - cells(from));
                // A road follows from afar, the rest goes where the finger is or nowhere.
                let far = way.distance(finger.clamp_length_max(kind.reach()));
                way.dot(finger) > 0.0 && (kind == Kind::Road || far < 1.0)
            })
    }

    fn land(&mut self, at: Vec2) {
        self.touched = false;
        self.note = None;
        let spots = self.level.spots().filter(|&spot| self.joined(spot));
        let from = spots
            .map(|spot| (spot, cells(spot).distance(at)))
            .filter(|(_, far)| *far < CATCH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(spot, _)| spot);
        self.draft = Some(Draft {
            from: from.filter(|_| self.tool.is_some()),
            to: None,
            start: at,
            moved: false,
        });
        if self.tool.is_none() {
            self.erase(at);
        }
    }

    fn slide(&mut self, at: Vec2) {
        let Some(mut draft) = self.draft else { return };
        draft.moved |= draft.start.distance(at) > SLACK;
        let Some(kind) = self.tool else {
            self.erase(at);
            return;
        };
        if let (true, Some(from)) = (draft.moved, draft.from) {
            draft.to = self.goal(kind, from, at);
            // Road goes on for as long as the finger does.
            if let (Kind::Road, Some(to)) = (kind, draft.to)
                && cells(to).distance(at) < 0.3
                && !self.level.holds(to)
            {
                self.add(Part::new(kind, from, to));
                draft.from = Some(to);
                draft.to = None;
            }
        }
        self.draft = Some(draft);
    }

    fn lift(&mut self, at: Vec2) {
        let part = self.drafted();
        let Some(draft) = self.draft.take() else {
            return;
        };
        match (part, draft.moved) {
            (Some(part), _) => self.add(part),
            (None, false) if self.tool.is_some() => {
                self.erase(at);
            }
            (None, true) if self.tool.is_some() && draft.from.is_none() => {
                self.note = Some("Start at a joint: a brass one, or the end of a part.".into());
            }
            (None, true)
                if draft
                    .from
                    .is_some_and(|from| cells(from).distance(at) > 0.6) =>
            {
                self.note = Some(match self.level.lane {
                    Some(_) => "It does not fit there. The boat needs the red frame.".into(),
                    None => "It does not fit there. Try another joint.".into(),
                });
            }
            _ => {}
        }
    }

    /// The next part that the first level teaches.
    fn lesson(&self) -> Option<Part> {
        let missing = |part: &&Part| !self.plan.iter().any(|built| built.ends == part.ends);
        let first = self.number == 0 && self.failure.is_none();
        LESSON.iter().find(missing).filter(|_| first).copied()
    }

    fn hint(&self) -> String {
        if let Some(note) = &self.note {
            return note.clone();
        }
        if let Some(failure) = &self.failure {
            return failure.text.clone();
        }
        let (cost, budget) = (self.cost(), self.level.budget);
        if cost > budget {
            return format!("${} over the budget. Take something out.", cost - budget);
        }
        if self.number == 0 {
            let Some(next) = self.lesson() else {
                return "It will hold. Tap Test and watch the truck.".into();
            };
            if self.tool != Some(next.kind) {
                return format!("Now pick {} below.", next.kind.name());
            }
            return match next.kind {
                Kind::Road if self.plan.is_empty() => {
                    "Drag along the dots from bank to bank to lay the road.".into()
                }
                Kind::Road => "Go on along the dots to the other bank.".into(),
                _ => "Prop the road up: drag from the brass joint to the ringed one.".into(),
            };
        }
        match self.tool {
            _ if self.plan.is_empty() => self.level.tip.into(),
            Some(kind) => kind.about(),
            None => "Tap a part to take it out, or wipe over several.".into(),
        }
    }

    fn start(&mut self) {
        self.mode = Mode::Test;
        self.draft = None;
        self.failure = None;
        self.verdict = None;
        self.note = None;
        self.fresh = true;
    }
}

/// Says where in the gap something is.
fn whereabouts(level: &Level, part: &Part) -> &'static str {
    let middle = (cells(part.ends[0]).x + cells(part.ends[1]).x) / 2.0;
    match middle / f32::from(level.span) {
        share if share < 0.34 => "near the left bank",
        share if share > 0.66 => "near the right bank",
        _ => "in the middle",
    }
}

impl Run {
    /// Turns the wheels, a little faster on one side to keep to the middle of the road.
    fn drive(&self, field: &mut Field, pace: f32) {
        let (at, turn) = field.world.pose(self.truck.chassis);
        let ahead = turn * Vec3::X;
        let off = ((ahead.z + at.z * 0.35) * 1.6).clamp(-0.35, 0.35);
        let speed = pace * self.truck.speed;
        for (joint, side) in self.truck.wheels {
            let rate = speed * (1.0 + off * side) / self.truck.radius;
            field.world.crank(joint, -rate, self.truck.torque);
        }
    }

    /// Hangs up the cables, which are no part of a recipe.
    fn string(&mut self, field: &mut Field) {
        field.world.brace(PASSES);
        let mut next = self.joints;
        for member in &mut self.members {
            if member.body.is_none() {
                field.world.tether(member.pins[0], member.pins[1]);
                member.joints = [next; 2];
                next += 1;
            }
        }
    }

    /// Measures how hard every part is pulled.
    fn weigh(&mut self, field: &Field, dt: f32) {
        let share = 1.0 - (-dt / STRAIN).exp();
        for member in &mut self.members {
            if member.broken {
                continue;
            }
            for ((load, last), joint) in member
                .load
                .iter_mut()
                .zip(&mut member.last)
                .zip(member.joints)
            {
                let pull = field.world.pull(joint) / member.part.kind.strength();
                // What lasts a single step is a wheel that hits an edge.
                let held = pull.min(std::mem::replace(last, pull));
                *load += (held.min(6.0) - *load) * share;
            }
            if self.time > GRACE {
                self.peak = self.peak.max(member.load[0].max(member.load[1]));
            }
        }
    }

    /// Takes out the joint that is pulled hardest, if that is too hard.
    fn snap(&mut self, field: &mut Field) {
        let worst = (0..self.members.len())
            .filter(|&k| !self.members[k].broken)
            .flat_map(|k| [(k, 0), (k, 1)])
            .max_by(|a, b| {
                let load = |&(k, end): &(usize, usize)| self.members[k].load[end];
                load(a).total_cmp(&load(b))
            });
        let Some((k, end)) = worst else { return };
        if self.members[k].load[end] < 1.0 || self.calm < PAUSE || self.time < GRACE {
            return;
        }
        self.calm = 0.0;
        let ends = self.members[k].pins.map(|pin| field.at(pin));
        let member = &mut self.members[k];
        member.broken = true;
        field.world.cut(member.joints[end]);
        field.bangs.push((ends[end], 0.9));
        field.thump(0.6);
        self.broke.get_or_insert((k, ends[end]));
        if member.body.is_none() {
            // Both halves of a cable fall.
            for trim in &mut field.trims[member.shows.clone()] {
                trim.half = Vec3::splat(0.001);
                trim.at = ends[end];
            }
            let middle = (ends[0] + ends[1]) / 2.0;
            for from in ends {
                let half = Vec3::new(from.distance(middle) / 2.0 - 0.05, 0.045, 0.045);
                let body = field.add(Body {
                    color: UNSEEN,
                    turn: slope(ends[0], ends[1]),
                    layer: Layer::Ghost,
                    ..Body::new(Shape::Cuboid(half), (from + middle) / 2.0)
                });
                for z in [-SIDE, SIDE] {
                    let at = Vec3::Z * z;
                    field.trims.push(Trim::new(body, at, half, RUBBER));
                }
            }
        }
    }

    /// Shows the load of every part, and cables where they hang now.
    fn paint(&self, field: &mut Field) {
        for member in &self.members {
            if member.broken && member.body.is_none() {
                continue;
            }
            let color = if member.broken {
                RUBBER
            } else {
                model::heat(member.load[0].max(member.load[1]))
            };
            let ends = member.pins.map(|pin| field.world.pose(pin).0);
            for (k, trim) in field.trims[member.shows.clone()].iter_mut().enumerate() {
                trim.color = color;
                if member.body.is_none() {
                    let side = if k == 0 { -SIDE } else { SIDE };
                    trim.at = (ends[0] + ends[1]) / 2.0 + Vec3::Z * side;
                    trim.turn = slope(ends[0], ends[1]);
                    trim.half.x = ends[0].distance(ends[1]) / 2.0;
                }
            }
        }
    }
}

impl Span {
    /// Decides whether the truck is across, in the river or going nowhere.
    fn judge(&mut self) {
        let Some(run) = &self.run else { return };
        if self.verdict.is_some() || self.failure.is_some() {
            return;
        }
        let level = self.level;
        let [near, far] = [(0, 0), (level.span, level.rise)].map(|at| place(level, at));
        if run.at.x > far.x + 3.0 && run.at.y > far.y {
            let cost = self.cost();
            let stars = 1 + level.pars.iter().filter(|&&par| cost <= par).count() as u8;
            let best = format!("Three stars take ${} or less.", level.pars[0]);
            let text = match (stars, run.broke) {
                (3, None) => format!("The bridge cost ${cost}, and it stands."),
                (3, _) => format!("The bridge cost ${cost}. It did not have to last."),
                _ => format!("The bridge cost ${cost}. {best}"),
            };
            self.verdict = Some(Verdict {
                title: "Across!".into(),
                text,
                stars: Some(stars),
                score: Some(cost),
            });
            return;
        }
        let fell = run.at.y < near.y.min(far.y) - 2.4;
        if !fell && run.stuck < PATIENCE {
            return;
        }
        let part = run.broke.map(|(k, _)| run.members[k].part);
        let end = if fell {
            "The truck fell."
        } else {
            "The truck is stuck."
        };
        let text = match &part {
            Some(part) => format!(
                "{end} The {} {} broke first.",
                part.kind.name().to_lowercase(),
                whereabouts(level, part)
            ),
            None if count(&self.plan, |part| part.kind == Kind::Road) == 0 => {
                format!("{end} There is no road.")
            }
            None => format!("{end} No joint broke, so something was not held."),
        };
        self.failure = Some(Failure { text, part });
    }
}

impl Game for Span {
    fn step(&mut self, field: &mut Field, dt: f32, _: f32) {
        let Some(run) = &mut self.run else { return };
        if run.time == 0.0 {
            run.string(field);
        }
        run.time += dt;
        run.calm += dt;
        run.weigh(field, dt);
        run.snap(field);
        run.paint(field);
        run.at = field.at(run.truck.chassis);
        if let Some(boat) = run.boat {
            let at = field.at(boat).with_z(model::voyage(run.time));
            field.world.swing(boat, at, Quat::IDENTITY, dt);
        }
        let over = self.verdict.is_some() || self.failure.is_some();
        let since = run.time - SETTLE;
        let pace = if over { 0.0 } else { since.clamp(0.0, 1.0) };
        run.drive(field, pace);
        if run.at.x > run.furthest + 0.2 || since < 0.0 {
            run.furthest = run.at.x;
            run.stuck = 0.0;
        } else {
            run.stuck += dt;
        }
        self.judge();
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn finger(&mut self, tip: Tip, touch: Touch, field: &mut Field) -> bool {
        if self.mode != Mode::Plan {
            return false;
        }
        self.area = tip.area;
        match (touch, point(self.level, tip.ray)) {
            (Touch::Press, Some(at)) => self.land(at),
            (Touch::Move, Some(at)) => self.slide(at),
            (Touch::Lift, Some(at)) => self.lift(at),
            _ => self.draft = None,
        }
        self.sketch(field.trims);
        true
    }

    fn fingers(&mut self, _: &[Vec2], area: Vec2) {
        self.area = area;
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        let key = Key::new;
        if self.mode == Mode::Test {
            let mut edit = key(EDIT, "Edit");
            edit.main = self.failure.is_some();
            return vec![vec![edit, key(AGAIN, "Test again")]];
        }
        let look = key(
            LOOK,
            match self.mode {
                Mode::Look => "Draw",
                _ => "3D view",
            },
        );
        let road = count(&self.plan, |part| part.kind == Kind::Road) > 0;
        let test = Key {
            live: road && self.cost() <= self.level.budget,
            main: self.lesson().is_none(),
            ..key(TEST, "Test")
        };
        if self.mode == Mode::Look {
            return vec![vec![look, test]];
        }
        let lesson = self.lesson().map(|part| part.kind);
        let kinds = self.level.kinds.iter().map(|&kind| Key {
            on: self.tool == Some(kind),
            main: lesson == Some(kind) && self.tool != lesson,
            ..key(kind as usize, kind.name())
        });
        let erase = Key {
            on: self.tool.is_none(),
            ..key(ERASE, "Erase")
        };
        let undo = Key {
            live: !self.past.is_empty(),
            ..key(UNDO, "Undo")
        };
        let clear = Key {
            live: !self.plan.is_empty(),
            ..key(CLEAR, "Clear")
        };
        vec![
            kinds.chain([erase]).collect(),
            vec![undo, clear, look, test],
        ]
    }

    fn strike(&mut self, key: usize, field: &mut Field) {
        self.draft = None;
        self.note = None;
        match key {
            ERASE => self.tool = None,
            UNDO => {
                if let Some(plan) = self.past.pop() {
                    self.plan = plan;
                    self.changed();
                }
            }
            CLEAR => {
                self.touched = false;
                self.note_past();
                self.plan.clear();
                self.changed();
            }
            LOOK => {
                self.mode = match self.mode {
                    Mode::Plan => Mode::Look,
                    _ => Mode::Plan,
                }
            }
            TEST | AGAIN => return self.start(),
            EDIT => {
                self.mode = Mode::Plan;
                self.verdict = None;
                self.fresh = true;
                return;
            }
            kind => {
                self.tool = Kind::ALL.get(kind).copied();
                self.note = self.tool.filter(|_| self.number > 0).map(Kind::about);
            }
        }
        self.sketch(field.trims);
    }

    fn remake(&mut self) -> Option<Recipe> {
        if !std::mem::take(&mut self.fresh) {
            return None;
        }
        self.run = None;
        Some(if self.mode == Mode::Test {
            self.lay_test()
        } else {
            self.lay_plan()
        })
    }

    fn view(&self) -> (Vec3, f32) {
        // The wider the water, the further back.
        let wide = f32::from(self.level.span) * CELL;
        let back = 0.25 + wide * 0.045;
        // 1 on a phone held upright, 0 where the scene is as wide as it is high.
        let slim = ((1.0 - self.area.x / self.area.y.max(1.0)) / 0.4).clamp(0.0, 1.0);
        match &self.run {
            // Between the truck and the middle of the bridge, but not down in the water with it,
            // where the banks would hide what broke.
            Some(run) => {
                let broke = run.broke.filter(|_| self.failure.is_some());
                let (x, back) = match broke {
                    Some((_, at)) => ((run.at.x + at.x) / 2.0, back * (0.8 + 0.3 * slim)),
                    None => (run.at.x * (0.6 + 0.3 * slim), back * 0.8),
                };
                (Vec3::new(x, run.at.y.max(-2.0) * 0.5 - 1.2, 0.0), back)
            }
            None => (Vec3::Y * -1.2, back * (1.0 + 0.2 * slim)),
        }
    }

    fn orbit(&self) -> Orbit {
        Orbit {
            yaw: 0.5,
            pitch: 0.3,
            distance: 26.0,
        }
    }

    fn sight(&self) -> Option<Sight> {
        if self.mode != Mode::Plan {
            return None;
        }
        let level = self.level;
        let reach = (FIELD / 2.0).tan();
        let wide = f32::from(level.span) * CELL / 2.0 + 1.5;
        let (low, high) = (model::water(level) - 1.0, f32::from(TOP) * CELL + 0.6);
        let open = (1.0 - COVERED / self.area.y).max(0.4);
        let across = wide / (reach * self.area.x / self.area.y);
        let back = across.max((high - low) / 2.0 / (reach * open));
        let turn = Quat::from_rotation_x(-TILT);
        let middle = Vec3::new(0.0, (low + high) / 2.0, SIDE);
        Some(Sight {
            at: middle + turn * Vec3::Z * back,
            turn,
            field: FIELD,
        })
    }

    fn signs(&self) -> Vec<Sign> {
        let near = |at: Spot| place(self.level, at) + Vec3::Z * SIDE;
        let ring = |at: Vec3, color: u32| Sign {
            at,
            size: 0.55,
            color,
        };
        match self.mode {
            Mode::Test => {
                let broke = self.run.as_ref().and_then(|run| run.broke);
                let shown = broke.filter(|_| self.failure.is_some());
                shown.map(|(_, at)| ring(at, ALARM)).into_iter().collect()
            }
            Mode::Look => Vec::new(),
            Mode::Plan => {
                if let Some(draft) = self.draft {
                    let ends = [draft.from, draft.to].into_iter().flatten();
                    return ends.map(|at| ring(near(at), 0xff_ff_ff)).collect();
                }
                if let Some(part) = self.failure.as_ref().and_then(|all| all.part) {
                    let [a, b] = part.ends.map(near);
                    return vec![ring((a + b) / 2.0, ALARM)];
                }
                let lesson = self.lesson().filter(|part| self.tool == Some(part.kind));
                let ends = lesson.into_iter().flat_map(|part| part.ends);
                ends.map(|at| ring(near(at), GOLD)).collect()
            }
        }
    }

    fn trace(&self, _: f32) -> Vec<Vec3> {
        let lesson = self
            .lesson()
            .filter(|part| self.mode == Mode::Plan && self.tool == Some(part.kind));
        let Some(part) = lesson else {
            return Vec::new();
        };
        // The road is one long stroke.
        let last = LESSON.iter().rfind(|other| other.kind == part.kind);
        let to = match (part.kind, last) {
            (Kind::Road, Some(last)) => last.ends[1],
            _ => part.ends[1],
        };
        let [a, b] = [part.ends[0], to].map(|at| place(self.level, at) + Vec3::Z * SIDE);
        let dots = (a.distance(b) / 0.4) as usize;
        (0..=dots)
            .map(|k| a.lerp(b, k as f32 / dots as f32))
            .collect()
    }

    fn hud(&self) -> Hud {
        if let (Mode::Test, Some(run)) = (self.mode, &self.run) {
            let load = format!("{:.0}%", run.peak.min(1.0) * 100.0);
            return Hud {
                facts: vec![("Top load", load)],
                hint: match &self.failure {
                    Some(failure) => Some(failure.text.clone()),
                    None if run.time < SETTLE => {
                        Some("Green bears little, red is about to break.".into())
                    }
                    None => None,
                },
            };
        }
        let cost = format!("${} of ${}", self.cost(), self.level.budget);
        Hud {
            facts: vec![("Cost", cost)],
            // Looking around needs none.
            hint: (self.mode == Mode::Plan).then(|| self.hint()),
        }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
