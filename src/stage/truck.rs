//! The trophy truck in Car. The wheel bearings, axle, control arms and links each
//! follow the body the engine simulates, even when the scene is playing a recording.

mod body;
pub(super) mod mesh;
mod suspension;
mod wheel;

use std::f32::consts::FRAC_PI_2;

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
use crate::{scene::truck as rig, sim::Sim};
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
    Transform::from_xyz(0.0, 0.53, -rig::HALF_BASE - 0.055)
        .with_rotation(Quat::from_rotation_x(-0.55) * Quat::from_rotation_z(FRAC_PI_2))
}

struct Corner {
    shock: Entity,
    shade: Entity,
}

/// What moves on one truck without being a body.
struct Ride {
    drive: Entity,
    corners: [Corner; 4],
}

/// The colors of the rivals in a race.
const COATS: [u32; 3] = [0x1f6bff, 0x2fbf4a, 0xb040f0];

#[derive(Clone, Copy)]
pub(super) enum Mount {
    Chassis,
    Wheel,
    Axle,
    Upright,
    Knuckle,
    Wishbone(usize),
    RearLink(usize),
}

impl Mount {
    /// Which truck a body is a part of, and which part.
    pub fn for_body(sim: &Sim, body: usize) -> Option<(usize, Self)> {
        let car = sim.cars().find(|car| car.bodies().contains(&body))?;
        Some((car.order, Self::of(car, body)?))
    }

    fn of(car: &rig::Truck, body: usize) -> Option<Self> {
        if body == car.chassis {
            return Some(Self::Chassis);
        }
        if body == car.axle {
            return Some(Self::Axle);
        }
        for hub in car.front {
            if body == hub.upright {
                return Some(Self::Upright);
            }
            if body == hub.knuckle {
                return Some(Self::Knuckle);
            }
            if let Some(level) = hub.arms.iter().position(|&k| k == body) {
                return Some(Self::Wishbone(level));
            }
        }
        for pair in car.rear {
            if let Some(level) = pair.iter().position(|&k| k == body) {
                return Some(Self::RearLink(level));
            }
        }
        car.wheels.contains(&body).then_some(Self::Wheel)
    }
}

pub(super) struct Truck {
    pub sky: EnvironmentMapLight,
    paint: Part,
    /// The paint of each rival.
    coats: [Handle<StandardMaterial>; 3],
    /// The start number of each truck.
    digits: [Part; 4],
    trim: Part,
    glass: Part,
    lamps: Part,
    tire: Part,
    rim: Part,
    axle: Part,
    upright: Part,
    knuckle: Part,
    front: [Part; 2],
    rear: [Part; 2],
    shaft: Part,
    shock: Part,
    shade: Part,
    /// In the order of the trucks.
    rides: Vec<Ride>,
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
        let coats = COATS.map(|color| finish(color, 0.27, 0.10));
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
        let body = body::body(0);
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
            coats,
            digits: [0, 1, 2, 3]
                .map(|order| Part::new(world, body::body(order).digits, metal.clone())),
            trim: Part::new(world, body.trim, metal.clone()),
            glass: Part::new(world, body.glass, window),
            lamps: Part::new(world, body.lamps, lit),
            tire: Part::new(world, tire, rubber),
            rim: Part::new(world, rim, metal.clone()),
            axle: Part::new(world, suspension::axle(), metal.clone()),
            upright: Part::new(world, suspension::upright(), metal.clone()),
            knuckle: Part::new(world, suspension::knuckle(), metal.clone()),
            front: [0, 1].map(|level| Part::new(world, suspension::wishbone(level), metal.clone())),
            rear: [0, 1].map(|level| Part::new(world, suspension::rear_link(level), metal.clone())),
            shaft: Part::new(world, suspension::shaft(), metal.clone()),
            shock: Part::new(world, suspension::coilover(), metal),
            shade: Part::new(world, Skin::shade(), shade),
            rides: Vec::new(),
        }
    }

    /// Only the primary finish changes for speed and sleep colors.
    pub fn finish(&self, order: usize, mount: Mount) -> Handle<StandardMaterial> {
        match mount {
            Mount::Chassis => match self.coats.get(order.wrapping_sub(1)) {
                Some(coat) => coat.clone(),
                None => self.paint.finish.clone(),
            },
            Mount::Wheel => self.tire.finish.clone(),
            _ => self.trim.finish.clone(),
        }
    }

    pub fn spawn(&mut self, world: &mut World, order: usize, mount: Mount) -> Entity {
        let part = match mount {
            Mount::Chassis => &self.paint,
            Mount::Wheel => &self.tire,
            Mount::Axle => &self.axle,
            Mount::Upright => &self.upright,
            Mount::Knuckle => &self.knuckle,
            Mount::Wishbone(level) => &self.front[level],
            Mount::RearLink(level) => &self.rear[level],
        };
        let frame = part.spawn(world, Transform::IDENTITY);
        world
            .entity_mut(frame)
            .insert(MeshMaterial3d(self.finish(order, mount)));
        if let Mount::Wheel = mount {
            self.rim.attach(world, frame, Transform::IDENTITY);
        }
        if !matches!(mount, Mount::Chassis) {
            return frame;
        }
        let glass = self.glass.attach(world, frame, Transform::IDENTITY);
        world.entity_mut(glass).insert(NotShadowCaster);
        for part in [&self.trim, &self.lamps, &self.digits[order]] {
            part.attach(world, frame, Transform::IDENTITY);
        }
        for part in [&self.tire, &self.rim] {
            part.attach(world, frame, spare());
        }
        // Bevy removes these children with the chassis on a reset.
        let drive = self.shaft.attach(world, frame, Transform::IDENTITY);
        let corners = [0; 4].map(|_| {
            let shock = self.shock.attach(world, frame, Transform::IDENTITY);
            let shade = self.shade.attach(world, frame, Transform::IDENTITY);
            world.entity_mut(shade).insert(NotShadowCaster);
            Corner { shock, shade }
        });
        self.rides.truncate(order);
        self.rides.push(Ride { drive, corners });
        frame
    }

    pub fn suspend(&self, world: &mut World, sim: &Sim, car: &rig::Truck, shadows: bool) -> bool {
        let Some(ride) = self.rides.get(car.order) else {
            return false;
        };
        let mut changed = false;
        let (at, turn) = sim.shown(car.chassis);
        let inverse = turn.inverse();
        let span = |a: Vec3, b: Vec3| {
            let link = b - a;
            Transform::from_translation(a)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, link.normalize_or(Vec3::Y)))
                .with_scale(vec3(1.0, link.length(), 1.0))
        };
        let local = |body, pin| {
            let (center, rotation) = sim.shown(body);
            inverse * (center - at + rotation * pin)
        };
        let input = local(car.axle, Vec3::Z * 0.195);
        changed |= place(world, ride.drive, span(vec3(0.0, -0.18, 0.27), input));
        for (k, corner) in ride.corners.iter().enumerate() {
            let shock = car.shocks[k];
            changed |= place(
                world,
                corner.shock,
                span(local(shock.arm, shock.foot), shock.top),
            );
            let wheel = car.wheels[k];
            let (center, spin) = sim.shown(wheel);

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
                changed |= place(world, corner.shade, pose);
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if let Some(mut shown) = world.get_mut::<Visibility>(corner.shade)
                && *shown != visibility
            {
                *shown = visibility;
                changed = true;
            }
        }
        changed
    }
}

fn place(world: &mut World, part: Entity, pose: Transform) -> bool {
    if let Some(mut now) = world.get_mut::<Transform>(part)
        && *now != pose
    {
        *now = pose;
        return true;
    }
    false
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
