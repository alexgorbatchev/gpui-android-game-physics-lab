//! The trophy truck in Car. Its shell and wheels ride on the five bodies the engine
//! already drives. The control arms and shocks span the changing gaps between them.

mod body;
mod mesh;
mod wheel;

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{
    asset::{Assets, Handle},
    ecs::{entity::Entity, hierarchy::ChildOf, world::World},
    image::Image,
    light::{EnvironmentMapLight, NotShadowCaster},
    material::AlphaMode,
    math::{Quat, Vec3, vec3},
    mesh::{Mesh, Mesh3d},
    pbr::{MeshMaterial3d, StandardMaterial},
    prelude::{Transform, Visibility},
};

use super::{light::maps, rgb, sky::smooth};
use crate::sim::Sim;
use mesh::Skin;

const WHITE: u32 = 0xffffff;
const DARK: u32 = 0x10141c;
const STEEL: u32 = 0x414a57;
const ALLOY: u32 = 0xbac5ca;
const ORANGE: u32 = 0xff6506;

struct Part {
    mesh: Handle<Mesh>,
    finish: Handle<StandardMaterial>,
}

impl Part {
    fn new(world: &mut World, skin: Skin, finish: Handle<StandardMaterial>) -> Self {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(skin.mesh());
        Self { mesh, finish }
    }

    fn spawn(&self, world: &mut World, transform: Transform) -> Entity {
        world
            .spawn((
                Mesh3d(self.mesh.clone()),
                MeshMaterial3d(self.finish.clone()),
                transform,
            ))
            .id()
    }

    fn attach(&self, world: &mut World, parent: Entity, transform: Transform) -> Entity {
        let child = self.spawn(world, transform);
        world.entity_mut(child).insert(ChildOf(parent));
        child
    }
}

/// The spare lies against the cage, with its outer face tipped toward the chase camera.
fn spare() -> Transform {
    Transform::from_xyz(0.0, 0.46, -1.15)
        .with_rotation(Quat::from_rotation_x(-0.55) * Quat::from_rotation_z(FRAC_PI_2))
}

fn tower(side: f32, z: f32) -> Vec3 {
    vec3(0.536 * side, 0.352, z)
}

struct Corner {
    arm: Entity,
    shock: Entity,
    shade: Entity,
}

#[derive(Clone, Copy)]
pub(super) enum Mount {
    Chassis,
    Wheel,
}

impl Mount {
    pub fn for_body(sim: &Sim, body: usize) -> Option<Self> {
        let (chassis, wheels) = sim.car()?;
        if body == chassis {
            Some(Self::Chassis)
        } else {
            wheels.contains(&body).then_some(Self::Wheel)
        }
    }
}

pub(super) struct Truck {
    pub sky: EnvironmentMapLight,
    paint: Part,
    trim: Part,
    glass: Part,
    lamps: Part,
    tire: Part,
    rim: Part,
    arm: Part,
    shock: Part,
    shade: Part,
    corners: Vec<Corner>,
}

impl Truck {
    pub fn new(world: &mut World) -> Self {
        let mut paints = world.resource_mut::<Assets<StandardMaterial>>();
        let mut finish = |color, roughness, metallic| {
            paints.add(StandardMaterial {
                base_color: rgb(color),
                perceptual_roughness: roughness,
                metallic,
                ..Default::default()
            })
        };
        let enamel = finish(ORANGE, 0.27, 0.10);
        let metal = finish(WHITE, 0.43, 0.30);
        let rubber = finish(0x303035, 0.78, 0.0);
        let window = paints.add(StandardMaterial {
            base_color: bevy::color::Color::srgba(1.0, 1.0, 1.0, 0.49),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.11,
            metallic: 0.58,
            ..Default::default()
        });
        let shade = paints.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..Default::default()
        });
        let lit = paints.add(StandardMaterial {
            unlit: true,
            ..Default::default()
        });
        let body = body::body();
        let (tire, rim) = wheel::wheel();
        let mut images = world.resource_mut::<Assets<Image>>();
        let [diffuse_map, specular_map] = maps(daylight, reflection).map(|image| images.add(image));
        Self {
            sky: EnvironmentMapLight {
                diffuse_map,
                specular_map,
                intensity: 670.0,
                ..Default::default()
            },
            paint: Part::new(world, body.paint, enamel),
            trim: Part::new(world, body.trim, metal.clone()),
            glass: Part::new(world, body.glass, window),
            lamps: Part::new(world, body.lamps, lit),
            tire: Part::new(world, tire, rubber),
            rim: Part::new(world, rim, metal.clone()),
            arm: Part::new(world, wishbone(), metal.clone()),
            shock: Part::new(world, coilover(), metal),
            shade: Part::new(world, Skin::shade(), shade),
            corners: Vec::new(),
        }
    }

    /// Only the primary finish changes for speed and sleep colors.
    pub fn finish(&self, mount: Mount) -> Handle<StandardMaterial> {
        match mount {
            Mount::Chassis => self.paint.finish.clone(),
            Mount::Wheel => self.tire.finish.clone(),
        }
    }

    pub fn spawn(&mut self, world: &mut World, mount: Mount) -> Entity {
        if let Mount::Wheel = mount {
            let tire = self.tire.spawn(world, Transform::IDENTITY);
            self.rim.attach(world, tire, Transform::IDENTITY);
            return tire;
        }
        let frame = self.paint.spawn(world, Transform::IDENTITY);
        let glass = self.glass.attach(world, frame, Transform::IDENTITY);
        world.entity_mut(glass).insert(NotShadowCaster);
        for part in [&self.trim, &self.lamps] {
            part.attach(world, frame, Transform::IDENTITY);
        }
        for part in [&self.tire, &self.rim] {
            part.attach(world, frame, spare());
        }
        // Bevy removes the links with the chassis on a reset.
        self.corners.clear();
        for _ in 0..4 {
            let arm = self.arm.attach(world, frame, Transform::IDENTITY);
            let shock = self.shock.attach(world, frame, Transform::IDENTITY);
            let shade = self.shade.attach(world, frame, Transform::IDENTITY);
            world.entity_mut(shade).insert(NotShadowCaster);
            self.corners.push(Corner { arm, shock, shade });
        }
        frame
    }

    pub fn suspend(
        &self,
        world: &mut World,
        sim: &Sim,
        chassis: usize,
        wheels: [usize; 4],
        shadows: bool,
    ) {
        let (at, turn) = sim.shown(chassis);
        let inverse = turn.inverse();
        let span = |a: Vec3, b: Vec3| {
            let link = b - a;
            Transform::from_translation(a)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, link.normalize_or(Vec3::Y)))
                .with_scale(vec3(1.0, link.length(), 1.0))
        };
        for (corner, wheel) in self.corners.iter().zip(wheels) {
            let seat = sim.bodies[wheel].at - sim.bodies[chassis].at;
            let (center, spin) = sim.shown(wheel);
            let hub = inverse * (center - at);
            let x = seat.x.signum();
            let inner = vec3(0.28 * x, -0.17, seat.z);
            let outer = hub - vec3(0.1 * x, 0.035, 0.0);
            place(world, corner.arm, span(inner, outer));
            place(
                world,
                corner.shock,
                span(inner.lerp(outer, 0.76), tower(x, seat.z)),
            );

            // Rest the patch on the track, independent of body roll and wheel spin.
            let radius = sim.bodies[wheel].shape.half_extents().y;
            let contact = 1.0 - smooth(radius, radius + 0.28, center.y);
            let visibility = if shadows && contact > 0.01 {
                let axis = spin * Vec3::X;
                let yaw = Quat::from_rotation_y((-axis.z).atan2(axis.x));
                let spot = inverse * (center.with_y(0.006) - at);
                let pose = Transform::from_translation(spot)
                    .with_rotation(inverse * yaw)
                    .with_scale(vec3(0.412 * contact, 1.0, 0.47 * contact));
                place(world, corner.shade, pose);
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if let Some(mut shown) = world.get_mut::<Visibility>(corner.shade)
                && *shown != visibility
            {
                *shown = visibility;
            }
        }
    }
}

fn place(world: &mut World, part: Entity, pose: Transform) {
    if let Some(mut now) = world.get_mut::<Transform>(part)
        && *now != pose
    {
        *now = pose;
    }
}

/// A pale sky over the gray track and a dark band where its walls meet the horizon.
fn daylight(way: Vec3) -> Vec3 {
    let paving = vec3(0.41, 0.40, 0.41);
    let sky = vec3(1.28, 1.48, 1.71).lerp(vec3(0.31, 0.53, 0.84), way.y.max(0.0));
    paving.lerp(sky, smooth(-0.08, 0.13, way.y))
}

fn reflection(way: Vec3) -> Vec3 {
    let wall = smooth(-0.17, -0.14, way.y) - smooth(0.01, 0.035, way.y);
    let horizon = smooth(0.03, 0.075, way.y) - smooth(0.09, 0.34, way.y);
    let cloud = way
        .dot(vec3(-0.87, 0.39, -0.3).normalize())
        .max(0.0)
        .powi(29);
    daylight(way) * (1.0 - wall * 0.95) + Vec3::splat(horizon * 2.6 + cloud * 6.0)
}

/// Each link runs from zero to one along y. Scaling only that axis keeps the thickness.
fn wishbone() -> Skin {
    let mut arm = Skin::default();
    for z in [-0.21, 0.21] {
        arm.rod(Vec3::Z * z, Vec3::Y, 0.035, STEEL);
    }
    arm.rod(
        vec3(0.0, 0.47, -0.115),
        vec3(0.0, 0.47, 0.115),
        0.023,
        ALLOY,
    );
    arm
}

fn coilover() -> Skin {
    let mut shock = Skin::default();
    shock.rod(Vec3::ZERO, Vec3::Y, 0.022, ALLOY);
    shock.rod(Vec3::Y * 0.37, Vec3::Y, 0.041, STEEL);
    for end in [0.12, 0.88] {
        shock.rod(
            Vec3::Y * (end - 0.03),
            Vec3::Y * (end + 0.03),
            0.078,
            ORANGE,
        );
    }
    let coil: Vec<_> = (0..=48)
        .map(|k| {
            let t = k as f32 / 48.0;
            let (s, c) = (TAU * 6.0 * t).sin_cos();
            vec3(0.064 * c, 0.15 + 0.7 * t, 0.064 * s)
        })
        .collect();
    shock.tube(&coil, 0.012, 0xffb620);
    shock
}
