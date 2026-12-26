//! One interface over every physics engine.

mod avian3d;
mod box2d;
mod box3d;
mod rapier2d;
mod rapier3d;
pub(crate) mod rig;
mod tape;

use bevy::math::{Quat, Vec2, Vec3};

use crate::{
    scene::{Blob, Body, Joint, Rig, Sheet, Weld, truck::Truck},
    settings::{Engine, Tweaks},
    sim::Ray,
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

/// A cloth, or a piece torn off one, as it hangs now.
pub struct Cloth {
    pub color: u8,
    pub points: Vec<Vec3>,
    /// How fast each point moves.
    pub speeds: Vec<f32>,
    pub asleep: bool,
    pub triangles: Vec<[u32; 3]>,
}

/// The part of a soft body that a finger holds.
pub struct Clutch {
    pub body: usize,
    pub particles: Vec<usize>,
    /// The body's shape when it was picked up. A tear renumbers the particles.
    pub version: u32,
}

/// Bodies and joints are numbered in the order they were added.
pub trait World {
    fn add(&mut self, body: &Body);
    fn join(&mut self, joint: &Joint, bodies: &[Body]);
    /// How hard a joint is pulled, in newtons.
    fn pull(&self, joint: usize) -> f32;
    /// Removes a joint. Once only.
    fn cut(&mut self, joint: usize);
    /// Holds two bodies together, in a 3D engine. It gets the next number, as a joint does.
    fn weld(&mut self, _weld: &Weld, _bodies: &[Body]) {}
    /// The force and the torque that a weld puts on the second of its bodies, in newtons and
    /// newton meters along the axes of the world.
    fn strain(&self, _joint: usize) -> (Vec3, Vec3) {
        (Vec3::ZERO, Vec3::ZERO)
    }
    /// Runs a cable between the middles of two bodies, as long as they are apart now. It bears
    /// a pull and no push, weighs nothing, and is numbered as a joint. For 3D scenes only.
    fn tether(&mut self, _a: usize, _b: usize) {}
    /// Sets how fast a motor turns a hinge that has some `hold`, in radians a second, and its
    /// most torque. For 3D scenes only.
    fn crank(&mut self, _joint: usize, _rate: f32, _torque: f32) {}
    /// Solves each step this many times more, for a scene in which light things bear heavy
    /// ones.
    fn brace(&mut self, _passes: u32) {}
    /// Takes the limits off a hinge.
    fn free(&mut self, _joint: usize) {}
    /// Makes the surface of a body move at `speed` to the right on its top side, as a belt
    /// does, in a flat scene.
    fn run(&mut self, _body: usize, _speed: f32) {}
    /// Sets the speed and the force of the motor on a sliding joint.
    fn drive(&mut self, _joint: usize, _speed: f32, _push: f32) {}
    /// Whether anything that can move and weighs more than `least` kilograms touches a body.
    fn touched(&self, _body: usize, _least: f32) -> bool {
        false
    }
    /// Adds a soft body, in an engine that has them.
    fn soften(&mut self, _blob: &Blob) {}
    /// Adds a cloth, in an engine that has them.
    fn hang(&mut self, _sheet: &Sheet) {}
    /// Makes a machine of bodies that are already there, or fills the scene with water or
    /// wind, in an engine that can.
    fn rig(&mut self, _rig: &Rig, _bodies: &[Body]) {}
    /// Tells the machine what to do until told otherwise. A walker goes the way `to` points, as
    /// fast as it is long, up to 1. A car takes `to` as its driver sees it: z is the throttle, or
    /// reverse below 0, and x turns the wheel to the left. An arm reaches for the point `to`.
    fn steer(&mut self, _to: Vec3) {}
    /// Makes another truck to race the one of the rig, which must be there already.
    fn rival(&mut self, _truck: &Truck, _bodies: &[Body]) {}
    /// Does what `steer` does for the rival numbered `rival`, in the order they came.
    fn urge(&mut self, _rival: usize, _to: Vec3) {}
    fn step(&mut self, dt: f32, tweaks: &Tweaks);
    fn pose(&self, body: usize) -> (Vec3, Quat);
    fn velocity(&self, body: usize) -> Vec3;
    /// Sets the velocity and wakes the body.
    fn push(&mut self, body: usize, velocity: Vec3);
    /// Moves the body and stops it.
    fn place(&mut self, body: usize, at: Vec3, turn: Quat);
    /// Takes a guided body there during the next step of `dt` seconds.
    fn swing(&mut self, body: usize, at: Vec3, turn: Quat, dt: f32);
    /// Sets how fast it turns, in radians a second about each axis, and wakes it.
    fn spin(&mut self, _body: usize, _rate: Vec3) {}
    /// Pushes a body at `at` with `impulse`, in newton seconds, in a 3D scene.
    fn shove(&mut self, _body: usize, _impulse: Vec3, _at: Vec3) {}
    /// How much bodies grip each other, as the tweaks say.
    fn friction(&self) -> f32;
    /// Moves the body, which keeps its velocity and how it turns.
    fn shift(&mut self, _body: usize, _at: Vec3) {}
    /// Takes a body out of the scene for good. It keeps its number, and what it was last like is
    /// all that can be asked about it.
    fn remove(&mut self, _body: usize) {}
    fn asleep(&self, body: usize) -> bool;
    fn counts(&self) -> Counts;
    /// Where bodies touch now.
    fn contacts(&self, out: &mut Vec<Vec3>);
    fn outlines(&self) -> Vec<Outline> {
        Vec::new()
    }
    fn cloths(&self) -> Vec<Cloth> {
        Vec::new()
    }
    /// The part of a soft body that `ray` meets, or passes within `slack` of, and how far
    /// along.
    fn clutch(&self, _ray: Ray, _slack: f32) -> Option<(Clutch, f32)> {
        None
    }
    /// The part of a soft body nearest to `at`, after a tear.
    fn regrip(&self, _at: Vec3) -> Option<Clutch> {
        None
    }
    /// The middle of what is held, unless a tear changed the body since.
    fn held(&self, _clutch: &Clutch) -> Option<Vec3> {
        None
    }
    /// Sets the velocity of what is held.
    fn tow(&mut self, _clutch: &Clutch, _velocity: Vec3) {}
    /// Returns soft bodies that got into the walls or the floor of a flat arena, and forgets
    /// those that fell off a 3D floor.
    fn corral(&mut self) {}
    /// Pushes soft bodies within `reach` away from `center`. An engine with explosions of its
    /// own pushes everything, and says so.
    fn blast(&mut self, _center: Vec3, _reach: f32, _strength: f32) -> bool {
        false
    }
    /// Starts to write down all that happens, in an engine that can.
    fn record(&mut self) {}
    /// Stops that and gets ready to show it. Gives how many steps it took, unless there is
    /// nothing to show.
    fn rewind(&mut self) -> Option<u32> {
        None
    }
    /// Shows the scene as it was after `step` steps of the recording.
    fn seek(&mut self, _step: u32) {}
    /// Returns from the recording to where the scene really is.
    fn resume(&mut self) {}
    /// Makes everything fall along `gravity`, in m/s², until the next `retune`. Wakes nothing.
    fn tilt(&mut self, gravity: Vec3);
    /// Wakes everything.
    fn rouse(&mut self);
    /// Applies gravity, surface and sleep settings to what is already there.
    fn retune(&mut self, tweaks: &Tweaks);
}

/// How many more substeps, or passes of the solver, a world takes in which things are welded.
/// Without them, what is built sags and shakes.
const FIRM: u32 = 6;

/// Where bodies are that were taken out of a scene.
const AWAY: Vec3 = Vec3::new(0.0, -500.0, 0.0);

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
