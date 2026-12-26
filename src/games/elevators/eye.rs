//! Where the player looks from, and what a finger points at.

use std::f32::consts::FRAC_PI_2;

use bevy::math::{EulerRot, Quat, Vec2, Vec3};

use super::{
    house::House,
    plan::{self, CAR_HALF, CAR_HIGH, PITCH},
};
use crate::{games::Sight, panel, sim::Ray};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Building,
    Car,
    Inside,
    Lobby,
    Machine,
    Person,
}

impl View {
    pub const ALL: [(&'static str, Self); 6] = [
        ("Building", Self::Building),
        ("Car", Self::Car),
        ("Inside", Self::Inside),
        ("Lobby", Self::Lobby),
        ("Machine", Self::Machine),
        ("Person", Self::Person),
    ];
}

/// What the player picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Nothing,
    Car(usize),
    Floor(usize),
    Person(usize),
}

pub struct Eye {
    pub view: View,
    yaw: f32,
    pitch: f32,
    /// How much nearer it stands than usual, as a factor.
    near: f32,
    /// How far up and to the side the player moved what it looks at.
    pan: Vec2,
    /// What it looks at and from how far, which follow what they should be.
    focus: Vec3,
    back: f32,
    /// How large the scene is, and what the panel covers of it, both in points.
    pub area: Vec2,
    pub covered: Vec2,
    /// Where two fingers were, to zoom.
    pinch: Option<(Vec2, f32)>,
    /// Whether to jump to the next place rather than glide there.
    cut: bool,
}

/// How much it sees from top to bottom, in radians.
const FIELD: f32 = 0.62;
const WIDER: f32 = 1.42;
/// What the bar with the figures and the buttons take of the scene, in points.
const BARS: Vec2 = Vec2::new(84.0, 62.0);

impl Eye {
    pub fn new() -> Self {
        let mut this = Self {
            view: View::Building,
            yaw: 0.0,
            pitch: 0.0,
            near: 1.0,
            pan: Vec2::ZERO,
            focus: Vec3::ZERO,
            back: 60.0,
            area: Vec2::new(412.0, 700.0),
            covered: Vec2::ZERO,
            pinch: None,
            cut: true,
        };
        this.look(View::Building);
        this
    }

    pub fn look(&mut self, view: View) {
        if (view == View::Inside) != (self.view == View::Inside) {
            self.cut = true;
        }
        self.view = view;
        self.near = 1.0;
        self.pan = Vec2::ZERO;
        (self.yaw, self.pitch) = match view {
            View::Building => (0.3, 0.1),
            View::Car => (0.42, 0.16),
            View::Inside => (0.6, 0.1),
            View::Lobby => (-0.34, 0.14),
            View::Machine => (0.12, 0.12),
            View::Person => (0.35, 0.24),
        };
    }

    /// A finger went `by` points across the scene.
    pub fn drag(&mut self, by: Vec2, house: &House) {
        if self.view == View::Inside {
            self.yaw = (self.yaw + by.x * 0.005).rem_euclid(std::f32::consts::TAU);
            self.pitch = (self.pitch + by.y * 0.004).clamp(-1.2, 1.2);
            return;
        }
        // The building is open at the front only.
        self.yaw = (self.yaw - by.x * 0.006).clamp(-1.15, 1.15);
        if self.view == View::Building {
            let high = house.plan.roof();
            let step = 2.0 * self.back * (FIELD / 2.0).tan() / self.area.y.max(1.0);
            self.pan.y = (self.pan.y + by.y * step).clamp(-high * 0.55, high * 0.6);
        } else {
            self.pitch = (self.pitch + by.y * 0.005).clamp(-0.1, 1.2);
        }
    }

    /// Two fingers pinch to come nearer, and move to look elsewhere. Says whether two are down.
    pub fn pinch(&mut self, at: &[Vec2]) -> bool {
        let [a, b, ..] = at else {
            self.pinch = None;
            return false;
        };
        let (middle, wide) = ((*a + *b) / 2.0, a.distance(*b).max(20.0));
        if let Some((was, before)) = self.pinch {
            self.near = (self.near * wide / before).clamp(0.6, 14.0);
            let by = middle - was;
            let step = 2.0 * self.back * (FIELD / 2.0).tan() / self.area.y.max(1.0);
            self.pan += Vec2::new(-by.x, by.y) * step;
            self.pan = self
                .pan
                .clamp(Vec2::new(-24.0, -45.0), Vec2::new(24.0, 45.0));
        }
        self.pinch = Some((middle, wide));
        true
    }

    /// Follows what it looks at. `place` is where the car or the person is.
    pub fn follow(&mut self, house: &House, place: Vec3, open: bool, dt: f32) {
        let covered = if open {
            panel::cover(self.area)
        } else {
            Vec2::ZERO
        };
        let ease = 1.0 - (-dt * 7.0).exp();
        self.covered += (covered - self.covered) * ease;
        let free = (self.area - self.covered).max(Vec2::splat(80.0));
        let share = free / self.area.max(Vec2::ONE);
        let tan = (FIELD / 2.0).tan();
        let aspect = self.area.x / self.area.y.max(1.0);
        // From how far a box of this size fits into what is left of the scene.
        let fit = |wide: f32, high: f32| {
            (wide / 2.0 / (tan * aspect * share.x)).max(high / 2.0 / (tan * share.y))
        };
        let plan = &house.plan;
        let roof = plan.roof();
        let (focus, back) = match self.view {
            View::Building => {
                let bars = if open && covered.y > 0.0 {
                    BARS.with_y(8.0)
                } else {
                    BARS
                };
                let clear = 1.0 - (bars.x + bars.y) / free.y.max(200.0);
                // From the pit to the mast.
                let (low, high) = (-plan::PIT, roof + 4.4);
                let back = fit(plan.half() * 2.0 + 1.6, (high - low) / clear.max(0.4));
                let step = 2.0 * back * tan / self.area.y.max(1.0);
                let middle = (low + high) / 2.0 + (bars.x - bars.y) / 2.0 * step;
                (Vec3::new(0.0, middle, 0.0), back)
            }
            View::Car => (place + Vec3::new(0.0, 1.2, -0.6), fit(6.4, 7.0)),
            View::Inside => (place, 0.0),
            View::Lobby => {
                let back = fit(plan.hall() + 3.0, 6.0);
                // Rather more building than ground, if there is room.
                let spare = back * tan * share.y - 3.0;
                (Vec3::new(0.0, 1.9 + spare * 0.2, 0.4), back)
            }
            View::Machine => {
                let wide = plan.shafts as f32 * PITCH + 2.0;
                (
                    Vec3::new(-plan::STAIRS / 2.0, roof + 1.2, -1.2),
                    fit(wide.max(6.0), 5.5),
                )
            }
            View::Person => (place + Vec3::Y * 1.0, fit(4.6, 5.0)),
        };
        let back = back / self.near;
        let to = focus + Vec3::new(self.pan.x, self.pan.y, 0.0);
        // It sticks to a car that it is in, and stays right with one that it follows.
        let tight = matches!(self.view, View::Inside);
        let quick = if matches!(self.view, View::Car | View::Person) {
            13.0
        } else {
            5.0
        };
        let share = if tight || self.cut {
            1.0
        } else {
            1.0 - (-dt * quick).exp()
        };
        self.cut = false;
        self.focus = self.focus.lerp(to, share);
        self.back += (back - self.back) * share;
    }

    pub fn sight(&self) -> Sight {
        let turn = Quat::from_euler(EulerRot::YXZ, self.yaw, -self.pitch, 0.0);
        if self.view == View::Inside {
            // The eye looks along -z at first, and the doors are at +z.
            let turn = Quat::from_rotation_y(FRAC_PI_2 * 2.0) * turn;
            return Sight {
                at: self.focus,
                turn,
                field: WIDER,
            };
        }
        let tan = (FIELD / 2.0).tan();
        let aspect = self.area.x / self.area.y.max(1.0);
        // So that what it looks at is in the middle of what the panel leaves.
        let off = self.covered / self.area.max(Vec2::ONE) * self.back * tan;
        let aside = turn * Vec3::new(off.x * aspect, -off.y, 0.0);
        Sight {
            at: self.focus + aside + turn * Vec3::Z * self.back,
            turn,
            field: FIELD,
        }
    }

    /// How far away it is from what it looks at.
    pub fn distance(&self) -> f32 {
        self.back
    }

    /// What `ray` meets: a person, a car or a floor.
    pub fn pick(&self, ray: Ray, house: &House, feet: impl Fn(usize) -> Option<Vec3>) -> Target {
        if ray.along.z > -0.05 {
            return Target::Nothing;
        }
        let plan = &house.plan;
        // About a fingertip, at that distance.
        let wide = (self.back * 0.014).clamp(0.3, 0.9);
        let mut best: Option<(f32, usize)> = None;
        if self.back < 62.0 {
            for who in 0..house.people.len() {
                let Some(at) = feet(who) else { continue };
                let to = at + Vec3::Y * 0.9 - ray.from;
                let along = to.dot(ray.along);
                let off = to - ray.along * along;
                let off = Vec2::new(off.x, off.y * 0.45).length() + off.z.abs() * 0.4;
                if along > 0.0 && off < wide && best.is_none_or(|(least, _)| off < least) {
                    best = Some((off, who));
                }
            }
        }
        if let Some((_, who)) = best {
            return Target::Person(who);
        }
        let at = |z: f32| ray.from + ray.along * ((z - ray.from.z) / ray.along.z);
        let shaft = at(-0.6);
        for (k, lift) in house.lifts.iter().enumerate() {
            let up = shaft.y - lift.high();
            if (shaft.x - plan.shaft(k)).abs() < CAR_HALF + 0.2
                && (-0.4..CAR_HIGH + 0.5).contains(&up)
            {
                return Target::Car(k);
            }
        }
        let hall = at(1.0);
        if hall.x.abs() > plan.half() + 0.5 || hall.y < -0.4 || hall.y > plan.roof() {
            return Target::Nothing;
        }
        let floor = (0..plan.floors())
            .rev()
            .find(|&floor| plan.level(floor) <= hall.y + 0.2);
        floor.map_or(Target::Nothing, Target::Floor)
    }
}
