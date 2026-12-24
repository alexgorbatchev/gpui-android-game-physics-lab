//! What the tweak panel edits.

/// How many dimensions a scene has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Flat,
    Solid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Rapier2d,
    Box2d,
    Rapier3d,
    Box3d,
    Avian3d,
}

impl Engine {
    pub const ALL: [Self; 5] = [
        Self::Rapier2d,
        Self::Box2d,
        Self::Rapier3d,
        Self::Box3d,
        Self::Avian3d,
    ];

    pub fn space(self) -> Space {
        match self {
            Self::Rapier2d | Self::Box2d => Space::Flat,
            Self::Rapier3d | Self::Box3d | Self::Avian3d => Space::Solid,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Rapier2d | Self::Rapier3d => "Rapier",
            Self::Box2d => "Box2D",
            Self::Box3d => "Box3D",
            Self::Avian3d => "Avian",
        }
    }

    /// The crate and version behind it, for the statistics.
    pub fn package(self) -> &'static str {
        match self {
            Self::Rapier2d => "rapier2d 0.36",
            Self::Box2d => "boxdd 0.8 (Box2D)",
            Self::Rapier3d => "rapier3d 0.36",
            Self::Box3d => "boxddd 0.5 (Box3D)",
            Self::Avian3d => "avian3d 0.8 (Bevy ECS)",
        }
    }
}

/// Which color a body wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Palette,
    Speed,
    Sleep,
}

/// How a 3D frame reaches GPUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Bevy renders on GPUI's device and the texture stays on the GPU.
    Shared,
    /// The frame is copied to memory and uploaded again as an image.
    Readback,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tweaks {
    pub bodies: u32,
    /// Downward acceleration in m/s².
    pub gravity: f32,
    /// Sideways acceleration in m/s².
    pub wind: f32,
    pub bounce: f32,
    pub friction: f32,
    /// Substeps in Box2D, Box3D and Avian; solver iterations in Rapier.
    pub substeps: u32,
    /// Physics steps a second.
    pub hertz: u32,
    pub speed: f32,
    pub sleeping: bool,
    /// Whether chains, cables and cloth give way.
    pub tearing: bool,
    pub paint: Paint,
    pub contacts: bool,
    pub velocities: bool,
    pub bounds: bool,
    pub shadows: bool,
    /// Samples a pixel: 1, 2 or 4.
    pub samples: u32,
    /// Share of the screen's own resolution that 3D renders at.
    pub resolution: f32,
    pub zoom: f32,
    pub route: Route,
}

impl Default for Tweaks {
    fn default() -> Self {
        Self {
            bodies: 160,
            gravity: 9.8,
            wind: 0.0,
            bounce: 0.2,
            friction: 0.6,
            substeps: 4,
            hertz: 60,
            speed: 1.0,
            sleeping: true,
            tearing: true,
            paint: Paint::Palette,
            contacts: false,
            velocities: false,
            bounds: false,
            shadows: true,
            samples: 4,
            resolution: 0.75,
            zoom: 1.0,
            route: if cfg!(target_os = "android") {
                Route::Shared
            } else {
                Route::Readback
            },
        }
    }
}
