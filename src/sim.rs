//! Runs one scene in one engine at a fixed rate, and lets a finger disturb it.

use std::time::Instant;

use bevy::math::{Quat, Vec3};

use crate::{
    scene::{self, Body, Dice, FLAT_HALF_WIDTH, Recipe, Scene},
    settings::{Engine, Space, Tweaks},
    worlds::{self, Clutch, Counts, Outline, World},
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

/// What a finger holds.
enum Held {
    Body(usize),
    Soft(Clutch),
}

struct Grab {
    held: Held,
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
            blobs,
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
        log::info!(
            "scene: {} in {}, {} bodies, {} joints, {} soft",
            scene.name(),
            engine.package(),
            bodies.len(),
            joints.len(),
            blobs.len()
        );
        Self {
            engine,
            scene,
            bodies,
            soft: blobs.len(),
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
        if let Some(grab) = &self.grab {
            let pull = |at: Vec3| ((grab.target - at) * 14.0).clamp_length_max(40.0);
            match &grab.held {
                Held::Body(k) => {
                    let (at, _) = self.world.pose(*k);
                    self.world.push(*k, pull(at));
                }
                Held::Soft(clutch) => {
                    let at = self.world.held(clutch).extend(0.0);
                    self.world.tow(clutch, pull(at).truncate());
                }
            }
        }
        self.world.step(dt, tweaks);
        self.recycle();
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
        let held = match self.hit(ray, slack) {
            Some((body, _)) => Some(Held::Body(body)),
            None if self.engine.space() == Space::Flat => self
                .world
                .clutch(ray.from.truncate(), slack)
                .map(Held::Soft),
            None => None,
        };
        self.grab = held.map(|held| {
            let distance = (self.held(&held) - ray.from).dot(ray.along);
            Grab {
                held,
                distance,
                target: ray.from + ray.along * distance,
            }
        });
        self.grab.is_some()
    }

    fn held(&self, held: &Held) -> Vec3 {
        match held {
            Held::Body(k) => self.world.pose(*k).0,
            Held::Soft(clutch) => self.world.held(clutch).extend(0.0),
        }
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
        Some([self.held(&grab.held), grab.target])
    }

    /// Where `ray` lands: on a body, on the floor, or in the plane of a flat scene.
    pub fn landing(&self, ray: Ray) -> Option<Vec3> {
        if self.engine.space() == Space::Flat {
            return Some(ray.from.with_z(0.0));
        }
        let floor = (-ray.from.y / ray.along.y).max(0.0);
        let floor = (ray.along.y < 0.0).then_some(floor);
        let body = self.hit(ray, 0.0).map(|(_, distance)| distance);
        let distance = match (floor, body) {
            (Some(a), Some(b)) => a.min(b),
            (a, b) => a.or(b)?,
        };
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
        self.world.blast(center.truncate(), reach, strength);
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
