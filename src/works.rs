//! The parts of a machine that do more than fall and roll. Each one minds only what touches it
//! or what it is wired to, and acts through a motor of the engine. Nothing knows what comes
//! next.

use bevy::math::{Quat, Vec2, Vec3};

use crate::worlds::World;

/// What a part does. Bodies and joints are given by their places in the scene.
#[derive(Clone, Copy, Debug)]
pub enum Does {
    /// A plate that switches on for good when something hits it.
    Button { plate: usize },
    /// A piston that shoots out when something comes to rest on it, and then pulls back.
    Launcher {
        piston: usize,
        slide: usize,
        /// The way it shoots.
        way: Vec3,
        /// How far it moves, in meters.
        stroke: f32,
        /// How fast it gets, in m/s.
        speed: f32,
        /// How hard it pushes, in newtons.
        push: f32,
    },
    /// A belt that a gear drives by a strap around `reach` meters of radius.
    Belt {
        belt: usize,
        gear: usize,
        reach: f32,
    },
    /// A hatch whose latch lets go when it gets power.
    Hatch { hinge: usize },
    /// Shines when it gets power.
    Bulb,
}

/// What a launcher is up to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// How long something has been on it, in seconds.
    Ready(f32),
    /// How long it has been on its way, in seconds.
    Out(f32),
    Back,
}

#[derive(Clone, Copy, Debug)]
pub struct Gadget {
    does: Does,
    /// The gadget that gives it power, if it needs any.
    power: Option<usize>,
    /// Whether it did anything yet.
    pub on: bool,
    phase: Phase,
    /// Where a piston started.
    home: Option<Vec3>,
    /// The last angle of the gear that drives it.
    angle: Option<f32>,
    /// How fast a belt runs, in m/s, and how far it ran.
    speed: f32,
    pub run: f32,
}

impl Gadget {
    pub fn new(does: Does, power: Option<usize>) -> Self {
        Self {
            does,
            power,
            on: false,
            phase: Phase::Ready(0.0),
            home: None,
            angle: None,
            speed: 0.0,
            run: 0.0,
        }
    }

    fn step(&mut self, power: bool, least: f32, world: &mut dyn World, dt: f32) {
        match self.does {
            Does::Button { plate } => self.on |= world.touched(plate, least),
            Does::Bulb => self.on = power,
            Does::Hatch { hinge } => {
                if power && !self.on {
                    self.on = true;
                    world.free(hinge);
                }
            }
            Does::Belt { belt, gear, reach } => {
                let turn = world.pose(gear).1;
                let angle = 2.0 * turn.z.atan2(turn.w);
                let Some(last) = self.angle.replace(angle) else {
                    return;
                };
                let round = std::f32::consts::TAU;
                let step = angle - last;
                let step = step - (step / round).round() * round;
                // The top side goes the way the gear turns.
                let speed = -step / dt * reach;
                self.run += speed * dt;
                self.on |= self.run.abs() > 0.1;
                if (speed - self.speed).abs() > 0.02 {
                    self.speed = speed;
                    world.run(belt, speed);
                }
            }
            Does::Launcher {
                piston,
                slide,
                way,
                stroke,
                speed,
                push,
            } => {
                let at = world.pose(piston).0;
                let out = (at - *self.home.get_or_insert(at)).dot(way);
                self.phase = match self.phase {
                    Phase::Ready(_) if !world.touched(piston, least) => Phase::Ready(0.0),
                    Phase::Ready(since) if since < SETTLE => Phase::Ready(since + dt),
                    Phase::Ready(_) => {
                        self.on = true;
                        world.drive(slide, speed, push);
                        Phase::Out(0.0)
                    }
                    Phase::Out(since) if out > stroke * 0.97 || since > 1.0 => {
                        world.drive(slide, -1.0, push);
                        Phase::Back
                    }
                    Phase::Out(since) => Phase::Out(since + dt),
                    Phase::Back if out < 0.02 => Phase::Ready(0.0),
                    Phase::Back => Phase::Back,
                };
            }
        }
    }
}

/// How long something must be on a launcher to set it off, in seconds.
const SETTLE: f32 = 0.25;

/// How something for show looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// A bulb on its stand, by its radius.
    Bulb(f32),
    /// By half the distance between its ends and its radius.
    Belt(f32, f32),
    /// From the gear that drives a belt to the end of the belt, and the radius at each end.
    Strap(Vec2, f32, f32),
    /// Over a bucket: half its width, and how far its middle is below.
    Handle(f32, f32),
    /// The spring behind a piston, by how far the wall behind it is from where it starts.
    Spring(Vec2, f32),
    /// A plate to hit, by half its size.
    Target(f32, f32),
    Crate(f32),
    /// The dots of a domino.
    Dots(u8),
}

/// Something for show, on a body or on the wall behind.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub look: Look,
    pub body: Option<usize>,
    /// From the middle of the body, if it is on one.
    pub at: Vec2,
    pub angle: f32,
    /// The gadget whose state it shows.
    pub gadget: Option<usize>,
}

/// A wire that glows once the gadget it starts at is on.
#[derive(Clone, Debug)]
pub struct Wire {
    pub points: Vec<Vec2>,
    pub from: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Works {
    /// What weighs less, in kilograms, sets off no plate and no launcher.
    pub least: f32,
    pub gadgets: Vec<Gadget>,
    pub props: Vec<Prop>,
    pub wires: Vec<Wire>,
}

impl Works {
    /// Turns the ways of the launchers along with the scene around them.
    pub fn turn(&mut self, by: Quat) {
        for gadget in &mut self.gadgets {
            if let Does::Launcher { way, .. } = &mut gadget.does {
                *way = by * *way;
            }
        }
    }

    /// Lets every gadget see to itself after a step of the engine.
    pub fn step(&mut self, world: &mut dyn World, dt: f32) {
        for k in 0..self.gadgets.len() {
            let power = self.gadgets[k].power;
            let power = power.is_some_and(|from| self.gadgets[from].on);
            self.gadgets[k].step(power, self.least, world, dt);
        }
    }
}
