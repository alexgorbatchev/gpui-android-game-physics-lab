//! What makes the parts of a machine set each other off: cues that wait for something to
//! happen in the scene, and what they do about it.

use bevy::math::{Quat, Vec2, Vec3};

use crate::{
    scene::{Body, Dice},
    worlds::World,
};

/// What a cue waits for.
#[derive(Clone, Debug)]
pub enum When {
    Start,
    /// The middle of any of these bodies comes between two corners.
    Reaches(Vec<usize>, [Vec2; 2]),
    /// A body has turned this far in all, in radians.
    Turns(usize, f32),
    /// A line has burned to its end.
    Burnt(usize),
    /// Another cue has done its part.
    Done(usize),
}

/// What a cue does.
#[derive(Clone, Copy, Debug)]
pub enum Act {
    /// Lets go of a hinge that a motor held.
    Release(usize),
    /// Runs a belt at a speed, in m/s.
    Run(usize, f32),
    /// Cuts a joint.
    Cut(usize),
    /// Puts a body that was not there yet into the scene, at a velocity.
    Fire(usize, Vec2),
    /// Throws a body so that it falls to a place, in this many seconds under the usual gravity.
    Toss(usize, Vec2, f32),
    /// Takes a body out of the scene.
    Pop(usize),
    /// Lights a line at its start.
    Light(usize),
    /// Turns a lamp on, or closes scissors, or presses a button.
    Switch(usize),
    /// A blast where a body is, which it does not survive. The share is as for a finger's.
    Boom(usize, f32),
    /// Starts a rocket.
    Launch(usize),
}

#[derive(Clone, Debug)]
pub struct Cue {
    pub when: When,
    /// A cue that must have acted before this one starts to wait.
    pub after: Option<usize>,
    /// Seconds from when it happens to when the cue acts.
    pub wait: f32,
    pub acts: Vec<Act>,
}

/// A fuse or a wire.
#[derive(Clone, Debug)]
pub struct Line {
    pub points: Vec<Vec2>,
    /// How fast it burns, in m/s.
    pub speed: f32,
    /// A wire stays and glows behind its spark. A fuse is gone.
    pub wire: bool,
    /// How far it burned, in meters, once it is lit.
    pub burnt: Option<f32>,
}

impl Line {
    pub fn length(&self) -> f32 {
        self.points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum()
    }

    /// Splits it `along` meters from its start.
    pub fn split(&self, along: f32) -> (Vec<Vec2>, Vec<Vec2>) {
        let mut left = along;
        for (k, pair) in self.points.windows(2).enumerate() {
            let length = pair[0].distance(pair[1]);
            if left < length {
                let at = pair[0].lerp(pair[1], left / length);
                let mut first = self.points[..=k].to_vec();
                first.push(at);
                let mut second = vec![at];
                second.extend(&self.points[k + 1..]);
                return (first, second);
            }
            left -= length;
        }
        (self.points.clone(), Vec::new())
    }
}

/// How something for show looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Lamp,
    Scissors,
    Button,
    /// Points along x.
    Cannon,
    Bell,
    Spikes,
    /// By half the distance between its ends and its radius.
    Belt(f32, f32),
    /// Over a bucket: half its width, and how far its middle is below.
    Handle(f32, f32),
    Dynamite,
    Anvil,
    /// The handle of a detonator.
    Plunger,
    Balloon(f32),
    /// The glint on a balloon.
    Glint(f32),
    Rocket,
    Crate(f32),
    /// The dots of a domino.
    Dots(u8),
    /// A plank that bounces, by half its length.
    Springs(f32),
}

/// Something for show, on a body or on the wall behind.
#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub look: Look,
    pub body: Option<usize>,
    /// From the middle of the body, if it is on one.
    pub at: Vec2,
    pub angle: f32,
    /// Seconds since it was switched on.
    pub on: Option<f32>,
}

/// A spark, for show.
#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub at: Vec2,
    pub velocity: Vec2,
    pub age: f32,
    pub life: f32,
    /// As 0xRRGGBB.
    pub color: u32,
    /// In meters.
    pub size: f32,
    /// How much of gravity it feels.
    pub weight: f32,
}

/// From the hottest.
const FIRE: [u32; 4] = [0xff_f3_b0, 0xff_c8_57, 0xff_8a_3d, 0xe8_4a_3a];
const PARTY: [u32; 6] = [
    0x5b_9d_ff, 0xff_7a_6b, 0xff_c8_57, 0x4f_d1_a5, 0xb9_8c_ff, 0x5f_d4_f0,
];
/// More sparks than this would show no better.
const MOST_SPARKS: usize = 900;
/// How hard a rocket pushes, in m/s².
const THRUST: f32 = 15.0;

#[derive(Clone, Copy, Debug)]
pub struct Rocket {
    pub body: usize,
    /// Where it bursts.
    pub target: Vec2,
    /// In m/s, once it is lit.
    pub speed: Option<f32>,
}

#[derive(Clone, Debug)]
struct Watch {
    cue: Cue,
    /// Seconds since what it waits for happened.
    since: Option<f32>,
    done: bool,
    /// For cues that count turns: the last angle, and all of them together.
    angle: Option<f32>,
    turned: f32,
}

/// A blast that the scene must see to.
pub struct Boom {
    pub at: Vec3,
    pub charge: f32,
}

#[derive(Clone, Debug)]
pub struct Works {
    watches: Vec<Watch>,
    pub lines: Vec<Line>,
    pub props: Vec<Prop>,
    pub rockets: Vec<Rocket>,
    pub sparks: Vec<Spark>,
    /// Which bodies are out of the scene.
    pub gone: Vec<usize>,
    /// Seconds since a belt started, by the body, and how fast it runs.
    pub belts: Vec<(usize, f32, f32)>,
    /// In m/s², downward.
    gravity: f32,
    dice: Dice,
}

impl Works {
    pub fn new(
        cues: Vec<Cue>,
        lines: Vec<Line>,
        props: Vec<Prop>,
        rockets: Vec<Rocket>,
        gone: Vec<usize>,
    ) -> Self {
        let watches = cues.into_iter().map(|cue| Watch {
            cue,
            since: None,
            done: false,
            angle: None,
            turned: 0.0,
        });
        Self {
            watches: watches.collect(),
            lines,
            props,
            rockets,
            sparks: Vec::new(),
            gone,
            belts: Vec::new(),
            gravity: 0.0,
            dice: Dice(0x51_7C_C1_B7),
        }
    }

    /// Whether each cue has acted, in order.
    pub fn progress(&self) -> impl Iterator<Item = bool> {
        self.watches.iter().map(|watch| watch.done)
    }

    pub fn shown(&self, body: usize) -> bool {
        !self.gone.contains(&body)
    }

    /// Moves everything on after a step of the engine.
    pub fn step(
        &mut self,
        world: &mut dyn World,
        bodies: &[Body],
        dt: f32,
        gravity: f32,
    ) -> Vec<Boom> {
        self.gravity = gravity;
        self.burn(dt);
        self.fly(world, dt);
        for prop in &mut self.props {
            if let Some(on) = &mut prop.on {
                *on += dt;
            }
        }
        for (_, _, run) in &mut self.belts {
            *run += dt;
        }
        for spark in &mut self.sparks {
            spark.age += dt;
            spark.velocity.y -= gravity * spark.weight * dt;
            spark.velocity *= 1.0 - (1.2 * dt).min(1.0);
            spark.at += spark.velocity * dt;
        }
        self.sparks.retain(|spark| spark.age < spark.life);

        let mut booms = Vec::new();
        for k in 0..self.watches.len() {
            if self.watches[k].done {
                continue;
            }
            let due = |cue: usize| self.watches[cue].done;
            let due = self.watches[k].cue.after.is_none_or(due);
            if self.watches[k].since.is_none() && due && self.happened(k, world) {
                self.watches[k].since = Some(0.0);
            }
            let watch = &mut self.watches[k];
            let Some(since) = &mut watch.since else {
                continue;
            };
            if *since < watch.cue.wait {
                *since += dt;
                continue;
            }
            watch.done = true;
            for act in watch.cue.acts.clone() {
                self.act(act, world, bodies, &mut booms);
            }
        }
        booms
    }

    fn happened(&mut self, k: usize, world: &dyn World) -> bool {
        match &self.watches[k].cue.when {
            When::Start => true,
            When::Reaches(bodies, [low, high]) => bodies.iter().any(|&body| {
                let at = world.pose(body).0.truncate();
                !self.gone.contains(&body) && at.cmpge(*low).all() && at.cmple(*high).all()
            }),
            &When::Turns(body, by) => {
                let turn = world.pose(body).1;
                let angle = 2.0 * turn.z.atan2(turn.w);
                let watch = &mut self.watches[k];
                if let Some(last) = watch.angle.replace(angle) {
                    let step = angle - last;
                    // The short way round.
                    let round = std::f32::consts::TAU;
                    watch.turned += step - (step / round).round() * round;
                }
                watch.turned.abs() > by
            }
            &When::Burnt(line) => {
                let line = &self.lines[line];
                line.burnt.is_some_and(|burnt| burnt >= line.length())
            }
            &When::Done(cue) => self.watches[cue].done,
        }
    }

    fn act(&mut self, act: Act, world: &mut dyn World, bodies: &[Body], booms: &mut Vec<Boom>) {
        let middle = |world: &dyn World, body: usize| world.pose(body).0.truncate();
        match act {
            Act::Release(joint) => world.hold(joint, 0.0),
            Act::Run(body, speed) => {
                world.run(body, speed);
                self.belts.push((body, speed, 0.0));
            }
            Act::Cut(joint) => world.cut(joint),
            Act::Fire(body, velocity) => {
                self.gone.retain(|gone| *gone != body);
                world.show(body, true);
                world.push(body, velocity.extend(0.0));
                let at = middle(world, body);
                for _ in 0..46 {
                    let speed = velocity * self.dice.unit() * 0.5
                        + Vec2::new(self.dice.spread(1.6), self.dice.spread(1.6));
                    let color = self.flame();
                    self.spark(at, speed, 0.55, color, 0.0);
                }
            }
            Act::Toss(body, to, time) => {
                // The same arc under any gravity.
                let time = time * (9.8 / self.gravity.max(0.5)).sqrt();
                let way = to - middle(world, body);
                let velocity = way / time + Vec2::Y * self.gravity * time / 2.0;
                world.push(body, velocity.extend(0.0));
            }
            Act::Pop(body) => {
                if self.gone.contains(&body) {
                    return;
                }
                let color = PARTY[bodies[body].color as usize % PARTY.len()];
                let at = middle(world, body);
                for k in 0..18 {
                    let out = Vec2::from_angle(k as f32 / 18.0 * std::f32::consts::TAU);
                    self.spark(at + out * 0.2, out * 3.0, 0.5, color, 0.6);
                }
                self.hide(world, body);
            }
            Act::Light(line) => self.lines[line].burnt = Some(0.0),
            Act::Switch(prop) => self.props[prop].on = Some(0.0),
            Act::Boom(body, charge) => {
                let at = middle(world, body);
                self.hide(world, body);
                for _ in 0..150 {
                    let out = Vec2::from_angle(self.dice.unit() * std::f32::consts::TAU);
                    let speed = out * self.dice.unit().sqrt() * 11.0 + Vec2::Y * 3.0;
                    let color = self.flame();
                    self.spark(at, speed, 1.0, color, 0.5);
                }
                booms.push(Boom {
                    at: at.extend(0.0),
                    charge,
                });
            }
            Act::Launch(rocket) => self.rockets[rocket].speed = Some(0.0),
        }
    }

    fn hide(&mut self, world: &mut dyn World, body: usize) {
        if self.shown(body) {
            self.gone.push(body);
            world.show(body, false);
        }
    }

    fn flame(&mut self) -> u32 {
        FIRE[(self.dice.unit() * FIRE.len() as f32) as usize]
    }

    /// `life` is the longest a spark lasts, and `weight` how much of gravity it feels.
    fn spark(&mut self, at: Vec2, velocity: Vec2, life: f32, color: u32, weight: f32) {
        if self.sparks.len() < MOST_SPARKS {
            let life = life * (0.5 + 0.5 * self.dice.unit());
            let size = 0.035 + 0.045 * self.dice.unit();
            self.sparks.push(Spark {
                at,
                velocity,
                age: 0.0,
                life,
                color,
                size,
                weight,
            });
        }
    }

    fn burn(&mut self, dt: f32) {
        for k in 0..self.lines.len() {
            let line = &mut self.lines[k];
            let length = line.length();
            let speed = line.speed;
            let Some(burnt) = &mut line.burnt else {
                continue;
            };
            if *burnt >= length {
                continue;
            }
            *burnt += speed * dt;
            let burnt = *burnt;
            let tip = self.lines[k].split(burnt).1.first().copied();
            if let Some(tip) = tip {
                for _ in 0..2 {
                    let out = Vec2::from_angle(self.dice.unit() * std::f32::consts::TAU);
                    let speed = out * (0.6 + 1.6 * self.dice.unit());
                    let color = self.flame();
                    self.spark(tip, speed, 0.3, color, 0.4);
                }
            }
        }
    }

    fn fly(&mut self, world: &mut dyn World, dt: f32) {
        for k in 0..self.rockets.len() {
            let Rocket {
                body,
                target,
                speed,
            } = self.rockets[k];
            let Some(speed) = speed.filter(|_| self.shown(body)) else {
                continue;
            };
            let speed = speed + THRUST * dt;
            self.rockets[k].speed = Some(speed);
            // It leaves upright and leans over toward its target. No engine has a say in it, so
            // it always gets there.
            let (at, turn) = world.pose(body);
            let at = at.truncate();
            let ahead = (turn * Vec3::Y).truncate();
            let way = target - at;
            let lean = (speed / 4.0).min(1.0) * 6.0 * dt;
            let ahead = ahead.lerp(way.normalize_or(Vec2::Y), lean).normalize();
            let next = at + ahead * speed * dt;
            let turn = Quat::from_rotation_z(ahead.to_angle() - std::f32::consts::FRAC_PI_2);
            world.place(body, next.extend(0.0), turn);
            world.push(body, (ahead * speed).extend(0.0));
            for _ in 0..3 {
                let speed =
                    -ahead * (2.0 + 2.0 * self.dice.unit()) + ahead.perp() * self.dice.spread(0.5);
                let color = self.flame();
                self.spark(next - ahead * 0.4, speed, 0.45, color, 0.0);
            }
            if way.length() < speed * dt + 0.15 || way.y < 0.0 {
                self.hide(world, body);
                self.burst(next, k);
            }
        }
    }

    /// Two rings and a scatter of sparks, in colors of their own.
    fn burst(&mut self, at: Vec2, k: usize) {
        let count = 150;
        for spark in 0..count {
            let (speed, color) = match spark % 5 {
                0 => (3.2, PARTY[(k + 2) % PARTY.len()]),
                1 => (8.5 * self.dice.unit(), 0xff_ff_ff),
                _ => (7.0, PARTY[k % PARTY.len()]),
            };
            let out = Vec2::from_angle(spark as f32 * 2.4);
            let speed = out * speed * (0.85 + 0.15 * self.dice.unit());
            self.spark(at, speed, 2.2, color, 0.22);
        }
    }
}
