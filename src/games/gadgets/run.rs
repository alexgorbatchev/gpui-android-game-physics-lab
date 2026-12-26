//! What the working parts do while the machine runs. Each one minds only what is near it, what
//! touches it and whether there is power, and acts on bodies with a push, a motor or a cut.

use bevy::math::{Quat, Vec2, Vec3};

use super::{
    Field,
    parts::{BUCKET, Cord, Kind, LANE, Loose, RIB},
};
use crate::form::Model;

/// What weighs less, in kilograms, presses no button and rings no bell.
const LEAST: f32 = 0.02;
/// How long something must be on a spring to set it off, in seconds.
const SETTLE: f32 = 0.2;
/// How fast a conveyor runs, in m/s.
const PACE: f32 = 2.4;
/// How far a fan blows, half as wide as its wind is, and how fast that is where it starts.
const GUST: (f32, f32, f32) = (4.5, 0.6, 6.5);
/// How far a magnet pulls.
const PULL: f32 = 2.6;
/// How near a flame must be to a rope or a fuse.
const SINGE: f32 = 0.3;
/// How long a rope and a fuse burn, in seconds.
const ROPE: f32 = 0.5;
const FUSE: f32 = 1.2;
/// How long a rocket burns, and how hard it pushes, in m/s².
const BOOST: (f32, f32) = (2.2, 17.0);

/// What a spring is up to.
#[derive(Clone, Copy, Debug)]
pub enum Phase {
    /// How long something has been on it, in seconds.
    Ready(f32),
    Out(f32),
    Back,
}

/// What a part does. Bodies, joints and models are given by their places in the lists.
#[derive(Clone, Copy, Debug)]
pub enum Does {
    Button {
        cap: usize,
        model: usize,
    },
    Belt {
        body: usize,
        home: Vec3,
        way: f32,
        bands: [usize; 2],
        /// The middle of the belt, along x, and how far it ran.
        middle: f32,
        run: f32,
    },
    Fan {
        at: Vec3,
        way: Vec3,
        blades: usize,
        turn: Quat,
        angle: f32,
    },
    Burner {
        at: Vec3,
        flame: usize,
    },
    Magnet {
        pole: Vec3,
    },
    Spring {
        piston: usize,
        slide: usize,
        way: Vec3,
        from: Vec3,
        stroke: f32,
        speed: f32,
        push: f32,
        phase: Phase,
    },
    Buckets {
        pair: [usize; 2],
        /// Where they started.
        home: [Vec3; 2],
        /// How far the first one may go down and up from there, how far up it is and how fast
        /// it goes. The second one does the opposite.
        down: (f32, f32),
        by: f32,
        speed: f32,
    },
    Hang {
        hook: Vec3,
        ball: usize,
        joint: usize,
        cord: usize,
        burnt: f32,
    },
    Rocket {
        body: usize,
        /// The fuse, from where it is lit.
        fuse: [Vec3; 2],
        /// The fuse, its spark and the flame.
        looks: [usize; 3],
        from: f32,
        /// How long ago the fuse caught.
        lit: Option<f32>,
    },
    Pins {
        at: Vec3,
        half: Vec3,
    },
    Bell {
        body: usize,
    },
    Cat {
        body: usize,
        looks: [usize; 2],
    },
    Lamp {
        trim: usize,
        bulb: usize,
    },
    Basket {
        at: Vec3,
        half: Vec2,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Device {
    pub does: Does,
    /// Whether it did what it is there for.
    pub on: bool,
}

impl Device {
    pub fn new(does: Does) -> Self {
        Self { does, on: false }
    }
}

/// What it takes to win.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    /// A ball of this kind in a basket.
    Land(Kind),
    Light,
    Ring,
    Pop,
    Launch,
    Wake,
}

impl Goal {
    /// What the player reads once it is met.
    pub fn done(self) -> &'static str {
        match self {
            Self::Land(_) => "In the basket",
            Self::Light => "Lights on",
            Self::Ring => "It rings",
            Self::Pop => "Popped",
            Self::Launch => "Lift-off",
            Self::Wake => "The cat is up",
        }
    }
}

/// A machine that runs.
#[derive(Default)]
pub struct Works {
    devices: Vec<Device>,
    loose: Vec<Loose>,
    cords: Vec<Cord>,
    pub power: bool,
    /// Balloons that popped.
    popped: u32,
    /// How long a ball has been in a basket, in seconds.
    held: f32,
    /// How long nothing has moved, in seconds.
    pub calm: f32,
    pub clock: f32,
}

/// How near `at` is to the line from `a` to `b`.
fn off(at: Vec3, a: Vec3, b: Vec3) -> f32 {
    let along = b - a;
    let share = (at - a).dot(along) / along.length_squared().max(1e-6);
    at.distance(a + along * share.clamp(0.0, 1.0))
}

impl Works {
    pub fn new(devices: Vec<Device>, loose: Vec<Loose>, cords: Vec<Cord>) -> Self {
        Self {
            devices,
            loose,
            cords,
            ..Self::default()
        }
    }

    /// Whether the machine did what it had to.
    pub fn met(&self, goal: Goal) -> bool {
        let done = |wanted: fn(&Does) -> bool| {
            let mut all = self.devices.iter();
            all.any(|device| device.on && wanted(&device.does))
        };
        match goal {
            Goal::Land(_) => self.held > 0.5,
            Goal::Light => done(|does| matches!(does, Does::Lamp { .. })),
            Goal::Ring => done(|does| matches!(does, Does::Bell { .. })),
            Goal::Pop => self.popped > 0,
            Goal::Launch => done(|does| matches!(does, Does::Rocket { .. })),
            Goal::Wake => done(|does| matches!(does, Does::Cat { .. })),
        }
    }

    /// Lets every part see to itself after a step of the engine.
    pub fn step(
        &mut self,
        field: &mut Field,
        models: &mut [Model],
        goal: Goal,
        dt: f32,
        gravity: f32,
    ) {
        self.clock += dt;
        for ball in &mut self.loose {
            if !ball.gone && field.at(ball.body).y < -4.0 {
                ball.gone = true;
                field.remove(ball.body);
            }
        }
        let button = |device: &Device| matches!(device.does, Does::Button { .. });
        let wired = self.devices.iter().any(button);
        let had = self.power;
        self.power = !wired || self.devices.iter().any(|one| button(one) && one.on);
        if self.power && !had {
            // What sleeps on a belt would not notice that it runs.
            field.world.rouse();
        }
        let flames: Vec<Vec3> = self
            .devices
            .iter()
            .filter(|_| self.power)
            .filter_map(|device| match device.does {
                Does::Burner { at, .. } => Some(at),
                _ => None,
            })
            .collect();
        self.float(field, gravity, dt);
        let mut held = false;
        for k in 0..self.devices.len() {
            let mut device = self.devices[k];
            if let Does::Basket { at, half } = device.does {
                held |= self.loose.iter().any(|ball| {
                    let off = (field.at(ball.body) - at).abs();
                    !ball.gone
                        && goal == Goal::Land(ball.kind)
                        && off.x < half.x
                        && off.y < half.y
                        && off.z < 0.5
                });
            }
            self.act(&mut device, field, models, &flames, dt, gravity);
            self.devices[k] = device;
        }
        self.held = if held { self.held + dt } else { 0.0 };
        self.pop(field, models, &flames);
        let moves = (0..field.bodies.len())
            .any(|k| !field.bodies[k].fixed && field.speed(k) > 0.4 && field.at(k).y > -100.0);
        self.calm = if moves { 0.0 } else { self.calm + dt };
    }

    /// Balloons are lighter than the air they push aside.
    fn float(&self, field: &mut Field, gravity: f32, dt: f32) {
        let rises = |ball: &&Loose| ball.kind == Kind::Balloon && !ball.gone;
        for ball in self.loose.iter().filter(rises) {
            let speed = field.world.velocity(ball.body);
            field
                .world
                .push(ball.body, speed + Vec3::Y * gravity * 0.24 * dt);
        }
    }

    /// Balloons meet pins and flames.
    fn pop(&mut self, field: &mut Field, models: &mut [Model], flames: &[Vec3]) {
        for k in 0..self.loose.len() {
            let ball = self.loose[k];
            if ball.gone || ball.kind != Kind::Balloon {
                continue;
            }
            let at = field.at(ball.body);
            let burnt = flames
                .iter()
                .any(|flame| flame.distance(at) < ball.radius + 0.22);
            let pricked = self.devices.iter().any(|device| match device.does {
                Does::Pins { at: pins, half } => {
                    let near = at.clamp(pins - half, pins + half);
                    near.distance(at) < ball.radius + 0.02
                }
                _ => false,
            });
            if at.y > 14.0 || burnt || pricked {
                self.loose[k].gone = true;
                models[ball.model].hidden = true;
                field.remove(ball.body);
                if burnt || pricked {
                    self.popped += 1;
                    field.bangs.push((at, 0.7));
                    field.thump(0.5);
                }
            }
        }
    }

    fn act(
        &mut self,
        device: &mut Device,
        field: &mut Field,
        models: &mut [Model],
        flames: &[Vec3],
        dt: f32,
        gravity: f32,
    ) {
        let power = self.power;
        match &mut device.does {
            Does::Button { cap, model } => {
                if !device.on && (field.world.touched(*cap, LEAST) || self.sat(field, *cap)) {
                    device.on = true;
                    models[*model].at = Vec3::NEG_Y * 0.06;
                    field.thump(0.4);
                }
            }
            Does::Belt {
                body,
                home,
                way,
                bands,
                middle,
                run,
            } => {
                // It goes on a little during each step and is then set back, so that what lies
                // on it is taken along.
                field.world.shift(*body, *home);
                let by = if power { *way * PACE * dt } else { 0.0 };
                let to = *home + Vec3::X * by;
                field.world.swing(*body, to, Quat::IDENTITY, dt);
                if power {
                    self.carry(*home, *way, field, dt);
                }
                *run = (*run + by) % RIB;
                models[bands[0]].at.x = *middle + *run;
                models[bands[1]].at.x = *middle - *run;
            }
            Does::Fan {
                at,
                way,
                blades,
                turn,
                angle,
            } => {
                if !power {
                    return;
                }
                *angle = (*angle + dt * 14.0) % std::f32::consts::TAU;
                models[*blades].turn = *turn * Quat::from_rotation_x(*angle);
                self.blow(*at, *way, field, dt);
            }
            Does::Burner { flame, .. } => {
                let model = &mut models[*flame];
                model.hidden = !power;
                model.scale = 1.0 + 0.09 * (self.clock * 23.0).sin() * (self.clock * 9.0).cos();
            }
            Does::Magnet { pole } => {
                let pulled = |ball: &&Loose| ball.kind == Kind::Iron && !ball.gone;
                for ball in self.loose.iter().filter(pulled) {
                    let to = *pole - field.at(ball.body);
                    let far = to.length();
                    if far < PULL && far > 0.05 {
                        let pull = (34.0 / (far * far + 0.4)).min(32.0);
                        let speed = field.world.velocity(ball.body);
                        field.world.push(ball.body, speed + to / far * pull * dt);
                    }
                }
            }
            Does::Spring {
                piston,
                slide,
                way,
                from,
                stroke,
                speed,
                push,
                phase,
            } => {
                let out = (field.at(*piston) - *from).dot(*way);
                *phase = match *phase {
                    Phase::Ready(_) if !field.world.touched(*piston, LEAST) => Phase::Ready(0.0),
                    Phase::Ready(since) if since < SETTLE => Phase::Ready(since + dt),
                    Phase::Ready(_) => {
                        device.on = true;
                        field.world.drive(*slide, *speed, *push);
                        field.thump(0.5);
                        Phase::Out(0.0)
                    }
                    Phase::Out(since) if out > *stroke * 0.97 || since > 0.6 => {
                        field.world.drive(*slide, -1.0, *push);
                        Phase::Back
                    }
                    Phase::Out(since) => Phase::Out(since + dt),
                    Phase::Back if out < 0.02 => Phase::Ready(0.0),
                    Phase::Back => Phase::Back,
                };
            }
            Does::Buckets {
                pair,
                home,
                down,
                by,
                speed,
            } => {
                let load = pair.map(|bucket| self.load(field, bucket));
                let pull = (load[1] - load[0]) * gravity / (load[0] + load[1] + 1.0);
                *speed =
                    (*speed + pull * dt).clamp(-3.0, 3.0) * if pull == 0.0 { 0.9 } else { 1.0 };
                // What lies under a bucket holds both up.
                let sinks = pair[usize::from(*speed > 0.0)];
                if self.blocked(field, sinks) {
                    *speed = 0.0;
                }
                let to = (*by + *speed * dt).clamp(down.0, down.1);
                *speed = (to - *by) / dt;
                *by = to;
                for (k, up) in [(0, to), (1, -to)] {
                    let to = home[k] + Vec3::Y * up;
                    field.world.swing(pair[k], to, Quat::IDENTITY, dt);
                }
            }
            Does::Hang {
                hook,
                ball,
                joint,
                cord,
                burnt,
            } => {
                if device.on {
                    return;
                }
                let end = field.at(*ball);
                if flames.iter().any(|&flame| off(flame, *hook, end) < SINGE) {
                    *burnt += dt;
                }
                if *burnt > ROPE {
                    device.on = true;
                    self.cords[*cord].cut = true;
                    field.world.cut(*joint);
                }
            }
            Does::Rocket {
                body,
                fuse,
                looks,
                from,
                lit,
            } => {
                let [cord, spark, flame] = *looks;
                let Some(since) = lit else {
                    if flames
                        .iter()
                        .any(|flame| flame.distance(fuse[0]) < SINGE + 0.1)
                    {
                        *lit = Some(0.0);
                    }
                    return;
                };
                *since += dt;
                let at = field.at(*body);
                device.on |= at.y > *from + 1.5;
                let share = *since / FUSE;
                models[spark].hidden = share > 1.0;
                models[cord].hidden = share > 1.0;
                models[spark].at = fuse[0].lerp(fuse[1], share.min(1.0));
                models[spark].scale = 1.0 + 0.4 * (self.clock * 31.0).sin();
                let burns = share > 1.0 && *since < FUSE + BOOST.0;
                models[flame].hidden = !burns;
                models[flame].scale = 1.0 + 0.06 * (self.clock * 37.0).sin();
                if burns && at.y > -100.0 {
                    let way = field.world.pose(*body).1 * Vec3::Y;
                    let speed = field.world.velocity(*body);
                    field.world.push(*body, speed + way * BOOST.1 * dt);
                }
                if at.y > 16.0 {
                    field.remove(*body);
                }
            }
            Does::Bell { body } => {
                if !device.on && field.world.touched(*body, LEAST) {
                    device.on = true;
                    let at = field.at(*body);
                    field.bangs.push((at, 1.1));
                    field.thump(0.7);
                }
            }
            Does::Cat { body, looks } => {
                if !device.on && field.world.touched(*body, LEAST) {
                    device.on = true;
                    models[looks[0]].hidden = true;
                    models[looks[1]].hidden = false;
                    field.thump(0.5);
                }
            }
            Does::Lamp { trim, bulb } => {
                if power && !device.on {
                    device.on = true;
                    models[*bulb].hidden = false;
                    // It lights the room, and the bulb hides it.
                    field.trims[*trim].half = Vec3::splat(0.2);
                }
            }
            Does::Pins { .. } | Does::Basket { .. } => {}
        }
    }

    /// Whether a bucket came down on a button.
    fn sat(&self, field: &Field, cap: usize) -> bool {
        let at = field.at(cap);
        self.devices.iter().any(|device| match device.does {
            Does::Buckets { pair, .. } => pair.into_iter().any(|bucket| {
                let off = (field.at(bucket) - Vec3::Y * BUCKET.y - at).abs();
                off.x < 0.6 && off.y < 0.09 && off.z < 0.5
            }),
            _ => false,
        })
    }

    /// What the balls in a bucket weigh.
    fn load(&self, field: &Field, bucket: usize) -> f32 {
        let middle = field.at(bucket);
        let inside = |ball: &&Loose| {
            let off = field.at(ball.body) - middle;
            !ball.gone && off.abs().cmplt(BUCKET + Vec3::Y * ball.radius).all()
        };
        self.loose.iter().filter(inside).map(|ball| ball.mass).sum()
    }

    fn blocked(&self, field: &Field, bucket: usize) -> bool {
        let floor = field.at(bucket) - Vec3::Y * BUCKET.y;
        self.loose.iter().any(|ball| {
            let off = field.at(ball.body) - floor;
            let under = (-ball.radius - 0.06..0.0).contains(&off.y);
            !ball.gone && under && off.x.abs() < BUCKET.x + 0.1 && off.z.abs() < BUCKET.z
        })
    }

    /// The ribs of a conveyor hold on to what would roll back on it.
    fn carry(&self, home: Vec3, way: f32, field: &mut Field, dt: f32) {
        for ball in self.loose.iter().filter(|ball| !ball.gone) {
            let off = field.at(ball.body) - home;
            let on = (0.0..ball.radius + 0.2).contains(&off.y);
            if !on || off.x.abs() > 1.3 || off.z.abs() > 0.5 {
                continue;
            }
            let speed = field.world.velocity(ball.body);
            let lag = way * PACE - speed.x;
            let gain = lag.clamp(-9.0 * dt, 9.0 * dt);
            field.world.push(ball.body, speed + Vec3::X * gain);
        }
    }

    /// Wind drags at what is in it, and moves what is light for its size the most.
    fn blow(&self, at: Vec3, way: Vec3, field: &mut Field, dt: f32) {
        let (reach, wide, fast) = GUST;
        for ball in self.loose.iter().filter(|ball| !ball.gone) {
            let from = field.at(ball.body) - at;
            let ahead = from.dot(way);
            let side = from - way * ahead;
            if !(0.1..reach).contains(&ahead)
                || side.length() > wide + ball.radius * 0.5
                || side.z.abs() > LANE / 2.0
            {
                continue;
            }
            let wind = fast * (1.0 - ahead / reach * 0.7);
            let speed = field.world.velocity(ball.body);
            let area = ball.radius * ball.radius * std::f32::consts::PI;
            let grip = (area / ball.mass * 0.55).min(5.0);
            let gain = (wind - speed.dot(way)).max(0.0) * grip * dt;
            field.world.push(ball.body, speed + way * gain);
        }
    }

    /// Where the ropes that still hold are.
    pub fn ropes(&self, field: &Field) -> Vec<[Vec3; 2]> {
        let whole = self.cords.iter().filter(|cord| !cord.cut);
        whole
            .map(|cord| {
                cord.ends.map(|(body, off)| match body {
                    Some(body) => {
                        let (at, turn) = field.world.pose(body);
                        at + turn * off
                    }
                    None => off,
                })
            })
            .collect()
    }
}
