//! Machines that wreck a car while it stands there: a fist and a mallet on wheels, a wrecking
//! ball on a crane, a cannon, a crane that drops the car, a press, a winch, and a crane that
//! stacks cars. And the drivers of a pile-up, who do it themselves.

use std::f32::consts::{PI, TAU};

use bevy::math::{Quat, Vec3, vec3};

use super::plan::LOW;
use crate::crumple::car::{Car, Tow};

fn turned(way: Vec3) -> f32 {
    way.x.atan2(way.z)
}

fn ease(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

/// The nearest way around from one angle to another.
fn around(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Something heavy that the player sets on the car. The car pushes back.
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub body: usize,
    pub at: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    /// In kilograms. Nothing stops it while it is not loose.
    pub mass: f32,
    pub loose: bool,
}

/// Where the player wants it to hit, and which way that pushes, level.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub at: Vec3,
    pub way: Vec3,
}

impl Aim {
    /// From the way the eye looks and where on the car that is: about square to its side.
    pub fn new(at: Vec3, along: Vec3, car: &Car) -> Self {
        let off = car.turn.inverse() * (at - car.at) / car.make.figures().size;
        let side = if off.x.abs() > off.z.abs() {
            Vec3::X * off.x.signum()
        } else {
            Vec3::Z * off.z.signum()
        };
        let square = -(car.turn * side).with_y(0.0).normalize_or(Vec3::Z);
        let eye = along.with_y(0.0).normalize_or(square);
        Self {
            at,
            way: (square * 0.7 + eye * 0.3).normalize_or(square),
        }
    }
}

/// What rolls to its place around the car, out of its way.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: (f32, f32, f32),
    to: (f32, f32, f32),
    facing: (f32, f32),
    middle: Vec3,
    share: f32,
    time: f32,
}

impl Glide {
    fn new(from: Vec3, facing: f32, to: Vec3, faces: f32, middle: Vec3) -> Self {
        let round = |at: Vec3| {
            let off = at - middle;
            (turned(off), off.with_y(0.0).length(), at.y)
        };
        let (from, mut to) = (round(from), round(to));
        let by = around(from.0, to.0);
        to.0 = from.0 + by;
        Self {
            from,
            to,
            facing: (facing, facing + around(facing, faces)),
            middle: middle.with_y(0.0),
            share: 0.0,
            time: 0.22 + 0.45 * by.abs() + 0.12 * (from.1 - to.1).abs(),
        }
    }

    /// Where it is after `dt` more seconds, which way it faces, and whether it arrived.
    fn go(&mut self, dt: f32) -> (Vec3, f32, bool) {
        self.share = (self.share + dt / self.time).min(1.0);
        let share = self.share * self.share * (3.0 - 2.0 * self.share);
        let angle = ease(self.from.0, self.to.0, share);
        // Wide around the corners of the car.
        let out = (share * PI).sin() * (self.to.0 - self.from.0).abs() * 0.7;
        let far = ease(self.from.1, self.to.1, share) + out;
        let at = self.middle
            + vec3(angle.sin() * far, 0.0, angle.cos() * far)
            + Vec3::Y * ease(self.from.2, self.to.2, share);
        let faces = ease(self.facing.0, self.facing.1, share);
        (at, faces, self.share >= 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Fist,
    Mallet,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Rest,
    Roll(Glide),
    Strike,
    Back,
}

/// A stand on wheels with a fist that shoots out, or a mallet that comes down.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub tool: Tool,
    pub head: Mover,
    pub stand: usize,
    /// Where the stand is, with the height of its arm, and which way it faces.
    foot: Vec3,
    faces: f32,
    phase: Phase,
    /// How far the fist is out, in meters, or how far up the mallet is, in radians, and how fast
    /// that changes.
    out: f32,
    pace: f32,
    /// It touched the car in this strike.
    met: bool,
    pub power: usize,
}

/// How far from what it hits the stand stops, and how long the arm of a mallet is.
const REACH: f32 = 3.4;
const ARM: f32 = 3.0;
/// How far the fist is out at rest, and how far past its mark it goes.
const HOME: f32 = 0.95;
const THROUGH: f32 = 0.75;
/// How far up a mallet rests, and how far down it goes.
const RAISED: f32 = 1.45;
const DOWN: f32 = -0.2;
/// Mass and speed for each strength.
const FIST: [(f32, f32); 3] = [(250.0, 9.0), (500.0, 13.0), (900.0, 19.0)];
const MALLET: [(f32, f32); 3] = [(200.0, 9.0), (450.0, 13.0), (900.0, 17.0)];
const BALL: [(f32, f32); 3] = [(2_200.0, 0.6), (2_200.0, 1.0), (2_200.0, 1.45)];
/// The radius of what they hit with.
pub const GLOVE: f32 = 0.3;
pub const HEAD: Vec3 = vec3(0.17, 0.32, 0.17);

impl Arm {
    pub fn new(tool: Tool, head: usize, stand: usize) -> Self {
        let mut arm = Self {
            tool,
            head: Mover {
                body: head,
                at: Vec3::ZERO,
                turn: Quat::IDENTITY,
                velocity: Vec3::ZERO,
                mass: 1.0,
                loose: false,
            },
            stand,
            foot: vec3(4.2, 0.95, 1.0),
            faces: -PI / 2.0,
            phase: Phase::Rest,
            out: if tool == Tool::Fist { HOME } else { RAISED },
            pace: 0.0,
            met: false,
            power: 1,
        };
        arm.pose();
        arm
    }

    fn way(&self) -> Vec3 {
        vec3(self.faces.sin(), 0.0, self.faces.cos())
    }

    /// Where the stand is and how it is turned.
    pub fn place(&self) -> (Vec3, Quat) {
        (self.foot, Quat::from_rotation_y(self.faces))
    }

    /// Puts the head where the arm holds it. Gives which way it goes.
    fn pose(&mut self) -> Vec3 {
        let way = self.way();
        match self.tool {
            Tool::Fist => {
                self.head.at = self.foot + way * self.out;
                self.head.turn = Quat::from_rotation_y(self.faces);
                way
            }
            Tool::Mallet => {
                let (sin, cos) = self.out.sin_cos();
                self.head.at = self.foot + (way * cos + Vec3::Y * sin) * ARM;
                self.head.turn =
                    Quat::from_rotation_y(self.faces) * Quat::from_rotation_x(-self.out);
                // Down is where `out` gets less.
                way * sin - Vec3::Y * cos
            }
        }
    }

    pub fn strike(&mut self, aim: Aim, middle: Vec3) {
        if !matches!(self.phase, Phase::Rest) {
            return;
        }
        let (reach, high) = match self.tool {
            Tool::Fist => (REACH, aim.at.y.clamp(GLOVE + 0.08, 1.9)),
            Tool::Mallet => (ARM, aim.at.y.clamp(0.45, 1.9) + 0.25),
        };
        let to = (aim.at - aim.way * reach).with_y(high);
        self.phase = Phase::Roll(Glide::new(
            self.foot,
            self.faces,
            to,
            turned(aim.way),
            middle,
        ));
    }

    /// Whether it is on its way to the car, or in it.
    pub fn strikes(&self) -> bool {
        matches!(self.phase, Phase::Strike)
    }

    fn step(&mut self, dt: f32) {
        self.head.loose = false;
        let mut pace = 0.0;
        match &mut self.phase {
            Phase::Rest => {}
            Phase::Roll(glide) => {
                let (at, faces, there) = glide.go(dt);
                (self.foot, self.faces) = (at, faces);
                if there {
                    self.phase = Phase::Strike;
                    (self.pace, self.met) = (0.0, false);
                }
            }
            Phase::Strike => {
                let table = if self.tool == Tool::Fist {
                    FIST
                } else {
                    MALLET
                };
                let (mass, fast) = table[self.power];
                self.head.mass = mass;
                self.head.loose = true;
                if !self.met {
                    // Up to speed within a meter or so.
                    self.pace = (self.pace + fast * fast / 1.8 * dt).min(fast);
                }
                let done = match self.tool {
                    Tool::Fist => self.out > REACH + THROUGH,
                    Tool::Mallet => self.out < DOWN,
                };
                if done || self.met && self.pace < 0.8 {
                    self.phase = Phase::Back;
                }
                pace = self.pace;
            }
            Phase::Back => {
                let (home, fast) = match self.tool {
                    Tool::Fist => (HOME, 2.6),
                    Tool::Mallet => (RAISED, 0.9),
                };
                let by = (home - self.out).clamp(-fast * dt, fast * dt);
                self.out += by;
                if (home - self.out).abs() < 1e-3 {
                    self.phase = Phase::Rest;
                }
            }
        }
        self.head.velocity = self.pose() * pace;
    }

    /// Takes over what the car did to it.
    fn after(&mut self, at: Vec3, velocity: Vec3, touched: bool, dt: f32) {
        if !self.strikes() {
            return;
        }
        let way = self.pose();
        self.met |= touched;
        self.pace = velocity.dot(way).max(0.0);
        match self.tool {
            Tool::Fist => self.out += (at - self.head.at).dot(way).max(0.0),
            Tool::Mallet => {
                if self.met {
                    self.pace += 9.81 * self.out.cos().max(0.0) * dt;
                }
                self.out -= (at - self.head.at).dot(way).max(0.0) / ARM;
            }
        }
        self.pose();
    }
}

/// How long the rope of the wrecking ball is, and how large it is.
const ROPE: f32 = 7.5;
pub const BALL_SIZE: f32 = 0.5;

#[derive(Clone, Copy, Debug)]
enum Swing {
    Free,
    /// By a finger, to there.
    Held(Vec3),
    /// By the crane, which then lets go.
    Hauled(Glide),
}

/// A wrecking ball on a rope.
#[derive(Clone, Copy, Debug)]
pub struct Crane {
    pub ball: Mover,
    /// What the rope hangs on, and its body.
    pub hook: Vec3,
    pub block: usize,
    swing: Swing,
    /// How far back the crane pulls it.
    pub power: usize,
}

impl Crane {
    pub fn new(ball: usize, block: usize) -> Self {
        let hook = vec3(2.0, ROPE + 0.95, 0.2);
        Self {
            ball: Mover {
                body: ball,
                at: hook - Vec3::Y * ROPE,
                turn: Quat::IDENTITY,
                velocity: Vec3::ZERO,
                mass: BALL[0].0,
                loose: true,
            },
            hook,
            block,
            swing: Swing::Free,
            power: 1,
        }
    }

    pub fn strike(&mut self, aim: Aim, middle: Vec3) {
        // It hangs right at its mark when it is at rest.
        let rest = aim.at - aim.way * (BALL_SIZE * 0.8);
        let hook = rest.with_y(rest.y.clamp(BALL_SIZE + 0.08, 1.6) + ROPE);
        let from = self.hook;
        self.swing = Swing::Hauled(Glide::new(
            from,
            turned(
                -(self.ball.at - self.hook)
                    .with_y(0.0)
                    .normalize_or(-aim.way),
            ),
            hook,
            turned(aim.way),
            middle,
        ));
    }

    pub fn hold(&mut self, at: Option<Vec3>) {
        self.swing = match at {
            Some(at) => Swing::Held(at),
            None => Swing::Free,
        };
    }

    fn step(&mut self, dt: f32, gravity: f32) {
        let ball = &mut self.ball;
        ball.loose = false;
        match &mut self.swing {
            Swing::Free => {
                ball.loose = true;
                ball.velocity.y -= gravity * dt;
                // It comes to rest once it hardly swings.
                let drag =
                    if ball.velocity.length() < 0.5 && (ball.at.y - self.hook.y) < -ROPE * 0.995 {
                        1.5
                    } else {
                        0.06
                    };
                ball.velocity *= 1.0 - drag * dt;
            }
            Swing::Held(to) => {
                let mut off = *to - self.hook;
                // Never above the hook, and never with a slack rope.
                off.y = off.y.min(-0.15 * ROPE);
                let to = self.hook + off.normalize_or(Vec3::NEG_Y) * ROPE;
                let to = to.with_y(to.y.max(BALL_SIZE + 0.05));
                let step = (to - ball.at).clamp_length_max(14.0 * dt);
                ball.velocity = step / dt;
            }
            Swing::Hauled(glide) => {
                let (hook, faces, there) = glide.go(dt);
                self.hook = hook;
                // Up first, so that it clears the car.
                let (_, angle) = BALL[self.power];
                let (sin, cos) = angle.sin_cos();
                let way = vec3(faces.sin(), 0.0, faces.cos());
                let to = hook - (way * sin + Vec3::Y * cos) * ROPE;
                let share = 1.0 - (-dt * 9.0).exp();
                let to = ball.at.lerp(to, share);
                let to = hook + (to - hook).normalize_or(Vec3::NEG_Y) * ROPE;
                ball.velocity = (to - ball.at) / dt;
                if there && ball.velocity.length() < 0.6 {
                    self.swing = Swing::Free;
                    ball.velocity = Vec3::ZERO;
                }
            }
        }
    }

    fn after(&mut self, at: Vec3, velocity: Vec3) {
        let ball = &mut self.ball;
        (ball.at, ball.velocity) = (at, velocity);
        let off = ball.at - self.hook;
        if off.length() > ROPE {
            let way = off.normalize();
            ball.at = self.hook + way * ROPE;
            let out = ball.velocity.dot(way);
            if out > 0.0 {
                ball.velocity -= way * out;
            }
        }
        if ball.at.y < BALL_SIZE {
            ball.at.y = BALL_SIZE;
            ball.velocity.y = ball.velocity.y.max(0.0);
        }
        if matches!(self.swing, Swing::Held(_)) {
            ball.velocity = Vec3::ZERO;
        }
    }
}

/// How fast its shots fly.
const SHOTS: [f32; 3] = [25.0, 42.0, 65.0];
pub const SHOT: f32 = 0.15;
/// How far from its mark it stands.
const RANGE: f32 = 6.5;

/// A cannon that rolls around the car.
#[derive(Clone, Copy, Debug)]
pub struct Cannon {
    pub body: usize,
    foot: Vec3,
    faces: f32,
    lift: f32,
    roll: Option<(Glide, Aim)>,
    pub power: usize,
}

impl Cannon {
    pub fn new(body: usize) -> Self {
        Self {
            body,
            foot: vec3(4.6, 0.75, 5.0),
            faces: PI * 1.24,
            lift: 0.05,
            roll: None,
            power: 1,
        }
    }

    pub fn place(&self) -> (Vec3, Quat) {
        (
            self.foot,
            Quat::from_rotation_y(self.faces) * Quat::from_rotation_x(-self.lift),
        )
    }

    pub fn strike(&mut self, aim: Aim, middle: Vec3) {
        if self.roll.is_none() {
            let to = (aim.at - aim.way * RANGE).with_y(self.foot.y);
            let faces = turned(aim.way);
            let glide = Glide::new(self.foot, self.faces, to, faces, middle);
            self.roll = Some((glide, aim));
        }
    }

    /// Goes on, and gives where a shot leaves it and how fast.
    fn step(&mut self, dt: f32, gravity: f32) -> Option<(Vec3, Vec3)> {
        let (glide, aim) = self.roll.as_mut()?;
        let (at, faces, there) = glide.go(dt);
        let aim = *aim;
        (self.foot, self.faces) = (at, faces);
        let fast = SHOTS[self.power];
        let off = aim.at - self.foot;
        let far = off.with_y(0.0).length();
        let falls = gravity * (far / fast).powi(2) / 2.0;
        let lift = ((off.y + falls) / far).atan();
        self.lift = ease(self.lift, lift, 1.0 - (-dt * 12.0).exp());
        if !there || (self.lift - lift).abs() > 0.004 {
            return None;
        }
        self.roll = None;
        let way = self.place().1 * Vec3::Z;
        Some((self.foot + way * 1.25, way * fast))
    }
}

/// How high the car hangs over whatever it falls on, and how it can be turned.
pub const HEIGHTS: [f32; 3] = [3.0, 6.0, 12.0];
pub const TILTS: [&str; 4] = ["Wheels down", "Nose down", "On its side", "Upside down"];

/// A crane that lifts the car and lets go of it.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub magnet: usize,
    pub high: usize,
    pub tilt: usize,
    pub holds: bool,
    /// It lets go as soon as the car hangs where it should.
    pub lets: bool,
    /// Where the magnet is.
    at: Vec3,
}

impl Drop {
    pub fn new(magnet: usize) -> Self {
        Self {
            magnet,
            high: 1,
            tilt: 0,
            holds: true,
            lets: false,
            at: Vec3::Y * 12.0,
        }
    }

    fn step(&mut self, car: &mut Car, dt: f32, first: bool) {
        let size = car.make.figures().size;
        let half = size.with_y(size.y / 2.0);
        let middle = |car: &Car| car.at + car.turn * Vec3::Y * half.y;
        let top = |car: &Car| {
            let turn = bevy::math::Mat3::from_quat(car.turn);
            let up = turn.x_axis.y.abs() * half.x
                + turn.y_axis.y.abs() * half.y
                + turn.z_axis.y.abs() * half.z;
            (middle(car) + Vec3::Y * up, up)
        };
        if !self.holds {
            let away = self.at.with_y(HEIGHTS[self.high] + 4.5);
            self.at += (away - self.at) * (1.0 - (-dt * 1.5).exp());
            return;
        }
        // Not quite straight, for nothing falls that way.
        let turn = match self.tilt {
            0 => Quat::from_rotation_z(0.05) * Quat::from_rotation_x(0.04),
            1 => Quat::from_rotation_x(1.2) * Quat::from_rotation_z(0.06),
            2 => Quat::from_rotation_x(0.05) * Quat::from_rotation_z(1.35),
            _ => Quat::from_rotation_x(0.08) * Quat::from_rotation_z(PI - 0.1),
        };
        let (goal, share) = (turn, if first { 1.0 } else { 1.0 - (-dt * 3.5).exp() });
        let turn = car.turn.slerp(goal, share).normalize();
        let now = middle(car);
        car.turn = car.turn.normalize();
        let (_, up) = top(car);
        let to = vec3(0.0, HEIGHTS[self.high] + up, 0.2);
        if self.lets && to.distance(now) < 0.05 && goal.angle_between(car.turn) < 0.03 {
            (self.holds, self.lets) = (false, false);
            car.wake();
            return;
        }
        let there = to.distance(now) < 0.002 && goal.angle_between(car.turn) < 0.002;
        if there && !first && car.asleep {
            return;
        }
        let by = (to - now) * share;
        let by = if first {
            by
        } else {
            by.clamp_length_max(9.0 * dt)
        };
        car.carry(now + by - turn * Vec3::Y * half.y, turn);
        car.asleep = true;
        self.at = top(car).0 + Vec3::Y * 0.12;
    }
}

/// How fast the plate of the press comes down, in m/s, and half of how thick it is.
const PLATE: f32 = 0.42;
const PLATE_HALF: f32 = 0.35;

/// A press that comes down on the car.
#[derive(Clone, Copy, Debug)]
pub struct Press {
    pub plate: usize,
    pub from: Vec3,
    pub presses: bool,
    lifts: bool,
    pub down: f32,
}

impl Press {
    pub fn new(plate: usize, from: Vec3) -> Self {
        Self {
            plate,
            from,
            presses: false,
            lifts: false,
            down: 0.0,
        }
    }

    /// How fast the plate goes up, in m/s.
    pub fn pace(&self) -> f32 {
        match (self.presses, self.lifts) {
            (false, _) => 0.0,
            (true, false) => -PLATE,
            (true, true) => 2.0 * PLATE,
        }
    }

    fn after(&mut self, dt: f32) {
        let most = self.from.y - PLATE_HALF - LOW;
        self.down = (self.down - self.pace() * dt).clamp(0.0, most);
        // Once it is all the way down it goes back up, to show what it did.
        self.lifts |= self.down >= most;
        if self.lifts && self.down <= 0.0 {
            (self.presses, self.lifts) = (false, false);
        }
    }

    pub fn place(&self) -> Vec3 {
        self.from - Vec3::Y * self.down
    }
}

/// How hard a winch pulls, in tonnes, and that in newtons.
pub const TONNES: [f32; 3] = [1.0, 5.0, 30.0];
const TONNE: f32 = 9_810.0;
/// How far from the car it stands, how fast it reels in, in m/s, and how long it takes to pull
/// as hard as it can.
const AWAY: f32 = 6.5;
const REEL: f32 = 0.9;
const RAMP: f32 = 2.4;

#[derive(Clone, Copy, Debug)]
enum Haul {
    Rest,
    Roll(Glide, Aim),
    /// The hook flies to the car, or back again.
    Throw(f32, Vec3),
    Pull(f32),
    Back(f32, Vec3),
}

/// A winch on wheels that hooks on to the car, which is clamped to the ground, and pulls.
#[derive(Clone, Copy, Debug)]
pub struct Winch {
    pub stand: usize,
    foot: Vec3,
    faces: f32,
    haul: Haul,
    /// Where the hook is.
    pub hook: Vec3,
    pub power: usize,
    /// How hard it pulls, in newtons, and the hardest that it did.
    pub pull: f32,
    pub peak: f32,
}

impl Winch {
    pub fn new(stand: usize) -> Self {
        let mut winch = Self {
            stand,
            foot: vec3(6.6, 0.95, 1.6),
            faces: -PI / 2.0,
            haul: Haul::Rest,
            hook: Vec3::ZERO,
            power: 1,
            pull: 0.0,
            peak: 0.0,
        };
        winch.hook = winch.drum();
        winch
    }

    pub fn place(&self) -> (Vec3, Quat) {
        (self.foot, Quat::from_rotation_y(self.faces))
    }

    /// Where the cable leaves it.
    pub fn drum(&self) -> Vec3 {
        self.foot + self.place().1 * vec3(0.0, 0.0, 0.42)
    }

    pub fn strike(&mut self, aim: Aim, middle: Vec3) {
        if matches!(self.haul, Haul::Rest) {
            let to = (aim.at - aim.way * AWAY).with_y(self.foot.y);
            let faces = turned(aim.way);
            let glide = Glide::new(self.foot, self.faces, to, faces, middle);
            self.haul = Haul::Roll(glide, aim);
            self.peak = 0.0;
        }
    }

    pub fn pulls(&self) -> bool {
        matches!(self.haul, Haul::Pull(_))
    }

    pub fn rests(&self) -> bool {
        matches!(self.haul, Haul::Rest | Haul::Back(..))
    }

    /// Whether it pulls as hard as it can, and the car holds.
    pub fn stalls(&self) -> bool {
        matches!(self.haul, Haul::Pull(time) if time > RAMP + 1.2)
            && self.pull > TONNES[self.power] * TONNE * 0.96
    }

    pub fn let_go(&mut self) {
        if self.pulls() {
            self.haul = Haul::Back(0.0, self.hook);
        }
    }

    fn step(&mut self, car: &mut Car, dt: f32) {
        /// How long the hook takes to the car.
        const FLIES: f32 = 0.4;
        let drum = self.drum();
        match &mut self.haul {
            Haul::Rest => self.hook = drum,
            Haul::Roll(glide, aim) => {
                let (at, faces, there) = glide.go(dt);
                let aim = *aim;
                (self.foot, self.faces) = (at, faces);
                self.hook = self.drum();
                if there {
                    self.haul = Haul::Throw(0.0, aim.at);
                }
            }
            Haul::Throw(time, to) => {
                *time += dt / FLIES;
                let share = time.min(1.0);
                let to = *to;
                self.hook = drum.lerp(to, share) + Vec3::Y * (share * PI).sin() * 0.7;
                if share >= 1.0 {
                    car.wake();
                    car.tow = Some(Tow {
                        nodes: car.grab(to),
                        to: drum,
                        long: 0.0,
                        most: 0.0,
                        pull: 0.0,
                    });
                    self.hook = car.hook().unwrap_or(to);
                    if let Some(tow) = &mut car.tow {
                        tow.long = self.hook.distance(drum);
                    }
                    self.haul = Haul::Pull(0.0);
                }
            }
            Haul::Pull(time) => {
                *time += dt;
                let share = (*time / RAMP).min(1.0);
                self.hook = car.hook().unwrap_or(self.hook);
                if let Some(tow) = &mut car.tow {
                    tow.most = TONNES[self.power] * TONNE * share;
                    self.pull = tow.pull;
                    self.peak = self.peak.max(self.pull);
                    // It stalls once it pulls as hard as it can.
                    if tow.pull < tow.most * 0.97 {
                        tow.long = (tow.long - REEL * dt).max(0.0);
                    }
                    if self.hook.distance(drum) < 1.5 {
                        self.haul = Haul::Back(0.0, self.hook);
                    }
                }
            }
            Haul::Back(time, from) => {
                car.tow = None;
                self.pull = 0.0;
                *time += dt / FLIES / 1.5;
                self.hook = from.lerp(drum, time.min(1.0));
                if *time >= 1.0 {
                    self.haul = Haul::Rest;
                }
            }
        }
    }
}

/// Where the cars of the stack go, how high the weight hangs over that, and half its size.
pub const HANGS: f32 = 10.6;
pub const WEIGHT: Vec3 = vec3(0.95, 0.45, 2.0);

#[derive(Clone, Copy, Debug)]
enum Load {
    Hangs,
    Falls,
    Rises,
}

/// A crane that puts cars on top of each other, and a weight that comes down on them.
#[derive(Clone, Copy, Debug)]
pub struct Stack {
    pub magnet: usize,
    /// Which car it carries, how long it has, and from where.
    carries: Option<(usize, f32, Vec3, Quat)>,
    /// How many of the cars are on the stack or on their way.
    pub count: usize,
    pub weight: Mover,
    load: Load,
    at: Vec3,
}

impl Stack {
    pub fn new(magnet: usize, weight: usize) -> Self {
        Self {
            magnet,
            carries: None,
            count: 1,
            weight: Mover {
                body: weight,
                at: Vec3::Y * HANGS,
                turn: Quat::IDENTITY,
                velocity: Vec3::ZERO,
                mass: 20_000.0,
                loose: false,
            },
            load: Load::Hangs,
            at: vec3(3.4, HANGS, 0.0),
        }
    }

    pub fn hangs(&self) -> bool {
        matches!(self.load, Load::Hangs)
    }

    /// Whether another car can go on it.
    pub fn takes(&self, cars: usize) -> bool {
        self.count < cars && self.carries.is_none() && self.hangs()
    }

    pub fn add(&mut self, cars: &[Car]) {
        if self.takes(cars.len()) {
            let car = &cars[self.count];
            self.carries = Some((self.count, 0.0, car.at, car.turn));
            self.count += 1;
        }
    }

    pub fn weigh(&mut self) {
        self.load = match self.load {
            Load::Hangs if self.carries.is_none() => Load::Falls,
            Load::Falls => Load::Rises,
            load => load,
        };
    }

    fn step(&mut self, cars: &mut [Car], dt: f32, gravity: f32) {
        /// How long the way of a car takes, in seconds.
        const LONG: f32 = 2.6;
        let weight = &mut self.weight;
        weight.loose = matches!(self.load, Load::Falls);
        match self.load {
            Load::Hangs => weight.velocity = Vec3::ZERO,
            Load::Falls => {
                // The cable brakes it, or it would hit like a bomb.
                let least = -3.2;
                weight.velocity = Vec3::Y * (weight.velocity.y - gravity * dt).max(least);
            }
            Load::Rises => weight.velocity = Vec3::Y * 2.6,
        }
        let Some((which, time, from, turn)) = &mut self.carries else {
            let away = vec3(3.4, HANGS, 0.0);
            self.at += (away - self.at) * (1.0 - (-dt * 1.8).exp());
            return;
        };
        let which = *which;
        *time += dt / LONG;
        let top = cars[..which]
            .iter()
            .map(|car| {
                let (_, high) = car.reach();
                high.y
            })
            .fold(0.0, f32::max);
        let ease = |share: f32| {
            let share = share.clamp(0.0, 1.0);
            share * share * (3.0 - 2.0 * share)
        };
        let high = top + 0.5;
        // Up first, and then over the others.
        let up = ease(*time * 2.4);
        let over = ease((*time - 0.3) / 0.6);
        let to = vec3(0.0, high, 0.0);
        let mut at = from.lerp(to, over);
        at.y = ease_between(from.y, high.max(2.4), high, up, over);
        // Every other one the other way around.
        let faces = Quat::from_rotation_y(if which % 2 == 1 { PI } else { 0.0 } + 0.02);
        let turn = turn.slerp(faces, over);
        let car = &mut cars[which];
        car.carry(at, turn);
        car.asleep = true;
        self.at = at + Vec3::Y * (car.make.figures().size.y + 0.12);
        if *time >= 1.0 {
            car.wake();
            self.carries = None;
        }
    }

    fn after(&mut self, at: Vec3, velocity: Vec3) {
        let weight = &mut self.weight;
        // Its rails keep it level and in line.
        weight.at.y = at.y.max(WEIGHT.y);
        weight.velocity = Vec3::Y * velocity.y;
        if matches!(self.load, Load::Rises) && weight.at.y >= HANGS {
            weight.at.y = HANGS;
            self.load = Load::Hangs;
        }
    }
}

/// From `from` up to `most` and then down to `to`.
fn ease_between(from: f32, most: f32, to: f32, up: f32, over: f32) -> f32 {
    ease(ease(from, most, up), to, over * over)
}

/// How fast the cars of a pile-up go, in km/h.
pub const SPEEDS: [f32; 3] = [50.0, 80.0, 120.0];
/// How many cars there are on the road at most.
pub const DRIVERS: usize = 12;

/// Drivers who see the car ahead stop too late.
#[derive(Clone, Copy, Debug)]
pub struct Rush {
    pub power: usize,
    pub gone: bool,
    /// How long each one has seen it for.
    alarm: [f32; DRIVERS],
}

impl Rush {
    pub fn new() -> Self {
        Self {
            power: 1,
            gone: false,
            alarm: [0.0; DRIVERS],
        }
    }

    pub fn go(&mut self, cars: &mut [Car]) {
        if std::mem::replace(&mut self.gone, true) {
            return;
        }
        for car in cars.iter_mut().filter(|car| (car.turn * Vec3::Z).z > 0.98) {
            car.push(car.turn * Vec3::Z * (SPEEDS[self.power] / 3.6));
        }
    }

    fn step(&mut self, cars: &mut [Car], dt: f32) {
        if !self.gone {
            return;
        }
        let fast = SPEEDS[self.power] / 3.6;
        let seen = cars.iter().map(|car| {
            let half = car.make.figures().size.z;
            (car.at, car.speed(), half)
        });
        let seen: Vec<(Vec3, f32, f32)> = seen.collect();
        for (k, car) in cars.iter_mut().enumerate() {
            let own = seen[k];
            if (car.turn * Vec3::Z).z < 0.98 && own.1 < 1.0 || car.jolt > 12.0 {
                car.stick = bevy::math::Vec2::ZERO;
                continue;
            }
            let ahead = seen.iter().enumerate().filter(|&(j, other)| {
                j != k && other.0.z > own.0.z && (other.0.x - own.0.x).abs() < 1.7
            });
            let near = ahead.min_by(|a, b| a.1.0.z.total_cmp(&b.1.0.z));
            let alarms = near.is_some_and(|(_, other)| {
                let gap = other.0.z - own.0.z - own.2 - other.2;
                other.1 < own.1 - 2.5 && gap < own.1 * 2.2
            });
            if alarms || self.alarm[k] > 0.0 {
                self.alarm[k] += dt;
            }
            // Some look at their phones.
            let late = 0.45 + 0.75 * ((k as f32 * 0.618) % 1.0);
            let pedal = if self.alarm[k] > late {
                if own.1 > 1.0 { -1.0 } else { 0.0 }
            } else {
                ((fast - own.1) * 0.4).clamp(0.0, 1.0)
            };
            car.stick = bevy::math::Vec2::new(0.0, pedal);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Toy {
    None,
    Arm(Arm),
    Crane(Crane),
    Cannon(Cannon),
    Drop(Drop),
    Press(Press),
    Winch(Winch),
    Stack(Stack),
    Rush(Rush),
}

impl Toy {
    /// Goes on before the cars do. Gives where a shot starts and how fast.
    pub fn step(&mut self, cars: &mut [Car], dt: f32, gravity: f32) -> Option<(Vec3, Vec3)> {
        match self {
            Self::Arm(arm) => arm.step(dt),
            Self::Crane(crane) => crane.step(dt, gravity),
            Self::Cannon(cannon) => return cannon.step(dt, gravity),
            Self::Drop(drop) => drop.step(&mut cars[0], dt, false),
            Self::Winch(winch) => winch.step(&mut cars[0], dt),
            Self::Stack(stack) => stack.step(cars, dt, gravity),
            Self::Rush(rush) => rush.step(cars, dt),
            Self::None | Self::Press(_) => {}
        }
        None
    }

    /// Gets the car where it starts.
    pub fn begin(&mut self, car: &mut Car) {
        match self {
            Self::Drop(drop) => drop.step(car, 0.01, true),
            Self::Winch(_) => {
                car.clamp();
            }
            _ => {}
        }
    }

    /// Where the hook of a winch is.
    pub fn hook(&self) -> Vec3 {
        match self {
            Self::Winch(winch) => winch.hook,
            _ => Vec3::ZERO,
        }
    }

    pub fn mover(&self) -> Option<&Mover> {
        match self {
            Self::Arm(arm) => Some(&arm.head),
            Self::Crane(crane) => Some(&crane.ball),
            Self::Stack(stack) => Some(&stack.weight),
            _ => None,
        }
    }

    /// Goes on after the car did, now that this left the mover at `at`, that fast.
    pub fn after(&mut self, at: Vec3, velocity: Vec3, touched: bool, dt: f32) {
        match self {
            Self::Arm(arm) => arm.after(at, velocity, touched, dt),
            Self::Crane(crane) => crane.after(at, velocity),
            Self::Press(press) => press.after(dt),
            Self::Stack(stack) => stack.after(at, velocity),
            _ => {}
        }
    }

    /// Whether the player may tap the car to hit it.
    pub fn aims(&self) -> bool {
        matches!(
            self,
            Self::Arm(_) | Self::Crane(_) | Self::Cannon(_) | Self::Winch(_)
        )
    }

    pub fn strike(&mut self, aim: Aim, middle: Vec3) {
        match self {
            Self::Arm(arm) => arm.strike(aim, middle),
            Self::Crane(crane) => crane.strike(aim, middle),
            Self::Cannon(cannon) => cannon.strike(aim, middle),
            Self::Winch(winch) => winch.strike(aim, middle),
            _ => {}
        }
    }

    /// How hard it hits, from 0 to 2, if one can choose.
    pub fn power(&mut self) -> Option<&mut usize> {
        match self {
            Self::Arm(arm) => Some(&mut arm.power),
            Self::Crane(crane) => Some(&mut crane.power),
            Self::Cannon(cannon) => Some(&mut cannon.power),
            Self::Winch(winch) => Some(&mut winch.power),
            Self::Rush(rush) => Some(&mut rush.power),
            _ => None,
        }
    }

    /// Whether it is on its way to where it will strike from.
    pub fn rolls(&self) -> bool {
        match self {
            Self::Arm(arm) => matches!(arm.phase, Phase::Roll(_)),
            Self::Crane(crane) => matches!(crane.swing, Swing::Hauled(_)),
            Self::Cannon(cannon) => cannon.roll.is_some(),
            Self::Winch(winch) => matches!(winch.haul, Haul::Roll(..) | Haul::Throw(..)),
            _ => false,
        }
    }

    /// Takes over what the player chose on another one of its kind.
    pub fn keep(&mut self, old: &Self) {
        let mut old = *old;
        if let (Some(now), Some(was)) = (self.power(), old.power()) {
            *now = *was;
        }
        if let (Self::Drop(now), Self::Drop(was)) = (self, old) {
            (now.high, now.tilt) = (was.high, was.tilt);
        }
    }

    /// Where its bodies belong now.
    pub fn places(&self) -> Vec<(usize, Vec3, Quat)> {
        match self {
            Self::None | Self::Rush(_) => Vec::new(),
            Self::Winch(winch) => {
                let (at, turn) = winch.place();
                vec![(winch.stand, at, turn)]
            }
            Self::Stack(stack) => vec![
                (stack.magnet, stack.at, Quat::IDENTITY),
                (stack.weight.body, stack.weight.at, Quat::IDENTITY),
            ],
            Self::Arm(arm) => {
                let (at, turn) = arm.place();
                vec![
                    (arm.stand, at, turn),
                    (arm.head.body, arm.head.at, arm.head.turn),
                ]
            }
            Self::Crane(crane) => {
                let ball = &crane.ball;
                let along = (crane.hook - ball.at).normalize_or(Vec3::Y);
                let turn = Quat::from_rotation_arc(Vec3::Y, along);
                vec![
                    (ball.body, ball.at, turn),
                    (crane.block, crane.hook, Quat::IDENTITY),
                ]
            }
            Self::Cannon(cannon) => {
                let (at, turn) = cannon.place();
                vec![(cannon.body, at, turn)]
            }
            Self::Drop(drop) => vec![(drop.magnet, drop.at, Quat::IDENTITY)],
            Self::Press(press) => vec![(press.plate, press.place(), Quat::IDENTITY)],
        }
    }
}
