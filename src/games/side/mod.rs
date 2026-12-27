//! 2.5D side-scroller car mayhem minigames: 3D break-apart vehicles constrained to the x-y plane.

pub mod bridge;
pub mod car;
pub mod factory;
pub mod plow;
pub mod seesaw;
pub mod shaft;
pub mod skijump;
pub mod slingshot;
pub mod tumbler;

use bevy::math::{Quat, Vec2, Vec3, vec3};

use super::{Field, Sight};
use crate::scene::{Body, GRASS, KEG, PALE, ROCK, RUBBER, Recipe, Shape, Trim, UNSEEN, WOOD};

/// Smooth 2.5D side-view camera looking at the x-y plane from +z with a slight downward tilt.
#[derive(Clone, Copy, Debug)]
pub struct SideCam {
    pub focus: Vec2,
    pub dist: f32,
    pub tilt: f32,
    pub field: f32,
}

impl SideCam {
    pub fn new(focus: Vec2, dist: f32) -> Self {
        Self {
            focus,
            dist,
            tilt: 0.08,
            field: 0.56,
        }
    }

    pub fn follow(&mut self, target: Vec2, dist: f32, dt: f32) {
        let rate = 1.0 - (-dt * 4.5).exp();
        self.focus = self.focus.lerp(target, rate);
        self.dist += (dist - self.dist) * (1.0 - (-dt * 2.5).exp());
    }

    pub fn sight(&self) -> Sight {
        let up = self.dist * self.tilt.sin();
        let back = self.dist * self.tilt.cos();
        Sight {
            at: vec3(self.focus.x, self.focus.y + up, back),
            turn: Quat::from_rotation_x(-self.tilt),
            field: self.field,
        }
    }
}

/// Explosive fuel drum that detonates when struck hard or caught in another blast.
#[derive(Clone, Copy, Debug)]
pub struct Keg {
    pub body: usize,
    pub lit: Option<f32>,
    pub gone: bool,
    pub reach: f32,
    pub power: f32,
}

impl Keg {
    pub fn spawn(recipe: &mut Recipe, at: Vec2) -> Self {
        let half = vec3(0.38, 0.48, 0.38);
        let body = recipe.bodies.len();
        recipe.bodies.push(Body {
            color: KEG,
            density: 1.4,
            drag: 0.5,
            planar: true,
            bounce: Some(0.08),
            ..Body::new(Shape::Cuboid(half), vec3(at.x, at.y + half.y, 0.0))
        });
        for level in [-0.26, 0.26] {
            recipe.trims.push(Trim::new(
                body,
                Vec3::Y * level,
                vec3(0.4, 0.05, 0.4),
                RUBBER,
            ));
        }
        recipe
            .trims
            .push(Trim::new(body, Vec3::ZERO, vec3(0.39, 0.14, 0.39), PALE));
        Self {
            body,
            lit: None,
            gone: false,
            reach: 6.2,
            power: 16.0,
        }
    }
}

/// Detonates any kegs hit fast enough, blasting dynamic planar bodies and cars.
/// Returns `(blasts_this_step, blast_centers)`.
pub fn step_kegs(
    kegs: &mut [Keg],
    cars: &mut [car::SideCar],
    field: &mut Field,
    dt: f32,
) -> (u32, Vec<Vec3>) {
    const TRIGGER: f32 = 2.4;
    let mut fired = Vec::new();
    for keg in kegs.iter_mut() {
        if keg.gone {
            continue;
        }
        if let Some(t) = &mut keg.lit {
            *t -= dt;
            if *t <= 0.0 {
                keg.gone = true;
                fired.push((keg.body, field.at(keg.body), keg.reach, keg.power));
            }
        } else if field.speed(keg.body) > TRIGGER {
            keg.lit = Some(0.05);
        }
    }
    let mut centers = Vec::new();
    for (body, center, reach, power) in fired {
        field.remove(body);
        field.bangs.push((center, reach * 0.72));
        field.thump(0.85);
        centers.push(center);
        // Chain-ignite neighboring kegs.
        for other in kegs.iter_mut() {
            if !other.gone && other.lit.is_none() && field.at(other.body).distance(center) < reach {
                other.lit = Some(0.07);
            }
        }
        // Blast dynamic planar bodies in the x-y plane.
        for k in 0..field.bodies.len() {
            if field.bodies[k].fixed || k == body {
                continue;
            }
            let pos = field.at(k);
            let off = (pos - center).with_z(0.0);
            let dist = off.length();
            if dist >= reach {
                continue;
            }
            let falloff = (1.0 - dist / reach).powi(2);
            let dir = if dist > 0.05 { off / dist } else { Vec3::Y };
            let kick = (dir + Vec3::Y * 0.45).normalize() * (power * falloff);
            let vel = field.world.velocity(k) + kick;
            field.world.push(k, vel.clamp_length_max(28.0));
            field
                .world
                .spin(k, Vec3::Z * (dir.x.signum() * -7.0 * falloff));
        }
        for c in cars.iter_mut() {
            c.blast(field, center, reach, power);
        }
    }
    (centers.len() as u32, centers)
}

/// Adds a ghost anchor at body 0 and decorative background hills, trees, and rocks behind the
/// play plane so the 2.5D side view reads with grounded depth without obstructing z = 0.
pub fn backdrop(recipe: &mut Recipe, x_from: f32, x_to: f32, y_at: impl Fn(f32) -> f32) -> usize {
    let anchor = recipe.bodies.len();
    recipe.bodies.push(Body {
        color: UNSEEN,
        layer: crate::scene::Layer::Ghost,
        ..Body::wall(Shape::Cuboid(Vec3::splat(0.1)), Vec3::ZERO)
    });
    let step = 5.4;
    let mut x = x_from;
    let mut i = 0usize;
    while x <= x_to {
        let y = y_at(x);
        // Continuous hillside slab under each tree/rock cluster so nothing floats.
        let ridge_y = y - 14.0;
        recipe.trims.push(Trim::new(
            anchor,
            vec3(x, ridge_y, -8.5),
            vec3(step * 0.56, 14.0, 2.2),
            crate::scene::HULL,
        ));
        let z = -5.6 - (i % 2) as f32 * 1.4;
        let tall = 0.85 + ((i * 7) % 5) as f32 * 0.14;
        let trunk = vec3(0.16, 0.72, 0.16) * tall;
        recipe.trims.push(Trim::new(
            anchor,
            vec3(x, y + trunk.y - 0.15, z),
            trunk,
            WOOD,
        ));
        for (up, r) in [(1.75, 1.05), (2.6, 0.74)] {
            recipe.trims.push(Trim {
                round: true,
                ..Trim::new(
                    anchor,
                    vec3(x, y + up * tall, z),
                    vec3(r, r * 0.9, r) * tall,
                    GRASS,
                )
            });
        }
        if i.is_multiple_of(2) {
            let rz = -7.0;
            let r = 0.45 + (i % 3) as f32 * 0.14;
            let ry = y_at(x + 2.1);
            recipe.trims.push(Trim {
                round: true,
                ..Trim::new(
                    anchor,
                    vec3(x + 2.1, ry + r * 0.15, rz),
                    vec3(r * 1.25, r * 0.55, r),
                    ROCK,
                )
            });
        }
        x += step;
        i += 1;
    }
    anchor
}
