//! Realistic 2.5D side-view mayhem toys for Crash: industrial shredders, alpine jumps,
//! collapsing viaducts, catapults, seesaws, drop shafts and armored plows.

use std::f32::consts::TAU;

use bevy::math::{Quat, Vec3, vec3};

use super::Link;
use crate::crumple::car::Car;

/// Belt speeds for Shredder line: Normal, Fast, Overdrive (in m/s).
pub const BELTS: [f32; 3] = [6.0, 9.5, 13.5];

/// One powered conveyor deck pushing cars along +z.
#[derive(Clone, Copy, Debug)]
pub struct Belt {
    pub z_from: f32,
    pub z_to: f32,
    pub top_y: f32,
}

/// One overhead hydraulic stomp press slamming vertically onto the deck.
#[derive(Clone, Copy, Debug)]
pub struct Stomp {
    pub body: usize,
    pub z: f32,
    pub low_y: f32,
    pub high_y: f32,
    pub rate: f32,
    pub phase: f32,
    pub y: f32,
    pub vy: f32,
}

impl Stomp {
    pub fn new(body: usize, z: f32, deck_y: f32, rate: f32, phase: f32) -> Self {
        let low_y = deck_y + 0.88;
        let high_y = deck_y + 3.85;
        let mut s = Self {
            body,
            z,
            low_y,
            high_y,
            rate,
            phase,
            y: high_y,
            vy: 0.0,
        };
        s.eval(0.0);
        s
    }

    /// Evaluates asymmetric hydraulic cycle: slow lift, brief hold, fast downward slam, crush dwell.
    fn eval(&mut self, speed_scale: f32) {
        let p = self.phase.rem_euclid(1.0);
        let span = self.high_y - self.low_y;
        let freq = self.rate * speed_scale;
        let (frac, dfrac) = if p < 0.58 {
            // Smooth rise from bottom to top.
            let u = p / 0.58;
            let s = u * u * (3.0 - 2.0 * u);
            let ds = 6.0 * u * (1.0 - u) / 0.58;
            (s, ds)
        } else if p < 0.72 {
            // Hold poised at the top.
            (1.0, 0.0)
        } else if p < 0.86 {
            // Fast hydraulic slam downward.
            let u = (p - 0.72) / 0.14;
            let s = 1.0 - u * u;
            let ds = -2.0 * u / 0.14;
            (s, ds)
        } else {
            // Dwell briefly at the bottom to finish folding the frame.
            (0.0, 0.0)
        };
        self.y = self.low_y + span * frac;
        self.vy = span * dfrac * freq;
    }

    fn step(&mut self, dt: f32, speed_scale: f32) {
        self.phase = (self.phase + self.rate * speed_scale * dt).rem_euclid(1.0);
        self.eval(speed_scale);
    }

    fn pose(&self) -> (usize, Vec3, Quat, Vec3) {
        (
            self.body,
            vec3(0.0, self.y, self.z),
            Quat::IDENTITY,
            vec3(0.0, self.vy, 0.0),
        )
    }
}

/// One overhead swinging steel wrecking ball sweeping along z.
#[derive(Clone, Copy, Debug)]
pub struct Pendulum {
    pub body: usize,
    pub pivot: Vec3,
    pub len: f32,
    pub amp: f32,
    pub rate: f32,
    pub phase: f32,
    pub at: Vec3,
    pub velocity: Vec3,
}

impl Pendulum {
    pub fn new(body: usize, pivot: Vec3, len: f32, amp: f32, rate: f32, phase: f32) -> Self {
        let mut p = Self {
            body,
            pivot,
            len,
            amp,
            rate,
            phase,
            at: pivot - Vec3::Y * len,
            velocity: Vec3::ZERO,
        };
        p.eval(0.0);
        p
    }

    fn eval(&mut self, speed_scale: f32) {
        let theta = self.amp * (self.phase * TAU).sin();
        let omega = self.amp * TAU * self.rate * speed_scale * (self.phase * TAU).cos();
        let (s, c) = theta.sin_cos();
        self.at = self.pivot + vec3(0.0, -self.len * c, self.len * s);
        self.velocity = vec3(0.0, self.len * omega * s, self.len * omega * c);
    }

    fn step(&mut self, dt: f32, speed_scale: f32) {
        self.phase = (self.phase + self.rate * speed_scale * dt).rem_euclid(1.0);
        self.eval(speed_scale);
    }

    fn pose(&self) -> (usize, Vec3, Quat, Vec3) {
        let along = (self.pivot - self.at).normalize_or(Vec3::Y);
        let turn = Quat::from_rotation_arc(Vec3::Y, along);
        (self.body, self.at, turn, self.velocity)
    }
}

/// Side-view industrial car shredder line: powered conveyor belts, hydraulic stomp presses,
/// and swinging steel wrecking pendulums.
#[derive(Clone, Debug)]
pub struct Shredder {
    pub power: usize,
    pub running: bool,
    pub belts: Vec<Belt>,
    pub stomps: Vec<Stomp>,
    pub pendulums: Vec<Pendulum>,
}

impl Shredder {
    pub fn new(belts: Vec<Belt>, stomps: Vec<Stomp>, pendulums: Vec<Pendulum>) -> Self {
        Self {
            power: 1,
            running: false,
            belts,
            stomps,
            pendulums,
        }
    }

    fn speed_scale(&self) -> f32 {
        match self.power {
            0 => 0.78,
            1 => 1.0,
            _ => 1.38,
        }
    }

    pub fn toggle(&mut self, cars: &mut [Car]) {
        self.running = !self.running;
        if self.running {
            for car in cars {
                car.handbrake = false;
                car.wake();
            }
        }
    }

    pub fn step(&mut self, cars: &mut [Car], dt: f32) {
        if !self.running {
            for stomp in &mut self.stomps {
                stomp.vy = 0.0;
            }
            for pendulum in &mut self.pendulums {
                pendulum.velocity = Vec3::ZERO;
            }
            return;
        }
        let scale = self.speed_scale();
        for stomp in &mut self.stomps {
            stomp.step(dt, scale);
        }
        for pendulum in &mut self.pendulums {
            pendulum.step(dt, scale);
        }
        let target = BELTS[self.power];
        for car in cars.iter_mut() {
            let on_belt = self.belts.iter().any(|belt| {
                car.at.z >= belt.z_from
                    && car.at.z <= belt.z_to
                    && car.at.y >= belt.top_y - 0.5
                    && car.at.y <= belt.top_y + 2.3
            });
            if on_belt {
                car.handbrake = false;
                let deficit = target - car.velocity.z;
                if deficit > 0.0 {
                    // Steady belt drive that keeps even a crushed, wheel-less shell moving.
                    let accel = (deficit * 5.0).min(24.0);
                    car.boost(vec3(0.0, 0.0, accel * dt));
                }
            }
        }
    }

    pub fn pressing(&self) -> bool {
        self.running
            && (self.stomps.iter().any(|s| s.vy < -1.0)
                || self
                    .pendulums
                    .iter()
                    .any(|p| p.velocity.length_squared() > 4.0))
    }

    pub fn kinematics(&self) -> Vec<(usize, Vec3, Quat, Vec3)> {
        let mut out = Vec::with_capacity(self.stomps.len() + self.pendulums.len());
        out.extend(self.stomps.iter().map(Stomp::pose));
        out.extend(self.pendulums.iter().map(Pendulum::pose));
        out
    }

    pub fn links(&self, body_pos: &impl Fn(usize) -> Vec3) -> Vec<(Vec3, Vec3, f32, Link)> {
        let mut out = Vec::new();
        for p in &self.pendulums {
            let ball = body_pos(p.body);
            // Suspension cable + overhead yellow steel gantry beam behind the lane.
            out.push((ball, p.pivot, 0.055, Link::Rope));
            out.push((
                vec3(2.8, p.pivot.y, p.pivot.z),
                vec3(-1.2, p.pivot.y, p.pivot.z),
                0.22,
                Link::Yellow,
            ));
            out.push((
                vec3(2.8, 0.0, p.pivot.z),
                vec3(2.8, p.pivot.y, p.pivot.z),
                0.24,
                Link::Yellow,
            ));
        }
        out
    }
}

/// Lip angles for Alpine jump: Low, Mid, Steep (radians above horizontal).
pub const LIPS: [f32; 3] = [0.15, 0.24, 0.34];

/// Side-view alpine ski jump: tilting kicker lip, downhill drop-in, and roof rocket boost.
#[derive(Clone, Debug)]
pub struct Alpine {
    /// Selected kicker lip angle index (`0..3`).
    pub power: usize,
    /// Whether the roof rocket is armed (before launch).
    pub armed: bool,
    /// Whether the car has dropped in.
    pub gone: bool,
    /// Whether the mid-air boost button has been pressed.
    pub boosted: bool,
    /// Remaining rocket fuel, in seconds.
    pub fuel: f32,
    /// Whether the rocket is firing on this step.
    pub firing: bool,
    /// Guided kicker lip body ID and its front-bottom hinge pivot `(z, y)` and half-extents.
    pub lip_body: usize,
    pub lip_hinge: Vec3,
    pub lip_half: Vec3,
    /// Peak height achieved during the jump.
    pub peak_y: f32,
    /// Elapsed time since drop-in.
    pub elapsed: f32,
}

impl Alpine {
    pub fn new(lip_body: usize, lip_hinge: Vec3, lip_half: Vec3) -> Self {
        Self {
            power: 1,
            armed: true,
            gone: false,
            boosted: false,
            fuel: 2.2,
            firing: false,
            lip_body,
            lip_hinge,
            lip_half,
            peak_y: 0.0,
            elapsed: 0.0,
        }
    }

    pub fn go(&mut self, cars: &mut [Car]) {
        if std::mem::replace(&mut self.gone, true) {
            return;
        }
        cars[0].handbrake = false;
        cars[0].boost(vec3(0.0, -1.5, 11.5));
    }

    pub fn toggle_or_boost(&mut self) {
        if !self.gone {
            self.armed = !self.armed;
        } else if self.fuel > 0.05 {
            self.boosted = true;
        }
    }

    pub fn lip_pose(&self) -> (usize, Vec3, Quat, Vec3) {
        let angle = LIPS[self.power];
        let turn = Quat::from_rotation_x(-angle);
        // Hinge sits at the lower-back top edge of the lip slab.
        let at = self.lip_hinge + turn * vec3(0.0, -self.lip_half.y, self.lip_half.z);
        (self.lip_body, at, turn, Vec3::ZERO)
    }

    pub fn step(&mut self, cars: &mut [Car], dt: f32) {
        self.firing = false;
        if !self.gone {
            return;
        }
        self.elapsed += dt;
        let car = &mut cars[0];
        car.handbrake = false;
        self.peak_y = self.peak_y.max(car.at.y);

        // Downhill in-run boost while armed (burns up to 1.1s, reserving 1.1s for mid-air Boost!).
        let on_ramp = car.at.z < self.lip_hinge.z + self.lip_half.z * 2.0;
        let auto_burn = self.armed && on_ramp && self.fuel > 1.1;
        let air_burn = self.boosted && self.fuel > 0.0;
        if auto_burn || air_burn {
            self.firing = true;
            self.fuel = (self.fuel - dt).max(0.0);
            let fwd = (car.turn * Vec3::Z).normalize_or(Vec3::Z);
            let thrust = if air_burn {
                // Mid-air boost adds forward carry plus slight nose lift.
                (fwd * 0.85 + Vec3::Y * 0.28).normalize() * 18.5
            } else {
                fwd * 15.0
            };
            car.boost(thrust * dt);
        }
    }

    pub fn exhaust(&self, cars: &[Car]) -> Option<(Vec3, Vec3)> {
        if !self.firing {
            return None;
        }
        let car = &cars[0];
        let back = -(car.turn * Vec3::Z);
        let at = car.at + car.turn * vec3(0.0, 0.95, -1.7);
        Some((at, back * 14.0 + car.velocity * 0.4))
    }
}

/// One collapsible viaduct deck span and its supporting concrete pier.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub deck: usize,
    pub pier: Option<usize>,
    pub at: Vec3,
    pub half_y: f32,
    pub pier_at: Vec3,
    pub pier_half_y: f32,
    /// When the span is scheduled to blow after convoy launch (Auto mode), in seconds.
    pub delay: f32,
    /// Pitch angular velocity direction when collapsing (+1 or -1).
    pub tilt_dir: f32,
    pub blown: bool,
    pub vy: f32,
    pub pitch: f32,
    pub omega: f32,
    pub pier_vy: f32,
}

impl Span {
    pub fn new(
        deck: usize,
        pier: Option<(usize, Vec3, f32)>,
        at: Vec3,
        half_y: f32,
        delay: f32,
        tilt_dir: f32,
    ) -> Self {
        let (pier, pier_at, pier_half_y) = match pier {
            Some((id, pos, hy)) => (Some(id), pos, hy),
            None => (None, Vec3::ZERO, 0.0),
        };
        Self {
            deck,
            pier,
            at,
            half_y,
            pier_at,
            pier_half_y,
            delay,
            tilt_dir,
            blown: false,
            vy: 0.0,
            pitch: 0.0,
            omega: 0.0,
            pier_vy: 0.0,
        }
    }

    fn blow(&mut self) -> Vec3 {
        self.blown = true;
        self.vy = -1.8;
        self.omega = self.tilt_dir * 0.85;
        self.pier_vy = -5.5;
        if self.pier.is_some() {
            self.pier_at.with_y(self.at.y - 1.2)
        } else {
            self.at - Vec3::Y * 0.5
        }
    }

    fn step(&mut self, dt: f32, gravity: f32) {
        if !self.blown {
            return;
        }
        let floor_y = self.half_y + 0.15;
        if self.at.y > floor_y {
            self.vy -= gravity * dt;
            self.at.y += self.vy * dt;
            self.pitch = (self.pitch + self.omega * dt).clamp(-1.15, 1.15);
            if self.at.y <= floor_y {
                self.at.y = floor_y;
                self.vy = 0.0;
                self.omega = 0.0;
            }
        }
        if self.pier.is_some() && self.pier_at.y > -self.pier_half_y - 2.0 {
            self.pier_vy -= gravity * 1.4 * dt;
            self.pier_at.y += self.pier_vy * dt;
        }
    }
}

/// Side-view collapsing multi-span canyon viaduct with convoy and detonatable piers.
#[derive(Clone, Debug)]
pub struct Viaduct {
    /// Timing mode: 0 = Auto, 1 = Early, 2 = Manual.
    pub power: usize,
    pub gone: bool,
    pub elapsed: f32,
    pub deck_y: f32,
    pub convoy_speed: f32,
    pub spans: Vec<Span>,
    /// Recent pier blast centers waiting to spawn fire/smoke bursts in Crash::step.
    pub blasts: Vec<Vec3>,
}

impl Viaduct {
    pub fn new(deck_y: f32, convoy_speed: f32, spans: Vec<Span>) -> Self {
        Self {
            power: 0,
            gone: false,
            elapsed: 0.0,
            deck_y,
            convoy_speed,
            spans,
            blasts: Vec::new(),
        }
    }

    pub fn go(&mut self, cars: &mut [Car]) {
        if std::mem::replace(&mut self.gone, true) {
            return;
        }
        for car in cars {
            car.handbrake = false;
            car.push(vec3(0.0, 0.0, self.convoy_speed));
        }
    }

    pub fn blow_all(&mut self, cars: &mut [Car]) {
        if !self.gone {
            self.go(cars);
        }
        for span in &mut self.spans {
            if !span.blown {
                let burst = span.blow();
                self.blasts.push(burst);
            }
        }
        for car in cars {
            car.wake();
        }
    }

    pub fn blown_count(&self) -> usize {
        self.spans.iter().filter(|s| s.blown).count()
    }

    pub fn any_intact(&self) -> bool {
        self.spans.iter().any(|s| !s.blown)
    }

    pub fn step(&mut self, cars: &mut [Car], dt: f32, gravity: f32) {
        if !self.gone {
            return;
        }
        self.elapsed += dt;
        // Keep convoy cars cruising across intact bridge deck until they fall off.
        for car in cars.iter_mut() {
            car.handbrake = false;
            if car.at.y >= self.deck_y - 2.0 && car.at.z < 76.0 {
                let deficit = self.convoy_speed - car.velocity.z;
                if deficit > 0.0 {
                    car.boost(vec3(0.0, 0.0, (deficit * 3.5).min(14.0) * dt));
                }
            }
        }
        let scale = match self.power {
            0 => 1.0,
            1 => 0.48,
            _ => f32::INFINITY,
        };
        for span in &mut self.spans {
            if !span.blown && self.elapsed >= span.delay * scale {
                let burst = span.blow();
                self.blasts.push(burst);
            }
            span.step(dt, gravity);
        }
    }

    pub fn kinematics(&self) -> Vec<(usize, Vec3, Quat, Vec3)> {
        let mut out = Vec::with_capacity(self.spans.len() * 2);
        for s in &self.spans {
            out.push((
                s.deck,
                s.at,
                Quat::from_rotation_x(s.pitch),
                vec3(0.0, s.vy, 0.0),
            ));
            if let Some(pier) = s.pier {
                out.push((pier, s.pier_at, Quat::IDENTITY, vec3(0.0, s.pier_vy, 0.0)));
            }
        }
        out
    }

    pub fn drain_blasts(&mut self) -> Vec<Vec3> {
        std::mem::take(&mut self.blasts)
    }
}

/// Launch angles (radians) and speeds (m/s) for Car catapult.
pub const SLING_ANGLES: [f32; 3] = [0.32, 0.46, 0.64];
pub const SLING_SPEEDS: [f32; 3] = [15.5, 19.5, 24.0];
pub const SLING_LABELS: [&str; 3] = ["Soft ›", "Hard ›", "Full ›"];

/// Side-view ballistic car slingshot hurling a full crumple car into multi-story towers.
#[derive(Clone, Debug)]
pub struct Catapult {
    /// Selected launch angle index (`0 = Low, 1 = Mid, 2 = High`).
    pub power: usize,
    /// Selected tension index (`0 = Soft, 1 = Hard, 2 = Full`).
    pub tension: usize,
    pub gone: bool,
    pub fork_z: f32,
    pub fork_y: f32,
    pub pad_y: f32,
    pub car_at: Vec3,
}

impl Catapult {
    pub fn new(fork_z: f32, pad_y: f32) -> Self {
        Self {
            power: 1,
            tension: 1,
            gone: false,
            fork_z,
            fork_y: pad_y + 4.4,
            pad_y,
            car_at: vec3(0.0, pad_y + 0.8, fork_z - 3.0),
        }
    }

    pub fn cycle_tension(&mut self) {
        if !self.gone {
            self.tension = (self.tension + 1) % SLING_SPEEDS.len();
        }
    }

    pub fn go(&mut self, cars: &mut [Car]) {
        if std::mem::replace(&mut self.gone, true) {
            return;
        }
        let angle = SLING_ANGLES[self.power];
        let speed = SLING_SPEEDS[self.tension];
        let (s, c) = angle.sin_cos();
        cars[0].handbrake = false;
        cars[0].push(vec3(0.0, speed * s, speed * c));
    }

    pub fn step(&mut self, cars: &[Car]) {
        self.car_at = cars[0].at;
    }

    pub fn links(&self) -> Vec<(Vec3, Vec3, f32, Link)> {
        let mut out = Vec::new();
        // Slingshot steel fork posts standing behind the lane (+x) and beside the launch pad.
        let far_base = vec3(2.5, self.pad_y, self.fork_z);
        let far_tip = vec3(2.5, self.fork_y, self.fork_z);
        out.push((far_base, far_tip, 0.22, Link::Yellow));
        // Diagonal brace behind the fork.
        out.push((
            vec3(2.5, self.pad_y, self.fork_z - 3.6),
            far_tip,
            0.16,
            Link::Yellow,
        ));
        // Elastic sling bands: taut from fork tips to the car's front tow point while poised.
        let anchor = if self.gone {
            vec3(1.2, self.pad_y + 0.8, self.fork_z + 0.6)
        } else {
            self.car_at + vec3(0.0, 0.15, 1.85)
        };
        out.push((far_tip, anchor, 0.08, Link::Rope));
        out.push((
            vec3(2.5, self.fork_y - 0.9, self.fork_z),
            anchor,
            0.08,
            Link::Rope,
        ));
        // Aiming guide rod cleanly ahead of the fork showing the selected launch angle.
        if !self.gone {
            let angle = SLING_ANGLES[self.power];
            let (s, c) = angle.sin_cos();
            let from = vec3(0.0, self.pad_y + 1.0, self.fork_z + 0.8);
            let to = from + vec3(0.0, s, c) * (3.2 + self.tension as f32 * 1.4);
            out.push((from, to, 0.06, Link::Yellow));
        }
        out
    }
}
