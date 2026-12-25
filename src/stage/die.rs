//! Dice that look like the real thing: their mesh, their paint, the room they reflect and the
//! shade beneath them. All of it is computed when dice are first shown.

use std::f32::consts::{PI, TAU};

use bevy::{
    asset::{Assets, Handle, RenderAssetUsages},
    color::Color,
    ecs::{entity::Entity, world::World},
    image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::{EnvironmentMapLight, NotShadowCaster},
    material::AlphaMode,
    math::{Quat, Vec2, Vec3},
    mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology},
    pbr::{MeshMaterial3d, StandardMaterial},
    prelude::Transform,
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};
use half::f16;

use super::{
    rgb,
    sky::{cloud, noise, smooth},
};
use crate::{
    games::dice::{face, pips},
    palette,
    scene::{Dice as Luck, GRASS, PALE, WOOD},
};

/// How round the edges are, as a share of half the size.
const ROUND: f32 = 0.24;
/// How many steps half an edge's curve has.
const STEPS: usize = 5;

/// How far a pip reaches from its middle, as a share of half the size, and that of the one.
const PIP: f32 = 0.172;
const ACE: f32 = 0.198;
/// How steep a pip is at its rim.
const STEEP: f32 = 1.7;

/// How many texels a side of the sharpest reflection has.
const ROOM: usize = 64;
/// What a brightness of one in the room is, in candela per square meter.
const BRIGHT: f32 = 420.0;

/// How dark the floor is right beside a die on it.
const SHADE: f32 = 0.72;
/// How far that reaches, in sizes of a die.
const REACH: f32 = 0.95;
/// Points around that shade, and rings.
const SIDES: usize = 40;
const RINGS: usize = 7;

/// How far a side leans at its edges.
const PILLOW: f32 = 0.05;

/// How many texels a sheet of felt or wood has in each direction, and how many meters of the
/// scene it covers.
const SHEET: usize = 512;
const FELT: f32 = 3.0;
const PLANK: Vec2 = Vec2::new(14.0, 1.8);

/// What all dice share.
pub struct Dice {
    pub mesh: Handle<Mesh>,
    /// By the color they are tinted with.
    paints: Vec<(usize, Handle<StandardMaterial>)>,
    pub room: EnvironmentMapLight,
    felt: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    /// The sides and the floor of their tray, by half their size.
    slabs: Vec<(Vec3, Handle<Mesh>)>,
    shade: Handle<Mesh>,
    gloom: Handle<StandardMaterial>,
    /// While there are dice.
    shadow: Option<Entity>,
}

impl Dice {
    pub fn new(world: &mut World) -> Self {
        let start = std::time::Instant::now();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mesh = meshes.add(body());
        let shade = meshes.add(shade(&[]));
        // The app stands still meanwhile, so all cores help.
        let (lights, cloth, timber) = std::thread::scope(|scope| {
            let lights = scope.spawn(room);
            let cloth = scope.spawn(felt);
            let timber = wood();
            let done = "painting cannot fail";
            (
                lights.join().expect(done),
                cloth.join().expect(done),
                timber,
            )
        });
        let mut images = world.resource_mut::<Assets<Image>>();
        let [diffuse_map, specular_map] = lights.map(|image| images.add(image));
        let [cloth, timber] = [cloth, timber].map(|image| images.add(image));
        let mut paints = world.resource_mut::<Assets<StandardMaterial>>();
        let gloom = paints.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..Default::default()
        });
        let felt = paints.add(StandardMaterial {
            base_color_texture: Some(cloth),
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            ..Default::default()
        });
        let wood = paints.add(StandardMaterial {
            base_color_texture: Some(timber),
            perceptual_roughness: 0.5,
            reflectance: 0.35,
            ..Default::default()
        });
        log::info!("dice ready in {:?}", start.elapsed());
        Self {
            mesh,
            paints: Vec::new(),
            room: EnvironmentMapLight {
                diffuse_map,
                specular_map,
                intensity: BRIGHT,
                ..Default::default()
            },
            felt,
            wood,
            slabs: Vec::new(),
            shade,
            gloom,
            shadow: None,
        }
    }

    /// What dice wear in the color numbered `slot`.
    pub fn paint(&mut self, world: &mut World, slot: usize) -> Handle<StandardMaterial> {
        if let Some((_, paint)) = self.paints.iter().find(|(known, _)| *known == slot) {
            return paint.clone();
        }
        let mut paints = world.resource_mut::<Assets<StandardMaterial>>();
        let paint = paints.add(StandardMaterial {
            // Their own color is what their mesh carries.
            base_color: if slot == PALE as usize {
                Color::WHITE
            } else {
                rgb(palette::color(slot))
            },
            perceptual_roughness: 0.2,
            ..Default::default()
        });
        self.paints.push((slot, paint.clone()));
        paint
    }

    /// What their tray is made of, if a part of `color` belongs to it, and that part's mesh.
    pub fn tray(
        &mut self,
        world: &mut World,
        color: u8,
        half: Vec3,
    ) -> Option<(Handle<Mesh>, Handle<StandardMaterial>)> {
        let paint = match color {
            GRASS => self.felt.clone(),
            WOOD => self.wood.clone(),
            _ => return None,
        };
        let known = self.slabs.iter().find(|(known, _)| *known == half);
        let mesh = known.map(|(_, mesh)| mesh.clone()).unwrap_or_else(|| {
            let sheet = if color == GRASS {
                Vec2::splat(FELT)
            } else {
                PLANK
            };
            let mesh = world
                .resource_mut::<Assets<Mesh>>()
                .add(slab(half, sheet, color == WOOD));
            self.slabs.push((half, mesh.clone()));
            mesh
        });
        Some((mesh, paint))
    }

    /// Darkens the floor around dice, by where they are and half their size.
    pub fn ground(&mut self, world: &mut World, dice: &[((Vec3, Quat), f32)]) {
        let mesh = shade(dice);
        if let Some(mut worn) = world.resource_mut::<Assets<Mesh>>().get_mut(&self.shade) {
            *worn = mesh;
        }
        if self.shadow.is_none() {
            let shadow = world.spawn((
                Mesh3d(self.shade.clone()),
                MeshMaterial3d(self.gloom.clone()),
                Transform::IDENTITY,
                NotShadowCaster,
                // It changes all the time and is always in view.
                bevy::camera::visibility::NoFrustumCulling,
            ));
            self.shadow = Some(shadow.id());
        }
    }

    /// Forgets the dice of the scene before.
    pub fn clear(&mut self, world: &mut World) {
        self.slabs.clear();
        if let Some(shadow) = self.shadow.take() {
            world.despawn(shadow);
        }
    }
}

/// Each side's own right and up, and where it faces.
fn axes(side: u8) -> [Vec3; 3] {
    let turn = Quat::from_rotation_arc(Vec3::Z, face(side).1);
    [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| (turn * axis).round())
}

/// A cube of half size one with round edges and drilled pips. Its normals carry the light, for
/// a normal map needs tangents, and a mesh with tangents makes the GPU fault in the emulator.
fn body() -> Mesh {
    let mut all = Grid::default();
    for side in 0..6 {
        all.side(side);
    }
    all.mesh()
}

/// Half the flat part of a side.
const FLAT: f32 = 1.0 - ROUND;
/// The flat part has nine fields, with room for a pip each. This many steps lead along one.
const FIELDS: [f32; 4] = [-FLAT, -0.25, 0.25, FLAT];
const ALONG: usize = 8;
/// Where a pip's rings of points are, as shares of its size. The enamel begins at `PAINT`,
/// where there are two.
const PAINT: f32 = 0.965;
const BOWL: [f32; 9] = [1.25, 1.07, 1.03, PAINT, PAINT, 0.93, 0.8, 0.55, 0.28];
/// Cast resin, black enamel and red, linear.
const RESIN: Vec3 = Vec3::new(0.85, 0.805, 0.71);
const BLACK: Vec3 = Vec3::splat(0.009);
const ROUGE: Vec3 = Vec3::new(0.55, 0.012, 0.016);

#[derive(Default)]
struct Grid {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    corners: Vec<u32>,
}

impl Grid {
    /// Adds a point of a side, `at` it as if the cube were sharp, `deep` below its surface and
    /// leaning by `lean`.
    fn point(&mut self, side: u8, at: Vec2, deep: f32, lean: Vec2, color: Vec3) -> u32 {
        let [right, up, out] = axes(side);
        let place = |at: Vec2| right * at.x + up * at.y;
        let sharp = place(at) + out;
        let inner = sharp.clamp(Vec3::splat(-FLAT), Vec3::splat(FLAT));
        let round = (sharp - inner).normalize();
        // Polishing takes more off near the edges, so no side is quite flat. Where two sides
        // meet they must agree.
        let edge = smooth(1.0, FLAT, at.abs().max_element());
        let normal = (round + place(at * PILLOW * edge + lean)).normalize();
        self.points
            .push((inner + round * ROUND - out * deep).to_array());
        self.normals.push(normal.to_array());
        self.colors.push(color.extend(1.0).to_array());
        self.points.len() as u32 - 1
    }

    fn side(&mut self, side: u8) {
        // Along a side: the curve of one edge from its middle, the flat part, the other edge.
        let curve = (1..=STEPS).map(|k| FLAT + ROUND * (k as f32 / STEPS as f32 * PI / 4.0).tan());
        let high: Vec<f32> = curve.collect();
        let mut marks: Vec<f32> = high.iter().rev().map(|at| -at).collect();
        for pair in FIELDS.windows(2) {
            let step = (pair[1] - pair[0]) / ALONG as f32;
            marks.extend((0..ALONG).map(|k| pair[0] + step * k as f32));
        }
        marks.push(FLAT);
        marks.extend(high);
        let count = marks.len();
        let first = self.points.len() as u32;
        for y in &marks {
            for x in &marks {
                self.point(side, Vec2::new(*x, *y), 0.0, Vec2::ZERO, RESIN);
            }
        }
        let known = |x: usize, y: usize| first + (y * count + x) as u32;
        let flat = STEPS..count - 1 - STEPS;
        for y in 0..count - 1 {
            for x in 0..count - 1 {
                if !(flat.contains(&x) && flat.contains(&y)) {
                    let [a, b] = [known(x, y), known(x + 1, y)];
                    let [c, d] = [known(x + 1, y + 1), known(x, y + 1)];
                    self.corners.extend([a, b, c, a, c, d]);
                }
            }
        }
        let spots = pips(face(side).0);
        for field in 0..9 {
            let (left, low) = (STEPS + field % 3 * ALONG, STEPS + field / 3 * ALONG);
            // Around the field, counterclockwise.
            let rim: Vec<(usize, usize)> = (0..ALONG * 4)
                .map(|k| {
                    let along = k % ALONG;
                    match k / ALONG {
                        0 => (left + along, low),
                        1 => (left + ALONG, low + along),
                        2 => (left + ALONG - along, low + ALONG),
                        _ => (left, low + ALONG - along),
                    }
                })
                .collect();
            let middle = Vec2::new((field % 3) as f32, (field / 3) as f32) / 2.0 - 0.5;
            let mut outer: Vec<u32> = rim.iter().map(|&(x, y)| known(x, y)).collect();
            let (mut deep, mut color) = (0.0, RESIN);
            if spots.iter().any(|spot| spot.distance(middle) < 0.1) {
                let size = reach(spots.len());
                let enamel = if spots.len() == 1 { ROUGE } else { BLACK };
                let mut last = BOWL[0];
                for (k, share) in BOWL.into_iter().enumerate() {
                    // Less light gets to the rim of a hole.
                    let color = if k < 4 {
                        RESIN * (1.0 - 0.25 * smooth(1.25, PAINT, share))
                    } else {
                        enamel
                    };
                    deep += (slope(share) + slope(last)) / 2.0 * (last - share) * size;
                    last = share;
                    let ring = rim.iter().map(|&(x, y)| {
                        let way = (Vec2::new(marks[x], marks[y]) - middle).normalize();
                        let at = middle + way * share * size;
                        self.point(side, at, deep, -way * slope(share), color)
                    });
                    let inner: Vec<u32> = ring.collect();
                    for k in 0..inner.len() {
                        let next = (k + 1) % inner.len();
                        let [a, b, c, d] = [outer[k], outer[next], inner[next], inner[k]];
                        self.corners.extend([a, b, c, a, c, d]);
                    }
                    outer = inner;
                }
                deep += slope(last) / 2.0 * last * size;
                color = enamel;
            }
            let middle = self.point(side, middle, deep, Vec2::ZERO, color);
            for k in 0..outer.len() {
                let next = outer[(k + 1) % outer.len()];
                self.corners.extend([outer[k], next, middle]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.corners))
    }
}

/// How far the pips of a side with so many reach.
fn reach(count: usize) -> f32 {
    if count == 1 { ACE } else { PIP }
}

/// How steep a pip is at a share of its size from the middle: nearly flat where enamel filled
/// it, then up to a rim that polishing rounded off.
fn slope(share: f32) -> f32 {
    STEEP * share.min(1.0).powi(3) * (1.0 - smooth(0.93, 1.07, share))
}

/// A box whose texture covers `sheet` meters, with the grain along its longest side.
fn slab(half: Vec3, sheet: Vec2, rail: bool) -> Mesh {
    let long = if half.x > half.y { Vec3::X } else { Vec3::Y };
    // Only the rails overlap. Keep the felt at z = 0, below the contact shadows.
    let lift = if rail && long == Vec3::X {
        Vec3::Z * 0.01
    } else {
        Vec3::ZERO
    };
    let (mut points, mut normals) = (Vec::new(), Vec::new());
    let (mut spots, mut corners) = (Vec::new(), Vec::new());
    for side in 0..6 {
        let [right, up, out] = axes(side);
        let along = if out.dot(long) == 0.0 { long } else { right };
        let across = out.cross(along);
        let first = points.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let at = (right * x + up * y + out) * half;
            points.push((at + lift).to_array());
            normals.push(out.to_array());
            // Another part of the sheet on every side.
            let spot = Vec2::new(at.dot(along), at.dot(across)) + half.truncate() * 0.37;
            spots.push((spot / sheet).to_array());
        }
        corners.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, spots)
    .with_inserted_indices(Indices::U32(corners))
}

/// Short fibers pressed into cloth.
fn felt() -> Image {
    let mut luck = Luck(0x00FE_1700);
    let mut light = vec![0.0_f32; SHEET * SHEET];
    for _ in 0..42_000 {
        let mut at = Vec2::new(luck.unit(), luck.unit()) * SHEET as f32;
        let mut way = Vec2::from_angle(luck.spread(PI));
        let shine = luck.spread(0.24);
        for _ in 0..12 {
            let [x, y] = [at.x, at.y].map(|k| k.rem_euclid(SHEET as f32) as usize % SHEET);
            light[y * SHEET + x] += shine;
            way = Vec2::from_angle(luck.spread(0.35)).rotate(way);
            at += way;
        }
    }
    let dyed = Vec3::new(0.018, 0.108, 0.052);
    let colors = light
        .iter()
        .map(|light| dyed * (1.0 + light.clamp(-0.6, 1.1)));
    sheet(colors.collect(), ImageAddressMode::Repeat)
}

/// Polished walnut, with the grain along x.
fn wood() -> Image {
    let colors = (0..SHEET * SHEET).map(|k| {
        let at = Vec2::new((k % SHEET) as f32, (k / SHEET) as f32) / SHEET as f32;
        let bend = cloud(Vec3::new(at.x * 3.0, at.y * 1.6, 5.0)) * 2.2;
        let rings = ((at.y * 6.0 + bend) * TAU).sin() * 0.5 + 0.5;
        let grain = cloud(Vec3::new(at.x * 14.0, at.y * 70.0, 2.0));
        let pores = smooth(0.62, 0.8, noise(Vec3::new(at.x * 34.0, at.y * 170.0, 8.0)));
        let dark = Vec3::new(0.030, 0.0085, 0.003);
        let pale = Vec3::new(0.150, 0.050, 0.016);
        dark.lerp(pale, (rings * 0.45 + grain * 0.75).min(1.0)) * (1.0 - 0.5 * pores)
    });
    // Mirrored, for its ends do not meet.
    sheet(colors.collect(), ImageAddressMode::MirrorRepeat)
}

/// A square image that repeats.
fn sheet(mut colors: Vec<Vec3>, repeat: ImageAddressMode) -> Image {
    let (mut data, mut size, mut levels) = (Vec::new(), SHEET, 0);
    loop {
        levels += 1;
        for color in &colors {
            let [r, g, b] = color
                .to_array()
                .map(|part| (encoded(part).clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            data.extend([r, g, b, 255]);
        }
        if size == 1 {
            break;
        }
        let half = size / 2;
        let mean = |k: usize| {
            let k = k / half * 2 * size + k % half * 2;
            (colors[k] + colors[k + 1] + colors[k + size] + colors[k + size + 1]) / 4.0
        };
        colors = (0..half * half).map(mean).collect();
        size = half;
    }
    let extent = Extent3d {
        width: SHEET as u32,
        height: SHEET as u32,
        depth_or_array_layers: 1,
    };
    let mut image = picture(data, extent, TextureFormat::Rgba8UnormSrgb, levels);
    if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
        sampler.address_mode_u = repeat;
        sampler.address_mode_v = repeat;
    }
    image
}

/// A linear share of light as a screen counts it.
fn encoded(part: f32) -> f32 {
    if part <= 0.003_130_8 {
        part * 12.92
    } else {
        1.055 * part.powf(1.0 / 2.4) - 0.055
    }
}

/// Light from a rectangle, by the way to its middle, its size as seen from there, and how soft
/// its edges are.
fn panel(way: Vec3, to: Vec3, half: Vec2, soft: f32) -> f32 {
    let to = to.normalize();
    let ahead = way.dot(to);
    if ahead <= 0.0 {
        return 0.0;
    }
    let right = Vec3::Z.cross(to).normalize_or(Vec3::X);
    let up = to.cross(right);
    let at = Vec2::new(way.dot(right), way.dot(up)) / ahead;
    let edge = |at: f32, half: f32| 1.0 - smooth(half - soft, half + soft, at.abs());
    edge(at.x, half.x) * edge(at.y, half.y)
}

/// The room a tray stands in, as light from a direction. The tray's floor faces up along z.
fn glow(way: Vec3) -> Vec3 {
    let walls = Vec3::new(0.46, 0.42, 0.38);
    let ceiling = Vec3::new(0.72, 0.72, 0.74);
    let felt = Vec3::new(0.10, 0.20, 0.13);
    let above = walls.lerp(ceiling, smooth(0.1, 0.9, way.z));
    // A lamp across the room, and a long light low on the other side.
    let lamp = panel(way, Vec3::new(0.75, -0.5, 0.6), Vec2::splat(0.2), 0.05);
    let low = panel(way, Vec3::new(0.3, -1.0, 0.35), Vec2::new(0.9, 0.12), 0.06);
    felt.lerp(above, smooth(-0.12, 0.06, way.z))
        + Vec3::new(9.0, 6.6, 4.2) * lamp
        + Vec3::new(2.4, 2.2, 2.0) * low
}

/// The tall window with four panes that the sun comes through. The sun itself lights what is
/// dull, so only shiny things need to see it.
fn window(way: Vec3) -> Vec3 {
    let to = Vec3::new(-0.3, 0.52, 0.86);
    let whole = panel(way, to, Vec2::new(0.42, 0.5), 0.03);
    let bars = panel(way, to, Vec2::new(0.022, 0.6), 0.012).max(panel(
        way,
        to,
        Vec2::new(0.6, 0.022),
        0.012,
    ));
    Vec3::new(13.0, 13.8, 14.6) * whole * (1.0 - bars * 0.85)
}

/// The direction of a texel. The shader turns z around, for cubes are left-handed.
fn direction(side: usize, x: usize, y: usize, size: usize) -> Vec3 {
    let share = |k: usize| (k as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let (u, v) = (share(x), share(y));
    let at = match side {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    (at * Vec3::new(1.0, 1.0, -1.0)).normalize()
}

/// The `k`th of `count` points spread evenly over a unit square.
fn even(k: usize, count: usize) -> Vec2 {
    let mirrored = (k as u32).reverse_bits() as f32 / 4_294_967_296.0;
    Vec2::new((k as f32 + 0.5) / count as f32, mirrored)
}

/// The room as seen in a surface so rough that faces `way`.
fn mirrored(way: Vec3, rough: f32) -> Vec3 {
    let glow = |way| glow(way) + window(way);
    if rough == 0.0 {
        return glow(way);
    }
    const COUNT: usize = 96;
    let turn = Quat::from_rotation_arc(Vec3::Z, way);
    let wide = (rough * rough).powi(2);
    let (mut light, mut whole) = (Vec3::ZERO, 0.0);
    for k in 0..COUNT {
        let at = even(k, COUNT);
        let up = ((1.0 - at.y) / (1.0 + (wide - 1.0) * at.y)).sqrt();
        let out = Vec2::from_angle(at.x * TAU) * (1.0 - up * up).max(0.0).sqrt();
        let half = turn * out.extend(up);
        let from = half * 2.0 * way.dot(half) - way;
        let share = from.dot(way);
        if share > 0.0 {
            light += glow(from) * share;
            whole += share;
        }
    }
    light / whole.max(1e-4)
}

/// What lights a surface without shine that faces `way`.
fn spread(way: Vec3) -> Vec3 {
    const COUNT: usize = 512;
    let turn = Quat::from_rotation_arc(Vec3::Z, way);
    let all = (0..COUNT).map(|k| {
        let at = even(k, COUNT);
        let out = Vec2::from_angle(at.x * TAU) * at.y.sqrt();
        glow(turn * out.extend((1.0 - at.y).sqrt()))
    });
    all.sum::<Vec3>() / COUNT as f32
}

/// The room twice, as a cube: what lights dull surfaces, and what shiny ones reflect.
fn room() -> [Image; 2] {
    let cube = |size: usize, levels: u32, light: &dyn Fn(Vec3, f32) -> Vec3| {
        let mut data = Vec::new();
        for side in 0..6 {
            for level in 0..levels {
                let size = size >> level;
                let rough = level as f32 / (levels - 1).max(1) as f32;
                for k in 0..size * size {
                    let light = light(direction(side, k % size, k / size, size), rough);
                    for part in light.extend(1.0).to_array() {
                        data.extend(f16::from_f32(part).to_le_bytes());
                    }
                }
            }
        }
        let extent = Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 6,
        };
        let mut image = picture(data, extent, TextureFormat::Rgba16Float, levels);
        image.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..Default::default()
        });
        image
    };
    [
        cube(8, 1, &|way, _| spread(way)),
        cube(ROOM, ROOM.ilog2() + 1, &mirrored),
    ]
}

/// An image with all of its smaller versions in `data`.
fn picture(data: Vec<u8>, size: Extent3d, format: TextureFormat, levels: u32) -> Image {
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 4,
        ..Default::default()
    });
    image
}

/// The shade around dice, where they keep light from the floor. It fades as they rise.
fn shade(dice: &[((Vec3, Quat), f32)]) -> Mesh {
    let (mut points, mut normals) = (Vec::new(), Vec::new());
    let (mut colors, mut corners) = (Vec::new(), Vec::new());
    for ((at, turn), half) in dice {
        let half = *half;
        let rise = ((at.z - half) / half).max(0.0);
        let dark = SHADE * (-rise * 1.1).exp();
        // The square it stands on, by whichever of its edges lies flattest.
        let flattest = [Vec3::X, Vec3::Y, Vec3::Z]
            .map(|axis| *turn * axis)
            .into_iter()
            .min_by(|a, b| a.z.abs().total_cmp(&b.z.abs()))
            .expect("there are three");
        let along = flattest.truncate().normalize_or(Vec2::X);
        let first = points.len() as u32;
        for ring in 0..RINGS {
            let out = ring as f32 / (RINGS - 1) as f32;
            for k in 0..SIDES {
                let way = Vec2::from_angle(k as f32 / SIDES as f32 * TAU);
                let square = way / way.abs().max_element() * (1.0 - ROUND * 0.7);
                // Corners give less shade than sides.
                let corner = way.x.abs().min(way.y.abs()) * 1.1;
                let far = out * REACH * (1.0 + rise * 0.6);
                let spot = along.rotate(square + way * far) * half;
                points.push((at.truncate() + spot).extend(0.006).to_array());
                normals.push([0.0, 0.0, 1.0]);
                let fade = (1.0 - out).powf(2.2 + corner);
                colors.push([0.0, 0.0, 0.0, dark * fade]);
            }
        }
        let point = |ring: usize, k: usize| first + (ring * SIDES + k % SIDES) as u32;
        for k in 1..SIDES - 1 {
            corners.extend([point(0, 0), point(0, k), point(0, k + 1)]);
        }
        for ring in 0..RINGS - 1 {
            for k in 0..SIDES {
                let [a, b] = [point(ring, k), point(ring, k + 1)];
                let [c, d] = [point(ring + 1, k), point(ring + 1, k + 1)];
                corners.extend([a, c, d, a, d, b]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(corners))
}
