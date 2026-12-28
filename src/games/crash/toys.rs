//! Machines that wreck a car while it stands there: a fist and a mallet on wheels, a wrecking
//! ball on a crane, a cannon, a crane that drops the car, a press, a winch, and a crane that
//! stacks cars. And the drivers of a pile-up, who do it themselves.

use std::f32::consts::{PI, TAU};

use bevy::math::{Quat, Vec3, vec3};

use super::{
    Link,
    bomb::Bomb,
    plan::LOW,
    side::{Alpine, Catapult, Chute, Lever, Ram, Shredder, Viaduct},
};
use crate::crumple::{
    car::{Car, Tow},
    make::Make,
};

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

/// Where the player wants it to hit, which way that pushes, level, and how high the car is.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub at: Vec3,
    pub way: Vec3,
    pub top: f32,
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
            top: car.reach().1.y,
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

/// Where something on wheels stands, and which way it faces.
#[derive(Clone, Copy, Debug)]
struct Post {
    foot: Vec3,
    faces: f32,
    roll: Option<Glide>,
}

impl Post {
    fn new((foot, faces): (Vec3, f32)) -> Self {
        Self {
            foot,
            faces,
            roll: None,
        }
    }

    fn turn(&self) -> Quat {
        Quat::from_rotation_y(self.faces)
    }

    fn way(&self) -> Vec3 {
        self.turn() * Vec3::Z
    }

    /// Goes on to where it belongs, around `middle` if that is on another side. Gives whether it
    /// is there.
    fn go(&mut self, (to, faces): (Vec3, f32), middle: Vec3, dt: f32) -> bool {
        /// Slower than what the car takes for a hit.
        const FAST: f32 = 2.4;
        if let Some(glide) = &mut self.roll {
            let (foot, faces, there) = glide.go(dt);
            (self.foot, self.faces) = (foot, faces);
            if there {
                self.roll = None;
            }
            return false;
        }
        let (off, by) = (to - self.foot, around(self.faces, faces));
        if off.length() < 0.006 && by.abs() < 0.006 {
            return true;
        }
        if around(turned(self.foot - middle), turned(to - middle)).abs() > 0.4 {
            self.roll = Some(Glide::new(self.foot, self.faces, to, faces, middle));
        } else {
            let share = 1.0 - (-dt * 9.0).exp();
            self.foot += (off * share).clamp_length_max(FAST * dt);
            self.faces += by * share;
        }
        false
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
    Strike,
    Back,
}

/// A stand on wheels with a fist that shoots out, or a mallet that comes down.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub tool: Tool,
    pub head: Mover,
    /// The cart, and the housing of the arm, which goes up and down on it.
    pub cart: usize,
    pub housing: usize,
    /// Where the housing is.
    post: Post,
    phase: Phase,
    /// Strikes as soon as it can.
    fires: bool,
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
/// How high the housing goes, and the middle of the cart.
const LOWEST: f32 = 0.55;
const HIGHEST: f32 = 2.4;
const CART: f32 = 0.33;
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
    pub fn new(tool: Tool, head: usize, cart: usize, housing: usize) -> Self {
        Self {
            tool,
            head: Mover {
                body: head,
                at: Vec3::ZERO,
                turn: Quat::IDENTITY,
                velocity: Vec3::ZERO,
                mass: 1.0,
                loose: false,
            },
            cart,
            housing,
            post: Post::new((Vec3::ZERO, 0.0)),
            phase: Phase::Rest,
            fires: false,
            out: if tool == Tool::Fist { HOME } else { RAISED },
            pace: 0.0,
            met: false,
            power: 1,
        }
    }

    /// Where the housing belongs to hit there, and which way it faces.
    fn goal(&self, aim: Aim) -> (Vec3, f32) {
        let (reach, up) = match self.tool {
            Tool::Fist => (REACH, 0.0),
            Tool::Mallet => (ARM, 0.25),
        };
        let high = (aim.at.y + up).clamp(LOWEST, HIGHEST);
        let to = (aim.at - aim.way * reach).with_y(high);
        (to, turned(aim.way))
    }

    /// Puts the head where the arm holds it. Gives which way it goes.
    fn pose(&mut self) -> Vec3 {
        let Post { foot, .. } = self.post;
        let (way, turn) = (self.post.way(), self.post.turn());
        match self.tool {
            Tool::Fist => {
                self.head.at = foot + way * self.out;
                self.head.turn = turn;
                way
            }
            Tool::Mallet => {
                let (sin, cos) = self.out.sin_cos();
                self.head.at = foot + (way * cos + Vec3::Y * sin) * ARM;
                self.head.turn = turn * Quat::from_rotation_x(-self.out);
                // Down is where `out` gets less.
                way * sin - Vec3::Y * cos
            }
        }
    }

    /// Whether it is on its way to the car, or in it.
    pub fn strikes(&self) -> bool {
        matches!(self.phase, Phase::Strike)
    }

    fn step(&mut self, aim: Aim, middle: Vec3, dt: f32) {
        self.head.loose = false;
        let mut pace = 0.0;
        match self.phase {
            Phase::Rest => {
                let there = self.post.go(self.goal(aim), middle, dt);
                if there && std::mem::take(&mut self.fires) {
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
    /// For that many seconds.
    Free(f32),
    /// By a finger, to there.
    Held(Vec3),
    /// By the crane, ready to let go.
    Hauled,
}

/// A wrecking ball on a rope.
#[derive(Clone, Copy, Debug)]
pub struct Crane {
    pub ball: Mover,
    /// What the rope hangs on, and its body.
    post: Post,
    pub block: usize,
    swing: Swing,
    fires: bool,
    /// How far back the crane pulls it.
    pub power: usize,
}

/// How long it swings before the crane pulls it back, in seconds.
const SWINGS: f32 = 6.5;

impl Crane {
    pub fn new(ball: usize, block: usize) -> Self {
        Self {
            ball: Mover {
                body: ball,
                at: Vec3::ZERO,
                turn: Quat::IDENTITY,
                velocity: Vec3::ZERO,
                mass: BALL[0].0,
                loose: true,
            },
            post: Post::new((Vec3::ZERO, 0.0)),
            block,
            swing: Swing::Hauled,
            fires: false,
            power: 1,
        }
    }

    /// Where the rope hangs, so that the ball at rest hangs right at its mark.
    fn goal(aim: Aim) -> (Vec3, f32) {
        let rest = aim.at - aim.way * (BALL_SIZE * 0.8);
        let low = BALL_SIZE + 0.08;
        let high = rest.y.min(aim.top - 0.1).max(low);
        (rest.with_y(high + ROPE), turned(aim.way))
    }

    /// Where the crane holds the ball, ready to let go.
    fn back(&self) -> Vec3 {
        let (sin, cos) = BALL[self.power].1.sin_cos();
        self.post.foot - (self.post.way() * sin + Vec3::Y * cos) * ROPE
    }

    pub fn hold(&mut self, at: Option<Vec3>) {
        self.swing = match at {
            Some(at) => Swing::Held(at),
            None => Swing::Free(0.0),
        };
    }

    /// Pulls the ball back, and up over the car first if that is in its way.
    fn haul(&mut self, aim: Aim, middle: Vec3, dt: f32) {
        let (mut to, faces) = Self::goal(aim);
        let way = vec3(faces.sin(), 0.0, faces.cos());
        let ball = self.ball.at;
        let clear = (ball - aim.at).dot(way) < -2.0 * BALL_SIZE;
        let above = ball.y > aim.top + BALL_SIZE;
        if !clear {
            to.y = aim.top + 2.0 * BALL_SIZE + ROPE;
            if !above {
                (to.x, to.z) = (self.post.foot.x, self.post.foot.z);
            }
        }
        let there = self.post.go((to, faces), middle, dt);
        let hook = self.post.foot;
        let place = if clear || above {
            self.back()
        } else {
            hook - Vec3::Y * ROPE
        };
        let share = 1.0 - (-dt * 5.0).exp();
        let by = ((place - ball) * share).clamp_length_max(7.0 * dt);
        let next = hook + (ball + by - hook).normalize_or(Vec3::NEG_Y) * ROPE;
        let ball = &mut self.ball;
        ball.velocity = (next - ball.at) / dt;
        ball.at = next;
        let still = next.distance(place) < 0.03 && ball.velocity.length() < 0.6;
        if there && clear && still && std::mem::take(&mut self.fires) {
            self.swing = Swing::Free(0.0);
            ball.velocity = Vec3::ZERO;
        }
    }

    fn step(&mut self, aim: Aim, middle: Vec3, dt: f32, gravity: f32) {
        let hook = self.post.foot;
        let ball = &mut self.ball;
        ball.loose = false;
        match &mut self.swing {
            Swing::Free(time) => {
                *time += dt;
                ball.loose = true;
                ball.velocity.y -= gravity * dt;
                // It comes to rest once it hardly swings.
                let calm = ball.velocity.length() < 0.5 && ball.at.y - hook.y < -ROPE * 0.995;
                ball.velocity *= 1.0 - if calm { 1.5 } else { 0.06 } * dt;
                if self.fires || *time > SWINGS {
                    self.swing = Swing::Hauled;
                }
            }
            Swing::Held(to) => {
                let mut off = *to - hook;
                // Never above the hook, and never with a slack rope.
                off.y = off.y.min(-0.15 * ROPE);
                let to = hook + off.normalize_or(Vec3::NEG_Y) * ROPE;
                let to = to.with_y(to.y.max(BALL_SIZE + 0.05));
                let step = (to - ball.at).clamp_length_max(14.0 * dt);
                ball.velocity = step / dt;
            }
            Swing::Hauled => self.haul(aim, middle, dt),
        }
    }

    fn after(&mut self, at: Vec3, velocity: Vec3) {
        if matches!(self.swing, Swing::Hauled) {
            return;
        }
        let ball = &mut self.ball;
        (ball.at, ball.velocity) = (at, velocity);
        let hook = self.post.foot;
        let off = ball.at - hook;
        if off.length() > ROPE {
            let way = off.normalize();
            ball.at = hook + way * ROPE;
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
    post: Post,
    lift: f32,
    fires: bool,
    pub power: usize,
}

impl Cannon {
    pub fn new(body: usize) -> Self {
        Self {
            body,
            post: Post::new((Vec3::ZERO, 0.0)),
            lift: 0.0,
            fires: false,
            power: 1,
        }
    }

    pub fn place(&self) -> (Vec3, Quat) {
        let turn = self.post.turn() * Quat::from_rotation_x(-self.lift);
        (self.post.foot, turn)
    }

    fn goal(aim: Aim) -> (Vec3, f32) {
        let to = (aim.at - aim.way * RANGE).with_y(0.75);
        (to, turned(aim.way))
    }

    /// How far up it has to point to hit there.
    fn rise(&self, aim: Aim, gravity: f32) -> f32 {
        let off = aim.at - self.post.foot;
        let far = off.with_y(0.0).length();
        let falls = gravity * (far / SHOTS[self.power]).powi(2) / 2.0;
        ((off.y + falls) / far).atan()
    }

    /// Goes on, and gives where a shot leaves it and how fast.
    fn step(&mut self, aim: Aim, middle: Vec3, dt: f32, gravity: f32) -> Option<(Vec3, Vec3)> {
        let there = self.post.go(Self::goal(aim), middle, dt);
        let lift = self.rise(aim, gravity);
        self.lift = ease(self.lift, lift, 1.0 - (-dt * 12.0).exp());
        if !there || (self.lift - lift).abs() > 0.004 || !std::mem::take(&mut self.fires) {
            return None;
        }
        let way = self.place().1 * Vec3::Z;
        Some((self.post.foot + way * 1.25, way * SHOTS[self.power]))
    }
}

/// How high the car hangs over whatever it falls on, and how it can be turned.
pub const HEIGHTS: [f32; 3] = [3.0, 6.0, 12.0];
pub const TILTS: [&str; 4] = ["Flat", "Nose", "Side", "Roof"];

/// A crane that lifts the car and lets go of it.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub magnet: usize,
    pub high: usize,
    pub tilt: usize,
    pub holds: bool,
    /// It lets go as soon as the car hangs where it should.
    pub lets: bool,
    /// Over which spot it hangs, and how far it is turned about.
    pub spot: Vec3,
    pub yaw: f32,
    /// A finger turns or moves it.
    pub led: bool,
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
            spot: Vec3::Z * 0.2,
            yaw: 0.0,
            led: false,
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
        let goal = Quat::from_rotation_y(self.yaw) * turn;
        let (haste, fast) = if self.led { (30.0, 60.0) } else { (3.5, 9.0) };
        let share = if first {
            1.0
        } else {
            1.0 - (-dt * haste).exp()
        };
        let turn = car.turn.slerp(goal, share).normalize();
        let now = middle(car);
        car.turn = car.turn.normalize();
        let (_, up) = top(car);
        let to = self.spot.with_y(HEIGHTS[self.high] + up);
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
            by.clamp_length_max(fast * dt)
        };
        car.carry(now + by - turn * Vec3::Y * half.y, turn);
        car.asleep = true;
        // Where it leaves the car right above its middle.
        let turn = bevy::math::Mat3::from_quat(car.turn);
        let up = Vec3::new(turn.x_axis.y, turn.y_axis.y, turn.z_axis.y).abs();
        let up = (half / up.max(Vec3::splat(1e-3))).min_element();
        self.at = middle(car) + Vec3::Y * (up + 0.1);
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
    /// The hook flies to the car, or back again.
    Throw(f32, Vec3),
    Pull(f32),
    Back(f32, Vec3),
}

/// A winch on wheels that hooks on to the car, which is clamped to the ground, and pulls.
#[derive(Clone, Copy, Debug)]
pub struct Winch {
    pub stand: usize,
    post: Post,
    /// What holds the car down, and where that stands.
    clamps: [usize; 4],
    pub under: (Vec3, Quat),
    make: Make,
    haul: Haul,
    fires: bool,
    /// Where the hook is.
    pub hook: Vec3,
    pub power: usize,
    /// How hard it pulls, in newtons, and the hardest that it did.
    pub pull: f32,
    pub peak: f32,
}

impl Winch {
    pub fn new(stand: usize, clamps: [usize; 4], make: Make) -> Self {
        Self {
            stand,
            post: Post::new((Vec3::ZERO, 0.0)),
            clamps,
            under: (Vec3::ZERO, Quat::IDENTITY),
            make,
            haul: Haul::Rest,
            fires: false,
            hook: Vec3::ZERO,
            power: 1,
            pull: 0.0,
            peak: 0.0,
        }
    }

    pub fn place(&self) -> (Vec3, Quat) {
        (self.post.foot, self.post.turn())
    }

    fn goal(aim: Aim) -> (Vec3, f32) {
        let to = (aim.at - aim.way * AWAY).with_y(0.95);
        (to, turned(aim.way))
    }

    /// Where each clamp stands, how it is turned, and the spot on the sill that it holds.
    pub fn clamps(&self) -> [(usize, Vec3, Quat, Vec3); 4] {
        let (at, turn) = self.under;
        let sills = self.make.figures().sills();
        std::array::from_fn(|k| {
            let sill = sills[k];
            let out = vec3(sill.x + 0.22 * sill.x.signum(), 0.15, sill.z);
            let faces = Quat::from_rotation_y((PI / 2.0).copysign(sill.x));
            let holds = at + turn * sill;
            (self.clamps[k], at + turn * out, turn * faces, holds)
        })
    }

    /// Where the cable leaves it.
    pub fn drum(&self) -> Vec3 {
        self.post.foot + self.post.way() * 0.42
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

    fn step(&mut self, aim: Aim, car: &mut Car, dt: f32) {
        /// How long the hook takes to the car.
        const FLIES: f32 = 0.4;
        let drum = self.drum();
        match &mut self.haul {
            Haul::Rest => {
                let there = self.post.go(Self::goal(aim), car.at, dt);
                self.hook = self.drum();
                if there && std::mem::take(&mut self.fires) {
                    self.haul = Haul::Throw(0.0, aim.at);
                    self.peak = 0.0;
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
    Rests,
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
    calm: f32,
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
            calm: 0.0,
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
            Load::Hangs if self.carries.is_none() => {
                self.calm = 0.0;
                Load::Falls
            }
            Load::Falls | Load::Rests => {
                self.calm = 0.0;
                Load::Rises
            }
            load => load,
        };
    }

    fn step(&mut self, cars: &mut [Car], dt: f32, gravity: f32) {
        /// How long the way of a car takes, in seconds.
        const LONG: f32 = 2.6;
        if matches!(self.load, Load::Rests) {
            let top = cars[..self.count]
                .iter()
                .map(|car| car.reach().1.y)
                .fold(0.0_f32, f32::max);
            if top < self.weight.at.y - WEIGHT.y - 0.25 {
                self.load = Load::Falls;
                self.calm = 0.0;
            }
        }
        if matches!(self.load, Load::Falls)
            && self.weight.at.y < HANGS - 0.5
            && cars[..self.count].iter().all(|car| car.asleep)
            && self.weight.velocity.y.abs() < 0.25
        {
            self.load = Load::Rests;
            self.calm = 0.0;
        }
        let weight = &mut self.weight;
        weight.loose = matches!(self.load, Load::Falls);
        match self.load {
            Load::Hangs | Load::Rests => weight.velocity = Vec3::ZERO,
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

    fn after(&mut self, at: Vec3, velocity: Vec3, dt: f32) {
        let weight = &mut self.weight;
        let prev_y = weight.at.y;
        // Its rails keep it level and in line.
        weight.at.y = at.y.max(WEIGHT.y);
        weight.velocity = Vec3::Y * velocity.y;
        if matches!(self.load, Load::Falls) && weight.at.y < HANGS - 0.5 {
            let dy = (weight.at.y - prev_y).abs() / dt.max(1e-4);
            if dy < 0.04 && velocity.y.abs() < 0.25 {
                self.calm += dt;
                if self.calm > 0.7 {
                    self.load = Load::Rests;
                    weight.velocity = Vec3::ZERO;
                    self.calm = 0.0;
                }
            } else {
                self.calm = 0.0;
            }
        }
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
                car.handbrake = true;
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
                if own.1 > 1.0 {
                    -1.0
                } else {
                    if own.1 < 0.5 {
                        car.handbrake = true;
                    }
                    0.0
                }
            } else {
                ((fast - own.1) * 0.4).clamp(0.0, 1.0)
            };
            car.stick = bevy::math::Vec2::new(0.0, pedal);
        }
    }
}

/// How fast the cliff catapult sends the car off the deck, in m/s.
pub const LAUNCHES: [f32; 3] = [10.5, 19.0, 27.5];

/// Sends a car off a high concrete deck into a side-view demolition cliff.
#[derive(Clone, Copy, Debug)]
pub struct Launch {
    pub power: usize,
    pub gone: bool,
}

impl Launch {
    pub fn new() -> Self {
        Self {
            power: 1,
            gone: false,
        }
    }

    pub fn go(&mut self, cars: &mut [Car]) {
        if std::mem::replace(&mut self.gone, true) {
            return;
        }
        let speed = LAUNCHES[self.power];
        let lift = if self.power == 2 { 2.8 } else { 0.6 };
        cars[0].handbrake = false;
        cars[0].push(vec3(0.0, lift, speed));
    }
}

#[derive(Clone, Debug)]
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
    Bomb(Bomb),
    Launch(Launch),
    Shredder(Shredder),
    Alpine(Alpine),
    Viaduct(Viaduct),
    Catapult(Catapult),
    Lever(Lever),
    Chute(Chute),
    Ram(Ram),
}

impl Toy {
    /// Goes on before the cars do. Gives where a shot starts and how fast.
    pub fn step(
        &mut self,
        aim: Aim,
        cars: &mut [Car],
        dt: f32,
        gravity: f32,
    ) -> Option<(Vec3, Vec3)> {
        let middle = cars[0].at;
        match self {
            Self::Arm(arm) => arm.step(aim, middle, dt),
            Self::Crane(crane) => crane.step(aim, middle, dt, gravity),
            Self::Cannon(cannon) => return cannon.step(aim, middle, dt, gravity),
            Self::Drop(drop) => drop.step(&mut cars[0], dt, false),
            Self::Winch(winch) => winch.step(aim, &mut cars[0], dt),
            Self::Stack(stack) => stack.step(cars, dt, gravity),
            Self::Rush(rush) => rush.step(cars, dt),
            Self::Shredder(shredder) => shredder.step(cars, dt),
            Self::Alpine(alpine) => alpine.step(cars, dt),
            Self::Viaduct(viaduct) => viaduct.step(cars, dt, gravity),
            Self::Catapult(catapult) => catapult.step(cars),
            Self::Lever(lever) => lever.step(cars, dt, gravity),
            Self::Chute(chute) => chute.step(cars, dt, gravity),
            Self::Ram(ram) => ram.step(cars, dt),
            // An explosion is more than a push. `Crash::smolder` sees to it.
            Self::None | Self::Press(_) | Self::Bomb(_) | Self::Launch(_) => {}
        }
        None
    }

    /// Gets the car where it starts.
    pub fn begin(&mut self, car: &mut Car) {
        match self {
            Self::Drop(drop) => drop.step(car, 0.01, true),
            Self::Winch(winch) => {
                car.clamp();
                winch.under = (car.at, car.turn);
            }
            Self::Ram(ram) => ram.sync_plow(car),
            _ => {}
        }
    }

    /// Puts it right where it strikes from.
    pub fn ready(&mut self, aim: Aim) {
        match self {
            Self::Arm(arm) => {
                arm.post = Post::new(arm.goal(aim));
                arm.pose();
            }
            Self::Crane(crane) => {
                crane.post = Post::new(Crane::goal(aim));
                crane.ball.at = crane.back();
            }
            Self::Cannon(cannon) => {
                cannon.post = Post::new(Cannon::goal(aim));
                cannon.lift = cannon.rise(aim, 9.81);
            }
            Self::Winch(winch) => {
                winch.post = Post::new(Winch::goal(aim));
                winch.hook = winch.drum();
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
            Self::Stack(stack) => stack.after(at, velocity, dt),
            _ => {}
        }
    }

    /// Whether the player may tap the car to hit it.
    pub fn aims(&self) -> bool {
        matches!(
            self,
            Self::Arm(_) | Self::Crane(_) | Self::Cannon(_) | Self::Winch(_) | Self::Bomb(_)
        )
    }

    /// Strikes as soon as it stands where it should.
    pub fn strike(&mut self) {
        match self {
            // Not while it still goes in, or it would hit again unasked.
            Self::Arm(arm) => arm.fires = !arm.strikes(),
            Self::Crane(crane) => crane.fires = true,
            Self::Cannon(cannon) => cannon.fires = true,
            Self::Winch(winch) => winch.fires = true,
            Self::Bomb(bomb) => bomb.light(),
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
            Self::Launch(launch) => Some(&mut launch.power),
            Self::Shredder(shredder) => Some(&mut shredder.power),
            Self::Alpine(alpine) => Some(&mut alpine.power),
            Self::Viaduct(viaduct) => Some(&mut viaduct.power),
            Self::Catapult(catapult) => Some(&mut catapult.power),
            Self::Lever(lever) => Some(&mut lever.power),
            Self::Ram(ram) => Some(&mut ram.power),
            Self::Bomb(bomb) => Some(&mut bomb.nook),
            _ => None,
        }
    }

    /// Whether the crane has the ball, which pushes nothing until it swings.
    pub fn hauls(&self) -> bool {
        matches!(self, Self::Crane(crane) if matches!(crane.swing, Swing::Hauled))
    }

    /// Whether it stands at the ready, or is on its way there.
    pub fn waits(&self) -> bool {
        match self {
            Self::Arm(arm) => matches!(arm.phase, Phase::Rest),
            Self::Crane(crane) => matches!(crane.swing, Swing::Hauled),
            Self::Cannon(_) => true,
            Self::Winch(winch) => matches!(winch.haul, Haul::Rest),
            Self::Drop(drop) => drop.holds,
            Self::Press(press) => !press.presses && press.down <= 0.0,
            Self::Bomb(bomb) => bomb.waits(),
            Self::None
            | Self::Stack(_)
            | Self::Rush(_)
            | Self::Launch(_)
            | Self::Shredder(_)
            | Self::Alpine(_)
            | Self::Viaduct(_)
            | Self::Catapult(_)
            | Self::Lever(_)
            | Self::Chute(_)
            | Self::Ram(_) => false,
        }
    }

    /// Whether the toy itself has finished moving and needs no further ticks.
    pub fn resting(&self) -> bool {
        match self {
            Self::None | Self::Rush(_) | Self::Launch(_) | Self::Alpine(_) | Self::Catapult(_) => {
                true
            }
            Self::Arm(arm) => {
                matches!(arm.phase, Phase::Rest) && !arm.fires && arm.post.roll.is_none()
            }
            Self::Crane(crane) => matches!(crane.swing, Swing::Hauled) && !crane.fires,
            Self::Cannon(cannon) => !cannon.fires && cannon.post.roll.is_none(),
            Self::Winch(winch) => {
                matches!(winch.haul, Haul::Rest) && !winch.fires && winch.post.roll.is_none()
            }
            Self::Drop(drop) => {
                if drop.holds {
                    !drop.lets && !drop.led
                } else {
                    (drop.at.y - (HEIGHTS[drop.high] + 4.5)).abs() < 0.02
                }
            }
            Self::Press(press) => !press.presses,
            Self::Shredder(shredder) => !shredder.running,
            Self::Viaduct(viaduct) => !viaduct.gone || !viaduct.any_intact(),
            Self::Lever(lever) => !lever.dropped || lever.planks.iter().all(|p| p.triggered),
            Self::Chute(chute) => !chute.dropped,
            Self::Ram(ram) => !ram.gone,
            Self::Stack(stack) => {
                stack.carries.is_none()
                    && stack.at.distance(vec3(3.4, HANGS, 0.0)) < 0.02
                    && matches!(stack.load, Load::Hangs | Load::Rests)
            }
            Self::Bomb(bomb) => bomb.waits(),
        }
    }

    /// Takes over what the player chose on another one of its kind.
    pub fn keep(&mut self, old: &Self) {
        let mut old = old.clone();
        if let (Some(now), Some(was)) = (self.power(), old.power()) {
            *now = *was;
        }
        if let (Self::Bomb(now), Self::Bomb(was)) = (&mut *self, &old) {
            now.film = was.film;
        }
        if let (Self::Alpine(now), Self::Alpine(was)) = (&mut *self, &old) {
            now.armed = was.armed;
        }
        if let (Self::Ram(now), Self::Ram(was)) = (&mut *self, &old) {
            now.armed = was.armed;
        }
        if let (Self::Catapult(now), Self::Catapult(was)) = (&mut *self, &old) {
            now.tension = was.tension;
        }
        if let (Self::Lever(now), Self::Lever(was)) = (&mut *self, &old) {
            now.height = was.height;
            now.sync_anvil();
        }
        if let (Self::Drop(now), Self::Drop(was)) = (self, old) {
            (now.high, now.tilt) = (was.high, was.tilt);
            (now.spot, now.yaw) = (was.spot, was.yaw);
        }
    }

    /// Whether a side-view car has been released from its starting brake.
    pub fn rolling(&self) -> bool {
        matches!(self, Self::Launch(launch) if launch.gone)
            || matches!(self, Self::Shredder(shredder) if shredder.running)
            || matches!(self, Self::Alpine(alpine) if alpine.gone)
            || matches!(self, Self::Viaduct(viaduct) if viaduct.gone)
            || matches!(self, Self::Catapult(catapult) if catapult.gone)
            || matches!(self, Self::Lever(lever) if lever.dropped)
            || matches!(self, Self::Chute(chute) if chute.dropped)
            || matches!(self, Self::Ram(ram) if ram.gone)
    }

    /// Whether a powered hazard is actively crushing or slamming into cars.
    pub fn presses(&self) -> bool {
        matches!(self, Self::Press(press) if press.pace() < 0.0)
            || matches!(self, Self::Shredder(shredder) if shredder.pressing())
            || matches!(self, Self::Chute(chute) if chute.pressing())
            || matches!(self, Self::Ram(ram) if ram.pressing())
    }

    /// Animated heavy kinematic bodies `(body, at, turn, velocity)` that override physics poses.
    pub fn kinematics(&self) -> Vec<(usize, Vec3, Quat, Vec3)> {
        match self {
            Self::Press(press) => vec![(
                press.plate,
                press.place(),
                Quat::IDENTITY,
                Vec3::Y * press.pace(),
            )],
            Self::Shredder(shredder) => shredder.kinematics(),
            Self::Alpine(alpine) => vec![alpine.lip_pose()],
            Self::Viaduct(viaduct) => viaduct.kinematics(),
            Self::Lever(lever) => lever.kinematics(),
            Self::Chute(chute) => chute.kinematics(),
            Self::Ram(ram) => ram.kinematics(),
            _ => Vec::new(),
        }
    }

    /// Rocket or booster exhaust `(position, velocity)` when active.
    pub fn exhaust(&self, cars: &[Car]) -> Option<(Vec3, Vec3)> {
        match self {
            Self::Alpine(alpine) => alpine.exhaust(cars),
            Self::Ram(ram) => ram.exhaust(cars),
            _ => None,
        }
    }

    /// Recent demolition blast positions emitted by side-view hazards.
    pub fn drain_blasts(&mut self) -> Vec<Vec3> {
        match self {
            Self::Viaduct(viaduct) => viaduct.drain_blasts(),
            Self::Lever(lever) => lever.drain_blasts(),
            Self::Chute(chute) => chute.drain_blasts(),
            Self::Ram(ram) => ram.drain_blasts(),
            _ => Vec::new(),
        }
    }

    /// Structural cables, piston rods and gantry beams for side-view hazards.
    pub fn side_links(&self, body_pos: &impl Fn(usize) -> Vec3) -> Vec<(Vec3, Vec3, f32, Link)> {
        match self {
            Self::Shredder(shredder) => shredder.links(body_pos),
            Self::Catapult(catapult) => catapult.links(),
            Self::Lever(lever) => lever.links(body_pos),
            Self::Chute(chute) => chute.links(body_pos),
            Self::Ram(ram) => ram.links(body_pos),
            _ => Vec::new(),
        }
    }

    /// Where its bodies belong now.
    pub fn places(&self) -> Vec<(usize, Vec3, Quat)> {
        match self {
            Self::None | Self::Rush(_) | Self::Launch(_) | Self::Catapult(_) => Vec::new(),
            Self::Shredder(shredder) => shredder
                .kinematics()
                .into_iter()
                .map(|(body, at, turn, _)| (body, at, turn))
                .collect(),
            Self::Alpine(alpine) => {
                let (body, at, turn, _) = alpine.lip_pose();
                vec![(body, at, turn)]
            }
            Self::Viaduct(viaduct) => viaduct
                .kinematics()
                .into_iter()
                .map(|(body, at, turn, _)| (body, at, turn))
                .collect(),
            Self::Lever(lever) => lever
                .kinematics()
                .into_iter()
                .map(|(body, at, turn, _)| (body, at, turn))
                .collect(),
            Self::Chute(chute) => chute
                .kinematics()
                .into_iter()
                .map(|(body, at, turn, _)| (body, at, turn))
                .collect(),
            Self::Ram(ram) => ram
                .kinematics()
                .into_iter()
                .map(|(body, at, turn, _)| (body, at, turn))
                .collect(),
            Self::Bomb(bomb) => {
                let (at, turn) = bomb.place();
                vec![(bomb.body, at, turn)]
            }
            Self::Winch(winch) => {
                let (at, turn) = winch.place();
                let clamps = winch.clamps().map(|(body, at, turn, _)| (body, at, turn));
                let mut all = vec![(winch.stand, at, turn)];
                all.extend(clamps);
                all
            }
            Self::Stack(stack) => vec![
                (stack.magnet, stack.at, Quat::IDENTITY),
                (stack.weight.body, stack.weight.at, Quat::IDENTITY),
            ],
            Self::Arm(arm) => {
                let Post { foot, .. } = arm.post;
                vec![
                    (arm.cart, foot.with_y(CART), arm.post.turn()),
                    (arm.housing, foot, arm.post.turn()),
                    (arm.head.body, arm.head.at, arm.head.turn),
                ]
            }
            Self::Crane(crane) => {
                let ball = &crane.ball;
                let hook = crane.post.foot;
                let along = (hook - ball.at).normalize_or(Vec3::Y);
                let turn = Quat::from_rotation_arc(Vec3::Y, along);
                vec![
                    (ball.body, ball.at, turn),
                    (crane.block, hook, Quat::IDENTITY),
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
