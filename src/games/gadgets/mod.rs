//! Chain reaction: place the missing parts of a machine and run it. While the player plans, the
//! parts are only pictures; "Run" gives them all to the engine, and "Stop" puts them back.

mod levels;
mod parts;
mod run;

use std::{cell::RefCell, sync::Arc};

use bevy::math::{Quat, Vec2, Vec3};

pub use self::{levels::NAMES, parts::Spot};
use self::{
    levels::{LEVELS, Level},
    parts::{Kind, LANE, Maker, STEP},
    run::{Does, Works},
};
use super::{Field, Game, Hud, Key, Reach, Sight, Sign, Tip, Touch, Verdict};
use crate::{
    camera::Orbit,
    form::{Form, Model, Paint},
    scene::Recipe,
    sim::Ray,
};

const RUN: usize = 0;
const UNDO: usize = 1;
const CLEAR: usize = 2;
const HINT: usize = 3;
const TURN: usize = 4;
const AWAY: usize = 5;
const BACK: usize = 6;
const FRONT: usize = 7;

/// How far the eye sees from top to bottom, in radians.
const FIELD: f32 = 0.6;
/// What the title and the hint take above the board, and the buttons below it, in points.
const ABOVE: f32 = 104.0;
const BELOW: f32 = 112.0;
/// How far a finger may slip and still tap.
const SLIP: f32 = 10.0;
/// How far above the finger a part hangs, in points, so that the finger does not hide it.
const LIFT: f32 = 58.0;
/// How long after the goal is met the machine goes on, in seconds.
const ENJOY: f32 = 1.4;
/// How many runs still give all stars.
const EASY: u32 = 4;
/// How many runs may fail before the game offers help.
const PATIENCE: u32 = 2;

const WOOD: u32 = 0xc8_8a_4c;
const DARK: u32 = 0x8a_58_30;
const BOARD: u32 = 0x2c_5a_66;
const HOLE: u32 = 0x1c_3e_48;
const OPEN: u32 = 0xa8_f0_c0;

/// What the player placed on a level, by the place of each part on the shelf.
type Plan = Vec<Option<Spot>>;

thread_local! {
    /// The plans of this session, so that starting afresh or changing the engine keeps them.
    static PLANS: RefCell<Vec<(usize, Plan)>> = const { RefCell::new(Vec::new()) };
}

/// Puts parts from the shelf of a level where `spots` says, for the next time it is laid out.
pub fn plan(level: usize, spots: &[Spot]) {
    let mut plan: Plan = vec![None; LEVELS[level].tray.len()];
    for spot in spots {
        let mut free = (0..plan.len()).filter(|&k| plan[k].is_none());
        let slot = free.find(|&k| LEVELS[level].tray[k] == spot.kind);
        plan[slot.expect("the shelf has it")] = Some(*spot);
    }
    keep(level, &plan);
}

/// One way to win a level.
pub fn answer(level: usize) -> &'static [Spot] {
    LEVELS[level].answer
}

fn keep(level: usize, plan: &Plan) {
    PLANS.with_borrow_mut(|plans| {
        plans.retain(|(known, _)| *known != level);
        plans.push((level, plan.clone()));
    });
}

fn kept(level: usize) -> Option<Plan> {
    PLANS.with_borrow(|plans| {
        let mut plans = plans.iter();
        let found = plans.find(|(known, _)| *known == level);
        found.map(|(_, plan)| plan.clone())
    })
}

/// A finger on the scene.
#[derive(Clone, Copy, Debug)]
enum Hold {
    /// It turns the eye, and was here last.
    Eye(Vec2),
    /// It is on a part from this place on the shelf, and began here.
    Part(usize, Vec2),
    /// It carries that part, which began here, if it was on the board.
    Carry(usize, Vec2, Option<Spot>),
    /// It did what it could.
    Idle,
}

struct Gadgets {
    index: usize,
    level: &'static Level,
    own: Plan,
    /// Which way each part on the shelf faces.
    turns: Vec<u8>,
    past: Vec<Plan>,
    picked: Option<usize>,
    hold: Option<Hold>,
    /// The part in the hand: how it lies, where, and whether it may stay there.
    ghost: Option<(Spot, Vec3, bool)>,
    /// How far it has risen above the finger, from 0 to 1.
    rise: f32,
    /// The plane that the player works in.
    front: bool,
    note: Option<String>,
    /// How often it ran, and how often that led nowhere.
    runs: u32,
    failed: u32,
    /// The next part of the answer, once the player asked for it, and whether they ever did.
    hint: Option<Spot>,
    helped: bool,
    works: Option<Works>,
    /// How long ago the goal was met.
    met: Option<f32>,
    verdict: Option<Verdict>,
    recipe: Option<Recipe>,
    /// Which way the eye has turned about the board, and how large the scene is on the screen.
    yaw: f32,
    pitch: f32,
    area: Vec2,
    models: Vec<Model>,
    /// How many of the models stay while a part is in the hand.
    steady: usize,
    /// Where that part could go.
    open: Option<Arc<Form>>,
    /// The board and the shelf.
    walls: Vec<Model>,
    pictures: Vec<(Kind, u8, bool, Arc<Form>)>,
    /// Where the wires are among the models, first without power and then with it.
    wires: usize,
    ropes: Vec<[Vec3; 2]>,
}

pub fn build(level: usize) -> (Recipe, Box<dyn Game>) {
    let index = level.min(LEVELS.len() - 1);
    let level = &LEVELS[index];
    let own = kept(index).unwrap_or_else(|| vec![None; level.tray.len()]);
    let turns = own.iter().map(|spot| spot.map_or(0, |spot| spot.turn));
    let mut game = Gadgets {
        index,
        level,
        turns: turns.collect(),
        own,
        past: Vec::new(),
        picked: None,
        hold: None,
        ghost: None,
        rise: 0.0,
        front: false,
        note: None,
        runs: 0,
        failed: 0,
        hint: None,
        helped: false,
        works: None,
        met: None,
        verdict: None,
        recipe: None,
        yaw: 0.36,
        pitch: 0.16,
        area: Vec2::new(412.0, 718.0),
        models: Vec::new(),
        steady: 0,
        open: None,
        walls: Vec::new(),
        pictures: Vec::new(),
        wires: 0,
        ropes: Vec::new(),
    };
    game.furnish();
    game.redraw();
    (game.lay(false).recipe, Box::new(game))
}

impl Gadgets {
    /// Whether the shelf is beside the board rather than below it.
    fn wide(&self) -> bool {
        self.area.x > self.area.y * 0.85
    }

    /// How far to the front the board goes.
    fn deep(&self) -> f32 {
        if self.level.deep { LANE + 0.6 } else { 0.6 }
    }

    /// Where a part waits on the shelf, by the middle of its foot.
    fn slot(&self, k: usize) -> Vec3 {
        let z = self.deep() - 0.6;
        if self.wide() {
            let (row, column) = ((k / 2) as f32, (k % 2) as f32);
            return Vec3::new(5.75 + column * 1.3, 7.0 - row * 1.5, 0.0);
        }
        let middle = (self.level.tray.len() - 1) as f32 / 2.0;
        Vec3::new((k as f32 - middle) * self.room().x, -1.62, z)
    }

    /// How much room each part has on the shelf.
    fn room(&self) -> Vec2 {
        if self.wide() {
            return Vec2::new(1.3, 1.2);
        }
        let share = 8.7 / self.level.tray.len() as f32;
        Vec2::new(share.min(2.2), 1.15)
    }

    /// The frame of the board, and with `all` every part, for the engine.
    fn lay(&self, all: bool) -> Maker {
        let mut make = Maker::default();
        let front = self.deep();
        let middle = (front - 0.6) / 2.0;
        let half = (front + 0.6) / 2.0;
        // The floor comes first, because lights hang from the first body.
        parts::frame(
            &mut make,
            Vec3::new(4.5, 0.2, half),
            Vec3::new(0.0, -0.2, middle),
        );
        for side in [-1.0, 1.0] {
            let at = Vec3::new(side * 4.4, 6.0, middle);
            parts::frame(&mut make, Vec3::new(0.1, 6.0, half), at);
        }
        for z in [-0.7, front + 0.1] {
            let at = Vec3::new(0.0, 6.0, z);
            parts::frame(&mut make, Vec3::new(4.5, 6.0, 0.1), at);
        }
        if all {
            for spot in self.level.fixed {
                make.put(spot, false);
            }
            for spot in self.own.iter().flatten() {
                make.put(spot, true);
            }
        }
        make
    }

    /// Makes the models of the board and the shelf.
    fn furnish(&mut self) {
        let flat = Quat::IDENTITY;
        let front = self.deep();
        let (middle, half) = ((front - 0.6) / 2.0, (front + 0.6) / 2.0);
        let mut board = Form::default();
        let mut block = |at: Vec3, half: Vec3, color: u32| board.block(at, half, flat, color);
        block(Vec3::new(0.0, 4.7, -0.72), Vec3::new(4.3, 4.7, 0.08), BOARD);
        block(
            Vec3::new(0.0, -0.13, middle),
            Vec3::new(4.55, 0.13, half + 0.06),
            WOOD,
        );
        block(Vec3::new(0.0, 9.5, -0.62), Vec3::new(4.55, 0.13, 0.2), WOOD);
        for side in [-1.0, 1.0] {
            let at = Vec3::new(side * 4.42, 4.7, -0.62);
            block(at, Vec3::new(0.13, 4.7, 0.2), WOOD);
        }
        let holes = (-8..=8).flat_map(|x| (0..=18).map(move |y| (x, y)));
        for (x, y) in holes {
            let at = Vec3::new(x as f32 * STEP, y as f32 * STEP, -0.636);
            board.dot(at, 0.045, HOLE);
        }
        let mut shelf = Form::default();
        let last = self.level.tray.len().saturating_sub(1);
        if self.wide() {
            for row in 0..=last / 2 {
                let at = self.slot(row * 2) + Vec3::new(0.65, -0.08, 0.0);
                shelf.block(at, Vec3::new(1.36, 0.07, 0.5), flat, DARK);
            }
            let rows = (last / 2) as f32 * 1.5;
            for side in [-0.75, 2.05] {
                let at = Vec3::new(5.75 + side, 7.6 - rows / 2.0 - 0.1, -0.4);
                shelf.block(at, Vec3::new(0.07, rows / 2.0 + 0.7, 0.1), flat, WOOD);
            }
        } else {
            let z = self.slot(0).z;
            shelf.block(
                Vec3::new(0.0, -1.7, z),
                Vec3::new(4.55, 0.08, 0.55),
                flat,
                DARK,
            );
            for side in [-1.0, 1.0] {
                let at = Vec3::new(side * 4.46, -0.98, z - 0.3);
                shelf.block(at, Vec3::new(0.09, 0.72, 0.12), flat, WOOD);
            }
        }
        self.walls = [board, shelf]
            .map(|form| Model::new(form, None, Vec3::ZERO))
            .to_vec();
    }

    fn picture(&mut self, kind: Kind, turn: u8, own: bool) -> Arc<Form> {
        let known = |one: &&(Kind, u8, bool, Arc<Form>)| (one.0, one.1, one.2) == (kind, turn, own);
        if let Some((.., form)) = self.pictures.iter().find(known) {
            return form.clone();
        }
        let form = Arc::new(parts::picture(kind, turn, own));
        self.pictures.push((kind, turn, own, form.clone()));
        form
    }

    /// Every part that is on the board now.
    fn placed(&self) -> impl Iterator<Item = &Spot> {
        self.level.fixed.iter().chain(self.own.iter().flatten())
    }

    /// Lines on the board from the buttons to all that needs power.
    fn wire(&self, color: u32) -> Form {
        let mut form = Form::default();
        let spots: Vec<&Spot> = self.placed().collect();
        let mut buttons = spots.iter().filter(|spot| spot.kind == Kind::Button);
        let Some(first) = buttons.next() else {
            return form;
        };
        let on = |spot: &Spot| {
            let up = if spot.kind == Kind::Fan { 0.0 } else { 0.12 };
            (spot.at() + Vec3::Y * up).with_z(-0.6)
        };
        let ends = buttons.chain(spots.iter().filter(|spot| spot.kind.electric()));
        let from = on(first);
        for (k, end) in ends.enumerate() {
            // Side by side, where they would lie on each other.
            let shift = Vec3::splat(k as f32 * 0.07);
            let to = on(end);
            let bend = Vec3::new(to.x, from.y, -0.6) + shift * Vec3::Y;
            let start = from + shift * Vec3::Y;
            for (a, b) in [(start, bend), (bend, to)] {
                if a.distance(b) > 0.05 {
                    form.bar(a, b, 0.03, color);
                }
            }
            form.ball(bend, Vec3::splat(0.031), color);
        }
        form
    }

    /// The board, the shelf and the wires.
    fn scenery(&mut self) -> Vec<Model> {
        let mut models = self.walls.clone();
        self.wires = models.len();
        let mut live = Model::new(self.wire(0xff_d8_5a), None, Vec3::ZERO);
        if !live.form.points.is_empty() {
            live.paint = Paint::Glow;
            live.hidden = true;
            models.extend([Model::new(self.wire(0x8a_6a_2c), None, Vec3::ZERO), live]);
        }
        let rods = self.rods();
        if !rods.points.is_empty() {
            models.push(Model::new(rods, None, Vec3::ZERO));
        }
        models
    }

    /// The parts that wait on the shelf, made small.
    fn waiting(&mut self) -> Vec<Model> {
        let carried = match self.hold {
            Some(Hold::Carry(slot, ..)) => Some(slot),
            _ => None,
        };
        let mut models = Vec::new();
        for slot in 0..self.own.len() {
            if self.own[slot].is_some() || carried == Some(slot) {
                continue;
            }
            let form = self.picture(self.level.tray[slot], self.turns[slot], true);
            let (low, high) = form.bounds();
            let size = high - low;
            let space = (self.room() * 0.88).extend(1.1);
            let scale = (space / size).min_element().min(0.8);
            let foot = low + size * Vec3::new(0.5, 0.0, 0.5);
            let mut model = Model::new(form, None, self.slot(slot) - foot * scale);
            model.scale = scale;
            model.paint = self.lit(slot);
            models.push(model);
        }
        models
    }

    fn lit(&self, slot: usize) -> Paint {
        if self.picked == Some(slot) {
            Paint::Lit
        } else {
            Paint::Plain
        }
    }

    /// What holds the parts of the front plane.
    fn rods(&self) -> Form {
        let mut form = Form::default();
        for spot in self.placed().filter(|spot| spot.front) {
            if spot.kind.loose() || spot.kind.deep() {
                continue;
            }
            let at = spot.at() + spot.kind.feet(spot.turn)[0].at.extend(0.0);
            form.bar(at.with_z(-0.64), at.with_z(LANE - 0.4), 0.045, 0x8c_98_a8);
        }
        form
    }

    /// Brings the models in line with the plan.
    fn redraw(&mut self) {
        let mut models = self.scenery();
        models.extend(self.waiting());
        for spot in self.level.fixed {
            let form = self.picture(spot.kind, spot.turn, false);
            models.push(Model::new(form, None, base(spot)));
        }
        for slot in 0..self.own.len() {
            let Some(spot) = self.own[slot] else { continue };
            let form = self.picture(spot.kind, spot.turn, true);
            let mut model = Model::new(form, None, base(&spot));
            model.paint = self.lit(slot);
            models.push(model);
        }
        if let Some(spot) = self.hint {
            let form = self.picture(spot.kind, spot.turn, true);
            let mut model = Model::new(form, None, base(&spot));
            model.paint = Paint::Glow;
            models.push(model);
        }
        self.steady = models.len();
        self.models = models;
        self.haunt();
    }

    /// Shows the part in the hand and where it could go. The other models stay.
    fn haunt(&mut self) {
        self.models.truncate(self.steady);
        let Some((spot, at, good)) = self.ghost else {
            return;
        };
        let form = self.picture(spot.kind, spot.turn, true);
        let mut model = Model::new(form, None, at);
        model.paint = if good { Paint::Lit } else { Paint::Bad };
        let open = match self.open.clone() {
            Some(open) => open,
            None => self.open.insert(Arc::new(self.dots(&spot))).clone(),
        };
        let mut dots = Model::new(open, None, Vec3::ZERO);
        dots.paint = Paint::Glow;
        self.models.extend([model, dots]);
    }

    /// Where a part could go, as spots on its plane.
    fn dots(&self, spot: &Spot) -> Form {
        let mut form = Form::default();
        let middle = middle(spot.kind, spot.turn);
        for (x, y) in grid() {
            let there = Spot { x, y, ..*spot };
            if self.fits(&there) {
                form.dot(there.at() + middle.extend(-0.05), 0.05, OPEN);
            }
        }
        form
    }

    /// Whether nothing is in the way of a part there. The one in the hand does not count.
    fn fits(&self, spot: &Spot) -> bool {
        let at = spot.at().truncate();
        let feet = spot.kind.feet(spot.turn);
        let inside = feet.iter().flat_map(|foot| foot.corners()).all(|corner| {
            let corner = corner + at;
            corner.x.abs() < 4.32 && (-0.05..9.6).contains(&corner.y)
        });
        inside
            && !self.placed().any(|other| {
                let shares = spot.kind.deep() || other.kind.deep() || spot.front == other.front;
                let by = other.at().truncate() - at;
                shares
                    && other.kind.feet(other.turn).iter().any(|theirs| {
                        let mut feet = feet.iter();
                        feet.any(|ours| ours.meets(theirs, by))
                    })
            })
    }

    /// The part under a finger: one of the player's by its place on the shelf, or a fixed one.
    fn under(&self, ray: Ray) -> Option<Result<usize, Kind>> {
        let far = |spot: &Spot| {
            let depth = if spot.kind.deep() { LANE } else { spot.depth() };
            let near = [0.0, 0.4].map(|more| {
                let at = cross(ray, depth + more) - spot.at().truncate();
                let feet = spot.kind.feet(spot.turn);
                let feet = feet.iter().map(|foot| foot.distance(at));
                feet.fold(f32::MAX, f32::min)
            });
            // What is in front goes first.
            near[0].min(near[1]) - if spot.front { 0.1 } else { 0.0 }
        };
        let mut near: Vec<(f32, Result<usize, Kind>)> = Vec::new();
        for (slot, spot) in self.own.iter().enumerate() {
            match spot {
                // A finger is thicker than a plank.
                Some(spot) => near.push((far(spot) - 0.1, Ok(slot))),
                None => {
                    let place = self.slot(slot) + Vec3::Y * 0.4;
                    let off = (cross(ray, place.z) - place.truncate()).abs();
                    if off.x < self.room().x / 2.0 && off.y < 0.7 {
                        near.push((-1.0, Ok(slot)));
                    }
                }
            }
        }
        for spot in self.level.fixed {
            near.push((far(spot), Err(spot.kind)));
        }
        let best = near.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
        best.filter(|(far, _)| *far < 0.35).map(|(_, part)| part)
    }

    /// Remembers how things stand, for "Undo".
    fn mark(&mut self) {
        self.past.push(self.own.clone());
        if self.past.len() > 60 {
            self.past.remove(0);
        }
    }

    /// The plan changed.
    fn changed(&mut self) {
        keep(self.index, &self.own);
        if let Some(hint) = self.hint
            && self.own.contains(&Some(hint))
        {
            self.hint = None;
        }
        self.redraw();
    }

    /// Turns the chosen part to the next way in which it fits.
    fn turn(&mut self) {
        let Some(slot) = self.picked else { return };
        let ways = self.level.tray[slot].turns();
        let Some(spot) = self.own[slot] else {
            self.turns[slot] = (self.turns[slot] + 1) % ways;
            self.redraw();
            return;
        };
        self.own[slot] = None;
        let next = (1..ways)
            .map(|by| Spot {
                turn: (spot.turn + by) % ways,
                ..spot
            })
            .find(|next| self.fits(next));
        self.own[slot] = Some(spot);
        match next {
            Some(next) => {
                self.mark();
                self.own[slot] = Some(next);
                self.turns[slot] = next.turn;
                self.changed();
            }
            None if ways > 1 => self.note = Some("There is no room to turn it here.".into()),
            None => {}
        }
    }

    /// Changes the plane, and takes the chosen part along.
    fn shift(&mut self, front: bool) {
        let picked = self.picked.and_then(|slot| Some((slot, self.own[slot]?)));
        if let Some((slot, spot)) = picked
            && !spot.kind.deep()
            && spot.front != front
        {
            self.own[slot] = None;
            let there = Spot { front, ..spot };
            if !self.fits(&there) {
                self.own[slot] = Some(spot);
                self.note = Some("Something is in the way there.".into());
                return;
            }
            self.own[slot] = Some(spot);
            self.mark();
            self.own[slot] = Some(there);
            self.changed();
        }
        self.front = front;
    }

    /// How many meters a point on the screen is, at the board.
    fn grain(&self) -> f32 {
        let (sight, far) = self.eye();
        2.0 * (sight.field / 2.0).tan() * far / self.area.y.max(1.0)
    }

    /// Holds the part of a place on the shelf above the finger.
    fn carry(&mut self, slot: usize, from: Vec2, tip: Tip) {
        let kind = self.level.tray[slot];
        let turn = self.turns[slot];
        let front = self.front && !kind.deep();
        let mut spot = Spot::new(kind, 0, 0, turn);
        spot.front = front;
        self.rise = self.rise.max(tip.at.distance(from) / 50.0).min(1.0);
        let lift = Vec2::Y * LIFT * self.rise * self.grain();
        let at = cross(tip.ray, spot.depth()) + lift;
        let off = at - middle(kind, turn);
        let near = |spot: &Spot| spot.at().truncate().distance(off);
        let home = if self.wide() { at.x > 4.7 } else { at.y < -0.6 };
        if home {
            let hangs = off.extend(base(&spot).z);
            self.ghost = Some((spot, hangs, true));
            self.haunt();
            return;
        }
        let there = |(x, y): (i8, i8)| Spot { x, y, ..spot };
        let all = grid().map(there);
        let nearest =
            |all: &mut dyn Iterator<Item = Spot>| all.min_by(|a, b| near(a).total_cmp(&near(b)));
        // The best place close by, or a red part where it cannot be.
        let good = nearest(
            &mut all
                .clone()
                .filter(|spot| near(spot) < 0.8 && self.fits(spot)),
        );
        let any = good.or_else(|| nearest(&mut all.clone()));
        let spot = any.expect("the board has holes");
        self.ghost = Some((spot, base(&spot), good.is_some()));
        self.haunt();
    }

    /// Lets go of the part in the hand.
    fn drop(&mut self, slot: usize, from: Option<Spot>, lost: bool) {
        self.hold = None;
        let Some((spot, at, good)) = self.ghost.take() else {
            return;
        };
        let placed = at == base(&spot) && good;
        let before = {
            let mut before = self.own.clone();
            before[slot] = from;
            before
        };
        let to = match (lost, placed) {
            (false, true) => Some(spot),
            // Back on the shelf.
            (false, false) if good => None,
            _ => from,
        };
        if !lost && !good {
            self.note = Some("It does not fit there.".into());
        }
        self.own[slot] = to;
        self.picked = to.is_some().then_some(slot);
        if before[slot] != to {
            self.past.push(before);
        }
        self.changed();
    }

    /// Gives every part to the engine. Their models now show what it does with them.
    fn run(&mut self) {
        self.picked = None;
        self.note = None;
        self.hint = None;
        self.met = None;
        self.runs += 1;
        let mut models = self.scenery();
        models.extend(self.waiting());
        let mut make = self.lay(true);
        for device in &mut make.devices {
            shift(&mut device.does, models.len());
        }
        for ball in &mut make.loose {
            ball.model += models.len();
        }
        models.append(&mut make.models);
        self.models = models;
        self.works = Some(Works::new(make.devices, make.loose, make.cords));
        self.recipe = Some(make.recipe);
    }

    fn stop(&mut self) {
        self.works = None;
        self.ropes.clear();
        self.met = None;
        self.recipe = Some(self.lay(false).recipe);
        self.redraw();
    }

    /// The next part of the answer that is not in its place.
    fn help(&mut self) {
        let missing = self.level.answer.iter();
        let mut missing = missing.filter(|spot| !self.own.contains(&Some(**spot)));
        self.hint = missing.next().copied();
        self.helped = true;
        self.picked = None;
        self.redraw();
    }

    fn used(&self) -> usize {
        self.own.iter().flatten().count()
    }

    fn judge(&self) -> Verdict {
        let (used, par) = (self.used(), self.level.answer.len());
        let slow = self.helped || self.runs > EASY;
        let stars = 3 - u8::from(slow) - u8::from(used > par);
        let count = |count: usize, what: &str| match count {
            1 => format!("1 {what}"),
            _ => format!("{count} {what}s"),
        };
        let mut text = format!(
            "{} and {}.",
            count(used, "part"),
            count(self.runs as usize, "run")
        );
        if used > par {
            text += &format!(" {} can do it.", count(par, "part"));
        } else if self.helped {
            text += " Three stars take no hint.";
        } else if slow {
            text += &format!(" Three stars take {EASY} runs at most.");
        }
        Verdict {
            title: self.level.goal.done().into(),
            text,
            stars: Some(stars),
            score: Some(used as u32),
        }
    }

    /// The eye, and how far it is from the middle of what it looks at. It stands so that the
    /// board and the shelf fill what the title and the buttons leave free.
    fn eye(&self) -> (Sight, f32) {
        let turn = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-self.pitch);
        let area = self.area.max(Vec2::ONE);
        let reach = Vec2::new(area.x / area.y, 1.0) * (FIELD / 2.0).tan();
        let front = self.deep();
        let (low, high) = if self.wide() {
            (Vec3::new(-4.6, -0.3, -0.7), Vec3::new(7.9, 9.65, front))
        } else {
            (Vec3::new(-4.55, -1.8, -0.7), Vec3::new(4.55, 9.65, front))
        };
        let corners = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| {
            let pick = |bit: u8, low: f32, high: f32| if k >> bit & 1 == 1 { high } else { low };
            Vec3::new(
                pick(0, low.x, high.x),
                pick(1, low.y, high.y),
                pick(2, low.z, high.z),
            )
        });
        // The free part of the screen, from -1 to 1.
        let (bottom, top) = (-1.0 + 2.0 * BELOW / area.y, 1.0 - 2.0 * ABOVE / area.y);
        let side = 1.0 - 12.0 / area.x;
        let mut at = (low + high) / 2.0;
        let mut far = 30.0;
        for _ in 0..6 {
            let seen = corners.map(|corner| {
                let to = turn.inverse() * (corner - at);
                to.truncate() / (far - to.z) / reach
            });
            let least = seen.into_iter().fold(Vec2::MAX, Vec2::min);
            let most = seen.into_iter().fold(Vec2::MIN, Vec2::max);
            let grow = ((most - least) / Vec2::new(side * 2.0, top - bottom)).max_element();
            let off = (least + most) / 2.0 - Vec2::new(0.0, (top + bottom) / 2.0) * grow;
            at += turn * (off * reach * far).extend(0.0);
            far *= grow;
        }
        let sight = Sight {
            at: at + turn * Vec3::Z * far,
            turn,
            field: FIELD,
        };
        (sight, far)
    }
}

/// Where the model of a part goes.
fn base(spot: &Spot) -> Vec3 {
    if spot.kind.deep() {
        spot.at().with_z(0.0)
    } else {
        spot.at()
    }
}

/// Every hole of the board.
fn grid() -> impl Iterator<Item = (i8, i8)> + Clone {
    (-parts::WIDE..=parts::WIDE).flat_map(|x| (0..=parts::HIGH).map(move |y| (x, y)))
}

/// The middle of what a part takes up, from its spot.
fn middle(kind: Kind, turn: u8) -> Vec2 {
    let feet = kind.feet(turn);
    let corners = feet.iter().flat_map(|foot| foot.corners());
    let (low, high) = corners.fold((Vec2::MAX, Vec2::MIN), |(low, high), at| {
        (low.min(at), high.max(at))
    });
    (low + high) / 2.0
}

/// Where a ray meets the plane at depth `z`.
fn cross(ray: Ray, z: f32) -> Vec2 {
    let along = if ray.along.z.abs() < 1e-3 {
        -1e-3
    } else {
        ray.along.z
    };
    (ray.from + ray.along * ((z - ray.from.z) / along)).truncate()
}

/// Moves the models that a device knows `by` places on.
fn shift(does: &mut Does, by: usize) {
    match does {
        Does::Button { model, .. } => *model += by,
        Does::Belt { bands: looks, .. } | Does::Cat { looks, .. } => {
            looks.iter_mut().for_each(|look| *look += by);
        }
        Does::Rocket { looks, .. } => looks.iter_mut().for_each(|look| *look += by),
        Does::Fan { blades: look, .. }
        | Does::Burner { flame: look, .. }
        | Does::Lamp { bulb: look, .. } => *look += by,
        _ => {}
    }
}

impl Game for Gadgets {
    fn step(&mut self, field: &mut Field, dt: f32, gravity: f32) {
        // Until the recipe is taken, the engine has what was there before.
        let (Some(works), None) = (&mut self.works, &self.recipe) else {
            return;
        };
        works.step(field, &mut self.models, self.level.goal, dt, gravity);
        self.ropes = works.ropes(field);
        if let Some(glow) = self.models.get_mut(self.wires + 1)
            && glow.paint == Paint::Glow
        {
            glow.hidden = !works.power;
        }
        if works.met(self.level.goal) || self.met.is_some() {
            let since = self.met.unwrap_or(0.0) + dt;
            self.met = Some(since);
            if since > ENJOY && self.verdict.is_none() {
                self.verdict = Some(self.judge());
            }
        }
    }

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn finger(&mut self, tip: Tip, touch: Touch, _field: &mut Field) -> bool {
        self.area = tip.area;
        match (touch, self.hold) {
            (Touch::Press, _) => {
                self.note = None;
                let plans = self.works.is_none();
                let part = plans.then(|| self.under(tip.ray)).flatten();
                self.hold = Some(match part {
                    Some(Ok(slot)) => Hold::Part(slot, tip.at),
                    Some(Err(kind)) => {
                        self.picked = None;
                        self.note = Some(format!("{}. {}", kind.name(), kind.about()));
                        self.redraw();
                        Hold::Eye(tip.at)
                    }
                    None => Hold::Eye(tip.at),
                });
            }
            (Touch::Move, Some(Hold::Eye(from))) => {
                let by = tip.at - from;
                self.yaw = (self.yaw - by.x * 0.006).clamp(-1.1, 1.1);
                self.pitch = (self.pitch + by.y * 0.005).clamp(-0.05, 0.9);
                self.hold = Some(Hold::Eye(tip.at));
            }
            (Touch::Move, Some(Hold::Part(slot, from))) if tip.at.distance(from) > SLIP => {
                let spot = self.own[slot].take();
                if let Some(spot) = spot {
                    self.front = spot.front;
                }
                self.picked = None;
                self.rise = 0.0;
                self.hold = Some(Hold::Carry(slot, from, spot));
                self.open = None;
                self.redraw();
                self.carry(slot, from, tip);
            }
            (Touch::Move, Some(Hold::Carry(slot, from, _))) => self.carry(slot, from, tip),
            (Touch::Lift, Some(Hold::Part(slot, _))) => {
                self.hold = None;
                if self.picked == Some(slot) {
                    self.turn();
                } else {
                    self.picked = Some(slot);
                    if let Some(spot) = self.own[slot] {
                        self.front = spot.front;
                    }
                    self.redraw();
                }
            }
            (Touch::Lift | Touch::Cancel, Some(Hold::Carry(slot, _, spot))) => {
                self.drop(slot, spot, touch == Touch::Cancel);
            }
            (Touch::Lift | Touch::Cancel, _) => self.hold = Some(Hold::Idle),
            (Touch::Move, _) => {}
        }
        true
    }

    fn fingers(&mut self, _at: &[Vec2], area: Vec2) {
        if area == self.area || area.min_element() < 1.0 {
            return;
        }
        let wide = self.wide();
        self.area = area;
        if wide != self.wide() {
            self.furnish();
            if self.works.is_none() {
                self.redraw();
            } else {
                self.models[..self.walls.len()].clone_from_slice(&self.walls);
            }
        }
    }

    fn keys(&self) -> Vec<Vec<Key>> {
        if self.works.is_some() {
            let mut stop = Key::new(RUN, "Stop");
            stop.main = true;
            return vec![vec![stop]];
        }
        let mut part = Vec::new();
        if self.level.deep {
            for (id, name, front) in [(BACK, "Back row", false), (FRONT, "Front row", true)] {
                let mut key = Key::new(id, name);
                key.on = self.front == front;
                part.push(key);
            }
        }
        if let Some(slot) = self.picked {
            if self.level.tray[slot].turns() > 1 {
                part.push(Key::new(TURN, "Turn"));
            }
            if self.own[slot].is_some() {
                part.push(Key::new(AWAY, "Put away"));
            }
        }
        let mut run = Key::new(RUN, "Run");
        run.main = true;
        let mut undo = Key::new(UNDO, "Undo");
        undo.live = !self.past.is_empty();
        let mut clear = Key::new(CLEAR, "Clear");
        clear.live = self.used() > 0;
        let mut rest = vec![run, undo, clear];
        if self.failed >= PATIENCE {
            let mut hint = Key::new(HINT, "Hint");
            hint.on = self.hint.is_some();
            rest.push(hint);
        }
        let rows = [part, rest].into_iter();
        rows.filter(|row| !row.is_empty()).collect()
    }

    fn strike(&mut self, key: usize, _field: &mut Field) {
        self.note = None;
        match key {
            RUN if self.works.is_some() => {
                self.failed += u32::from(self.met.is_none());
                self.stop();
            }
            RUN => self.run(),
            _ if self.works.is_some() => {}
            UNDO => {
                if let Some(past) = self.past.pop() {
                    self.own = past;
                    self.picked = None;
                    self.changed();
                }
            }
            CLEAR => {
                self.mark();
                self.own.fill(None);
                self.picked = None;
                self.changed();
            }
            HINT => self.help(),
            TURN => self.turn(),
            AWAY => {
                if let Some(slot) = self.picked.take() {
                    self.mark();
                    self.own[slot] = None;
                    self.changed();
                }
            }
            BACK | FRONT => self.shift(key == FRONT),
            _ => {}
        }
    }

    fn remake(&mut self) -> Option<Recipe> {
        self.recipe.take()
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::Y * 4.5, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn sight(&self) -> Option<Sight> {
        Some(self.eye().0)
    }

    fn sun(&self) -> Option<Vec3> {
        Some(Vec3::new(-3.0, 7.0, 9.0))
    }

    fn signs(&self) -> Vec<Sign> {
        let chosen = self.picked.and_then(|slot| self.own[slot]);
        let spot = self.hint.or(chosen).filter(|_| self.ghost.is_none());
        let sign = |spot: Spot| {
            let feet = spot.kind.feet(spot.turn);
            let middle = middle(spot.kind, spot.turn);
            let corners = feet.iter().flat_map(|foot| foot.corners());
            let far = corners.map(|corner| corner.distance(middle));
            let depth = if spot.kind.deep() { LANE / 2.0 } else { 0.0 };
            Sign {
                at: base(&spot) + middle.extend(depth),
                size: far.fold(0.6, f32::max) + 0.1,
                color: 0xff_c8_57,
            }
        };
        spot.map(sign).into_iter().collect()
    }

    fn models(&self) -> &[Model] {
        &self.models
    }

    fn ropes(&self) -> Vec<[Vec3; 2]> {
        self.ropes.clone()
    }

    fn hud(&self) -> Hud {
        let facts = vec![("Parts", format!("{} of {}", self.used(), self.own.len()))];
        let hint = if let Some(works) = &self.works {
            let over = works.calm > 1.5 || works.clock > 30.0;
            if over && self.met.is_none() {
                Some("It has come to rest. Stop, and change something.".to_owned())
            } else {
                Some(self.level.ask.to_owned())
            }
        } else if let Some(note) = &self.note {
            Some(note.clone())
        } else if let Some(spot) = self.hint {
            let plane = match (self.level.deep, spot.front) {
                (false, _) => "",
                (_, false) => ", in the back row",
                (_, true) => ", in the front row",
            };
            let name = spot.kind.name().to_lowercase();
            Some(format!("The {name} goes here{plane}."))
        } else if let Some(slot) = self.picked {
            let kind = self.level.tray[slot];
            Some(format!("{}. {}", kind.name(), kind.about()))
        } else if self.used() == 0 && !self.level.lesson.is_empty() {
            Some(format!("{} {}", self.level.ask, self.level.lesson))
        } else {
            Some(self.level.ask.to_owned())
        };
        Hud { facts, hint }
    }

    fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }
}
