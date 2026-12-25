//! What the phone itself feels: how it is held and shoved, how far it is folded, and every
//! finger on it. A toy plays with these. A computer feels none of it.

use bevy::math::{Vec2, Vec3};

/// Standard gravity, in m/s².
pub const EARTH: f32 = 9.8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feel {
    /// What pulls at loose things inside the phone, in m/s²: to the right, up, and out of the
    /// screen. Gravity and every shove are in it.
    pub pull: Option<Vec3>,
    /// The angle between the halves of an unfolded phone, in degrees. Flat is 180.
    pub fold: Option<f32>,
    /// The fold runs across the screen rather than up and down.
    pub across: bool,
    /// Every finger on the window, in points. `None` where only one can be told.
    pub fingers: Option<Vec<Vec2>>,
}

/// What the phone feels now.
pub fn read() -> Option<Feel> {
    #[cfg(target_os = "android")]
    return Some(crate::android::feel());
    #[cfg(not(target_os = "android"))]
    None
}

/// Turns the sensors on or off. While they are on, the screen neither turns nor goes dark.
pub fn listen(on: bool) {
    #[cfg(target_os = "android")]
    crate::android::listen(on);
    #[cfg(not(target_os = "android"))]
    let _ = on;
}

/// Lets the hand feel a knock, as hard as `strength`, up to 1.
pub fn buzz(strength: f32) {
    #[cfg(target_os = "android")]
    crate::android::buzz(strength);
    #[cfg(not(target_os = "android"))]
    let _ = strength;
}
