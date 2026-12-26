//! The app: what is running, what a finger does to it, and one frame of it.

use std::{
    f32::consts::{PI, TAU},
    sync::Arc,
    time::{Duration, Instant},
};

use bevy::math::{UVec2, Vec2, Vec3};
use gpui::{Bounds, Context, Pixels, Point, RenderImage, ScrollHandle, Window, point};
use gpui_wgpu::{Underlay, set_underlay};

use crate::{
    camera::{Camera, Orbit},
    feel,
    games::{self, Reach as Spot, Tip, Touch},
    gpu::{self, Gpu},
    painter::{Painter, Shock},
    records::Records,
    scene::Scene,
    settings::{Engine, Route, Space, Tweaks},
    sim::{Sim, Tape, Tick},
    stage::Stage,
    stats::{Costs, Stats},
    update::Updates,
    worlds::Counts,
};

/// Frames after Bevy starts that say nothing about its pace: it is compiling pipelines.
const WARM_UP: u32 = 20;
/// Seconds of holding until a blast stops growing.
const CHARGE: f32 = 1.5;
/// Seconds a blast stays visible.
const FLASH: f32 = 0.35;
/// How large the stick is as a share of the scene's shorter side, its smallest and largest
/// radius, and how far it stays from the edges, in points.
const STICK: f32 = 0.2;
const STICK_SIZES: (f32, f32) = (72.0, 96.0);
const STICK_EDGE: f32 = 12.0;
/// How much of its radius a finger pushes to lean it all the way.
const STICK_TRAVEL: f32 = 0.8;
/// How far up or down it leans for all of the throttle or the brakes, which leaves room to
/// steer without letting go of them.
const FULL: f32 = 0.7;
/// Bends the steering, so that a small push to a side turns a car a little.
const GENTLE: f32 = 1.4;
/// The radius of a pad that a game shows by itself.
const KNOB: f32 = 58.0;
/// How fast the 3D eye catches up with what it follows, a second.
const CHASE: f32 = 5.0;
/// What the eye follows cannot go farther than this between two frames, in meters.
const LEAP: f32 = 12.0;
/// How quickly it comes around behind a car that goes at least this many m/s, per second.
const TRAIL: f32 = 2.6;
/// The same in a race, where the next turn comes sooner.
const RACING: f32 = 4.0;
const BRISK: f32 = 3.0;

/// How near a finger must land to the ball it plays, in points.
const NEARBY: f32 = 90.0;

/// What the bar takes at the bottom that goes back in time, in points.
const REEL: f32 = 54.0;
/// How near and far one may zoom.
const ZOOMS: (f32, f32) = (0.4, 3.0);

/// How far a finger may stray and still tap the scene, in points.
const TAP: f32 = 9.0;

/// The kinds of scene to pick from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Flat,
    Solid,
    Games,
    Toys,
    Wreck,
}

impl Tab {
    pub fn of(scene: Scene) -> Self {
        match scene.space() {
            _ if scene.toy() => Self::Toys,
            _ if scene.wreck() => Self::Wreck,
            Space::Flat => Self::Flat,
            Space::Solid if scene.game() => Self::Games,
            Space::Solid => Self::Solid,
        }
    }
}

/// What a touch on the scene does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Grab,
    Spawn,
    Blast,
}

/// What the finger that is down is doing.
#[derive(Clone, Copy, Debug)]
enum Hold {
    Nothing,
    Body,
    Orbit(Vec2),
    /// Playing a game, from where it landed and where it is.
    Play(Vec2, Vec2),
    /// Something a game asked for, and where it is.
    Finger(Vec2),
    Pour(Vec2),
    /// A blast that grows until the finger lifts.
    Charge(Vec2, Instant),
    /// The stick, and how far it is pushed, up to 1 in screen directions.
    Stick(Vec2),
}

/// How a change to the tweaks reaches the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Read afresh each frame.
    Frame,
    /// Told to the engine.
    World,
    /// Needs the scene built again.
    Scene,
}

pub struct Lab {
    pub tweaks: Tweaks,
    pub sim: Sim,
    pub tool: Tool,
    pub paused: bool,
    pub show_stats: bool,
    /// Whether to bring the stats back on leaving a scene that needs the top of the screen.
    stowed: bool,
    pub show_tweaks: bool,
    pub stats: Stats,
    pub counts: Counts,
    /// The pixels 3D last rendered at.
    pub rendered: Option<UVec2>,
    /// Why 3D cannot be shown.
    pub trouble: Option<&'static str>,
    pub updates: Updates,
    /// How far the bar of scenes is scrolled.
    pub strip: ScrollHandle,
    /// The scene each tab last showed, to return to.
    last_seen: [(Engine, Scene); 5],
    /// The level each game is at.
    levels: Vec<(Scene, usize)>,
    pub records: Records,
    /// Whether the level that just ended set a record. `None` until one ends.
    pub broke: Option<bool>,
    stage: Option<Stage>,
    /// Frames since 3D was asked for without a stage to show it.
    waiting: u32,
    /// Frames left before the stats count again.
    warming: u32,
    orbit: Orbit,
    /// What the 3D eye looks at, and how near it stands.
    view: (Vec3, f32),
    /// Where it was asked to look in the last frame.
    wanted: Vec3,
    /// How much of the scene a game's panel covers, in points. Eases in and out.
    covered: Vec2,
    camera: Camera,
    hold: Hold,
    /// How far the finger that turns the eye went, in points.
    strayed: f32,
    /// How far two fingers that zoom are apart, in points.
    pinch: Option<f32>,
    /// Where blasts went off, how far they reached, and when.
    blasts: Vec<(Vec3, f32, Instant)>,
    single: bool,
    /// Whether the phone was told to feel for a toy.
    listening: bool,
    /// When the last frame was drawn, by the app's clock. Holds and blasts run on it, so a
    /// screenshot can put them at any moment.
    drawn: Instant,
    image: Option<Arc<RenderImage>>,
    readback: gpu::Readback,
    /// Consecutive frames where the unpaused simulation was completely at rest.
    still_frames: u8,
    /// Whether the previous frame stopped requesting vsync animation frames.
    idle: bool,
    /// Periodic 1 Hz wake timer while idle with nerd stats visible.
    idle_timer: Option<gpui::Task<()>>,
}

fn vec(at: Point<Pixels>) -> Vec2 {
    Vec2::new(at.x.into(), at.y.into())
}

impl Lab {
    /// `now` is the time on the app's clock.
    pub fn new(engine: Engine, scene: Scene, tweaks: Tweaks, now: Instant) -> Self {
        let height = scene.least_height().max(16.0);
        let sim = Sim::new(engine, scene, 0, height, &tweaks);
        let (view, orbit) = (sim.view(tweaks.zoom), sim.orbit());
        Self {
            sim,
            view,
            wanted: view.0,
            covered: Vec2::ZERO,
            tool: Tool::Grab,
            paused: false,
            show_stats: !scene.tall(),
            stowed: scene.tall(),
            show_tweaks: false,
            stats: Stats::new(now),
            counts: Counts::default(),
            rendered: None,
            trouble: None,
            updates: Updates::default(),
            strip: ScrollHandle::new(),
            last_seen: [
                (Engine::Rapier2d, Scene::Pile),
                (Engine::Rapier3d, Scene::Heap),
                (Engine::Rapier3d, Scene::Siege),
                (Engine::Rapier3d, Scene::Labyrinth),
                (Engine::Rapier3d, Scene::Punch),
            ],
            levels: Vec::new(),
            records: Records::default(),
            broke: None,
            stage: None,
            waiting: 0,
            warming: 0,
            camera: Camera::new(
                engine.space(),
                Vec2::ONE,
                height,
                orbit,
                view.0,
                tweaks.zoom,
            ),
            orbit,
            hold: Hold::Nothing,
            strayed: 0.0,
            pinch: None,
            blasts: Vec::new(),
            single: false,
            listening: false,
            drawn: now,
            image: None,
            readback: gpu::Readback::default(),
            still_frames: 0,
            idle: false,
            idle_timer: None,
            tweaks,
        }
    }

    pub fn space(&self) -> Space {
        self.sim.engine.space()
    }

    /// Which GPU renders 3D, once something has.
    pub fn gpu(&self) -> Option<&Gpu> {
        self.stage.as_ref().map(Stage::gpu)
    }

    /// Whether the last frame shows all of the scene, which the first ones in 3D may not.
    pub fn complete(&self) -> bool {
        self.space() == Space::Flat
            || self.rendered.is_some() && self.stage.as_ref().is_some_and(Stage::complete)
    }

    pub fn tab(&self) -> Tab {
        Tab::of(self.sim.scene)
    }

    /// Every scene of this kind, whether or not the current engine can run it.
    pub fn scenes(&self) -> impl Iterator<Item = Scene> {
        let tab = self.tab();
        Scene::ALL
            .into_iter()
            .filter(move |scene| Tab::of(*scene) == tab)
    }

    /// Shows a scene in the current engine, or in one that can run it.
    pub fn open(&mut self, scene: Scene) {
        let engine = self.sim.engine;
        if supports(engine, scene) {
            self.show(engine, scene);
        } else {
            self.show(scene.engines()[0], scene);
        }
    }

    pub fn show(&mut self, engine: Engine, scene: Scene) {
        let scene = if supports(engine, scene) {
            scene
        } else {
            match engine.space() {
                Space::Flat => Scene::Pile,
                Space::Solid => Scene::Heap,
            }
        };
        self.last_seen[self.tab() as usize] = (self.sim.engine, self.sim.scene);
        self.stow(scene);
        self.build(engine, scene, self.sim.height());
        self.unveil();
    }

    /// Put the stats away if they would cover the scene. The user can still turn them on.
    fn stow(&mut self, next: Scene) {
        if self.sim.scene.tall() == next.tall() {
            return;
        }
        if next.tall() {
            self.stowed = self.show_stats;
            self.show_stats = false;
        } else {
            self.show_stats |= self.stowed;
        }
    }

    /// Scrolls the bar of scenes to the one on screen, and far enough to show that there are
    /// more beside it.
    pub fn unveil(&self) {
        let Some(at) = self.scenes().position(|scene| scene == self.sim.scene) else {
            return;
        };
        let hidden = self
            .strip
            .bounds_for_item(at)
            .is_some_and(|item| item.left() + self.strip.offset().x < self.strip.bounds().left());
        let last = self.scenes().count() - 1;
        self.strip.scroll_to_item(if hidden {
            at.saturating_sub(1)
        } else {
            (at + 1).min(last)
        });
    }

    pub fn enter(&mut self, tab: Tab) {
        if tab != self.tab() {
            let (engine, scene) = self.last_seen[tab as usize];
            self.strip.set_offset(Point::default());
            self.show(engine, scene);
        }
    }

    pub fn reset(&mut self) {
        self.build(self.sim.engine, self.sim.scene, self.sim.height());
    }

    /// The level of this game that is played next.
    fn level(&self, game: Scene) -> usize {
        let mut all = self.levels.iter();
        all.find(|(scene, _)| *scene == game)
            .map_or(0, |(_, level)| *level)
    }

    /// Goes `by` levels on, and around at either end.
    pub fn turn_to(&mut self, by: isize) {
        let game = self.sim.scene;
        let count = games::levels(game).len();
        if count > 0 {
            let level = self.level(game).checked_add_signed(by);
            let level = level.unwrap_or(count - 1) % count;
            self.levels.retain(|(scene, _)| *scene != game);
            self.levels.push((game, level));
            self.reset();
        }
    }

    fn build(&mut self, engine: Engine, scene: Scene, height: f32) {
        let height = height.max(scene.least_height());
        let same = (self.sim.scene, self.sim.level) == (scene, self.level(scene));
        let feel = std::mem::take(&mut self.sim.feel);
        // Games and the car choose where the eye stands, which suits no other scene.
        let placed = |sim: &Sim| sim.game.is_some() || sim.behind().is_some();
        let left = placed(&self.sim);
        let crash = |sim: &Sim| {
            sim.game
                .as_ref()
                .and_then(|game| Some(game.crash()?.choice()))
        };
        let choice = crash(&self.sim);
        self.sim = Sim::new(engine, scene, self.level(scene), height, &self.tweaks);
        self.sim.feel = feel;
        // The next scene wrecks the same vehicle.
        if let Some(choice) = choice.filter(|_| scene.wreck()) {
            for (dial, value) in choice {
                self.sim.turn(dial, value);
            }
        }
        self.view = self.sim.view(self.tweaks.zoom);
        self.wanted = self.view.0;
        // Another try is seen as the last one was, but a car faces the way it did at first.
        if !same && (left || placed(&self.sim)) || self.sim.behind().is_some() {
            self.orbit = self.sim.orbit();
        }
        self.broke = None;
        self.hold = Hold::Nothing;
        self.blasts.clear();
        self.stats.restart();
        self.still_frames = 0;
        self.idle = false;
        self.idle_timer = None;
        if let Some(stage) = &mut self.stage {
            stage.clear();
        }
        // Paused, the new scene still needs its first step to show contacts.
        self.single = self.paused;
    }

    pub fn single_step(&mut self) {
        self.paused = true;
        self.single = true;
    }

    pub fn tweak(&mut self, reach: Reach, change: impl FnOnce(&mut Tweaks)) {
        let before = self.tweaks.clone();
        change(&mut self.tweaks);
        if before == self.tweaks {
            return;
        }
        match reach {
            Reach::Frame => {}
            Reach::World => self.sim.retune(&self.tweaks),
            Reach::Scene => self.reset(),
        }
    }

    fn tip(&self, at: Vec2) -> Tip {
        Tip {
            ray: self.camera.ray(at),
            at,
            area: self.camera.size,
            camera: self.camera,
        }
    }

    /// Where on the screen a finger plays the game, if that is one place.
    pub fn handle(&self) -> Option<Vec2> {
        match self.sim.game.as_ref()?.reach() {
            Spot::Near(ball) => self.shown(ball),
            _ => None,
        }
    }

    /// Where a place in the scene is on the screen, in points from the scene's top left.
    pub fn shown(&self, at: Vec3) -> Option<Vec2> {
        self.camera.project(at)
    }

    pub fn press(&mut self, at: Vec2) {
        self.strayed = 0.0;
        let ray = self.camera.ray(at);
        if self.sim.driven() && self.on_stick(at) {
            self.hold = Hold::Stick(Vec2::ZERO);
            return self.drag(at);
        }
        if let Tape::Playing { .. } = self.sim.tape() {
            // What happened cannot be changed.
            self.hold = Hold::Orbit(at);
            return;
        }
        if self.sim.finger(self.tip(at), Touch::Press) {
            self.hold = Hold::Finger(at);
            return;
        }
        let near = self.handle();
        if let Some(game) = &mut self.sim.game {
            let ours = match game.reach() {
                Spot::Nowhere => false,
                Spot::Anywhere => true,
                Spot::Near(_) => near.is_some_and(|ball| ball.distance(at) < NEARBY),
            };
            let steers = game.steers();
            if ours {
                game.press();
            }
            self.hold = match ours {
                // The finger pushes the stick where it rests, and anywhere else brings it along.
                true if steers && self.on_stick(at) => Hold::Play(self.stick().0, at),
                true => Hold::Play(at, at),
                false => Hold::Orbit(at),
            };
            if ours && steers {
                self.drag(at);
            }
            return;
        }
        self.hold = match self.tool {
            Tool::Grab if self.sim.grab(ray) => Hold::Body,
            Tool::Grab if self.space() == Space::Solid => Hold::Orbit(at),
            Tool::Grab => Hold::Nothing,
            Tool::Spawn => {
                self.sim.spawn(ray);
                Hold::Pour(at)
            }
            Tool::Blast => Hold::Charge(at, self.drawn),
        };
    }

    pub fn drag(&mut self, at: Vec2) {
        match self.hold {
            Hold::Nothing => {}
            Hold::Body => self.sim.drag(self.camera.ray(at)),
            Hold::Orbit(from) => {
                self.strayed += at.distance(from);
                if self.pinch.is_none() {
                    self.orbit.turn(at - from);
                }
                self.hold = Hold::Orbit(at);
            }
            Hold::Play(from, _) => {
                self.hold = Hold::Play(from, at);
                let lean = self.lean(from, at);
                if let Some(game) = &mut self.sim.game {
                    let by = if game.steers() { lean } else { at - from };
                    game.aim(by, self.orbit.yaw);
                }
            }
            Hold::Finger(_) => {
                self.hold = Hold::Finger(at);
                self.sim.finger(self.tip(at), Touch::Move);
            }
            Hold::Pour(from) => {
                if at.distance(from) > 26.0 {
                    self.sim.spawn(self.camera.ray(at));
                    self.hold = Hold::Pour(at);
                }
            }
            Hold::Charge(_, since) => self.hold = Hold::Charge(at, since),
            Hold::Stick(_) => {
                self.hold = Hold::Stick(self.lean(self.stick().0, at));
            }
        }
    }

    /// How large the scene is, in points.
    pub fn area(&self) -> Vec2 {
        self.camera.size
    }

    /// Whether the scene shows a stick to drive or to fly with.
    pub fn sticks(&self) -> bool {
        let flies =
            |game: &dyn games::Game| game.steers() && matches!(game.reach(), Spot::Anywhere);
        self.sim.driven() || self.sim.game.as_deref().is_some_and(flies)
    }

    /// The middle of the stick, in the bottom left corner, and its radius.
    pub fn stick(&self) -> (Vec2, f32) {
        let area = self.camera.size;
        let radius = (area.min_element() * STICK).clamp(STICK_SIZES.0, STICK_SIZES.1);
        let off = radius + STICK_EDGE;
        (Vec2::new(off, area.y - off - self.reel()), radius)
    }

    /// What the bar that goes back in time takes at the bottom, if the scene has it.
    pub fn reel(&self) -> f32 {
        match self.sim.reel() {
            Some(_) => REEL,
            None => 0.0,
        }
    }

    fn on_stick(&self, at: Vec2) -> bool {
        let (middle, radius) = self.stick();
        at.distance(middle) < radius * 1.3
    }

    /// How far a finger at `at` pushes a stick around `from`, up to 1.
    fn lean(&self, from: Vec2, at: Vec2) -> Vec2 {
        ((at - from) / (self.stick().1 * STICK_TRAVEL)).clamp_length_max(1.0)
    }

    /// Where a finger pushes the stick to lean it by `lean`.
    pub fn push(&self, lean: Vec2) -> Vec2 {
        let (middle, radius) = self.stick();
        middle + lean * radius * STICK_TRAVEL
    }

    /// Passes the stick on.
    fn steer(&mut self) {
        let lean = match self.hold {
            Hold::Stick(lean) if self.sim.scene == Scene::Walker => lean,
            Hold::Stick(lean) => Vec2::new(
                lean.x.abs().powf(GENTLE).copysign(lean.x),
                (lean.y / FULL).clamp(-1.0, 1.0),
            ),
            _ => Vec2::ZERO,
        };
        self.sim.lean(lean, self.orbit.yaw);
    }

    /// Moves the eye toward what it follows.
    fn chase(&mut self, dt: f32) {
        let (to, near) = self.sim.view(self.tweaks.zoom);
        let from = std::mem::replace(&mut self.wanted, to);
        if from.distance(to) > LEAP {
            // It did not travel there: it started over.
            self.view.0 = to;
            if self.sim.reel().is_none() {
                self.orbit = self.sim.orbit();
            }
        } else if dt > 0.0 {
            // As if what it follows went there evenly. However long each frame takes, the eye
            // then stays as far behind.
            let behind = (to - from) / (dt * CHASE);
            let at = to - behind + (self.view.0 - from + behind) * (-dt * CHASE).exp();
            self.view.0 = at;
        }
        // It goes closer to a spot in a moment, and not at once.
        self.view.1 = if self.sim.reel().is_some() {
            near + (self.view.1 - near) * (-dt * CHASE).exp()
        } else {
            near
        };
    }

    /// Swings the eye around behind a car that drives. Around one that stands still, it stays
    /// where a finger turned it.
    fn trail(&mut self, dt: f32) {
        let held = self.paused || matches!(self.hold, Hold::Orbit(_) | Hold::Body);
        let Some((yaw, speed)) = self.sim.behind().filter(|_| !held) else {
            return;
        };
        // Slowly at first, so that setting off does not jerk it around.
        let trail = match self.sim.scene {
            Scene::Race => RACING,
            _ => TRAIL,
        };
        let share = 1.0 - (-dt * trail * ((speed - 0.5) / BRISK).clamp(0.0, 1.0)).exp();
        let off = (yaw - self.orbit.yaw + PI).rem_euclid(TAU) - PI;
        self.orbit.yaw += off * share;
    }

    /// Whether a finger is on the scene.
    pub fn holding(&self) -> bool {
        !matches!(self.hold, Hold::Nothing)
    }

    /// The finger lifted.
    pub fn release(&mut self) {
        if let Hold::Play(..) = self.hold {
            self.sim.play();
            self.hold = Hold::Nothing;
        }
        if let Hold::Finger(at) = self.hold {
            self.sim.finger(self.tip(at), Touch::Lift);
            self.hold = Hold::Nothing;
        }
        if let Hold::Orbit(at) = self.hold
            && self.strayed < TAP
        {
            self.sim.tap(self.tip(at));
        }
        if let Some((center, charge)) = self.charge() {
            self.sim.blast(center, charge);
            self.blasts
                .push((center, self.sim.reach(charge), self.drawn));
        }
        self.cancel();
    }

    /// The system took the finger away, which sets nothing off.
    pub fn cancel(&mut self) {
        if let (Hold::Play(..), Some(game)) = (self.hold, &mut self.sim.game) {
            game.cancel();
        }
        if let Hold::Finger(at) = self.hold {
            self.sim.finger(self.tip(at), Touch::Cancel);
        }
        self.sim.release();
        self.hold = Hold::Nothing;
    }

    /// The blast being held: where it is, and how far it has grown, from 0 to 1.
    fn charge(&self) -> Option<(Vec3, f32)> {
        let Hold::Charge(at, since) = self.hold else {
            return None;
        };
        let center = self.sim.landing(self.camera.ray(at))?;
        let held = self.drawn.duration_since(since);
        Some((center, (held.as_secs_f32() / CHARGE).min(1.0)))
    }

    /// Marks the lab active again after user input so animation resumes on the next frame.
    pub fn wake(&mut self) {
        self.still_frames = 0;
        self.idle_timer = None;
    }

    /// Whether the app needs continuous animation frames right now.
    pub fn animates(&self) -> bool {
        if self.space() == Space::Solid && !self.complete() {
            return true;
        }
        if self.warming > 0 || self.single || self.holding() || !self.blasts.is_empty() {
            return true;
        }
        let (target_view, target_near) = self.sim.view(self.tweaks.zoom);
        if self.view.0.distance_squared(target_view) > 1e-6
            || (self.view.1 - target_near).abs() > 1e-4
        {
            return true;
        }
        let game = self.sim.game.as_ref();
        let covers = game.is_some_and(|game| game.sight().is_none() && game.panel().is_some());
        let target_covered = if covers {
            crate::panel::cover(self.camera.size)
        } else {
            Vec2::ZERO
        };
        if self.covered.distance_squared(target_covered) > 0.25 {
            return true;
        }
        if self.paused {
            return false;
        }
        self.still_frames < 4
    }

    /// Schedules a low-frequency 1 Hz stats refresh while idle, or clears it when active.
    pub fn schedule_idle_refresh(&mut self, cx: &mut Context<Self>) {
        if self.animates() || !self.show_stats {
            self.idle_timer = None;
            return;
        }
        if self.idle_timer.is_some() {
            return;
        }
        self.idle_timer = Some(cx.spawn(async move |lab, cx| {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let _ = lab.update(cx, |lab, cx| {
                lab.idle_timer = None;
                cx.notify();
            });
        }));
    }

    /// Advances the scene and draws it into `bounds`.
    pub fn frame(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let raw_interval = now.duration_since(self.drawn);
        self.drawn = now;
        let interval = if self.idle {
            raw_interval.min(Duration::from_nanos(16_666_667))
        } else {
            raw_interval
        };
        let area = vec(point(bounds.size.width, bounds.size.height)).max(Vec2::ONE);
        self.fit(area);
        if self.sim.remake(&self.tweaks) {
            self.still_frames = 0;
            self.idle = false;
            if let Some(stage) = &mut self.stage {
                stage.clear();
            }
            if self.sim.reel().is_some() && self.sim.driven() {
                self.orbit = self.sim.orbit();
            }
            // Paused, what is new still needs its first step to show.
            self.single = self.paused;
        }
        self.steer();
        self.touch(vec(bounds.origin), area, window);

        let tick = if self.paused {
            if std::mem::take(&mut self.single) {
                self.sim.step(1.0 / self.tweaks.hertz as f32, &self.tweaks);
                self.still_frames = 0;
            }
            Tick::default()
        } else {
            // A long pause, such as a visit to another app, is not simulated.
            let elapsed = interval.min(Duration::from_millis(250));
            self.sim.advance(elapsed.as_secs_f32(), &self.tweaks)
        };
        // Where everything is now decides where the eye goes, or one of them would jerk.
        self.chase(interval.as_secs_f32());
        self.trail(interval.as_secs_f32());
        // A seek or loop can move the truck the whole length of the course.
        if std::mem::take(&mut self.sim.tape_jumped) && self.sim.car().is_some() {
            self.view = self.sim.view(self.tweaks.zoom);
            self.wanted = self.view.0;
        }
        let game = self.sim.game.as_ref();
        // An eye that a game moves itself knows about its panel.
        let covers = game.is_some_and(|game| game.sight().is_none() && game.panel().is_some());
        let covers = if covers {
            crate::panel::cover(area)
        } else {
            Vec2::ZERO
        };
        self.covered += (covers - self.covered) * (1.0 - (-interval.as_secs_f32() * 7.0).exp());
        if (covers - self.covered).length_squared() < 0.01 {
            self.covered = covers;
        }
        let front = game.and_then(|game| game.frame());
        let sight = game.and_then(|game| game.sight());
        self.camera = match (front, sight) {
            (Some(half), _) => Camera::front(area, half, self.tweaks.zoom),
            (None, Some(sight)) => Camera::free(area, sight, self.tweaks.zoom),
            (None, None) => Camera::new(
                self.space(),
                area,
                self.sim.height(),
                self.orbit,
                self.view.0,
                // From a little further back, as there is less room.
                self.tweaks.zoom
                    / self.view.1
                    / (1.0 + (self.covered / area.max(Vec2::ONE)).dot(Vec2::new(0.9, 0.3))),
            )
            .beside(self.covered),
        };
        let mut costs = Costs {
            physics: tick.cost,
            steps: tick.steps as f32,
            ..Costs::default()
        };

        for (center, reach) in std::mem::take(&mut self.sim.bangs) {
            self.blasts.push((center, reach, now));
        }
        let knock = std::mem::take(&mut self.sim.knock);
        if knock > 0.0 {
            feel::buzz(knock);
        }
        self.judge();
        let age = |since: &Instant| now.duration_since(*since).as_secs_f32() / FLASH;
        self.blasts.retain(|(.., since)| age(since) < 1.0);
        let flashes = self.blasts.iter().map(|(center, reach, since)| Shock {
            center: *center,
            radius: reach * (0.3 + 0.7 * age(since).min(1.0)),
            light: 1.0 - age(since).min(1.0),
        });
        let growing = self.charge().map(|(center, charge)| Shock {
            center,
            radius: self.sim.reach(charge),
            light: 0.8,
        });
        let shocks: Vec<Shock> = flashes.chain(growing).collect();
        match self.space() {
            Space::Flat => {
                set_underlay(None);
                self.drop_image(window);
                if let Some(stage) = &mut self.stage {
                    stage.release_scene();
                }
                self.readback = gpu::Readback::default();
                self.rendered = None;
                self.waiting = 0;
            }
            Space::Solid => self.draw_stage(bounds, area, &mut costs, window),
        }
        let start = Instant::now();
        let painter = Painter {
            sim: &self.sim,
            tweaks: &self.tweaks,
            camera: &self.camera,
            bounds,
        };
        if self.space() == Space::Flat {
            painter.scene(window);
        }
        if self.space() == Space::Flat || self.rendered.is_some() {
            painter.marks(&shocks, window);
            let (rest, radius) = self.stick();
            if self.sticks() {
                let (at, lean) = match self.hold {
                    Hold::Stick(lean) => (rest, lean),
                    Hold::Play(from, at) => (from, self.lean(from, at)),
                    _ => (rest, Vec2::ZERO),
                };
                painter.stick(at, radius, lean, window);
            }
            if let Some((at, lean)) = self.sim.game.as_ref().and_then(|game| game.knob()) {
                painter.stick(at, KNOB, lean, window);
            }
            painter.signs(window);
            if let Some(cab) = self.sim.game.as_ref().and_then(|game| game.cab()) {
                painter.cab(&cab, window, cx);
            }
        }
        costs.paint = milliseconds(start);
        let refreshed = self
            .stats
            .record(now, interval.as_secs_f32() * 1000.0, tick, costs);
        if refreshed {
            self.counts = self.sim.counts();
        }
        if self.paused {
            self.still_frames = 4;
        } else if self.sim.settled(self.counts.awake) {
            // Confirm directly against the physics world before going idle so we never sleep on
            // stale `self.counts` from up to a second ago.
            let awake = if refreshed {
                self.counts.awake
            } else {
                self.counts = self.sim.counts();
                self.counts.awake
            };
            if self.sim.settled(awake) {
                self.still_frames = self.still_frames.saturating_add(1).min(4);
            } else {
                self.still_frames = 0;
            }
        } else {
            self.still_frames = 0;
        }
        if raw_interval > Duration::from_secs(1) && !self.idle {
            // The app was away, which is no frame.
            self.warming = self.warming.max(1);
        }
        if self.warming > 0 {
            self.warming -= 1;
            self.stats.restart();
        }
        let animates = self.animates();
        self.idle = !animates;
        if animates {
            self.idle_timer = None;
            cx.notify();
        } else {
            self.schedule_idle_refresh(cx);
        }
    }

    /// Passes on what the phone feels, while a toy plays with it.
    fn touch(&mut self, origin: Vec2, area: Vec2, window: &Window) {
        let away = cfg!(target_os = "android") && !window.is_window_active();
        let listen = self.sim.scene.toy() && !self.paused && !away;
        if listen != self.listening {
            self.listening = listen;
            feel::listen(listen);
        }
        let Some(game) = &mut self.sim.game else {
            return;
        };
        if let Some(feel) = feel::read() {
            self.sim.feel = feel;
        }
        let on = |at: &Vec2| at.cmpge(Vec2::ZERO).all() && at.cmplt(area).all();
        let fingers: Vec<Vec2> = match (&self.sim.feel.fingers, self.hold) {
            (Some(all), _) => all.iter().map(|at| *at - origin).filter(on).collect(),
            (None, Hold::Play(_, at) | Hold::Finger(at)) => vec![at],
            _ => Vec::new(),
        };
        let zooms = matches!(self.hold, Hold::Orbit(_) | Hold::Nothing) && game.reel().is_some();
        let apart = match fingers[..] {
            [a, b] if zooms => Some(a.distance(b).max(1.0)),
            _ => None,
        };
        if let Some(now) = apart {
            // This is no tap.
            self.strayed = TAP * 2.0;
            let by = self.pinch.map_or(1.0, |was| now / was);
            self.tweaks.zoom = (self.tweaks.zoom * by).clamp(ZOOMS.0, ZOOMS.1);
        }
        self.pinch = apart;
        let mut down = [false; 2];
        for at in &fingers {
            down[usize::from(at.x > area.x / 2.0)] = true;
        }
        game.thumbs(down);
        game.fingers(&fingers, area);
    }

    /// Enters a level that just ended into the records.
    fn judge(&mut self) {
        let verdict = self.sim.game.as_ref().and_then(|game| game.verdict());
        if verdict.is_none() {
            // The player may try again without starting over.
            self.broke = None;
        }
        if let Some(verdict) = verdict
            && self.broke.is_none()
        {
            let score = verdict.score.filter(|_| games::fair(&self.tweaks));
            self.broke =
                Some(score.is_some_and(|score| {
                    self.records.enter(self.sim.scene, self.sim.level, score)
                }));
        }
    }

    /// Keeps a flat arena, or a game that fills the screen, the shape of the screen. The tweak panel shrinks the view, not
    /// the arena, so opening it disturbs nothing.
    fn fit(&mut self, area: Vec2) {
        let height = (area.y / area.x * 10.0)
            .clamp(5.0, 26.0)
            .max(self.sim.scene.least_height());
        let off = (height - self.sim.height()).abs() > 0.01;
        if off && !self.show_tweaks {
            if self.sim.scene.fitted() {
                self.build(self.sim.engine, self.sim.scene, height);
            } else {
                self.sim.set_height(height);
            }
        }
    }

    fn draw_stage(
        &mut self,
        bounds: Bounds<Pixels>,
        area: Vec2,
        costs: &mut Costs,
        window: &mut Window,
    ) {
        let Some(gpu) = Gpu::open() else {
            self.trouble = Some("No GPU device to render 3D with");
            return;
        };
        // Android can lose the device while the app is away; the stage goes with it.
        if self
            .stage
            .as_ref()
            .is_some_and(|stage| stage.gpu().device != gpu.device)
        {
            set_underlay(None);
            self.stage = None;
            self.readback = gpu::Readback::default();
        }
        if self.stage.is_none() {
            // Starting Bevy blocks, so show the frame that says so first.
            self.rendered = None;
            self.waiting += 1;
            if self.waiting < 3 {
                return;
            }
            self.stage = Some(Stage::new(gpu.clone()));
            self.warming = WARM_UP;
        }
        let Some(stage) = &mut self.stage else { return };
        let scale = window.scale_factor();
        let most = gpu.device.limits().max_texture_dimension_2d as f32;
        let pixels = (area * scale * self.tweaks.resolution)
            .round()
            .clamp(Vec2::splat(16.0), Vec2::splat(most))
            .as_uvec2();
        let start = Instant::now();
        let (texture, view, redrawn) = stage.draw(&self.sim, &self.tweaks, &self.camera, pixels);
        costs.stage = milliseconds(start);
        self.rendered = Some(pixels);
        if self.tweaks.route == Route::Shared && cfg!(target_os = "android") {
            let at = vec(bounds.origin) * scale;
            set_underlay(Some(Underlay {
                view: view.clone(),
                bounds: [at.x, at.y, area.x * scale, area.y * scale],
            }));
            self.drop_image(window);
            return;
        }
        set_underlay(None);
        if !redrawn && let Some(image) = &self.image {
            if let Err(error) =
                window.paint_image(bounds, bounds, Default::default(), image.clone(), 0, false)
            {
                log::error!("the 3D frame was not painted: {error}");
            }
            return;
        }
        let start = Instant::now();
        let image = self.readback.copy(&gpu, texture);
        costs.copy = milliseconds(start);
        match image {
            Ok(image) => {
                self.drop_image(window);
                if let Err(error) =
                    window.paint_image(bounds, bounds, Default::default(), image.clone(), 0, false)
                {
                    log::error!("the 3D frame was not painted: {error}");
                }
                self.image = Some(image);
            }
            Err(error) => log::error!("the 3D frame did not come back: {error}"),
        }
    }

    /// Frees the last copied frame, which GPUI would otherwise keep for good.
    fn drop_image(&mut self, window: &mut Window) {
        if let Some(image) = self.image.take()
            && let Err(error) = window.drop_image(image)
        {
            log::warn!("a 3D frame was not freed: {error}");
        }
    }
}

pub fn supports(engine: Engine, scene: Scene) -> bool {
    scene.engines().contains(&engine)
}

fn milliseconds(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1000.0
}
