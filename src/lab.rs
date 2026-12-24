//! The app: what is running, what a finger does to it, and one frame of it.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use bevy::math::{Quat, UVec2, Vec2, Vec3};
use gpui::{Bounds, Context, Pixels, Point, RenderImage, ScrollHandle, Window, point};
use gpui_wgpu::{Underlay, set_underlay};

use crate::{
    camera::{Camera, Orbit},
    gpu::{self, Gpu},
    painter::{Painter, Shock},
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
/// How far the stick reaches, and how far its middle is from the corner of the scene, in
/// points.
const STICK: f32 = 58.0;
const STICK_INSET: Vec2 = Vec2::new(82.0, 82.0);
/// How fast the 3D eye catches up with what it follows, a second.
const CHASE: f32 = 5.0;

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
    /// The stats were put away to make room for the machine, and come back after it.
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
    /// The scene each space last showed, to return to: flat, then solid.
    last_seen: [(Engine, Scene); 2],
    stage: Option<Stage>,
    /// Frames since 3D was asked for without a stage to show it.
    waiting: u32,
    /// Frames left before the stats count again.
    warming: u32,
    orbit: Orbit,
    /// What the 3D eye looks at, and how near it stands.
    view: (Vec3, f32),
    camera: Camera,
    hold: Hold,
    /// Where blasts went off, how far they reached, and when.
    blasts: Vec<(Vec3, f32, Instant)>,
    single: bool,
    /// When the last frame was drawn, by the app's clock. Holds and blasts run on it, so a
    /// screenshot can put them at any moment.
    drawn: Instant,
    image: Option<Arc<RenderImage>>,
}

fn vec(at: Point<Pixels>) -> Vec2 {
    Vec2::new(at.x.into(), at.y.into())
}

impl Lab {
    /// `now` is the time on the app's clock.
    pub fn new(engine: Engine, scene: Scene, tweaks: Tweaks, now: Instant) -> Self {
        let orbit = Orbit::default();
        let height = scene.least_height().max(16.0);
        let sim = Sim::new(engine, scene, height, &tweaks);
        let view = sim.view();
        Self {
            sim,
            view,
            tool: Tool::Grab,
            paused: false,
            show_stats: scene != Scene::Machine,
            stowed: scene == Scene::Machine,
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
            ],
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
            blasts: Vec::new(),
            single: false,
            drawn: now,
            image: None,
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

    /// Every scene of this kind, whether or not the current engine can run it.
    pub fn scenes(&self) -> impl Iterator<Item = Scene> {
        let space = self.space();
        Scene::ALL
            .into_iter()
            .filter(move |scene| scene.space() == space)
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
        let slot = |space| usize::from(space == Space::Solid);
        self.last_seen[slot(self.space())] = (self.sim.engine, self.sim.scene);
        self.stow(scene);
        self.build(engine, scene, self.sim.height());
        self.unveil();
    }

    /// Hides the stats while the machine is on screen, because they cover its first parts.
    fn stow(&mut self, next: Scene) {
        if (self.sim.scene == Scene::Machine) == (next == Scene::Machine) {
            return;
        }
        if next == Scene::Machine {
            self.stowed = self.show_stats;
            self.show_stats = false;
        } else {
            self.show_stats |= self.stowed;
        }
    }

    /// Scrolls the bar of scenes to the one on screen.
    pub fn unveil(&self) {
        if let Some(at) = self.scenes().position(|scene| scene == self.sim.scene) {
            self.strip.scroll_to_item(at);
        }
    }

    pub fn enter(&mut self, space: Space) {
        if space != self.space() {
            let (engine, scene) = self.last_seen[usize::from(space == Space::Solid)];
            self.strip.set_offset(Point::default());
            self.show(engine, scene);
        }
    }

    pub fn reset(&mut self) {
        self.build(self.sim.engine, self.sim.scene, self.sim.height());
    }

    fn build(&mut self, engine: Engine, scene: Scene, height: f32) {
        let height = height.max(scene.least_height());
        self.sim = Sim::new(engine, scene, height, &self.tweaks);
        self.view = self.sim.view();
        self.hold = Hold::Nothing;
        self.blasts.clear();
        self.stats.restart();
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

    pub fn press(&mut self, at: Vec2) {
        let ray = self.camera.ray(at);
        if self.sim.driven() && at.distance(self.stick()) < STICK * 1.25 {
            self.hold = Hold::Stick(Vec2::ZERO);
            return self.drag(at);
        }
        if let Tape::Playing { .. } = self.sim.tape() {
            // What happened cannot be changed.
            self.hold = Hold::Orbit(at);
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
                self.orbit.turn(at - from);
                self.hold = Hold::Orbit(at);
            }
            Hold::Pour(from) => {
                if at.distance(from) > 26.0 {
                    self.sim.spawn(self.camera.ray(at));
                    self.hold = Hold::Pour(at);
                }
            }
            Hold::Charge(_, since) => self.hold = Hold::Charge(at, since),
            Hold::Stick(_) => {
                let lean = ((at - self.stick()) / (STICK * 0.8)).clamp_length_max(1.0);
                self.hold = Hold::Stick(lean);
            }
        }
    }

    /// The middle of the stick, in the bottom right corner.
    fn stick(&self) -> Vec2 {
        self.camera.size - STICK_INSET
    }

    /// Passes the stick on. Up is away from the eye.
    fn steer(&mut self) {
        let lean = match self.hold {
            Hold::Stick(lean) => lean,
            _ => Vec2::ZERO,
        };
        let to = Quat::from_rotation_y(self.orbit.yaw) * Vec3::new(lean.x, 0.0, lean.y);
        self.sim.steer(to);
    }

    /// Whether a finger is on the scene.
    pub fn holding(&self) -> bool {
        !matches!(self.hold, Hold::Nothing)
    }

    /// The finger lifted.
    pub fn release(&mut self) {
        if let Some((center, charge)) = self.charge() {
            self.sim.blast(center, charge);
            self.blasts
                .push((center, self.sim.reach(charge), self.drawn));
        }
        self.cancel();
    }

    /// The system took the finger away, which sets nothing off.
    pub fn cancel(&mut self) {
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

    /// Advances the scene and draws it into `bounds`.
    pub fn frame(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let interval = now.duration_since(self.drawn);
        self.drawn = now;
        let area = vec(point(bounds.size.width, bounds.size.height)).max(Vec2::ONE);
        self.fit(area);
        let (focus, near) = self.sim.view();
        let share = 1.0 - (-interval.as_secs_f32() * CHASE).exp();
        self.view = (self.view.0.lerp(focus, share), near);
        self.camera = Camera::new(
            self.space(),
            area,
            self.sim.height(),
            self.orbit,
            self.view.0,
            self.tweaks.zoom / self.view.1,
        );
        self.steer();

        let tick = if self.paused {
            if std::mem::take(&mut self.single) {
                self.sim.step(1.0 / self.tweaks.hertz as f32, &self.tweaks);
            }
            Tick::default()
        } else {
            // A long pause, such as a visit to another app, is not simulated.
            let elapsed = interval.min(Duration::from_millis(250));
            self.sim.advance(elapsed.as_secs_f32(), &self.tweaks)
        };
        let mut costs = Costs {
            physics: tick.cost,
            steps: tick.steps as f32,
            ..Costs::default()
        };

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
            if self.sim.driven() {
                let lean = match self.hold {
                    Hold::Stick(lean) => lean,
                    _ => Vec2::ZERO,
                };
                painter.stick(self.stick(), STICK, lean, window);
            }
        }
        costs.paint = milliseconds(start);
        if self
            .stats
            .record(now, interval.as_secs_f32() * 1000.0, tick, costs)
        {
            self.counts = self.sim.counts();
        }
        if interval > Duration::from_secs(1) {
            // The app was away, which is no frame.
            self.warming = self.warming.max(1);
        }
        if self.warming > 0 {
            self.warming -= 1;
            self.stats.restart();
        }
        cx.notify();
    }

    /// Keeps a flat arena the shape of the screen. The tweak panel shrinks the view, not
    /// the arena, so opening it disturbs nothing.
    fn fit(&mut self, area: Vec2) {
        let height = (area.y / area.x * 10.0)
            .clamp(5.0, 26.0)
            .max(self.sim.scene.least_height());
        let off = (height - self.sim.height()).abs() > 0.01;
        if off && !self.show_tweaks {
            if self.space() == Space::Flat {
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
        let (texture, view) = stage.draw(&self.sim, &self.tweaks, &self.camera, pixels);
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
        let start = Instant::now();
        let image = gpu::read_back(&gpu, texture);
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
