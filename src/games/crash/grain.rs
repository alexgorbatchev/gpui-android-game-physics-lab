//! Debris and puffs, for show only. Where each is follows from when it began, so that any
//! moment can be drawn again.

use bevy::math::{Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matter {
    Spark,
    /// Hardened glass, in crumbs.
    Glass,
    /// Clear or colored plastic of a lamp, as 0xRRGGBB.
    Plastic(u32),
    /// Wood.
    Splinter,
    Dust,
    Steam,
    Smoke,
    Water,
}

#[derive(Clone, Copy, Debug)]
pub struct Grain {
    pub matter: Matter,
    pub at: Vec3,
    pub velocity: Vec3,
    /// When it began, by the clock of the scene, and how long it stays.
    pub born: f32,
    pub life: f32,
    pub size: f32,
    /// Anything from 0 to 1, by which it differs from others.
    pub luck: f32,
}

impl Grain {
    /// Whether it flies or drifts at `now`, rather than lie where it fell.
    pub fn flies(&self, now: f32) -> bool {
        now - self.born < self.life.min(1.6)
    }

    /// Where it is at `now`.
    pub fn place(&self, now: f32) -> Vec3 {
        let t = (now - self.born).max(0.0);
        // The air stops a puff soon, and what is hot rises.
        let rise = match self.matter {
            Matter::Steam => 0.9,
            Matter::Smoke => 0.5,
            Matter::Dust => 0.15,
            _ => return self.fall(t),
        };
        self.at + self.velocity * (1.0 - (-t * 2.5).exp()) / 2.5 + Vec3::Y * rise * t
    }

    fn fall(&self, t: f32) -> Vec3 {
        const LOW: f32 = 0.008;
        let fall = self.velocity.y;
        let high = (self.at.y - LOW).max(0.0);
        let land = (fall + (fall * fall + 19.62 * high).sqrt()) / 9.81;
        if t < land || self.matter == Matter::Water {
            return self.at + self.velocity * t - Vec3::Y * (4.905 * t * t);
        }
        // It hops once, and slides on a little.
        let level = self.velocity.with_y(0.0);
        let down = (9.81 * land - fall) * (0.12 + 0.16 * self.luck);
        let hop = 2.0 * down / 9.81;
        let since = t - land;
        let up = if since < hop {
            down * since - 4.905 * since * since
        } else {
            0.0
        };
        let slid = 0.35 * (1.0 - (-since * 3.5).exp()) * (0.4 + 0.6 * self.luck);
        let at = self.at + level * (land + slid);
        vec3(at.x, LOW + up, at.z)
    }
}
