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

/// Anvil drop heights (meters above pivot) and boost labels for Seesaw launch.
pub const ANVIL_HEIGHTS: [f32; 3] = [6.0, 9.5, 13.0];
pub const ANVIL_LABELS: [&str; 3] = ["Normal ›", "Strong ›", "Max ›"];

/// One hinged steel catapult seesaw plank.
#[derive(Clone, Copy, Debug)]
pub struct Plank {
    pub body: usize,
    pub pivot: Vec3,
    pub half_z: f32,
    pub pitch: f32,
    pub target_pitch: f32,
    pub triggered: bool,
    /// Optional index into `cars` launched when this plank snaps.
    pub rider: usize,
    /// Launch velocity `(vy, vz)` given to `cars[rider]` when triggered.
    pub impulse: (f32, f32),
}

impl Plank {
    pub fn new(body: usize, pivot: Vec3, half_z: f32, rider: usize, impulse: (f32, f32)) -> Self {
        Self {
            body,
            pivot,
            half_z,
            pitch: 0.20,
            target_pitch: 0.20,
            triggered: false,
            rider,
            impulse,
        }
    }

    fn snap(&mut self, cars: &mut [Car], scale: f32) -> Vec3 {
        self.triggered = true;
        self.target_pitch = -0.22;
        if let Some(car) = cars.get_mut(self.rider) {
            car.handbrake = false;
            car.push(vec3(0.0, self.impulse.0 * scale, self.impulse.1 * scale));
        }
        self.pivot + vec3(0.0, 0.4, -self.half_z * 0.72)
    }

    fn step(&mut self, dt: f32) {
        if self.triggered && self.pitch > self.target_pitch {
            self.pitch = (self.pitch - 1.4 * dt).max(self.target_pitch);
        }
    }

    fn pose(&self) -> (usize, Vec3, Quat, Vec3) {
        let turn = Quat::from_rotation_x(self.pitch);
        (self.body, self.pivot, turn, Vec3::ZERO)
    }
}

/// Side-view heavy drop anvil and chain-reaction catapult seesaws.
#[derive(Clone, Debug)]
pub struct Lever {
    /// Selected anvil mass tier (`0 = 5 t, 1 = 10 t, 2 = 20 t`).
    pub power: usize,
    /// Selected drop height (`0 = Low, 1 = Mid, 2 = High`).
    pub height: usize,
    pub dropped: bool,
    pub anvil: usize,
    pub anvil_at: Vec3,
    pub anvil_vy: f32,
    pub anvil_z: f32,
    pub anvil_floor: f32,
    pub gantry_y: f32,
    pub planks: Vec<Plank>,
    pub blasts: Vec<Vec3>,
}

impl Lever {
    pub fn new(anvil: usize, anvil_z: f32, pivot_y: f32, planks: Vec<Plank>) -> Self {
        let height = 1;
        let gantry_y = pivot_y + 15.5;
        Self {
            power: 1,
            height,
            dropped: false,
            anvil,
            anvil_at: vec3(0.0, pivot_y + ANVIL_HEIGHTS[height], anvil_z),
            anvil_vy: 0.0,
            anvil_z,
            anvil_floor: pivot_y + 1.1,
            gantry_y,
            planks,
            blasts: Vec::new(),
        }
    }

    pub fn cycle_height(&mut self) {
        if !self.dropped {
            self.height = (self.height + 1) % ANVIL_HEIGHTS.len();
        }
    }

    pub fn sync_anvil(&mut self) {
        if !self.dropped {
            let base = self.planks[0].pivot.y;
            self.anvil_at.y = base + ANVIL_HEIGHTS[self.power];
        }
    }

    pub fn drop(&mut self) {
        self.dropped = true;
    }

    fn strength(&self) -> f32 {
        let mass = [0.80, 1.0, 1.24][self.power];
        let drop = [0.88, 1.0, 1.14][self.height];
        mass * drop
    }

    pub fn step(&mut self, cars: &mut [Car], dt: f32, gravity: f32) {
        if !self.dropped {
            return;
        }
        // Drop the steel anvil onto the back pad of the primary seesaw.
        if !self.planks[0].triggered {
            self.anvil_vy -= gravity * 1.35 * dt;
            self.anvil_at.y += self.anvil_vy * dt;
            if self.anvil_at.y <= self.anvil_floor {
                self.anvil_at.y = self.anvil_floor;
                self.anvil_vy = 0.0;
                let scale = self.strength();
                let burst = self.planks[0].snap(cars, scale);
                self.blasts.push(burst);
            }
        }
        // Trigger any secondary relay seesaw when the launched car hits its catch pad.
        for i in 1..self.planks.len() {
            if !self.planks[i].triggered {
                let p = self.planks[i].pivot;
                let catch_z = p.z - self.planks[i].half_z * 0.55;
                let hit = cars.iter().enumerate().any(|(idx, car)| {
                    idx != self.planks[i].rider
                        && (car.at.z - catch_z).abs() < 4.5
                        && car.at.y < p.y + 3.2
                });
                if hit {
                    let burst = self.planks[i].snap(cars, 1.0);
                    self.blasts.push(burst);
                }
            }
        }
        for plank in &mut self.planks {
            plank.step(dt);
        }
    }

    pub fn kinematics(&self) -> Vec<(usize, Vec3, Quat, Vec3)> {
        let mut out = Vec::with_capacity(1 + self.planks.len());
        out.push((
            self.anvil,
            self.anvil_at,
            Quat::IDENTITY,
            vec3(0.0, self.anvil_vy, 0.0),
        ));
        out.extend(self.planks.iter().map(Plank::pose));
        out
    }

    pub fn links(&self, body_pos: &impl Fn(usize) -> Vec3) -> Vec<(Vec3, Vec3, f32, Link)> {
        let mut out = Vec::new();
        // Overhead yellow gantry tower behind the anvil drop zone.
        out.push((
            vec3(2.8, 0.0, self.anvil_z),
            vec3(2.8, self.gantry_y, self.anvil_z),
            0.24,
            Link::Yellow,
        ));
        out.push((
            vec3(2.8, self.gantry_y, self.anvil_z),
            vec3(-0.8, self.gantry_y, self.anvil_z),
            0.22,
            Link::Yellow,
        ));
        if !self.dropped {
            let at = body_pos(self.anvil);
            out.push((
                at + Vec3::Y * 0.65,
                vec3(0.0, self.gantry_y, self.anvil_z),
                0.04,
                Link::Rope,
            ));
        }
        out
    }

    pub fn drain_blasts(&mut self) -> Vec<Vec3> {
        std::mem::take(&mut self.blasts)
    }
}

/// One spinning steel paddle inside Drop shaft.
#[derive(Clone, Copy, Debug)]
pub struct Paddle {
    pub body: usize,
    pub at: Vec3,
    pub angle: f32,
    pub omega: f32,
}

impl Paddle {
    pub fn new(body: usize, at: Vec3, omega: f32) -> Self {
        Self {
            body,
            at,
            angle: 0.0,
            omega,
        }
    }

    fn step(&mut self, dt: f32) {
        self.angle = (self.angle + self.omega * dt).rem_euclid(TAU);
    }

    fn pose(&self) -> (usize, Vec3, Quat, Vec3) {
        (
            self.body,
            self.at,
            Quat::from_rotation_x(self.angle),
            vec3(0.0, self.omega.abs() * 2.0, self.omega * 1.6),
        )
    }
}

/// One reciprocating horizontal hydraulic crusher jaw inside Drop shaft.
#[derive(Clone, Copy, Debug)]
pub struct Jaw {
    pub body: usize,
    pub side: f32,
    pub y: f32,
    pub outer_z: f32,
    pub inner_z: f32,
    pub phase: f32,
    pub z: f32,
    pub vz: f32,
}

impl Jaw {
    pub fn new(body: usize, side: f32, y: f32, outer_z: f32, inner_z: f32, phase: f32) -> Self {
        let mut j = Self {
            body,
            side,
            y,
            outer_z,
            inner_z,
            phase,
            z: outer_z,
            vz: 0.0,
        };
        j.eval(0.0);
        j
    }

    fn eval(&mut self, rate: f32) {
        let s = 0.5 - 0.5 * (self.phase * TAU).cos();
        let ds = 0.5 * TAU * rate * (self.phase * TAU).sin();
        self.z = self.outer_z + (self.inner_z - self.outer_z) * s;
        self.vz = (self.inner_z - self.outer_z) * ds;
    }

    fn step(&mut self, dt: f32) {
        const RATE: f32 = 0.45;
        self.phase = (self.phase + RATE * dt).rem_euclid(1.0);
        self.eval(RATE);
    }

    fn pose(&self) -> (usize, Vec3, Quat, Vec3) {
        let turn = Quat::from_rotation_x(if self.side > 0.0 {
            std::f32::consts::FRAC_PI_2
        } else {
            -std::f32::consts::FRAC_PI_2
        });
        (
            self.body,
            vec3(0.0, self.y, self.z),
            turn,
            vec3(0.0, 0.0, self.vz),
        )
    }
}

/// One retractable release trapdoor at the top of Drop shaft.
#[derive(Clone, Copy, Debug)]
pub struct Trap {
    pub body: usize,
    pub at: Vec3,
    pub delay: f32,
    pub open: bool,
}

/// Side-view vertical Plinko crusher shaft with 3-car drop wave, 20 t overhead block, and floor blast.
#[derive(Clone, Debug)]
pub struct Chute {
    pub dropped: bool,
    pub elapsed: f32,
    pub anvil: usize,
    pub anvil_y: f32,
    pub anvil_vy: f32,
    pub anvil_falling: bool,
    pub charges: usize,
    pub traps: Vec<Trap>,
    pub paddles: Vec<Paddle>,
    pub jaws: Vec<Jaw>,
    pub blasts: Vec<Vec3>,
}

impl Chute {
    pub fn new(anvil: usize, traps: Vec<Trap>, paddles: Vec<Paddle>, jaws: Vec<Jaw>) -> Self {
        Self {
            dropped: false,
            elapsed: 0.0,
            anvil,
            anvil_y: 21.8,
            anvil_vy: 0.0,
            anvil_falling: false,
            charges: 2,
            traps,
            paddles,
            jaws,
            blasts: Vec::new(),
        }
    }

    pub fn drop_cars(&mut self, cars: &mut [Car]) {
        if std::mem::replace(&mut self.dropped, true) {
            return;
        }
        for car in cars {
            car.handbrake = false;
            car.wake();
        }
    }

    pub fn drop_anvil(&mut self) {
        self.dropped = true;
        self.anvil_falling = true;
    }

    pub fn floor_blast(&mut self, cars: &mut [Car]) {
        if self.charges == 0 {
            return;
        }
        self.charges -= 1;
        self.blasts.push(vec3(0.0, 0.8, -2.0));
        self.blasts.push(vec3(0.0, 0.8, 2.0));
        for (k, car) in cars.iter_mut().enumerate() {
            if car.at.y < 10.0 {
                car.handbrake = false;
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                car.boost(vec3(0.0, 15.5, side * 3.8));
            }
        }
        if self.anvil_y < 6.0 {
            self.anvil_vy = 11.0;
        }
    }

    pub fn step(&mut self, cars: &mut [Car], dt: f32, gravity: f32) {
        if !self.dropped {
            return;
        }
        self.elapsed += dt;
        for (k, trap) in self.traps.iter_mut().enumerate() {
            if !trap.open && self.elapsed >= trap.delay {
                trap.open = true;
                if let Some(car) = cars.get_mut(k) {
                    car.handbrake = false;
                    let nudge = if k % 2 == 0 { 1.8 } else { -1.8 };
                    car.boost(vec3(0.0, -1.5, nudge));
                }
            }
        }
        for paddle in &mut self.paddles {
            paddle.step(dt);
        }
        for jaw in &mut self.jaws {
            jaw.step(dt);
        }
        if !self.anvil_falling && self.elapsed >= 5.2 {
            self.anvil_falling = true;
        }
        if self.anvil_falling {
            self.anvil_vy -= gravity * 1.15 * dt;
            self.anvil_y += self.anvil_vy * dt;
            if self.anvil_y < 1.1 {
                self.anvil_y = 1.1;
                self.anvil_vy = 0.0;
            }
        }
    }

    pub fn pressing(&self) -> bool {
        self.dropped
            && (self.anvil_vy < -1.0
                || !self.paddles.is_empty()
                || self.jaws.iter().any(|j| j.vz.abs() > 1.0))
    }

    pub fn kinematics(&self) -> Vec<(usize, Vec3, Quat, Vec3)> {
        let mut out =
            Vec::with_capacity(1 + self.traps.len() + self.paddles.len() + self.jaws.len());
        out.push((
            self.anvil,
            vec3(0.0, self.anvil_y, 0.0),
            Quat::IDENTITY,
            vec3(0.0, self.anvil_vy, 0.0),
        ));
        for trap in &self.traps {
            // Closed trapdoor holds the car; opened trapdoor drops out of sight below ground.
            let pos = if trap.open {
                vec3(0.0, -30.0, trap.at.z)
            } else {
                trap.at
            };
            out.push((trap.body, pos, Quat::IDENTITY, Vec3::ZERO));
        }
        out.extend(self.paddles.iter().map(Paddle::pose));
        out.extend(self.jaws.iter().map(Jaw::pose));
        out
    }

    pub fn links(&self, body_pos: &impl Fn(usize) -> Vec3) -> Vec<(Vec3, Vec3, f32, Link)> {
        let mut out = Vec::new();
        let top = 24.5;
        // Overhead crane gantry framing the top of the shaft.
        out.push((
            vec3(2.8, top, -8.5),
            vec3(2.8, top, 8.5),
            0.24,
            Link::Yellow,
        ));
        if !self.anvil_falling {
            let at = body_pos(self.anvil);
            for dz in [-1.2, 1.2] {
                out.push((
                    at + vec3(0.0, 0.65, dz),
                    vec3(0.0, top, dz),
                    0.04,
                    Link::Rope,
                ));
            }
        }
        out
    }

    pub fn drain_blasts(&mut self) -> Vec<Vec3> {
        std::mem::take(&mut self.blasts)
    }
}

/// Target ramming speeds for Plow run: Light, Heavy, Max (m/s).
pub const RAM_SPEEDS: [f32; 3] = [15.0, 21.0, 27.5];
/// Wedge scoop multiplier for each ramming power level.
pub const RAM_PUSH: [f32; 3] = [0.7, 1.05, 1.5];

/// Side-view downhill scrapyard plow run: nose-mounted steel wedge plow, roof rocket boost,
/// and hood bomb blast through wooden shacks, crate barricades, and parked junker cars.
#[derive(Clone, Debug)]
pub struct Ram {
    /// Selected ramming rig speed (`0..3`: Light, Heavy, Max).
    pub power: usize,
    /// Whether the roof rocket auto-fires at launch.
    pub armed: bool,
    /// Whether the run has started.
    pub gone: bool,
    /// Whether mid-run Boost! was triggered.
    pub boosted: bool,
    /// Whether the nose hood bomb has detonated.
    pub bombed: bool,
    /// Remaining roof rocket fuel, in seconds.
    pub fuel: f32,
    /// Whether the roof rocket is actively burning this step.
    pub firing: bool,
    /// Guided steel wedge plow body riding on the hero car's front pushbars.
    pub plow: usize,
    pub plow_at: Vec3,
    pub plow_turn: Quat,
    pub plow_vel: Vec3,
    /// Track end z coordinate where drive assistance cuts out.
    pub track_end: f32,
    pub elapsed: f32,
    pub blasts: Vec<Vec3>,
    /// Initial positions of parked junker target cars (`cars[1..]`).
    pub target_homes: Vec<Vec3>,
    pub smashed: usize,
}

impl Ram {
    pub fn new(plow: usize, start_pos: Vec3, track_end: f32) -> Self {
        Self {
            power: 1,
            armed: true,
            gone: false,
            boosted: false,
            bombed: false,
            fuel: 2.3,
            firing: false,
            plow,
            plow_at: start_pos + vec3(0.0, 0.56, 2.8),
            plow_turn: Quat::from_rotation_x(-0.34),
            plow_vel: Vec3::ZERO,
            track_end,
            elapsed: 0.0,
            blasts: Vec::new(),
            target_homes: Vec::new(),
            smashed: 0,
        }
    }

    pub fn go(&mut self, cars: &mut [Car]) {
        if std::mem::replace(&mut self.gone, true) {
            return;
        }
        self.target_homes = cars.iter().skip(1).map(|c| c.at).collect();
        cars[0].handbrake = false;
        let speed = RAM_SPEEDS[self.power];
        cars[0].boost(vec3(0.0, -0.4, speed * 0.72));
    }

    pub fn toggle_or_boost(&mut self) {
        if !self.gone {
            self.armed = !self.armed;
        } else if self.fuel > 0.05 {
            self.boosted = true;
        }
    }

    pub fn detonate(&mut self, cars: &mut [Car]) {
        if !self.gone || self.bombed {
            return;
        }
        self.bombed = true;
        let center = self.plow_at + vec3(0.0, 0.35, 0.5);
        self.blasts.push(center);
        // Blast parked junker cars within reach forward and skyward.
        for car in cars.iter_mut().skip(1) {
            let off = car.at - center;
            let dist = off.length();
            if dist < 12.5 {
                let falloff = (1.0 - dist / 12.5).powf(1.4);
                let dir = (off.with_x(0.0).normalize_or(Vec3::Z) + Vec3::Y * 0.85).normalize();
                car.handbrake = false;
                car.wake();
                car.boost(dir * (20.0 * falloff));
            }
        }
        // Small forward kick to keep hero momentum through the shockwave.
        cars[0].boost(vec3(0.0, 1.2, 2.5));
    }

    pub fn sync_plow(&mut self, car: &Car) {
        // `size.z` is already the half-length of the car, so `front_z + 0.55` clears the bumper.
        let front_z = car.make.figures().size.z;
        let forward = (car.turn * Vec3::Z).normalize_or(Vec3::Z);
        let up = (car.turn * Vec3::Y).normalize_or(Vec3::Y);
        self.plow_at = car.at + forward * (front_z + 0.55) + up * 0.54;
        self.plow_turn = car.turn * Quat::from_rotation_x(-0.34);
        self.plow_vel = car.velocity;
    }

    pub fn step(&mut self, cars: &mut [Car], dt: f32) {
        self.firing = false;
        if cars.is_empty() {
            return;
        }
        self.sync_plow(&cars[0]);
        if !self.gone {
            return;
        }
        self.elapsed += dt;
        let target_v = RAM_SPEEDS[self.power];
        let push = RAM_PUSH[self.power];

        // Steady downhill ramming drive while upright and before the end wall.
        {
            let hero = &mut cars[0];
            hero.handbrake = false;
            let forward = (hero.turn * Vec3::Z).normalize_or(Vec3::Z);
            let upright = (hero.turn * Vec3::Y).y > 0.35;
            if hero.at.z < self.track_end - 6.0 && self.elapsed < 10.5 && upright {
                let deficit = (target_v - hero.velocity.z).clamp(0.0, 9.0);
                if deficit > 0.2 {
                    let dir = (forward * 0.78 + Vec3::Z * 0.22).normalize_or(Vec3::Z);
                    hero.boost(dir * (deficit * 1.45 * dt));
                }
            }
            // Roof rocket: initial 0.9s launch burst if armed, plus manual mid-run Boost!.
            let auto_burn = self.armed && self.elapsed < 0.9 && self.fuel > 1.35;
            let air_burn = self.boosted && self.fuel > 0.0;
            if auto_burn || air_burn {
                self.firing = true;
                self.fuel = (self.fuel - dt).max(0.0);
                let dir = (forward * 0.92 + Vec3::Y * 0.08).normalize_or(Vec3::Z);
                hero.boost(dir * (19.0 * dt));
            }
        }

        // Wedge plow scoops parked junker cars upward and forward on contact.
        let hero_vz = cars[0].velocity.z;
        let plow_at = self.plow_at;
        if hero_vz > 4.0 {
            for target in cars.iter_mut().skip(1) {
                let off = target.at - plow_at;
                let dist = off.with_x(0.0).length();
                if dist < 3.4 && off.z > -1.4 {
                    target.handbrake = false;
                    target.wake();
                    let scale = ((hero_vz / 18.0).clamp(0.4, 1.5)) * push;
                    target.boost(vec3(0.0, 7.5 * scale, 8.2 * scale) * (dt * 6.0).min(0.45));
                }
            }
        }

        self.sync_plow(&cars[0]);

        // Count smashed junker cars (displaced or crumpled).
        self.smashed = cars
            .iter()
            .skip(1)
            .enumerate()
            .filter(|(i, car)| {
                let moved = self
                    .target_homes
                    .get(*i)
                    .is_some_and(|home| car.at.distance(*home) > 1.2);
                moved || car.jolt > 5.0 || car.hurt > 200.0
            })
            .count();
    }

    pub fn pressing(&self) -> bool {
        self.gone && self.plow_vel.length() > 3.0
    }

    pub fn exhaust(&self, cars: &[Car]) -> Option<(Vec3, Vec3)> {
        if !self.firing || cars.is_empty() {
            return None;
        }
        let car = &cars[0];
        let back = -(car.turn * Vec3::Z);
        let at = car.at + car.turn * vec3(0.0, 1.0, -1.7);
        Some((at, back * 15.0 + car.velocity * 0.4))
    }

    pub fn kinematics(&self) -> Vec<(usize, Vec3, Quat, Vec3)> {
        vec![(self.plow, self.plow_at, self.plow_turn, self.plow_vel)]
    }

    pub fn links(&self, _body_pos: &impl Fn(usize) -> Vec3) -> Vec<(Vec3, Vec3, f32, Link)> {
        // Two heavy steel pushbars bolting the wedge plow blade to the front frame rails.
        let mut out = Vec::with_capacity(2);
        let back = -(self.plow_turn * Vec3::Z);
        let right = self.plow_turn * Vec3::X;
        for side in [-0.62, 0.62] {
            let blade = self.plow_at + right * side;
            let mount = blade + back * 0.58;
            out.push((mount, blade, 0.085, Link::Steel));
        }
        out
    }

    pub fn drain_blasts(&mut self) -> Vec<Vec3> {
        std::mem::take(&mut self.blasts)
    }
}
