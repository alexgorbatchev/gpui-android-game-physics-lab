//! Fire, smoke and dirt: many clouds that face the eye, each with a texture. And the light that
//! fire throws on what is around it.

use bevy::{
    asset::{Assets, Handle, RenderAssetUsages},
    camera::visibility::NoFrustumCulling,
    color::Color,
    ecs::{entity::Entity, world::World},
    light::{NotShadowCaster, PointLight},
    material::AlphaMode,
    math::{Quat, Vec2, Vec3, vec3},
    mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology},
    pbr::{MeshMaterial3d, StandardMaterial},
    prelude::{Transform, Visibility},
    render::render_resource::{Extent3d, TextureFormat},
};

use super::super::{
    light::picture,
    sky::{cloud, noise, smooth},
};
use crate::games::crash::{Crash, Grain, Matter, View};

/// How large the picture of one cloud is, and how many there are: smoke in the first row, fire in
/// the second.
const CELL: usize = 128;
const KINDS: usize = 4;

pub struct Billows {
    clouds: (Entity, Handle<Mesh>),
    lamp: Entity,
    /// The clock and the eye that they were drawn for last.
    drawn: Option<(f32, Vec3, Quat, bool)>,
    empty: bool,
}

/// Clouds from the top left, lit from there, with ragged edges. The colors are multiplied with
/// how thick they are already, so that fire can add light where it hides nothing.
fn puffs() -> Vec<u8> {
    let mut data = vec![0; CELL * KINDS * CELL * 2 * 4];
    let far = |at: Vec2| at.length();
    for row in 0..2 {
        for kind in 0..KINDS {
            let seed = vec3(kind as f32 * 13.7, row as f32 * 31.1, 5.0);
            let deep = |at: Vec2| {
                let warp = Vec2::new(
                    noise((at * 1.7).extend(1.0) + seed) - 0.5,
                    noise((at * 1.7).extend(9.0) + seed) - 0.5,
                );
                let at = at + warp * 0.45;
                let lumps = cloud((at * 2.3).extend(3.0) + seed);
                let fine = cloud((at * 6.0).extend(7.0) + seed);
                (1.0 - far(at).powi(2) * 1.05) - (lumps * 0.75 + fine * 0.3 - 0.36)
            };
            for y in 0..CELL {
                for x in 0..CELL {
                    let at = (Vec2::new(x as f32, y as f32) + 0.5) / CELL as f32 * 2.0 - 1.0;
                    let rim = smooth(1.0, 0.72, far(at));
                    let thick = deep(at);
                    let alpha = smooth(0.02, if row == 0 { 0.75 } else { 0.55 }, thick) * rim;
                    let shade = if row == 0 {
                        let lit = thick - deep(at + Vec2::new(-0.11, -0.16));
                        let fine = cloud((at * 4.6).extend(1.0) + seed);
                        (0.8 + lit * 0.9 + (fine - 0.5) * 0.25).clamp(0.45, 1.0)
                    } else {
                        // Bright veins between dark lumps.
                        let vein = 1.0 - (cloud((at * 3.1).extend(2.0) + seed) * 2.0 - 1.0).abs();
                        (0.24 + 0.9 * vein.powi(2)).min(1.0)
                    };
                    let k = ((row * CELL + y) * CELL * KINDS + kind * CELL + x) * 4;
                    let tone = (alpha * shade * 255.0) as u8;
                    data[k..k + 4].copy_from_slice(&[tone, tone, tone, (alpha * 255.0) as u8]);
                }
            }
        }
    }
    data
}

/// The corners of all clouds.
#[derive(Default)]
struct Clouds {
    points: Vec<[f32; 3]>,
    spots: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Clouds {
    fn puff(
        &mut self,
        at: Vec3,
        eye: Quat,
        size: Vec2,
        roll: f32,
        cell: (usize, usize),
        color: [f32; 4],
    ) {
        let k = self.points.len() as u32;
        let (sin, cos) = roll.sin_cos();
        const EDGE: f32 = 0.5 / CELL as f32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let off = Vec2::new(x * cos - y * sin, x * sin + y * cos) * size;
            self.points.push((at + eye * off.extend(0.0)).to_array());
            let (u, v) = ((x + 1.0) / 2.0, (1.0 - y) / 2.0);
            let (u, v) = (u.clamp(EDGE, 1.0 - EDGE), v.clamp(EDGE, 1.0 - EDGE));
            self.spots.push([
                (cell.0 as f32 + u) / KINDS as f32,
                (cell.1 as f32 + v) / 2.0,
            ]);
        }
        self.colors.extend([color; 4]);
        self.indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    fn mesh(mut self) -> Mesh {
        if self.points.is_empty() {
            // An empty mesh cannot be drawn.
            self.puff(
                Vec3::ZERO,
                Quat::IDENTITY,
                Vec2::ZERO,
                0.0,
                (0, 0),
                [0.0; 4],
            );
        }
        let count = self.points.len();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.spots)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }

    /// Draws one as it is at `now`.
    fn grain(&mut self, grain: &Grain, now: f32, eye: Quat) {
        let age = ((now - grain.born) / grain.life).clamp(0.0, 1.0);
        let at = grain.place(now);
        let kind = (grain.luck * 3.999) as usize;
        let roll = (grain.luck - 0.5) * 1.3 + age * (grain.luck - 0.5);
        let mut smoke = |size: f32, color: Vec3, alpha: f32| {
            // The ground would cut it off.
            let at = at.with_y(at.y.max(size * 0.9));
            let color = (color * alpha).extend(alpha).to_array();
            self.puff(at, eye, Vec2::splat(size), roll, (kind, 0), color);
        };
        match grain.matter {
            Matter::Powder => {
                let size = grain.size * (0.5 + 2.1 * age.sqrt());
                let color = Vec3::splat(0.16).lerp(Vec3::splat(0.42), age.sqrt());
                smoke(size, color, 0.5 * (1.0 - age).powf(1.4));
            }
            Matter::Dirt => {
                let size = grain.size * (0.45 + 2.6 * age.sqrt());
                smoke(size, vec3(0.6, 0.55, 0.47), 0.34 * (1.0 - age).powf(1.5));
            }
            Matter::Soot => {
                let size = grain.size * (0.55 + 2.8 * age.sqrt());
                let color = Vec3::splat(0.012).lerp(Vec3::splat(0.075), age);
                let thick = (age * 9.0).min(1.0) * (1.0 - age).powf(1.2);
                smoke(size, color, 0.7 * thick);
            }
            Matter::Fire => {
                let size = grain.size * (0.35 + 1.25 * age.powf(0.45));
                // It cools from its edge, some sooner than others.
                let heat = 1.0 - age / (0.34 + 0.2 * grain.luck);
                let cool = smooth(0.75, 0.1, heat);
                let lit = vec3(0.5, 0.13, 0.02) * heat.max(0.0);
                let color = lit + Vec3::splat(0.014).lerp(Vec3::splat(0.05), age);
                smoke(size, color, (0.25 + 0.55 * cool) * (1.0 - age).powf(1.5));
                if heat > 0.0 {
                    let at = at.with_y(at.y.max(size * 0.9));
                    let color = blaze(heat + 0.16 - 0.42 * (grain.luck * 7.0).fract())
                        * smooth(0.05, 0.4, heat);
                    let alpha = 0.85 * smooth(0.05, 0.6, heat);
                    let size = Vec2::splat(size * 1.02);
                    self.puff(
                        at,
                        eye,
                        size,
                        -roll,
                        (kind, 1),
                        color.extend(alpha).to_array(),
                    );
                }
            }
            Matter::Flame => {
                let heat = 1.0 - age;
                let size = grain.size * (0.5 + 0.75 * age.sqrt()) * (1.0 - 0.45 * age);
                let color = blaze(0.25 + 0.6 * heat) * (age * 8.0).min(1.0) * heat.sqrt() * 0.8;
                // Flames are taller than they are wide.
                let size = Vec2::new(size * 0.72, size * 1.25);
                let at = at.with_y(at.y.max(size.y * 0.8));
                let roll = roll * 0.35;
                self.puff(
                    at,
                    eye,
                    size,
                    roll,
                    (kind, 1),
                    color.extend(0.7 * heat.sqrt()).to_array(),
                );
            }
            _ => {}
        }
    }
}

/// The color of fire, from a dull red to nearly white.
fn blaze(heat: f32) -> Vec3 {
    let heat = heat.clamp(0.0, 1.0);
    let red = vec3(0.8, 0.07, 0.004).lerp(vec3(2.1, 0.52, 0.04), smooth(0.0, 0.55, heat));
    red.lerp(vec3(4.6, 2.3, 0.55), smooth(0.6, 1.0, heat))
}

impl Billows {
    pub fn new(world: &mut World) -> Self {
        let size = Extent3d {
            width: (CELL * KINDS) as u32,
            height: (CELL * 2) as u32,
            ..Default::default()
        };
        let picture = picture(puffs(), size, TextureFormat::Rgba8Unorm, 1);
        let picture = world
            .resource_mut::<Assets<bevy::image::Image>>()
            .add(picture);
        let paint = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color_texture: Some(picture),
                unlit: true,
                alpha_mode: AlphaMode::Premultiplied,
                cull_mode: None,
                fog_enabled: false,
                // Over what else shows through.
                depth_bias: 8.0,
                ..Default::default()
            });
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Clouds::default().mesh());
        let clouds = world.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(paint),
            Transform::IDENTITY,
            NotShadowCaster,
            NoFrustumCulling,
        ));
        let clouds = (clouds.id(), mesh);
        let lamp = world.spawn((
            PointLight {
                color: Color::linear_rgb(1.0, 0.5, 0.18),
                intensity: 0.0,
                range: 26.0,
                shadow_maps_enabled: false,
                ..Default::default()
            },
            Transform::IDENTITY,
            Visibility::Hidden,
        ));
        Self {
            clouds,
            lamp: lamp.id(),
            drawn: None,
            empty: true,
        }
    }

    pub fn clear(self, world: &mut World) {
        world.despawn(self.clouds.0);
        world.despawn(self.lamp);
    }

    /// Draws them as they are at the moment that `view` shows. Gives whether anything changed.
    pub fn follow(
        &mut self,
        world: &mut World,
        crash: &Crash,
        view: &View,
        (eye, turn): (Vec3, Quat),
    ) -> bool {
        let now = view.clock();
        if self.drawn == Some((now, eye, turn, crash.xray)) {
            return false;
        }
        self.drawn = Some((now, eye, turn, crash.xray));
        let glow = crash.glow(now, view.to.cars[0].moment.stood().0);
        if let Some(mut lamp) = world.get_mut::<PointLight>(self.lamp) {
            lamp.intensity = glow.map_or(0.0, |(_, much)| much);
        }
        if let Some(mut place) = world.get_mut::<Transform>(self.lamp) {
            place.translation = glow.map_or(Vec3::ZERO, |(at, _)| at);
        }
        super::show(world, self.lamp, glow.is_some());
        let there = |grain: &&Grain| {
            // Flames would look like beams that gave way.
            grain.matter.billows()
                && !(crash.xray && matches!(grain.matter, Matter::Fire | Matter::Flame))
                && grain.born <= now
                && now < grain.born + grain.life
        };
        let ahead = turn * Vec3::NEG_Z;
        let mut all: Vec<(f32, &Grain)> = crash
            .grains
            .iter()
            .filter(there)
            .map(|grain| ((grain.place(now) - eye).dot(ahead), grain))
            .collect();
        if all.is_empty() && std::mem::replace(&mut self.empty, true) {
            return glow.is_some();
        }
        self.empty = all.is_empty();
        // The farthest first, for they show through each other.
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut clouds = Clouds::default();
        for (_, grain) in all {
            clouds.grain(grain, now, turn);
        }
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let _ = meshes.insert(&self.clouds.1, clouds.mesh());
        true
    }
}
