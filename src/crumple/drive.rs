//! What turns the wheels of a family SUV: a 2.5 liter engine, a torque converter, six gears, and
//! drive on all four wheels when the front ones slip. With it, what keeps it in line: brakes
//! that do not lock, traction control and stability control.

use std::f32::consts::TAU;

use super::lattice::{HUBS, TIRE};

/// Between the axles, and between the wheels of one, in meters.
pub const LONG: f32 = HUBS[0].z - HUBS[2].z;
pub const WIDE: f32 = HUBS[0].x - HUBS[1].x;

/// Torque at full throttle, in newton meters, by turns a minute.
const TORQUE: [(f32, f32); 9] = [
    (0.0, 90.0),
    (1_000.0, 160.0),
    (2_000.0, 200.0),
    (3_000.0, 220.0),
    (4_100.0, 233.0),
    (5_000.0, 228.0),
    (6_000.0, 209.0),
    (6_500.0, 180.0),
    (6_900.0, 0.0),
];
const IDLE: f32 = 720.0;
/// Of the engine with its flywheel, and of a wheel around its axle, in kg m².
const FLYWHEEL: f32 = 0.19;
pub const HEFT: f32 = 1.2;
const GEARS: [f32; 6] = [3.30, 1.90, 1.42, 1.0, 0.713, 0.608];
const REVERSE: f32 = 3.7;
const FINAL: f32 = 4.07;
/// How much of the torque gets through all of it.
const WHOLE: f32 = 0.92;
/// How long a shift takes, in seconds.
const SHIFT: f32 = 0.35;
/// How fast the engine turns against wheels that stand, in rad/s for the root of its torque.
const STALL: f32 = 17.0;
/// The most that the brakes hold a front and a rear wheel, in newton meters, and the handbrake.
const BRAKES: [f32; 2] = [2_500.0, 1_250.0];
const HANDBRAKE: f32 = 2_200.0;
/// What drags at a wheel that rolls freely.
const DRAG: f32 = 9.0;
/// How much of the torque can go to the rear.
const REAR: f32 = 0.5;
/// How much steering a car with these tires needs more as it goes faster, in s²/m.
const UNDER: f32 = 0.022;

#[derive(Clone, Copy, Debug)]
pub struct Drive {
    /// How fast the engine turns, in rad/s.
    spin: f32,
    /// From 1, or -1 in reverse.
    pub gear: i8,
    shifting: f32,
    gas: f32,
    brake: f32,
    pub handbrake: bool,
    /// How much of the torque goes to the rear.
    rear: f32,
    /// What traction control leaves of the gas, and the anti-lock brakes of each brake.
    leave: f32,
    holds: [f32; 4],
    /// What stability control brakes each wheel with, in newton meters.
    saves: [f32; 4],
    /// Stability control steps in.
    pub saving: bool,
    /// How much of its power a hot engine has left.
    pub power: f32,
}

impl Default for Drive {
    fn default() -> Self {
        Self {
            spin: IDLE * TAU / 60.0,
            gear: 1,
            shifting: 0.0,
            gas: 0.0,
            brake: 0.0,
            handbrake: false,
            rear: 0.0,
            leave: 1.0,
            holds: [1.0; 4],
            saves: [0.0; 4],
            saving: false,
            power: 1.0,
        }
    }
}

/// What the driver and the car do, as the electronics see it.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    /// The stick: ahead, or brakes and then back.
    pub pedal: f32,
    pub handbrake: bool,
    /// How fast it goes ahead and to its left, in m/s, and turns to its left, in rad/s.
    pub ahead: f32,
    pub aside: f32,
    pub yaw: f32,
    /// How far the front wheels are turned to the left.
    pub steer: f32,
    pub runs: bool,
}

fn mix(a: f32, b: f32, share: f32) -> f32 {
    a + (b - a) * share
}

fn torque(rpm: f32) -> f32 {
    let k = TORQUE.partition_point(|&(at, _)| at <= rpm);
    if k == 0 || k == TORQUE.len() {
        return 0.0;
    }
    let ((a, low), (b, high)) = (TORQUE[k - 1], TORQUE[k]);
    mix(low, high, (rpm - a) / (b - a))
}

impl Drive {
    pub fn rpm(&self) -> f32 {
        self.spin * 60.0 / TAU
    }

    /// Whether the driver, or the car for them, is on the brakes.
    pub fn braking(&self) -> bool {
        self.brake > 0.05
    }

    /// How hard the engine works, from 0 to 1.
    pub fn load(&self) -> f32 {
        self.gas * (self.rpm() / 5_000.0).clamp(0.3, 1.0)
    }

    fn ratio(&self) -> f32 {
        if self.gear < 0 {
            -REVERSE * FINAL
        } else {
            GEARS[self.gear as usize - 1] * FINAL
        }
    }

    /// Moves the pedals, picks a gear and looks after the car, once every `dt` seconds.
    pub fn mind(&mut self, now: Now, dt: f32) {
        let Now { pedal, ahead, .. } = now;
        // Which way it is meant to go.
        let back = if ahead.abs() < 1.2 && pedal != 0.0 {
            pedal < 0.0
        } else {
            self.gear < 0
        };
        let (gas, brake) = if !now.runs {
            // Once it is slow, the electric handbrake stops it.
            (
                0.0,
                (-pedal).max(if ahead.abs() < 3.0 { 0.35 } else { 0.0 }),
            )
        } else if pedal == 0.0 {
            // It holds itself where it stands, as one with an electric handbrake does.
            (0.0, if ahead.abs() < 0.7 { 0.6 } else { 0.0 })
        } else if (pedal < 0.0) == back {
            (pedal.abs(), 0.0)
        } else {
            (0.0, pedal.abs())
        };
        let ease = |from: f32, to: f32, pace: f32| from + (to - from) * (1.0 - (-dt * pace).exp());
        self.gas = ease(self.gas, gas, 11.0);
        self.brake = ease(
            self.brake,
            brake,
            if brake > self.brake { 16.0 } else { 30.0 },
        );
        self.handbrake = now.handbrake;
        self.shift(back, ahead, dt);

        // How fast it should turn for how the wheels are steered, and what the ground allows.
        self.saves = [0.0; 4];
        self.saving = false;
        let should = ahead * now.steer / (LONG * (1.0 + UNDER * ahead * ahead / LONG));
        let most = 0.95 * 9.81 / ahead.max(4.0);
        let off = now.yaw - should.clamp(-most, most);
        if now.runs && ahead > 6.0 && !now.handbrake {
            let slides = (now.aside / ahead).atan().abs();
            let spins = off * now.yaw > 0.0 && (off.abs() > 0.12 || slides > 0.16);
            let pushes = off * should < 0.0 && off.abs() > 0.25;
            if spins {
                // The front wheel on the outside turns it back out.
                let k = usize::from(now.yaw > 0.0);
                self.saves[k] = (off.abs() * 6_000.0).min(1_800.0);
                self.saving = true;
            } else if pushes {
                // The rear wheel on the inside helps it in.
                let k = 2 + usize::from(should < 0.0);
                self.saves[k] = (off.abs() * 2_400.0).min(800.0);
                self.saving = true;
            }
        }
    }

    fn shift(&mut self, back: bool, ahead: f32, dt: f32) {
        self.shifting = (self.shifting - dt).max(0.0);
        if back != (self.gear < 0) {
            self.gear = if back { -1 } else { 1 };
            self.shifting = SHIFT;
            return;
        }
        if back || self.shifting > 0.0 {
            return;
        }
        let rpm = |gear: i8| ahead / TIRE * GEARS[gear as usize - 1] * FINAL * 60.0 / TAU;
        let now = rpm(self.gear);
        if self.gear < 6 && now > mix(2_000.0, 6_100.0, self.gas.powf(1.4)) {
            self.gear += 1;
            self.shifting = SHIFT;
        } else if self.gear > 1
            && now < mix(1_050.0, 3_000.0, self.gas.powf(1.4))
            && rpm(self.gear - 1) < 5_800.0
        {
            self.gear -= 1;
            self.shifting = SHIFT;
        }
    }

    /// The torque that drives each wheel and the most that brakes it, for one step of `h`
    /// seconds. `rates` is how fast they turn, and `slips` how much faster than the ground goes
    /// by, as a share of that.
    pub fn turn(
        &mut self,
        rates: [f32; 4],
        slips: [f32; 4],
        speed: f32,
        runs: bool,
        h: f32,
    ) -> [(f32, f32); 4] {
        let front = (rates[0] + rates[1]) / 2.0;
        let behind = (rates[2] + rates[3]) / 2.0;
        // The coupling to the rear shuts as the front runs ahead, and a little on full throttle.
        let wants = 0.3 * self.gas + (front - behind).abs() * 0.08;
        self.rear += (wants.min(REAR) - self.rear) * (h * 18.0).min(1.0);
        let ratio = self.ratio();
        let mut out = 0.0;
        if runs {
            let way = ratio.signum();
            let spins = slips.iter().map(|slip| slip * way).fold(0.0, f32::max);
            let slow = spins > 0.16 && self.gas > 0.0;
            self.leave = (self.leave + if slow { -7.0 } else { 5.0 } * h).clamp(0.3, 1.0);
            let shaft = mix(front, behind, self.rear) * ratio;
            let rpm = self.rpm();
            let mut gas = self.gas * self.leave;
            if self.shifting > 0.0 {
                gas *= 0.25;
            }
            // It keeps itself from dying.
            let idles = ((IDLE - rpm) / 120.0).clamp(0.0, 0.6);
            let rubs = 14.0 + 0.0062 * rpm;
            let made = (torque(rpm) * self.power + rubs) * gas.max(idles) - rubs;
            let share = shaft / self.spin.max(1.0);
            let shut = self.gear != 1 && self.gear > 0 && speed > 7.0 && self.shifting <= 0.0;
            let (load, times) = if shut {
                (((self.spin - shaft) * 14.0).clamp(-330.0, 330.0), 1.0)
            } else {
                let grips = ((1.0 - share) / 0.22).clamp(-0.35, 1.0);
                let pump = (self.spin / STALL).powi(2) * grips;
                (
                    pump,
                    1.0 + 0.95 * (1.0 - share.max(0.0) / 0.87).clamp(0.0, 1.0),
                )
            };
            self.spin = (self.spin + (made - load) * h / FLYWHEEL).clamp(30.0, 740.0);
            out = load * times * ratio * WHOLE;
        } else {
            self.spin *= 1.0 - (h * 4.0).min(1.0);
        }
        std::array::from_fn(|k| {
            let share = if k < 2 { 1.0 - self.rear } else { self.rear } / 2.0;
            let hold = &mut self.holds[k];
            let locks = slips[k].abs() > 0.15 && rates[k].abs() * TIRE < speed.abs();
            if locks && speed.abs() > 2.0 {
                *hold = (*hold - 40.0 * h).max(0.1);
            } else if slips[k].abs() < 0.11 {
                *hold = (*hold + 9.0 * h).min(1.0);
            }
            let mut brake = DRAG + self.brake * BRAKES[k / 2] * *hold;
            brake += self.saves[k];
            if self.handbrake && k > 1 {
                brake += HANDBRAKE;
            }
            if !runs {
                brake += 25.0;
            }
            (out * share, brake)
        })
    }
}
