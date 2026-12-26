//! The truck and the yard in Truck parking.

pub(super) mod shape;
mod truck;
pub(super) mod yard;

use bevy::{
    asset::{Assets, Handle},
    color::Color,
    ecs::{entity::Entity, hierarchy::ChildOf, world::World},
    image::Image,
    light::{EnvironmentMapLight, NotShadowCaster, PointLight, SpotLight},
    math::{Vec3, vec3},
    mesh::{Mesh, Mesh3d},
    pbr::{MeshMaterial3d, StandardMaterial},
    prelude::Transform,
};

use super::{light::maps, rgb, sky::smooth, truck::mesh::Skin};
use crate::{
    scene::{
        Shape,
        semi::{BUMPER, Look, Part, TAIL, Yard},
    },
    sim::Sim,
};
use truck::Model;

/// How bright the sun is, and what is left of it at night, in lux.
pub const SUN: f32 = 5_200.0;
pub const MOON: f32 = 560.0;

/// The trucks and cars. The first one is the player's.
const PAINTS: [u32; 6] = [
    0xc8_24_1e, 0x2c_5a_a0, 0xe4_e2_da, 0x2f_7a_5c, 0xd8_9c_24, 0x4a_50_5a,
];

type Finish = Handle<StandardMaterial>;

#[derive(Clone)]
struct Piece {
    mesh: Handle<Mesh>,
    /// `None` for paint, whose color each truck has of its own.
    finish: Option<Finish>,
}

pub struct Semi {
    day: EnvironmentMapLight,
    night: EnvironmentMapLight,
    tints: [Finish; PAINTS.len()],
    dull: Finish,
    shining: Finish,
    /// Brake and backing lamps, each off and on.
    lamps: [[Finish; 2]; 2],
    /// By `Part`, and the last one for a tractor that is parked.
    parts: [Vec<Piece>; 6],
    lights: [Handle<Mesh>; 2],
    /// One that faces either side, for front wheels and for duals.
    tires: [[Handle<Mesh>; 2]; 2],
    /// Everything that is not a body: tires, lamps and the yard.
    extra: Vec<Entity>,
    wheels: Vec<Entity>,
    glow: Vec<(Entity, bool)>,
}

impl Semi {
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
        let tints = PAINTS.map(|color| finish(color, 0.3, 0.1));
        let metal = finish(0xff_ff_ff, 0.24, 0.85);
        let dull = finish(0xff_ff_ff, 0.72, 0.0);
        let mut lit = |color| {
            paints.add(StandardMaterial {
                base_color: rgb(color),
                unlit: true,
                ..Default::default()
            })
        };
        let shining = lit(0xff_ff_ff);
        let lamps =
            [[0x5a_12_10, 0xff_3a_2c], [0x9a_a0_a4, 0xff_ff_ff]].map(|pair| pair.map(&mut lit));
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut sky = |light: fn(Vec3) -> Vec3, intensity| {
            let [diffuse_map, specular_map] = maps(light, light).map(|image| images.add(image));
            EnvironmentMapLight {
                diffuse_map,
                specular_map,
                intensity,
                ..Default::default()
            }
        };
        let (day, night) = (sky(daylight, 700.0), sky(midnight, 900.0));

        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut piece = |skin: Skin, finish: Option<&Finish>| Piece {
            mesh: meshes.add(skin.mesh()),
            finish: finish.cloned(),
        };
        let mut pieces = |model: Model, wheels: Option<Skin>| {
            let mut all = vec![
                piece(model.paint, None),
                piece(model.metal, Some(&metal)),
                piece(model.dull, Some(&dull)),
                piece(model.lamps, Some(&shining)),
            ];
            all.extend(wheels.map(|skin| piece(skin, Some(&dull))));
            all
        };
        let parts = [
            pieces(truck::tractor(), None),
            pieces(truck::trailer(0.0), None),
            pieces(truck::trailer(1.0), Some(truck::wheels(true))),
            Vec::new(),
            pieces(truck::car(), None),
            pieces(truck::tractor(), Some(truck::wheels(false))),
        ];
        let mut parts = parts;
        parts[Part::Cone as usize] = vec![piece(truck::cone(), Some(&dull))];
        let lights = truck::lights().map(|skin| meshes.add(skin.mesh()));
        let tires = [false, true].map(|deep| {
            [-1.0, 1.0].map(|side| {
                let mut skin = Skin::default();
                shape::wheel(&mut skin, Vec3::ZERO, side, deep);
                meshes.add(skin.mesh())
            })
        });
        Self {
            day,
            night,
            tints,
            dull,
            shining,
            lamps,
            parts,
            lights,
            tires,
            extra: Vec::new(),
            wheels: Vec::new(),
            glow: Vec::new(),
        }
    }

    pub fn sky(&self, night: bool) -> &EnvironmentMapLight {
        if night { &self.night } else { &self.day }
    }

    pub fn clear(&mut self, world: &mut World) {
        self.wheels.clear();
        self.glow.clear();
        for part in self.extra.drain(..) {
            world.despawn(part);
        }
    }

    /// Makes a body. The truck that drives gets its wheels and lamps, and brings the yard.
    pub fn spawn(&mut self, world: &mut World, sim: &Sim, body: usize, part: Part) -> Entity {
        let parked = part == Part::Tractor && sim.bodies[body].fixed;
        let kind = if parked { 5 } else { part as usize };
        let look = sim.game.as_ref().and_then(|game| game.semi());
        let own = look
            .as_ref()
            .is_some_and(|look| [look.tractor, look.trailer].contains(&body));
        let color = sim.bodies[body].color as usize % (PAINTS.len() - 1);
        let tint = &self.tints[if own { 0 } else { 1 + color }];
        let mut whole = None;
        for piece in &self.parts[kind] {
            let paint = piece.finish.as_ref().unwrap_or(tint).clone();
            let next = world
                .spawn((
                    Mesh3d(piece.mesh.clone()),
                    MeshMaterial3d(paint),
                    Transform::IDENTITY,
                ))
                .id();
            match whole {
                None => whole = Some(next),
                Some(whole) => {
                    world.entity_mut(next).insert(ChildOf(whole));
                }
            }
        }
        let whole = whole.expect("every part has pieces");
        if let Some(look) = look {
            if body == look.tractor {
                self.lay(world, &look.yard);
                self.shoe(world, &look);
                if look.yard.night {
                    Self::beam(world, whole, BUMPER + 0.1, 9_000_000.0, 0.62);
                }
            }
            if body == look.trailer {
                if look.yard.night {
                    Self::beam(world, whole, TAIL - 0.1, 1_600_000.0, 0.95);
                }
                for k in 0..2 {
                    let lamp = world.spawn((
                        Mesh3d(self.lights[k].clone()),
                        MeshMaterial3d(self.lamps[k][0].clone()),
                        Transform::IDENTITY,
                        NotShadowCaster,
                        ChildOf(whole),
                    ));
                    self.glow.push((lamp.id(), false));
                }
            }
        }
        whole
    }

    fn shoe(&mut self, world: &mut World, look: &Look) {
        for tire in &look.tires {
            let deep = tire.at.z < 1.0 && tire.at.x.abs() > 1.0;
            let side = usize::from(tire.at.x > 0.0);
            let wheel = world.spawn((
                Mesh3d(self.tires[usize::from(deep)][side].clone()),
                MeshMaterial3d(self.dull.clone()),
                Transform::IDENTITY,
            ));
            self.wheels.push(wheel.id());
            self.extra.push(wheel.id());
        }
    }

    fn lay(&mut self, world: &mut World, yard: &Yard) {
        let finishes = [&self.dull, &self.shining];
        for (skin, finish) in yard::yard(yard).into_iter().zip(finishes) {
            let mesh = world.resource_mut::<Assets<Mesh>>().add(skin.mesh());
            let part = world.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(finish.clone()),
                Transform::IDENTITY,
            ));
            self.extra.push(part.id());
        }
        let mesh = yard::dome(yard.night).mesh();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let dome = world.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(self.shining.clone()),
            Transform::IDENTITY,
            NotShadowCaster,
        ));
        self.extra.push(dome.id());
        if !yard.night {
            return;
        }
        for at in &yard.poles {
            let lamp = world.spawn((
                PointLight {
                    color: Color::srgb(1.0, 0.86, 0.62),
                    intensity: 5_200_000.0,
                    range: 52.0,
                    shadow_maps_enabled: false,
                    ..Default::default()
                },
                Transform::from_xyz(at.x, yard::LAMP - 0.4, at.y),
            ));
            self.extra.push(lamp.id());
        }
    }

    /// One light at the end of a part: both headlights, or what shows the way back.
    fn beam(world: &mut World, part: Entity, z: f32, power: f32, wide: f32) {
        let light = SpotLight {
            color: Color::srgb(1.0, 0.95, 0.85),
            intensity: power,
            range: 45.0,
            outer_angle: wide,
            inner_angle: wide * 0.5,
            shadow_maps_enabled: false,
            ..Default::default()
        };
        let way = vec3(0.0, -0.12, z.signum());
        let from = Transform::from_xyz(0.0, 1.4, z).looking_to(way, Vec3::Y);
        world.spawn((light, from, ChildOf(part)));
    }

    /// Puts wheels where they are now and lights the lamps. Returns whether anything changed.
    pub fn follow(&mut self, world: &mut World, sim: &Sim) -> bool {
        let Some(look) = sim.game.as_ref().and_then(|game| game.semi()) else {
            return false;
        };
        let mut changed = false;
        let bodies = [look.tractor, look.trailer].map(|body| sim.shown(body));
        for (&wheel, tire) in self.wheels.iter().zip(&look.tires) {
            let (at, turn) = bodies[usize::from(tire.trailer)];
            let pose = Transform::from_translation(at + turn * tire.at)
                .with_rotation(turn * truck::rolled(tire.steer, tire.roll));
            if let Some(mut now) = world.get_mut::<Transform>(wheel)
                && *now != pose
            {
                *now = pose;
                changed = true;
            }
        }
        for (k, on) in [look.braking, look.backing].into_iter().enumerate() {
            if let Some((lamp, lit)) = self.glow.get_mut(k)
                && *lit != on
            {
                *lit = on;
                let finish = self.lamps[k][usize::from(on)].clone();
                world.entity_mut(*lamp).insert(MeshMaterial3d(finish));
                changed = true;
            }
        }
        changed
    }
}

/// Which part of the game a body is.
pub fn part(sim: &Sim, body: usize) -> Option<Part> {
    match sim.bodies[body].shape {
        Shape::Semi(part) => Some(part),
        _ => None,
    }
}

/// Whether the lamps are lit.
pub fn night(sim: &Sim) -> bool {
    let look = sim.game.as_ref().and_then(|game| game.semi());
    look.is_some_and(|look| look.yard.night)
}

/// A clear afternoon over a paved yard.
fn daylight(way: Vec3) -> Vec3 {
    let paving = vec3(0.42, 0.42, 0.43);
    let sky = vec3(1.35, 1.48, 1.62).lerp(vec3(0.36, 0.58, 0.92), way.y.max(0.0));
    let sun = way.dot(vec3(-0.44, 0.79, 0.34)).max(0.0).powi(40);
    paving.lerp(sky, smooth(-0.06, 0.1, way.y)) + Vec3::splat(sun * 5.0)
}

/// Dark blue, with the glow of a town all along the horizon.
fn midnight(way: Vec3) -> Vec3 {
    let sky = vec3(0.10, 0.14, 0.26);
    let glow = smooth(-0.05, 0.02, way.y) - smooth(0.02, 0.4, way.y);
    let ground = vec3(0.10, 0.10, 0.12);
    ground.lerp(sky, smooth(-0.06, 0.1, way.y)) + vec3(0.45, 0.32, 0.2) * glow
}
