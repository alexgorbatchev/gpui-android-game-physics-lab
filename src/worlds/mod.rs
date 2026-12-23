//! One interface over every physics engine.

mod avian3d;
mod box2d;
mod box3d;
mod rapier2d;
mod rapier3d;

use bevy::math::{Quat, Vec2, Vec3};

use crate::{
    scene::{Blob, Body, Joint},
    settings::{Engine, Tweaks},
};

/// What an engine reports about its own work. `None` where it keeps no such figure.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub awake: usize,
    pub contacts: usize,
    pub joints: usize,
    pub islands: Option<usize>,
    pub memory: Option<usize>,
}

/// A soft body's outline.
pub struct Outline {
    pub color: u8,
    pub edges: Vec<[Vec2; 2]>,
    /// How far outside the edges it collides.
    pub skin: f32,
}

/// The part of a soft body that a finger holds.
pub struct Clutch {
    pub body: usize,
    pub particles: Vec<usize>,
}

/// Bodies are numbered in the order they were added.
pub trait World {
    fn add(&mut self, body: &Body);
    fn join(&mut self, joint: &Joint, bodies: &[Body]);
    /// Adds a soft body, in an engine that has them.
    fn soften(&mut self, _blob: &Blob) {}
    fn step(&mut self, dt: f32, tweaks: &Tweaks);
    fn pose(&self, body: usize) -> (Vec3, Quat);
    fn velocity(&self, body: usize) -> Vec3;
    /// Sets the velocity and wakes the body.
    fn push(&mut self, body: usize, velocity: Vec3);
    /// Moves the body and stops it.
    fn place(&mut self, body: usize, at: Vec3);
    fn asleep(&self, body: usize) -> bool;
    fn counts(&self) -> Counts;
    /// Where bodies touch now.
    fn contacts(&self, out: &mut Vec<Vec3>);
    fn outlines(&self) -> Vec<Outline> {
        Vec::new()
    }
    /// The part of a soft body at `at`, or within `slack` of it.
    fn clutch(&self, _at: Vec2, _slack: f32) -> Option<Clutch> {
        None
    }
    /// The middle of what is held.
    fn held(&self, _clutch: &Clutch) -> Vec2 {
        Vec2::ZERO
    }
    /// Sets the velocity of what is held.
    fn tow(&mut self, _clutch: &Clutch, _velocity: Vec2) {}
    /// Returns soft bodies that got into the walls or the floor of a flat arena.
    fn corral(&mut self) {}
    /// Pushes soft bodies within `reach` away from `center`.
    fn blast(&mut self, _center: Vec2, _reach: f32, _strength: f32) {}
    /// Applies gravity, surface and sleep settings to what is already there.
    fn retune(&mut self, tweaks: &Tweaks);
}

pub fn create(engine: Engine, tweaks: &Tweaks) -> Box<dyn World> {
    match engine {
        Engine::Rapier2d => Box::new(rapier2d::Rapier::new(tweaks)),
        Engine::Box2d => Box::new(box2d::Box2d::new(tweaks)),
        Engine::Rapier3d => Box::new(rapier3d::Rapier::new(tweaks)),
        Engine::Box3d => Box::new(box3d::Box3d::new(tweaks)),
        Engine::Avian3d => Box::new(avian3d::Avian::new(tweaks)),
    }
}

/// The turn about z, for engines that keep only an angle.
fn angle(turn: Quat) -> f32 {
    2.0 * turn.z.atan2(turn.w)
}
