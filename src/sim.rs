//! Runs one scene in one engine at a fixed rate, and lets a finger disturb it.

use std::time::Instant;

use bevy::math::{Quat, Vec3};

use crate::{
    scene::{self, Body, Dice, FLAT_HALF_WIDTH, Recipe, Scene, Tie},
    settings::{Engine, Space, Tweaks},
    worlds::{self, Cloth, Clutch, Counts, Outline, World},
};

/// A slow device drops simulated time past this many steps a frame, rather than fall
/// further behind with each one.
const MOST_STEPS: u32 = 6;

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
}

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
    pub bodies: Vec<Body>,
    /// Soft bodies, which only the engine knows more about.
    soft: usize,
    /// Joints that can still break, and how hard each lot was pulled of late.
    ties: Vec<(Tie, f32)>,
    world: Box<dyn World>,
    grab: Option<Grab>,
    owed: f32,
    dice: Dice,
    height: f32,
}

impl Sim {
    /// `height` is a flat arena's, in meters.
    pub fn new(engine: Engine, scene: Scene, height: f32, tweaks: &Tweaks) -> Self {
        let Recipe {
            bodies,
            joints,
            ties,
            blobs,
            sheets,
        } = scene.build(tweaks.bodies, height);
        let mut world = worlds::create(engine, tweaks);
        for body in &bodies {
            world.add(body);
        }
        for joint in &joints {
            world.join(joint, &bodies);
        }
        for blob in &blobs {
            world.soften(blob);
        }
        for sheet in &sheets {
            world.hang(sheet);
        }
        let soft = blobs.len() + sheets.len();
        log::info!(
            "scene: {} in {}, {} bodies, {} joints, {} soft",
            scene.name(),
            engine.package(),
            bodies.len(),
            joints.len(),
            soft
        );
        Self {
            engine,
            scene,
            bodies,
            soft,
            ties: ties.into_iter().map(|tie| (tie, 0.0)).collect(),
            world,
            grab: None,
            owed: 0.0,
            dice: Dice(0x1234_5678),
            height,
        }
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    /// Remembers the height for the next flat scene.
    pub fn set_height(&mut self, height: f32) {
        self.height = height;
    }

    pub fn advance(&mut self, elapsed: f32, tweaks: &Tweaks) -> Tick {
        let dt = 1.0 / tweaks.hertz as f32;
        self.owed += elapsed * tweaks.speed;
        let due = (self.owed / dt) as u32;
        self.owed -= due as f32 * dt;
        let steps = due.min(MOST_STEPS);
        let start = Instant::now();
        for _ in 0..steps {
            self.step(dt, tweaks);
        }
        Tick {
            steps,
            dropped: due - steps,
            cost: start.elapsed().as_secs_f32() * 1000.0,
        }
    }

    pub fn step(&mut self, dt: f32, tweaks: &Tweaks) {
        self.tug();
        self.world.step(dt, tweaks);
        if tweaks.tearing {
            self.snap(dt);
        }
        self.recycle();
    }

    /// Pulls what the finger holds toward it.
    fn tug(&mut self) {
        let Some(grab) = &mut self.grab else { return };
        let at = match &mut grab.held {
            Held::Body(k) => Some(self.world.pose(*k).0),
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
            Held::Body(k) => self.world.push(*k, pull),
            Held::Soft(clutch) => self.world.tow(clutch, pull),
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
            let back = if flat && at.y < -1.5 {
                Vec3::new(self.dice.spread(0.5), self.height * 0.95, 0.0)
            } else if flat && at.x.abs() > FLAT_HALF_WIDTH {
                at.with_x(at.x.signum() * (FLAT_HALF_WIDTH - 0.3))
            } else if at.y < -15.0 {
                Vec3::new(self.dice.spread(3.0), 9.0, self.dice.spread(3.0))
            } else {
                continue;
            };
            self.world.place(k, back);
        }
        self.world.corral();
    }

    pub fn pose(&self, body: usize) -> (Vec3, Quat) {
        self.world.pose(body)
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

    /// The nearest moving body `ray` meets, and how far away. `slack` fattens each one,
    /// for fingers.
    fn hit(&self, ray: Ray, slack: f32) -> Option<(usize, f32)> {
        self.bodies
            .iter()
            .enumerate()
            .filter(|(_, body)| !body.fixed)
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
            (Some((k, _)), None) => Some((Held::Body(k), self.world.pose(k).0)),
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
                grab.target.y = grab.target.y.max(0.3);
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
            Held::Body(k) => self.world.pose(*k).0,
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
        for k in 0..self.bodies.len() {
            if self.bodies[k].fixed {
                continue;
            }
            let away = self.world.pose(k).0 - center;
            let distance = away.length();
            if distance > reach {
                continue;
            }
            let out = (away / distance.max(0.05) + Vec3::Y * 0.4) * strength;
            let velocity = self.world.velocity(k) + out * (1.0 - distance / reach);
            self.world.push(k, velocity);
        }
        self.world.blast(center, reach, strength);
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
