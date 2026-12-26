//! The driver's place: a steering wheel for the left thumb, two pedals for the right one and
//! the gears between them. Everything else on the scene turns the eye.

use std::f32::consts::TAU;

use bevy::math::Vec2;

use super::drive::{Controls, Gear};

/// How far the wheel turns to either side, in radians.
pub const TURNS: f32 = 1.4 * TAU;
/// The rim's radius, and the middle's, which straightens the wheel. All sizes are in points.
pub const RIM: f32 = 76.0;
pub const HUB: f32 = 21.0;
/// How far a finger may land outside the rim.
const SLOP: f32 = 16.0;
const EDGE: f32 = 12.0;
const PEDAL: Vec2 = Vec2::new(62.0, 134.0);
const KEY: Vec2 = Vec2::new(50.0, 40.0);
/// How fast the middle straightens the wheel and the arrow keys turn it, in radians a second.
const EASE: f32 = 11.0;
const TYPED: f32 = 6.0;
/// How far a finger moves between two frames at most.
const STRIDE: f32 = 64.0;
/// What the controls and the hint take from the scene's height.
pub const BELOW: f32 = 196.0;
pub const ABOVE: f32 = 92.0;

pub const GEARS: [(Gear, &str); 4] = [
    (Gear::Back, "R"),
    (Gear::Neutral, "N"),
    (Gear::Ahead, "D"),
    (Gear::Park, "P"),
];

/// A box on the screen, by its corner and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec2,
    pub size: Vec2,
}

impl Spot {
    pub fn middle(self) -> Vec2 {
        self.at + self.size / 2.0
    }

    fn holds(self, point: Vec2, slack: f32) -> bool {
        let (low, high) = (self.at - slack, self.at + self.size + slack);
        point.cmpge(low).all() && point.cmple(high).all()
    }
}

/// Where everything is on a screen of one size.
#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub wheel: Vec2,
    pub throttle: Spot,
    pub brake: Spot,
    /// In the order of `GEARS`.
    pub gears: [Spot; 4],
    pub view: Spot,
    pub speed: Spot,
}

impl Places {
    pub fn new(area: Vec2) -> Self {
        let low = area.y - EDGE;
        let pedal = |from_right: f32| Spot {
            at: Vec2::new(area.x - EDGE - PEDAL.x - from_right, low - PEDAL.y),
            size: PEDAL,
        };
        let brake = pedal(PEDAL.x + 8.0);
        // Halfway between the wheel and the pedals on a phone, near the pedals when unfolded.
        let gap = brake.at.x - (EDGE + 2.0 * RIM);
        let left = brake.at.x - KEY.x - ((gap - KEY.x) / 2.0).min(24.0);
        let gears = std::array::from_fn(|k| Spot {
            at: Vec2::new(left, low - (4 - k) as f32 * (KEY.y + 4.0) + 4.0),
            size: KEY,
        });
        Self {
            wheel: Vec2::new(EDGE + RIM, low - RIM),
            throttle: pedal(0.0),
            brake,
            gears,
            view: Spot {
                at: Vec2::new(area.x - EDGE - 72.0, low - PEDAL.y - 50.0),
                size: Vec2::new(72.0, KEY.y),
            },
            speed: Spot {
                at: Vec2::new(area.x - EDGE - 138.0, low - PEDAL.y - 50.0),
                size: Vec2::new(60.0, KEY.y),
            },
        }
    }
}

/// The controls as they are shown.
#[derive(Clone, Copy, Debug)]
pub struct Cab {
    pub places: Places,
    /// How far the wheel is turned to the left, in radians.
    pub turned: f32,
    /// How far the front wheels are, from −1 to 1, for they follow slowly.
    pub lock: f32,
    pub throttle: f32,
    pub brake: f32,
    pub gear: Gear,
    pub view: &'static str,
    /// In km/h.
    pub speed: f32,
    /// A gear the player should choose next.
    pub wanted: Option<Gear>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Wheel,
    Throttle,
    Brake,
    /// Did all it does when it landed.
    Tap,
    Eye,
}

/// What fingers asked of the eye since the last frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    pub by: Vec2,
    /// How many times nearer it goes.
    pub nearer: f32,
    pub next: bool,
}

/// What the hands do.
pub struct Hands {
    area: Vec2,
    fingers: Vec<(Role, Vec2)>,
    /// How far the wheel is turned to the left, in radians.
    pub turned: f32,
    /// The wheel is on its way back to the middle.
    easing: bool,
    pub throttle: f32,
    pub brake: f32,
    pub gear: Gear,
    pub look: Look,
    /// There is only one finger or a mouse, so the throttle stays where it is left.
    pub latch: bool,
    /// Which arrow keys are down: left, right, up and down.
    keys: [bool; 4],
}

impl Hands {
    pub fn new(gear: Gear) -> Self {
        Self {
            area: Vec2::new(412.0, 718.0),
            fingers: Vec::new(),
            turned: 0.0,
            easing: false,
            throttle: 0.0,
            brake: 0.0,
            gear,
            look: Look::default(),
            latch: false,
            keys: [false; 4],
        }
    }

    pub fn area(&self) -> Vec2 {
        self.area
    }

    pub fn places(&self) -> Places {
        Places::new(self.area)
    }

    pub fn controls(&self) -> Controls {
        let [.., up, down] = self.keys;
        Controls {
            wheel: self.turned / TURNS,
            throttle: if up { 1.0 } else { self.throttle },
            brake: if down {
                self.brake.max(0.6)
            } else {
                self.brake
            },
            gear: self.gear,
        }
    }

    /// Lets go of everything but the wheel, when the level ends.
    pub fn drop(&mut self) {
        self.fingers.clear();
        self.keys = [false; 4];
        (self.throttle, self.brake) = (0.0, 0.0);
    }

    /// A finger landed.
    pub fn land(&mut self, at: Vec2, area: Vec2) {
        self.area = area;
        let places = self.places();
        let from = at.distance(places.wheel);
        let gear = places.gears.iter().position(|spot| spot.holds(at, 2.0));
        let role = if from < HUB {
            self.easing = true;
            Role::Tap
        } else if from < RIM + SLOP {
            self.easing = false;
            Role::Wheel
        } else if let Some(k) = gear {
            self.shift(GEARS[k].0);
            Role::Tap
        } else if places.view.holds(at, 2.0) {
            self.look.next = true;
            Role::Tap
        } else if places.throttle.holds(at, 4.0) {
            Role::Throttle
        } else if places.brake.holds(at, 4.0) {
            // Nobody brakes and pulls at once.
            self.throttle = 0.0;
            Role::Brake
        } else {
            Role::Eye
        };
        self.fingers.push((role, at));
        self.press();
    }

    pub fn shift(&mut self, gear: Gear) {
        self.gear = gear;
        self.throttle = 0.0;
    }

    /// Follows every finger to where it is now.
    pub fn follow(&mut self, now: &[Vec2], area: Vec2) {
        self.area = area;
        let hub = self.places().wheel;
        let mut free: Vec<Vec2> = now.to_vec();
        let before = std::mem::take(&mut self.fingers);
        let mut eyes = Vec::new();
        for (role, was) in before {
            let near = (0..free.len())
                .min_by(|&a, &b| free[a].distance(was).total_cmp(&free[b].distance(was)));
            let Some(k) = near.filter(|&k| free[k].distance(was) < STRIDE) else {
                continue;
            };
            let at = free.swap_remove(k);
            match role {
                Role::Wheel => {
                    let (a, b) = (was - hub, at - hub);
                    if a.length().min(b.length()) > HUB * 0.6 {
                        self.turned = (self.turned - a.angle_to(b)).clamp(-TURNS, TURNS);
                    }
                }
                Role::Eye => eyes.push((was, at)),
                _ => {}
            }
            self.fingers.push((role, at));
        }
        match eyes[..] {
            [(was, at)] => self.look.by += at - was,
            [(a, c), (b, d), ..] => {
                let share = c.distance(d) / a.distance(b).max(1.0);
                self.look.nearer += share.clamp(0.5, 2.0).ln();
            }
            [] => {}
        }
        for at in free {
            self.land(at, area);
        }
        self.press();
    }

    /// Sets the pedals to where fingers push them.
    fn press(&mut self) {
        let places = self.places();
        let push = |role: Role, spot: Spot| {
            let mut all = self.fingers.iter();
            let (_, at) = all.find(|(other, _)| *other == role)?;
            Some(((spot.at.y + spot.size.y - at.y) / (spot.size.y - 14.0)).clamp(0.12, 1.0))
        };
        let (throttle, brake) = (
            push(Role::Throttle, places.throttle),
            push(Role::Brake, places.brake),
        );
        let left = if self.latch { self.throttle } else { 0.0 };
        self.throttle = throttle.unwrap_or(left);
        self.brake = brake.unwrap_or(0.0);
    }

    /// A key went down or up.
    pub fn typed(&mut self, key: &str, down: bool) -> bool {
        let arrow = ["left", "right", "up", "down"]
            .iter()
            .position(|name| *name == key);
        if let Some(k) = arrow {
            self.keys[k] = down;
            if k < 2 {
                self.easing = false;
            }
            if k == 3 {
                self.throttle = 0.0;
            }
            return true;
        }
        let gear = GEARS
            .iter()
            .find(|(_, name)| name.eq_ignore_ascii_case(key));
        match (gear, key) {
            (Some((gear, _)), _) if down => self.shift(*gear),
            (_, "v") if down => self.look.next = true,
            (_, "space") => self.easing |= down,
            (Some(_), _) | (_, "v") => {}
            _ => return false,
        }
        true
    }

    pub fn step(&mut self, dt: f32) {
        let [left, right, ..] = self.keys;
        let way = f32::from(u8::from(left)) - f32::from(u8::from(right));
        self.turned = (self.turned + way * TYPED * dt).clamp(-TURNS, TURNS);
        if self.easing {
            self.turned -= self.turned.clamp(-EASE * dt, EASE * dt);
            self.easing = self.turned != 0.0;
        }
    }
}
