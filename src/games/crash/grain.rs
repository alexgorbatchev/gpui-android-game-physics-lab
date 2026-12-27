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
    /// A ball of fire that turns to smoke, a flame, and the black smoke over it.
    Fire,
    Flame,
    Soot,
    /// What is left of an explosive, and dirt that it threw up.
    Powder,
    Dirt,
    /// A burning bit.
    Ember,
    /// The flash of an explosion, the front of its blast, and a splinter on its way.
    Flash,
    Shock,
    Tracer,
}

impl Matter {
    /// Whether it is a cloud with a texture.
    pub fn billows(self) -> bool {
        matches!(
            self,
            Self::Fire | Self::Flame | Self::Soot | Self::Powder | Self::Dirt
        )
    }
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
        let life = if self.matter.billows() || self.matter == Matter::Ember {
            self.life
        } else {
            self.life.min(1.6)
        };
        now - self.born < life
    }

    /// Where it is at `now`.
    pub fn place(&self, now: f32) -> Vec3 {
        let t = (now - self.born).max(0.0);
        // The air stops a puff soon, and what is hot rises.
        let rise = match self.matter {
            Matter::Steam => 0.9,
            Matter::Smoke => 0.5,
            Matter::Dust => 0.15,
            Matter::Fire | Matter::Flame | Matter::Soot => return self.billow(t),
            Matter::Powder | Matter::Dirt => return self.billow(t),
            Matter::Tracer => return self.at + self.velocity * t,
            _ => return self.fall(t),
        };
        self.at + self.velocity * (1.0 - (-t * 2.5).exp()) / 2.5 + Vec3::Y * rise * t
    }

    /// Where the air takes a cloud: it stops what was thrown, and carries what is hot up and off.
    fn billow(&self, t: f32) -> Vec3 {
        // How fast it stops, how fast it rises in the end, and how soon it does.
        let (stops, rise, soon) = match self.matter {
            Matter::Fire => (3.0, 5.2, 1.3),
            Matter::Flame => (0.9, 0.9, 3.0),
            Matter::Soot => (1.1, 1.5, 2.0),
            Matter::Powder => (5.0, 0.55, 1.0),
            _ => (3.4, 0.12, 1.0),
        };
        let thrown = self.velocity * ((1.0 - (-t * stops).exp()) / stops);
        let up = rise * (t - (1.0 - (-t * soon).exp()) / soon);
        // A light wind, more of it higher up.
        let wind = vec3(0.42, 0.0, 0.2) * (t * (0.3 + up * 0.35).min(1.6));
        let sway = (self.luck * 40.0 + t * (2.0 + self.luck)).sin() * (0.1 * t).min(0.3);
        let at = self.at + thrown + wind + vec3(sway, up, -sway * 0.7);
        at.with_y(at.y.max(0.02))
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
