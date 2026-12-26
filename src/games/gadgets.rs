//! Chain reaction: place the missing parts of a machine and run it.

use bevy::math::Vec3;

use super::{Field, Game, Hud, Reach, Verdict};
use crate::{
    camera::Orbit,
    scene::{Body, FLOOR_HALF, Recipe, Shape},
};

struct Gadgets;

pub fn build(_level: usize) -> (Recipe, Box<dyn Game>) {
    let mut recipe = Recipe::default();
    recipe.bodies.push(Body::wall(
        Shape::Cuboid(Vec3::new(FLOOR_HALF, 0.5, FLOOR_HALF)),
        Vec3::new(0.0, -0.5, 0.0),
    ));
    (recipe, Box::new(Gadgets))
}

impl Game for Gadgets {
    fn step(&mut self, _field: &mut Field, _dt: f32, _gravity: f32) {}

    fn reach(&self) -> Reach {
        Reach::Nowhere
    }

    fn view(&self) -> (Vec3, f32) {
        (Vec3::Y, 1.0)
    }

    fn orbit(&self) -> Orbit {
        Orbit::default()
    }

    fn hud(&self) -> Hud {
        Hud::default()
    }

    fn verdict(&self) -> Option<&Verdict> {
        None
    }
}
