//! Runs one scene in one engine at a fixed rate, and lets a finger disturb it.

use std::time::Instant;

use bevy::math::{Quat, Vec2, Vec3};

use crate::{
    camera::Orbit,
    feel::Feel,
    games::{self, Field, Game, Reel, Tip, Touch, Wind},
    scene::{self, Body, Dice, FLAT_HALF_WIDTH, Layer, Recipe, Rig, Scene, Tie, Trim, Water},
    settings::{Engine, Space, Tweaks},
    works::Works,
    worlds::{self, Cloth, Clutch, Counts, Outline, World},
};

/// A slow device drops simulated time past this many steps a frame, times the scene's pace,
/// rather than fall further behind with each one.
const MOST_STEPS: u32 = 6;
/// How many times shorter steps are in slow motion.
const SLOWER: f32 = 4.0;

/// A line from the eye through a point on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub from: Vec3,
    pub along: Vec3,
}

/// What one frame of simulation cost.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tick {
    pub steps: u32,
    pub dropped: u32,
    /// Milliseconds for all of its steps.
    pub cost: f32,
}

/// How long a rope must be pulled too hard to break, in seconds. Solvers answer a bump with
/// a spike that lasts for one step.
const STRAIN: f32 = 0.03;

/// What a finger holds.
enum Held {
    Body(usize),
    Soft(Clutch),
    /// The end of an arm, which moves itself to the finger.
    Hand(usize),
}

/// What a recording is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tape {
    Off,
    /// Seconds of it so far, as watched.
    Recording(f32),
    Playing {
        /// Where it is and how long it is, in steps.
        at: f32,
        steps: u32,
        /// Seconds a step, as watched.
        dt: f32,
    },
}

/// How long a car lies on its side or roof before it is set back on its wheels, in seconds.
const ROLLED: f32 = 1.2;
/// How fast a finger moves a car, in m/s, and how hard it pulls, in m/s².
const HAUL: f32 = 6.0;
const HEAVE: f32 = 25.0;
/// How long a recording may get, in seconds.
const TAPE: f32 = 60.0;

struct Grab {
    held: Held,
    /// Where that is.
    at: Vec3,
    /// How far along the ray the body was picked up.
    distance: f32,
    target: Vec3,
}

pub struct Sim {
    pub engine: Engine,
    pub scene: Scene,
    /// Which level of a game this is, from 0.
    pub level: usize,
    pub bodies: Vec<Body>,
    pub trims: Vec<Trim>,
    rig: Option<Rig>,
    /// The trucks that race the player's.
    rivals: Vec<scene::truck::Truck>,
    /// The machine that runs by itself, if the scene has one.
    pub works: Option<Works>,
    /// What makes the scene a game, if it is one.
    pub game: Option<Box<dyn Game>>,
    /// Bangs that nothing showed yet: where, and how far they reach.
    pub bangs: Vec<(Vec3, f32)>,
    /// What the phone feels, for toys.
    pub feel: Feel,
    /// The hardest knock that the hand did not feel yet, up to 1.
    pub knock: f32,
    tape: Tape,
    /// Playback changed position since the last frame. A following camera must catch up at once.
    pub(crate) tape_jumped: bool,
    /// Seconds of the scene since it began.
    clock: f32,
    /// Seconds a car has been off its wheels.
    rolled: f32,
    /// Soft bodies, which only the engine knows more about.
    soft: usize,
    /// Joints that can still break, and how hard each lot was pulled of late.
    ties: Vec<(Tie, f32)>,
    world: Box<dyn World>,
    grab: Option<Grab>,
    owed: f32,
    /// Where all bodies were a step ago, and where the eye of the game looked.
    before: Vec<(Vec3, Quat)>,
    gazed: Option<(Vec3, f32)>,
    /// How far the picture is from there to where they are now, from 0 to 1. A screen that is
    /// not in step with the engine would show them jerk along otherwise.
    blend: f32,
    dice: Dice,
    height: f32,
}

impl Sim {
    /// `height` is a flat arena's, in meters.
    pub fn new(engine: Engine, scene: Scene, level: usize, height: f32, tweaks: &Tweaks) -> Self {
        let (recipe, game) = match games::build(scene, level, height) {
            Some((recipe, game)) => (recipe, Some(game)),
            None => (scene.build(tweaks.bodies, height), None),
        };
        Self::lay(engine, scene, level, height, tweaks, recipe, game)
    }

    fn lay(
        engine: Engine,
        scene: Scene,
        level: usize,
        height: f32,
        tweaks: &Tweaks,
        recipe: Recipe,
        game: Option<Box<dyn Game>>,
    ) -> Self {
        let Recipe {
            bodies,
            joints,
            welds,
            ties,
            blobs,
            sheets,
            trims,
            rig,
            rivals,
            works,
        } = recipe;
        let mut world = worlds::create(engine, tweaks);
        for body in &bodies {
            world.add(body);
        }
        for joint in &joints {
            world.join(joint, &bodies);
        }
        for weld in &welds {
            world.weld(weld, &bodies);
        }
        for blob in &blobs {
            world.soften(blob);
        }
        for sheet in &sheets {
            world.hang(sheet);
        }
        if let Some(rig) = &rig {
            world.rig(rig, &bodies);
        }
        for rival in &rivals {
            world.rival(rival, &bodies);
        }
        let soft = blobs.len() + sheets.len();
        log::info!(
            "scene: {} in {}, {} bodies, {} joints, {} soft",
            scene.name(),
            engine.package(),
            bodies.len(),
            joints.len() + welds.len(),
            soft
        );
        Self {
            engine,
            scene,
            level,
            bodies,
            trims,
            rig,
            rivals,
            works,
            game,
            bangs: Vec::new(),
            feel: Feel::default(),
            knock: 0.0,
            tape: Tape::Off,
            tape_jumped: false,
            clock: 0.0,
            rolled: 0.0,
            soft,
            ties: ties.into_iter().map(|tie| (tie, 0.0)).collect(),
            world,
            grab: None,
            owed: 0.0,
            before: Vec::new(),
            gazed: None,
            blend: 1.0,
            dice: Dice(0x1234_5678),
            height,
        }
    }

    /// Lays the scene out afresh if the game asks for it, and says whether it did.
    pub fn remake(&mut self, tweaks: &Tweaks) -> bool {
        let Some(recipe) = self.game.as_mut().and_then(|game| game.remake()) else {
            return false;
        };
        let game = self.game.take();
        let mut next = Self::lay(
            self.engine,
            self.scene,
            self.level,
            self.height,
            tweaks,
            recipe,
            game,
        );
        next.feel = std::mem::take(&mut self.feel);
        next.bangs = std::mem::take(&mut self.bangs);
        next.knock = self.knock;
        *self = next;
        true
    }

    /// Lets the game do something with the world.
    fn game<T>(&mut self, act: impl FnOnce(&mut dyn Game, &mut Field) -> T) -> Option<T> {
        let game = self.game.as_mut()?;
        let field = &mut Field {
            world: self.world.as_mut(),
            bodies: &mut self.bodies,
            trims: &mut self.trims,
            bangs: &mut self.bangs,
            feel: &self.feel,
            knock: &mut self.knock,
        };
        Some(act(game.as_mut(), field))
    }

    /// Tells the game what a finger did, and says whether the game wants it.
    pub fn finger(&mut self, tip: Tip, touch: Touch) -> bool {
        self.game(|game, field| game.finger(tip, touch, field))
            .unwrap_or_default()
    }

    /// Tells the game that a finger only tapped the scene.
    pub fn tap(&mut self, tip: Tip) {
        self.game(|game, field| game.tap(tip, field));
    }

    /// Tells the game which of its buttons was tapped.
    pub fn strike(&mut self, key: usize) {
        self.game(|game, field| game.strike(key, field));
    }

    /// Tells the game that a control of its panel is at `value`.
    pub fn turn(&mut self, dial: usize, value: f32) {
        self.game(|game, field| game.turn(dial, value, field));
    }

    /// Seconds of the scene since it began.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// How far the picture is from the last step but one to the last, from 0 to 1.
    pub fn blend(&self) -> f32 {
        self.blend
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    /// Remembers the height for the next flat scene.
    pub fn set_height(&mut self, height: f32) {
        self.height = height;
    }

    pub fn advance(&mut self, elapsed: f32, tweaks: &Tweaks) -> Tick {
        if let Tape::Playing { at, steps, dt } = &mut self.tape {
            let start = Instant::now();
            let next = *at + elapsed * tweaks.speed / *dt;
            let length = *steps as f32 + 1.0;
            let looped = next >= length;
            let from = *at as u32;
            *at = next % length;
            let (to, part) = (*at as u32, at.fract());
            self.tape_jumped |= looped;
            if looped {
                self.before.clear();
            } else if to > from {
                self.world.seek(to - 1);
                self.keep();
            }
            self.world.seek(to);
            self.blend = part;
            return Tick {
                cost: start.elapsed().as_secs_f32() * 1000.0,
                ..Tick::default()
            };
        }
        if self.rewound()
            && let Some(game) = &mut self.game
        {
            game.watch(elapsed * tweaks.speed);
            (self.owed, self.blend) = (0.0, 1.0);
            return Tick::default();
        }
        let haste = self.game.as_ref().map_or(1, |game| game.haste());
        let pace = self.scene.pace() * haste as f32;
        let slow = self.game.as_ref().map_or(1.0, |game| game.slow());
        // Slow motion shows more of what happens, and so it takes shorter steps.
        let dt = 1.0 / tweaks.hertz as f32 / if slow < 0.5 { SLOWER } else { 1.0 };
        self.owed += elapsed * tweaks.speed * pace * slow;
        let due = (self.owed / dt) as u32;
        self.owed -= due as f32 * dt;
        let steps = due.min(MOST_STEPS * pace as u32);
        let start = Instant::now();
        for k in 0..steps {
            if k + 1 == steps {
                self.keep();
            }
            self.step(dt, tweaks);
        }
        self.blend = if self.glides() { self.owed / dt } else { 1.0 };
        Tick {
            steps,
            dropped: due - steps,
            cost: start.elapsed().as_secs_f32() * 1000.0,
        }
    }

    /// What the game remembers, if it does.
    pub fn reel(&self) -> Option<Reel> {
        self.game.as_ref().and_then(|game| game.reel())
    }

    /// Whether the game shows something that is over.
    pub fn rewound(&self) -> bool {
        self.reel().is_some_and(|reel| !reel.live)
    }

    /// Goes to another moment that the game remembers.
    pub fn wind(&mut self, wind: Wind) {
        self.blend = 1.0;
        if let Some(game) = &mut self.game {
            game.wind(wind);
        }
    }

    /// Whether bodies are drawn between two steps. An eye that a game moves itself goes from step
    /// to step, and they go along with it.
    fn glides(&self) -> bool {
        let game = self.game.as_ref();
        game.is_none_or(|game| game.sight().is_none())
    }

    /// Remembers where everything is before a step.
    fn keep(&mut self) {
        let world = &self.world;
        self.before.clear();
        self.before
            .extend((0..self.bodies.len()).map(|body| world.pose(body)));
        self.gazed = self.game.as_ref().map(|game| game.view());
    }

    pub fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.blend = 1.0;
        if let Tape::Playing { at, steps, .. } = &mut self.tape {
            *at = (at.floor() + 1.0) % (*steps as f32 + 1.0);
            self.tape_jumped |= *at == 0.0;
            self.world.seek(*at as u32);
            return;
        }
        if self.rewound() {
            self.wind(Wind::Next);
            return;
        }
        self.clock += dt;
        self.tug(dt);
        self.world.step(dt, tweaks);
        if tweaks.tearing {
            self.snap(dt);
        }
        if let Some(works) = &mut self.works {
            works.step(self.world.as_mut(), dt);
        }
        let played = self.game(|game, field| game.step(field, dt, tweaks.gravity));
        if played.is_none() {
            self.recycle();
        }
        self.right(dt);
        if let Tape::Recording(seconds) = &mut self.tape {
            *seconds += dt / self.scene.pace();
            if *seconds >= TAPE {
                self.rewind(dt);
            }
        }
    }

    /// Pulls what the finger holds toward it.
    fn tug(&mut self, dt: f32) {
        if let Some(Rig::Arm { .. }) = self.rig
            && self.grab.is_none()
        {
            // Left alone, the hand draws a wavy ring that takes in the towers.
            let (z, x) = (self.clock * 0.7).sin_cos();
            let y = 1.7 + 0.9 * (self.clock * 1.9).sin();
            self.world.steer(Vec3::new(x * 3.4, y, z * 3.4));
        }
        let lead = self.rig.as_ref().and_then(Rig::lead);
        let Some(grab) = &mut self.grab else { return };
        let at = match &mut grab.held {
            Held::Body(k) | Held::Hand(k) => Some(self.world.pose(*k).0),
            Held::Soft(clutch) => self.world.held(clutch).or_else(|| {
                // It tore. The finger keeps what is left where it was.
                *clutch = self.world.regrip(grab.at)?;
                self.world.held(clutch)
            }),
        };
        let Some(at) = at else {
            self.grab = None;
            return;
        };
        grab.at = at;
        let pull = ((grab.target - at) * 14.0).clamp_length_max(40.0);
        match &grab.held {
            // A finger can lift a car, but only slowly.
            Held::Body(k) if matches!(self.rig, Some(Rig::Car(_))) && lead == Some(*k) => {
                let now = self.world.velocity(*k);
                let gain = (pull.clamp_length_max(HAUL) - now).clamp_length_max(HEAVE * dt);
                self.world.push(*k, now + gain);
            }
            Held::Body(k) => self.world.push(*k, pull),
            Held::Soft(clutch) => self.world.tow(clutch, pull),
            Held::Hand(_) => self.world.steer(grab.target),
        }
    }

    /// Breaks each rope that was pulled too hard, at the one place that bore the most.
    fn snap(&mut self, dt: f32) {
        let share = 1.0 - (-dt / STRAIN).exp();
        for (tie, load) in &mut self.ties {
            // Joints side by side share the load.
            let pull: f32 = tie.joints.iter().map(|&k| self.world.pull(k)).sum();
            *load += (pull - *load) * share;
        }
        while let Some(worst) = (0..self.ties.len())
            .filter(|&k| self.ties[k].1 > self.ties[k].0.strength)
            .max_by(|&a, &b| self.ties[a].1.total_cmp(&self.ties[b].1))
        {
            let (tie, _) = self.ties.swap_remove(worst);
            for joint in tie.joints {
                self.world.cut(joint);
            }
            // The break relieves the rest of the rope.
            for (other, load) in &mut self.ties {
                if other.rope == tie.rope {
                    *load = 0.0;
                }
            }
        }
    }

    /// Drops what fell out of the scene in again from the top, and returns what a hard
    /// enough push got into the walls of a flat one.
    fn recycle(&mut self) {
        let flat = self.engine.space() == Space::Flat;
        for k in 0..self.bodies.len() {
            if self.bodies[k].fixed {
                continue;
            }
            let at = self.world.pose(k).0;
            if let Some(rig) = &self.rig
                && rig.owns(k)
            {
                // All of a machine goes back to where it began.
                if at.y < -15.0 && rig.lead() == Some(k) {
                    self.shift(self.bodies[k].at, Quat::IDENTITY);
                }
                continue;
            }
            let back = if flat && at.y < -1.5 {
                Vec3::new(self.dice.spread(0.5), self.height * 0.95, 0.0)
            } else if flat && at.x.abs() > FLAT_HALF_WIDTH {
                at.with_x(at.x.signum() * (FLAT_HALF_WIDTH - 0.3))
            } else if at.y < -15.0 {
                Vec3::new(self.dice.spread(3.0), 9.0, self.dice.spread(3.0))
            } else {
                continue;
            };
            self.world.place(k, back, Quat::IDENTITY);
        }
        self.world.corral();
    }

    /// Sets a car that rolled over back on its wheels, facing the way it was.
    fn right(&mut self, dt: f32) {
        if self.scene == Scene::Race {
            // It sees to all of its trucks itself.
            return;
        }
        let Some(Rig::Car(truck)) = &self.rig else {
            return;
        };
        let (at, turn) = self.world.pose(truck.chassis);
        let resting = self.world.velocity(truck.chassis).length() < 1.0;
        self.rolled = if resting && (turn * Vec3::Y).y < 0.5 {
            self.rolled + dt
        } else {
            0.0
        };
        if self.rolled < ROLLED {
            return;
        }
        let ahead = turn * Vec3::Z;
        let upright = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
        self.shift(at + Vec3::Y * 0.8, upright);
    }

    /// Moves a whole machine so that the body that leads it is at `to`, turned by `turn` from
    /// how it began.
    fn shift(&mut self, to: Vec3, turn: Quat) {
        let Some(rig) = &self.rig else { return };
        let Some(lead) = rig.lead() else { return };
        let from = self.bodies[lead].at;
        for (k, body) in self.bodies.iter().enumerate() {
            if rig.owns(k) && !body.fixed {
                let at = to + turn * (body.at - from);
                self.world.place(k, at, turn * body.turn);
            }
        }
    }

    pub fn pose(&self, body: usize) -> (Vec3, Quat) {
        self.world.pose(body)
    }

    /// Where a body is between the last two steps, by the time that went by since.
    fn midway(&self, body: usize) -> (Vec3, Quat) {
        let (at, turn) = self.pose(body);
        let Some(&(from, turned)) = self.before.get(body).filter(|_| self.blend < 1.0) else {
            return (at, turn);
        };
        // What was put somewhere else did not travel there.
        let far = at.distance(from);
        if far > 0.25 && far > self.velocity(body).length() * 0.1 {
            return (at, turn);
        }
        (
            from.lerp(at, self.blend),
            turned.slerp(turn, self.blend).normalize(),
        )
    }

    /// Where a body is drawn, which a game may tilt for looks.
    pub fn shown(&self, body: usize) -> (Vec3, Quat) {
        let game = self.game.as_ref();
        let placed = game.and_then(|game| game.placed(body, self.blend));
        let (at, turn) = placed.unwrap_or_else(|| self.midway(body));
        (at, game.map_or(turn, |game| game.shown(body, turn)))
    }

    pub fn velocity(&self, body: usize) -> Vec3 {
        self.world.velocity(body)
    }

    pub fn asleep(&self, body: usize) -> bool {
        self.world.asleep(body)
    }

    pub fn counts(&self) -> Counts {
        self.world.counts()
    }

    pub fn moving(&self) -> usize {
        self.soft + self.bodies.iter().filter(|body| !body.fixed).count()
    }

    pub fn tape(&self) -> Tape {
        self.tape
    }

    /// Whether the engine can write down what happens and play it back.
    pub fn records(&self) -> bool {
        self.engine == Engine::Box3d
    }

    pub fn record(&mut self) {
        self.world.record();
        self.tape = Tape::Recording(0.0);
    }

    /// Ends the recording and plays it from the start. `dt` is what each step of it took.
    pub fn rewind(&mut self, dt: f32) {
        self.release();
        let recording = self.world.rewind();
        self.tape_jumped = recording.is_some();
        self.tape = match recording {
            Some(steps) => Tape::Playing {
                at: 0.0,
                steps,
                dt: dt / self.scene.pace(),
            },
            None => Tape::Off,
        };
    }

    /// Shows the recording at `share` of its length.
    pub fn scrub(&mut self, share: f32) {
        if let Tape::Playing { at, steps, .. } = &mut self.tape {
            self.tape_jumped = true;
            self.blend = 1.0;
            *at = (share.clamp(0.0, 1.0) * *steps as f32).round();
            self.world.seek(*at as u32);
        }
    }

    /// Leaves the recording and goes on from where the scene was when it ended.
    pub fn resume(&mut self) {
        self.world.resume();
        self.blend = 1.0;
        self.tape_jumped = true;
        self.tape = Tape::Off;
    }

    /// All dice, with half their size.
    pub fn dice(&self) -> impl Iterator<Item = (usize, f32)> {
        let all = self.bodies.iter().enumerate();
        all.filter_map(|(k, body)| match body.shape {
            crate::scene::Shape::Die(half) => Some((k, half)),
            _ => None,
        })
    }

    /// Includes the moving suspension during a replay.
    pub fn car(&self) -> Option<&scene::truck::Truck> {
        match &self.rig {
            Some(Rig::Car(truck)) => Some(truck),
            _ => None,
        }
    }

    /// The player's truck, and then its rivals.
    pub fn cars(&self) -> impl Iterator<Item = &scene::truck::Truck> {
        self.car().into_iter().chain(&self.rivals)
    }

    /// Whether the scene has something for the stick to drive.
    pub fn driven(&self) -> bool {
        self.game.as_ref().is_some_and(|game| game.stick())
            || matches!(self.rig, Some(Rig::Car(_) | Rig::Walker(_)))
                && !matches!(self.tape, Tape::Playing { .. })
    }

    /// Passes on a stick pushed by `lean`, right and down, before an eye turned by `yaw`. A
    /// walker goes that way on the screen. In a car, up is the throttle wherever it faces.
    pub fn lean(&mut self, lean: Vec2, yaw: f32) {
        if let Some(game) = self.game.as_mut().filter(|game| game.stick()) {
            game.drives(Vec3::new(-lean.x, 0.0, -lean.y));
            return;
        }
        self.steer(match self.rig {
            Some(Rig::Car(_)) => Vec3::new(-lean.x, 0.0, -lean.y),
            _ => Quat::from_rotation_y(yaw) * Vec3::new(lean.x, 0.0, lean.y),
        });
    }

    pub fn steer(&mut self, to: Vec3) {
        if self.driven() {
            let game = self.game.as_mut();
            self.world.steer(game.map_or(to, |game| game.drives(to)));
        }
    }

    /// Where the eye looks in a 3D scene, and how near it stands as a share of the usual.
    pub fn view(&self, zoom: f32) -> (Vec3, f32) {
        // Above the middle, so that scenes sit in the lower half of the screen, clear of the
        // stats.
        if let Some(game) = &self.game {
            let (at, near) = game.view();
            return match self.gazed.filter(|_| self.blend < 1.0) {
                Some((from, _)) if from.distance(at) < 1.5 => (from.lerp(at, self.blend), near),
                _ => (at, near),
            };
        }
        let still = (Vec3::Y * 5.0, 1.0);
        if self.scene == Scene::Contraption {
            return (Vec3::Y * 7.6, 0.75);
        }
        let Some(rig) = &self.rig else { return still };
        let at = |lead: usize| self.midway(lead).0;
        match rig {
            // As the eye comes in, look at the truck itself. Keeping the two meters of
            // headroom would take it below the bottom of a short screen.
            Rig::Car(truck) => (
                at(truck.chassis) + Vec3::Y * (2.0 / zoom.max(1.0).powi(2)),
                0.6,
            ),
            Rig::Walker(body) => (at(*body) + Vec3::Y * 1.8, 0.55),
            Rig::Arm { .. } => (Vec3::Y * 2.8, 0.6),
            Rig::Water(_) => (Vec3::Y * 2.5, 0.9),
            Rig::Pulleys(_) | Rig::Wind => still,
        }
    }

    /// How far an eye behind the car is turned, and how fast the car goes. `None` without a
    /// car, and while it stands on its nose or tail.
    pub fn behind(&self) -> Option<(f32, f32)> {
        if let Some(behind) = self.game.as_ref().and_then(|game| game.behind()) {
            return Some(behind);
        }
        let Some(Rig::Car(truck)) = &self.rig else {
            return None;
        };
        let back = self.midway(truck.chassis).1 * Vec3::NEG_Z;
        let speed = self.world.velocity(truck.chassis).length();
        (back.y.abs() < 0.9).then(|| (back.x.atan2(back.z), speed))
    }

    /// From where the eye looks at the scene at first.
    pub fn orbit(&self) -> Orbit {
        let game = self.game.as_ref();
        let mut orbit = game.map_or(Orbit::default(), |game| game.orbit());
        if let Some((yaw, _)) = self.behind() {
            orbit.yaw = yaw;
        }
        if self.scene == Scene::Fold && self.feel.across {
            // Its leaves lie the way the phone's halves do.
            orbit.yaw += std::f32::consts::FRAC_PI_2;
        }
        orbit
    }

    /// The finger that plays the game lifted.
    pub fn play(&mut self) {
        self.game(|game, field| game.release(field));
    }

    pub fn water(&self) -> Option<Water> {
        match self.rig {
            Some(Rig::Water(water)) => Some(water),
            _ => None,
        }
    }

    /// The straight parts of every rope over a beam, or what a game hangs things from.
    pub fn ropes(&self) -> Vec<[Vec3; 2]> {
        if let Some(game) = &self.game {
            return game.ropes();
        }
        let Some(Rig::Pulleys(pulleys)) = &self.rig else {
            return Vec::new();
        };
        pulleys
            .iter()
            .flat_map(|pulley| {
                let end = |side: usize| {
                    let (at, turn) = self.midway(pulley.weights[side]);
                    at + turn * pulley.knots[side]
                };
                let [left, right] = pulley.over;
                [[end(0), left], [left, right], [right, end(1)]]
            })
            .collect()
    }

    pub fn contacts(&self) -> Vec<Vec3> {
        let mut out = Vec::new();
        self.world.contacts(&mut out);
        out
    }

    pub fn outlines(&self) -> Vec<Outline> {
        self.world.outlines()
    }

    pub fn cloths(&self) -> Vec<Cloth> {
        self.world.cloths()
    }

    pub fn retune(&mut self, tweaks: &Tweaks) {
        self.world.retune(tweaks);
    }

    /// Whether the simulation has come completely to rest and needs no further physics steps until
    /// user input arrives.
    pub fn settled(&self, awake: usize) -> bool {
        if self.tape != Tape::Off || self.works.is_some() || self.scene.toy() || self.soft > 0 {
            return false;
        }
        if let Some(game) = &self.game {
            if let Some(crash) = game.crash() {
                return awake == 0 && crash.is_idle();
            }
            return false;
        }
        self.rig.is_none() && awake == 0
    }

    /// The nearest moving body `ray` meets, and how far away. `slack` fattens each one,
    /// for fingers.
    fn hit(&self, ray: Ray, slack: f32) -> Option<(usize, f32)> {
        self.bodies
            .iter()
            .enumerate()
            .filter(|(k, body)| {
                // Nothing holds a walker but the ground.
                !body.fixed
                    && body.layer != Layer::Ghost
                    && !matches!(self.rig, Some(Rig::Walker(walker)) if walker == *k)
            })
            .filter_map(|(k, body)| {
                let (at, turn) = self.world.pose(k);
                let back = turn.inverse();
                let half = body.shape.half_extents() + Vec3::splat(slack);
                let distance = through(back * (ray.from - at), back * ray.along, half)?;
                Some((k, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Picks up what is under `ray`. False when nothing is.
    pub fn grab(&mut self, ray: Ray) -> bool {
        let slack = match self.engine.space() {
            Space::Flat => 0.15,
            Space::Solid => 0.1,
        };
        let body = self.hit(ray, slack);
        let soft = self
            .world
            .clutch(ray, slack)
            .filter(|(_, distance)| body.is_none_or(|(_, body)| *distance < body));
        self.grab = match (body, soft) {
            (_, Some((clutch, _))) => self.world.held(&clutch).map(|at| (Held::Soft(clutch), at)),
            (Some((k, _)), None) => {
                // Any part of a machine moves the whole.
                let lead = self.rig.as_ref().filter(|rig| rig.owns(k));
                let k = lead.and_then(Rig::lead).unwrap_or(k);
                let held = match self.rig {
                    Some(Rig::Arm { .. }) if lead.is_some() => Held::Hand(k),
                    _ => Held::Body(k),
                };
                Some((held, self.world.pose(k).0))
            }
            (None, None) => None,
        }
        .map(|(held, at)| {
            let distance = (at - ray.from).dot(ray.along);
            Grab {
                held,
                at,
                distance,
                target: ray.from + ray.along * distance,
            }
        });
        self.grab.is_some()
    }

    pub fn drag(&mut self, ray: Ray) {
        if let Some(grab) = &mut self.grab {
            grab.target = ray.from + ray.along * grab.distance;
            if self.engine.space() == Space::Solid {
                let floor = match self.rig {
                    Some(Rig::Water(water)) => water.low.y,
                    _ => 0.0,
                };
                grab.target.y = grab.target.y.max(floor + 0.3);
            }
        }
    }

    pub fn release(&mut self) {
        self.grab = None;
    }

    /// The held spot and where the finger pulls it.
    pub fn grabbed(&self) -> Option<[Vec3; 2]> {
        let grab = self.grab.as_ref()?;
        let at = match &grab.held {
            Held::Body(k) | Held::Hand(k) => self.midway(*k).0,
            Held::Soft(clutch) => self.world.held(clutch).unwrap_or(grab.at),
        };
        Some([at, grab.target])
    }

    /// Where `ray` lands: on a body, a cloth or the floor, or in the plane of a flat scene.
    pub fn landing(&self, ray: Ray) -> Option<Vec3> {
        if self.engine.space() == Space::Flat {
            return Some(ray.from.with_z(0.0));
        }
        let floor = (-ray.from.y / ray.along.y).max(0.0);
        let floor = (ray.along.y < 0.0).then_some(floor);
        let body = self.hit(ray, 0.0).map(|(_, distance)| distance);
        let soft = self.world.clutch(ray, 0.0).map(|(_, distance)| distance);
        let distance = [floor, body, soft]
            .into_iter()
            .flatten()
            .min_by(f32::total_cmp)?;
        Some(ray.from + ray.along * distance)
    }

    /// Drops a body at the finger in a flat scene, or throws one along the ray in 3D.
    pub fn spawn(&mut self, ray: Ray) {
        let k = self.bodies.len();
        let mut body = match self.engine.space() {
            Space::Flat => {
                let mut body = scene::flat_body(&mut self.dice, k);
                body.at = ray.from.with_z(0.0);
                body
            }
            Space::Solid => {
                let mut body = scene::solid_body(&mut self.dice, k);
                body.at = ray.from + ray.along * 3.0;
                body.velocity = ray.along * 24.0;
                body
            }
        };
        body.density = 2.0;
        self.world.add(&body);
        self.bodies.push(body);
    }

    /// How far a blast reaches, in meters. `charge` runs from 0, a tap, to 1.
    pub fn reach(&self, charge: f32) -> f32 {
        let tap = match self.engine.space() {
            Space::Flat => 2.6,
            Space::Solid => 4.5,
        };
        tap * (1.0 + 2.0 * charge)
    }

    /// Throws everything within reach of `center` outward.
    pub fn blast(&mut self, center: Vec3, charge: f32) {
        let reach = self.reach(charge);
        let tap = match self.engine.space() {
            Space::Flat => 13.0,
            Space::Solid => 16.0,
        };
        let strength = tap * (1.0 + 0.8 * charge);
        if self.world.blast(center, reach, strength) {
            return;
        }
        for k in 0..self.bodies.len() {
            let rig = self.rig.as_ref().filter(|rig| rig.owns(k));
            // The parts of a machine follow the one that leads it.
            let led = rig.is_some_and(|rig| {
                matches!(rig, Rig::Walker(_) | Rig::Arm { .. }) || rig.lead() != Some(k)
            });
            let ghost = self.bodies[k].layer == Layer::Ghost;
            if self.bodies[k].fixed || led || ghost {
                continue;
            }
            let away = self.world.pose(k).0 - center;
            let distance = away.length();
            if distance > reach {
                continue;
            }
            let out = (away / distance.max(0.05) + Vec3::Y * 0.4) * strength;
            // A car hardly minds.
            let weight = rig.map_or(1.0, |_| self.bodies[k].density);
            let velocity = self.world.velocity(k) + out * (1.0 - distance / reach) / weight;
            self.world.push(k, velocity);
        }
    }
}

/// How far along a ray it enters the box of half extents `half` around the origin.
fn through(from: Vec3, along: Vec3, half: Vec3) -> Option<f32> {
    let (mut near, mut far) = (0.0_f32, f32::INFINITY);
    for axis in 0..3 {
        if along[axis].abs() < 1e-6 {
            if from[axis].abs() > half[axis] {
                return None;
            }
            continue;
        }
        let a = (-half[axis] - from[axis]) / along[axis];
        let b = (half[axis] - from[axis]) / along[axis];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some(near)
}
