//! The cars that crumple, where they do, and the debris.

mod flame;
mod glass;
mod machine;
mod props;
mod skin;
mod street;

use bevy::{
    asset::{Assets, Handle, RenderAssetUsages},
    camera::visibility::NoFrustumCulling,
    color::{ColorToComponents, LinearRgba},
    ecs::{entity::Entity, hierarchy::ChildOf, world::World},
    image::Image,
    light::{EnvironmentMapLight, NotShadowCaster},
    material::AlphaMode,
    math::{Mat3, Quat, Vec3, vec3},
    mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology},
    pbr::{MeshMaterial3d, StandardMaterial},
    prelude::{Cylinder, Transform, Visibility},
    tasks::ComputeTaskPool,
};

use self::skin::{Fit, Frame, panels};
use super::{
    light::maps,
    rgb,
    semi::yard,
    sky::{cloud, smooth},
};
use crate::{
    crumple::{
        blast::front,
        car::{Pose, Shot, pose, pose_rigid},
        lattice::{Class, Kind, Lattice, lattice},
        make::{Figures, Make},
        shell::{Finish, Owner, Piece, far, shell},
    },
    games::crash::{Crash, Grain, Link, Matter, Prop, Stand, Thing, View},
    sim::Sim,
};

pub const SUN: f32 = 6_400.0;

/// The player's car, and then the others.
const PAINTS: [u32; 10] = [
    0x1f_5c_9e, 0xd8_da_dc, 0x4a_4e_54, 0xa8_98_7c, 0x9a_1f_1c, 0xb8_bc_c0, 0x24_4a_38, 0xd9_7a_1e,
    0x17_19_1c, 0x5c_7f_96,
];
const VAN: u32 = 0xe4_e5_e3;
/// With more cars than this, each one gets fewer triangles.
const MANY: usize = 4;

type Paint = Handle<StandardMaterial>;

struct Paints {
    /// By `Finish`.
    finishes: Vec<Paint>,
    /// Lamps that are lit: heads, brakes.
    lit: [Paint; 2],
    dull: Paint,
    metal: Paint,
    shining: Paint,
    /// Puffs and debris, and tire marks.
    grains: Paint,
    marks: Paint,
    bones: Paint,
    yellow: Paint,
    /// Cast iron, and glazed or varnished things.
    iron: Paint,
    glossy: Paint,
}

/// What a car was drawn from last: the moments, how far between them, and how it was shown.
#[derive(Clone, PartialEq)]
struct Drawn {
    moments: [usize; 3],
    part: f32,
    xray: bool,
    strain: bool,
    /// It is in the way of an eye that looks at another car.
    hidden: bool,
}

/// One car as it stands on the stage.
struct Shown {
    make: Make,
    root: Entity,
    pose: Pose,
    panels: Vec<(Entity, Handle<Mesh>, Fit)>,
    coarse: bool,
    /// Each wheel with what does not roll along with it.
    wheels: [[Entity; 2]; 4],
    /// The tire of each wheel, and the same one without air.
    tires: [[Entity; 2]; 4],
    motor: Entity,
    bones: Option<(Entity, Handle<Mesh>)>,
    braking: bool,
    seen: bool,
    /// Kept, so that no other moment gets the same address.
    shots: Option<[Shot; 2]>,
    drawn: Option<Drawn>,
}

type ShoePart = (Owner, Handle<Mesh>, Finish);
type PropCacheKey = (Prop, [u32; 3], u8);

#[derive(Clone, Copy, PartialEq, Eq)]
struct GrainsState {
    clock: u32,
    count: usize,
    eye: [u32; 3],
    turn: [u32; 4],
    visible: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct SettledState {
    count: usize,
    first_born: u32,
    last_born: u32,
    visible: bool,
}

/// What the wheels of a car look like.
struct Shoes {
    /// What one is made of, by owner: `[full, coarse]`, built lazily on demand.
    parts: [Option<Vec<ShoePart>>; 2],
    /// A tire without air.
    flat: Handle<Mesh>,
}

pub struct Wreck {
    pub sky: EnvironmentMapLight,
    paints: Paints,
    /// The wheels of each make that was there so far.
    shoes: [Option<Shoes>; 3],
    motor: Handle<Mesh>,
    /// What a wheel turns on.
    hub: Handle<Mesh>,
    cars: Vec<Shown>,
    extra: Vec<Entity>,
    grains: Option<(Entity, Handle<Mesh>)>,
    settled: Option<(Entity, Handle<Mesh>)>,
    billows: Option<flame::Billows>,
    grains_state: Option<GrainsState>,
    settled_state: Option<SettledState>,
    settled_at: f32,
    marks: Option<(Entity, Handle<Mesh>, usize)>,
    /// Ropes, arms and beams, all of one mesh.
    rod: Handle<Mesh>,
    links: Vec<Entity>,
    /// Cached meshes for seed-independent props, keyed by `(prop, half_extents_bits, variant)`.
    prop_meshes: Vec<(PropCacheKey, Handle<Mesh>)>,
    /// Whether fire took the gloss off the paint.
    charred: bool,
    /// Frame counter used to stagger coarse car panel mesh rebuilds across frames.
    frame_tick: usize,
}

/// How rough and how metallic something is.
fn gloss(finish: Finish) -> (f32, f32) {
    match finish {
        Finish::Paint => (0.32, 0.25),
        Finish::Trim | Finish::Plastic => (0.5, 0.0),
        Finish::Metal | Finish::Rim => (0.28, 0.9),
        Finish::Disc => (0.5, 0.6),
        Finish::Mechanical | Finish::Radiator => (0.55, 0.4),
        Finish::Windshield | Finish::Glass => (0.06, 0.0),
        Finish::Headlight => (0.12, 0.5),
        Finish::Brakelight | Finish::Signal => (0.4, 0.0),
        Finish::Lens => (0.18, 0.0),
        Finish::Caliper => (0.4, 0.2),
        _ => (0.75, 0.0),
    }
}

fn paints(world: &mut World) -> Paints {
    let mut all = world.resource_mut::<Assets<StandardMaterial>>();
    let finishes = Finish::ALL.map(|finish| {
        let (rough, metallic) = gloss(finish);
        let glass = matches!(finish, Finish::Windshield | Finish::Glass | Finish::Lens);
        all.add(StandardMaterial {
            perceptual_roughness: rough,
            metallic,
            alpha_mode: if glass {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            // Torn metal shows its back.
            double_sided: true,
            cull_mode: None,
            clearcoat: if finish == Finish::Paint { 1.0 } else { 0.0 },
            clearcoat_perceptual_roughness: 0.04,
            ..Default::default()
        })
    });
    let mut lit = |color: Vec3| {
        all.add(StandardMaterial {
            emissive: LinearRgba::rgb(color.x, color.y, color.z),
            perceptual_roughness: 0.15,
            double_sided: true,
            cull_mode: None,
            ..Default::default()
        })
    };
    let lit = [lit(Vec3::new(3.2, 3.1, 2.8)), lit(Vec3::new(0.9, 0.0, 0.0))];
    let mut plain = |rough: f32, metallic: f32| {
        all.add(StandardMaterial {
            perceptual_roughness: rough,
            metallic,
            ..Default::default()
        })
    };
    let (dull, metal) = (plain(0.8, 0.0), plain(0.42, 0.55));
    let (iron, glossy) = (plain(0.5, 0.6), plain(0.3, 0.0));
    let yellow = all.add(StandardMaterial {
        base_color: rgb(0xd8_9c_14),
        perceptual_roughness: 0.5,
        ..Default::default()
    });
    let mut flat = |blend: bool, depth_bias: f32| {
        all.add(StandardMaterial {
            unlit: true,
            alpha_mode: if blend {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            cull_mode: None,
            depth_bias,
            ..Default::default()
        })
    };
    Paints {
        finishes: finishes.to_vec(),
        lit,
        dull,
        metal,
        shining: flat(false, 0.0),
        grains: flat(true, 0.0),
        marks: flat(true, 4.0),
        bones: flat(false, 0.0),
        yellow,
        iron,
        glossy,
    }
}

/// A bright day with a few clouds, and trees all around, which draw the lines on a car.
fn daylight(way: Vec3) -> Vec3 {
    let ground = vec3(0.23, 0.23, 0.235);
    let up = way.y.max(0.0);
    let sky = vec3(1.5, 1.62, 1.75).lerp(vec3(0.28, 0.5, 0.95), smooth(0.0, 0.75, up));
    let puff = smooth(0.52, 0.72, cloud(way * vec3(2.2, 5.0, 2.2) + 4.0)) * smooth(0.05, 0.3, up);
    let sky = sky.lerp(vec3(2.1, 2.1, 2.15), puff);
    let sun = way.dot(vec3(-0.49, 0.79, -0.37)).max(0.0).powi(60);
    let trees = 0.05 + 0.05 * cloud(way * vec3(9.0, 0.0, 9.0));
    let trees = smooth(trees + 0.02, trees - 0.01, way.y) * smooth(-0.03, 0.0, way.y);
    let light = ground.lerp(sky, smooth(-0.02, 0.01, way.y)) + Vec3::splat(sun * 9.0);
    light.lerp(vec3(0.11, 0.14, 0.09), trees)
}

/// A mesh with a color for each corner.
#[derive(Default)]
struct Sheet {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Sheet {
    fn quad(&mut self, corners: [Vec3; 4], colors: [[f32; 4]; 4]) {
        let k = self.points.len() as u32;
        self.points.extend(corners.map(|at| at.to_array()));
        self.normals.extend([[0.0, 1.0, 0.0]; 4]);
        self.colors.extend(colors);
        self.indices.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    fn mesh(mut self, topology: PrimitiveTopology) -> Mesh {
        if self.points.is_empty() {
            // An empty mesh cannot be drawn.
            self.quad([Vec3::ZERO; 4], [[0.0; 4]; 4]);
            if topology == PrimitiveTopology::LineList {
                self.indices.truncate(4);
            }
        }
        Mesh::new(topology, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

fn linear(color: u32) -> Vec3 {
    let [r, g, b, _] = rgb(color).to_linear().to_f32_array();
    vec3(r, g, b)
}

impl Shoes {
    fn build_parts(
        world: &mut World,
        make: Make,
        coarse: bool,
    ) -> (Vec<ShoePart>, Option<Handle<Mesh>>) {
        let figures = make.figures();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut flat = None;
        let mut made = |piece: &Piece| {
            let color = match piece.finish {
                Finish::Rubber => Vec3::splat(0.018),
                Finish::Rim => Vec3::splat(0.55),
                Finish::Disc => Vec3::splat(0.16),
                Finish::Caliper => linear(0xd0_9a_10),
                _ => Vec3::splat(0.08),
            };
            let mut sheet = |put: &dyn Fn(Vec3) -> Vec3| {
                let sheet = Sheet {
                    points: piece.points.iter().map(|&at| put(at).to_array()).collect(),
                    normals: piece.normals.iter().map(Vec3::to_array).collect(),
                    colors: piece
                        .shade
                        .iter()
                        .map(|&shade| (color * shade).extend(1.0).to_array())
                        .collect(),
                    indices: piece.indices.clone(),
                };
                meshes.add(sheet.mesh(PrimitiveTopology::TriangleList))
            };
            if piece.finish == Finish::Rubber && flat.is_none() {
                flat = Some(sheet(&|at| sag(at, figures)));
            }
            (piece.owner, sheet(&|at| at), piece.finish)
        };
        let parts = if coarse {
            far(make)
                .iter()
                .map(|far| &far.piece)
                .filter(|piece| piece.rolls())
                .map(&mut made)
                .collect()
        } else {
            shell(make)
                .iter()
                .filter(|piece| piece.rolls())
                .map(&mut made)
                .collect()
        };
        (parts, flat)
    }

    fn new(world: &mut World, make: Make, coarse: bool) -> Self {
        let (built, flat) = Self::build_parts(world, make, coarse);
        let mut parts = [None, None];
        parts[usize::from(coarse)] = Some(built);
        Self {
            parts,
            flat: flat.expect("a wheel has a tire"),
        }
    }

    fn parts(&mut self, world: &mut World, make: Make, coarse: bool) -> &[ShoePart] {
        let slot = usize::from(coarse);
        if self.parts[slot].is_none() {
            let (built, _) = Self::build_parts(world, make, coarse);
            self.parts[slot] = Some(built);
        }
        self.parts[slot].as_deref().unwrap()
    }
}

impl Wreck {
    pub fn new(world: &mut World) -> Self {
        let paints = paints(world);
        let mut images = world.resource_mut::<Assets<Image>>();
        let [diffuse_map, specular_map] = maps(daylight, daylight).map(|image| images.add(image));
        let sky = EnvironmentMapLight {
            diffuse_map,
            specular_map,
            intensity: 900.0,
            ..Default::default()
        };
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let motor = meshes.add(machine::motor().mesh());
        let hub = meshes.add(machine::hub().mesh());
        let rod = meshes.add(Cylinder::new(1.0, 1.0));
        Self {
            sky,
            paints,
            shoes: [None, None, None],
            motor,
            hub,
            cars: Vec::new(),
            extra: Vec::new(),
            grains: None,
            settled: None,
            billows: None,
            grains_state: None,
            settled_state: None,
            settled_at: -1.0,
            marks: None,
            rod,
            links: Vec::new(),
            prop_meshes: Vec::new(),
            charred: false,
            frame_tick: 0,
        }
    }

    /// Takes down everything that is not a body.
    pub fn clear(&mut self, world: &mut World) {
        let cars = self.cars.drain(..).flat_map(|car| {
            let bones = car.bones.map(|(bones, _)| bones);
            let wheels = car.wheels.into_iter().flatten();
            wheels.chain([car.root, car.motor]).chain(bones)
        });
        let grains = self.grains.take().map(|(grains, _)| grains);
        let settled = self.settled.take().map(|(settled, _)| settled);
        self.grains_state = None;
        self.settled_state = None;
        self.settled_at = -1.0;
        if let Some(billows) = self.billows.take() {
            billows.clear(world);
        }
        let marks = self.marks.take().map(|(marks, ..)| marks);
        let all = cars.chain(self.extra.drain(..)).chain(self.links.drain(..));
        let all = all.chain(grains).chain(settled).chain(marks);
        for old in all.collect::<Vec<_>>() {
            world.despawn(old);
        }
    }

    /// Makes a body of the engine.
    pub fn spawn(&mut self, world: &mut World, crash: &Crash, sim: &Sim, body: usize) -> Entity {
        let prop = crash.props[body];
        match prop {
            Prop::Ground => {
                self.lay(world, crash.stand);
                world.spawn((Transform::IDENTITY, Visibility::Hidden)).id()
            }
            Prop::Wheel => {
                let root = world.spawn((Transform::IDENTITY, Visibility::Visible)).id();
                let from = crash.loose.iter().find(|loose| loose.0 == body);
                let make = from.map_or(Make::Suv, |&(_, car, _)| crash.cars[car].make);
                self.shoe(world, make, root, Owner::Wheel, crash.stand.side_view());
                root
            }
            _ => {
                let own = &sim.bodies[body];
                let half = own.shape.half_extents();
                let key = prop_cache_key(prop, half, own.at, body);
                let mesh = if let Some(key) = key
                    && let Some((_, cached)) = self.prop_meshes.iter().find(|(k, _)| *k == key)
                {
                    cached.clone()
                } else {
                    let skin = props::prop(prop, own.shape, own.at, body);
                    let mesh = world.resource_mut::<Assets<Mesh>>().add(skin.mesh());
                    if let Some(key) = key {
                        self.prop_meshes.push((key, mesh.clone()));
                    }
                    mesh
                };
                let paint = match prop {
                    Prop::Barrel | Prop::Pole | Prop::Plate | Prop::Post | Prop::Crown => {
                        &self.paints.metal
                    }
                    Prop::Mallet | Prop::Magnet | Prop::Hook => &self.paints.metal,
                    Prop::Ball | Prop::Shot | Prop::Cannon | Prop::Weight => &self.paints.iron,
                    Prop::Glove
                    | Prop::Stand
                    | Prop::Housing
                    | Prop::Bollard
                    | Prop::Winch
                    | Prop::Clamp
                    | Prop::Grenade => &self.paints.glossy,
                    Prop::Street(
                        Thing::Stop
                        | Thing::Limit
                        | Thing::Hydrant
                        | Thing::Mailbox
                        | Thing::News
                        | Thing::Gnome
                        | Thing::Bagel,
                    ) => &self.paints.glossy,
                    _ => &self.paints.dull,
                };
                world
                    .spawn((
                        Mesh3d(mesh),
                        MeshMaterial3d(paint.clone()),
                        Transform::IDENTITY,
                    ))
                    .id()
            }
        }
    }

    fn lay(&mut self, world: &mut World, stand: Stand) {
        let finishes = [&self.paints.dull, &self.paints.shining];
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let ground = if stand == Stand::Street {
            vec![street::ground()]
        } else {
            props::ground().into()
        };
        let ground: Vec<_> = ground
            .into_iter()
            .map(|skin| meshes.add(skin.mesh()))
            .collect();
        let dome = meshes.add(yard::dome(false).mesh());
        for (mesh, finish) in ground.into_iter().zip(finishes) {
            let part = world.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(finish.clone()),
                Transform::IDENTITY,
            ));
            self.extra.push(part.id());
        }
        let dome = world.spawn((
            Mesh3d(dome),
            MeshMaterial3d(self.paints.shining.clone()),
            Transform::from_translation(Vec3::Z * 60.0),
            NotShadowCaster,
        ));
        self.extra.push(dome.id());
    }

    /// Hangs the parts of a wheel, or of what holds it, on `root`. Gives its tire.
    fn shoe(
        &mut self,
        world: &mut World,
        make: Make,
        root: Entity,
        owner: Owner,
        coarse: bool,
    ) -> Option<Entity> {
        let shoes =
            self.shoes[make as usize].get_or_insert_with(|| Shoes::new(world, make, coarse));
        let parts: Vec<_> = shoes
            .parts(world, make, coarse)
            .iter()
            .filter(|part| part.0 == owner)
            .cloned()
            .collect();
        let mut tire = None;
        for (_, mesh, finish) in parts {
            let part = world.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(self.paints.finishes[finish as usize].clone()),
                Transform::IDENTITY,
                ChildOf(root),
            ));
            if finish == Finish::Rubber {
                tire = Some(part.id());
            }
        }
        tire
    }

    fn park(&mut self, world: &mut World, make: Make, coarse: bool) -> Shown {
        let root = world.spawn((Transform::IDENTITY, Visibility::Visible)).id();
        let shown = panels(make, coarse).iter().map(|panel| {
            let empty = Sheet::default().mesh(PrimitiveTopology::TriangleList);
            let mesh = world.resource_mut::<Assets<Mesh>>().add(empty);
            let finish = match panel.piece.finish {
                Finish::Headlight => self.paints.lit[0].clone(),
                finish => self.paints.finishes[finish as usize].clone(),
            };
            let mut entity = world.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(finish),
                Transform::IDENTITY,
                ChildOf(root),
                // Its bounds would have to follow it.
                NoFrustumCulling,
            ));
            let interior = coarse
                && matches!(
                    panel.piece.finish,
                    Finish::Cabin
                        | Finish::Leather
                        | Finish::Mechanical
                        | Finish::Radiator
                        | Finish::Plastic
                );
            if panel.piece.glass() || panel.piece.finish == Finish::Lens || interior {
                entity.insert(NotShadowCaster);
            }
            (entity.id(), mesh, Fit::default())
        });
        let panels = shown.collect();
        let mut tires = [[Entity::PLACEHOLDER; 2]; 4];
        let wheels = [0, 1, 2, 3].map(|k| {
            [Owner::Wheel, Owner::Caliper].map(|owner| {
                let root = world.spawn((Transform::IDENTITY, Visibility::Visible)).id();
                if let Some(tire) = self.shoe(world, make, root, owner, coarse) {
                    tires[k][0] = tire;
                }
                if owner == Owner::Caliper {
                    world.spawn((
                        Mesh3d(self.hub.clone()),
                        MeshMaterial3d(self.paints.metal.clone()),
                        Transform::IDENTITY,
                        ChildOf(root),
                    ));
                    let shoes = self.shoes[make as usize].as_ref();
                    let flat = shoes.expect("its tires are on").flat.clone();
                    let flat = world.spawn((
                        Mesh3d(flat),
                        MeshMaterial3d(self.paints.finishes[Finish::Rubber as usize].clone()),
                        Transform::IDENTITY,
                        Visibility::Hidden,
                        ChildOf(root),
                    ));
                    tires[k][1] = flat.id();
                }
                root
            })
        });
        let motor = world.spawn((
            Mesh3d(self.motor.clone()),
            MeshMaterial3d(self.paints.metal.clone()),
            Transform::IDENTITY,
        ));
        Shown {
            make,
            root,
            pose: Pose::default(),
            panels,
            coarse,
            wheels,
            tires,
            motor: motor.id(),
            bones: None,
            braking: false,
            seen: true,
            shots: None,
            drawn: None,
        }
    }

    /// Brings all of it in line with what the game has now. Returns whether anything changed.
    pub fn follow(
        &mut self,
        world: &mut World,
        sim: &Sim,
        crash: &Crash,
        eye: (Vec3, Quat),
    ) -> bool {
        let mut changed = false;
        while self.cars.len() < crash.cars.len() {
            let make = crash.cars[self.cars.len()].make;
            let coarse = crash.cars.len() > MANY || crash.stand.side_view();
            let car = self.park(world, make, coarse);
            self.cars.push(car);
            changed = true;
        }
        let view = crash.seen(sim.blend());
        let near = crash.near(&view);
        self.frame_tick = self.frame_tick.wrapping_add(1);
        let tick = self.frame_tick;
        let address = |of: &Shot| std::sync::Arc::as_ptr(&of.moment).addr();
        // `(car_idx, paint, hidden, fit_panels)`
        let mut active_cars: Vec<(usize, Vec3, bool, bool)> = Vec::new();
        for (k, shown) in self.cars.iter_mut().enumerate() {
            let paint = match shown.make {
                Make::Van if k > 0 => VAN,
                _ => PAINTS[k % PAINTS.len()],
            };
            let paint = linear(paint);
            let [from, to] = [&view.from.cars[k], &view.to.cars[k]];
            let hides = near.is_some_and(|(which, spot, aside)| {
                let size = crash.cars[k].make.figures().size;
                let half = size.with_y(size.y / 2.0);
                let (at, turn) = view.to.cars[k].moment.stood();
                let middle = at + turn * Vec3::Y * half.y;
                which != k && between(eye.0, spot, aside, middle, turn, half)
            });
            let still = address(from) == address(to);
            let drawn = Drawn {
                moments: [
                    address(from),
                    address(to),
                    std::sync::Arc::as_ptr(&to.wear).addr(),
                ],
                part: if still { 1.0 } else { view.part },
                xray: crash.xray,
                strain: crash.strain,
                hidden: hides,
            };
            if shown.drawn.as_ref() == Some(&drawn) && shown.braking == to.braking {
                continue;
            }
            // Stagger panel mesh rebuilds across 4 frames for crowded multi-car scenes while
            // keeping smaller side-view scenes at full 60 fps deformation.
            let stagger = crash.cars.len() > MANY;
            let mode_changed = shown
                .drawn
                .as_ref()
                .is_none_or(|prev| prev.xray != crash.xray || prev.strain != crash.strain);
            let fit_panels = !stagger
                || still
                || mode_changed
                || shown.pose.nodes.is_empty()
                || (tick + k).is_multiple_of(4);
            if fit_panels {
                shown.drawn = Some(drawn);
            }
            shown.shots = Some([from.clone(), to.clone()]);
            active_cars.push((k, paint, hides, fit_panels));
        }
        if !active_cars.is_empty() {
            changed = true;
            // Update car poses in parallel across active cars. Cars not rebuilding panels on this
            // frame skip node/rotation work and only update rigid transform + wheels.
            let view_ref = &view;
            let part = view.part;
            let update_pose = |k: usize, car_pose: &mut Pose, hidden: bool, full: bool| {
                let from = &view_ref.from.cars[k].moment;
                let to = &view_ref.to.cars[k].moment;
                if full {
                    pose(from, to, part, car_pose);
                } else {
                    pose_rigid(from, to, part, car_pose);
                }
                if hidden {
                    car_pose.at.y -= 500.0;
                }
            };
            if active_cars.len() > 1 {
                let mut poses: Vec<(usize, &mut Pose, bool, bool)> =
                    Vec::with_capacity(active_cars.len());
                let mut cursor = 0usize;
                for (k, shown) in self.cars.iter_mut().enumerate() {
                    if cursor < active_cars.len() && active_cars[cursor].0 == k {
                        let (_, _, hidden, fit_panels) = active_cars[cursor];
                        poses.push((k, &mut shown.pose, hidden, fit_panels || crash.xray));
                        cursor += 1;
                    }
                }
                ComputeTaskPool::get().scope(|scope| {
                    for (k, car_pose, hidden, full) in poses {
                        scope.spawn(async move {
                            update_pose(k, car_pose, hidden, full);
                        });
                    }
                });
            } else {
                let (k, _, hidden, fit_panels) = active_cars[0];
                update_pose(k, &mut self.cars[k].pose, hidden, fit_panels || crash.xray);
            }
            // Update transforms, wheels, motor, lights and X-ray on the main thread.
            for &(k, ..) in &active_cars {
                let to = &view.to.cars[k];
                self.cars[k].place_parts(world, to, crash.xray, &self.paints);
            }
            if !crash.xray {
                // Build Frames once per car scheduled for panel updates, collect dirty panels
                // across those cars, and fit them in one shared parallel scope.
                let mut frames: Vec<(Make, bool, Frame<'_>)> =
                    Vec::with_capacity(active_cars.len());
                let mut dirty: Vec<(usize, usize, usize)> = Vec::new();
                let mut cursor = 0usize;
                for (car_idx, shown) in self.cars.iter_mut().enumerate() {
                    if cursor >= active_cars.len() || active_cars[cursor].0 != car_idx {
                        continue;
                    }
                    let (_, paint, _, fit_panels) = active_cars[cursor];
                    cursor += 1;
                    if !fit_panels {
                        continue;
                    }
                    let wear = &*view.to.cars[car_idx].wear;
                    let frame = Frame::new(shown.make, wear, &shown.pose, paint, crash.strain);
                    let fi = frames.len();
                    let car_panels = panels(shown.make, shown.coarse);
                    for (p, (panel, (.., fit))) in
                        car_panels.iter().zip(&mut shown.panels).enumerate()
                    {
                        if panel.moved(&frame, fit) {
                            dirty.push((fi, car_idx, p));
                        }
                    }
                    frames.push((shown.make, shown.coarse, frame));
                }
                if !dirty.is_empty() {
                    let frames_ref = &frames;
                    let built: Vec<(usize, usize, Mesh)> = ComputeTaskPool::get().scope(|scope| {
                        for &(fi, car_idx, p) in &dirty {
                            scope.spawn(async move {
                                let (make, coarse, ref frame) = frames_ref[fi];
                                let panel = &panels(make, coarse)[p];
                                (car_idx, p, panel.fitted(frame))
                            });
                        }
                    });
                    drop(frames);
                    let mut meshes = world.resource_mut::<Assets<Mesh>>();
                    for (car_idx, p, mesh) in built {
                        let _ = meshes.insert(&self.cars[car_idx].panels[p].1, mesh);
                    }
                }
            }
        }
        let charred = crash.stand == Stand::Grenade && view.to.cars[0].wear.charred();
        if charred != std::mem::replace(&mut self.charred, charred) {
            let mut all = world.resource_mut::<Assets<StandardMaterial>>();
            for finish in [
                Finish::Paint,
                Finish::Trim,
                Finish::Plastic,
                Finish::Metal,
                Finish::Rim,
            ] {
                if let Some(mut paint) = all.get_mut(&self.paints.finishes[finish as usize]) {
                    let (rough, metallic) = gloss(finish);
                    paint.perceptual_roughness = if charred { 0.92 } else { rough };
                    paint.metallic = if charred { 0.0 } else { metallic };
                    paint.clearcoat = f32::from(u8::from(finish == Finish::Paint && !charred));
                }
            }
            changed = true;
        }
        changed |= self.link(world, crash, &view);
        changed |= self.scatter(world, crash, view.clock(), eye);
        if crash.stand == Stand::Grenade {
            let billows = self
                .billows
                .get_or_insert_with(|| flame::Billows::new(world));
            changed |= billows.follow(world, crash, &view, eye);
        }
        changed |= self.mark(world, crash, view.to.laid);
        changed
    }

    /// Shows what joins two bodies.
    fn link(&mut self, world: &mut World, crash: &Crash, view: &View) -> bool {
        let links = crash.links(view);
        let mut changed = false;
        for (k, &(from, to, r, link)) in links.iter().enumerate() {
            let long = from.distance(to).max(1e-3);
            let place = Transform::from_translation((from + to) / 2.0)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from) / long))
                .with_scale(vec3(r, long, r));
            if let Some(&old) = self.links.get(k) {
                if let Some(mut now) = world.get_mut::<Transform>(old)
                    && *now != place
                {
                    *now = place;
                    changed = true;
                }
                continue;
            }
            let paint = match link {
                Link::Steel => &self.paints.metal,
                Link::Yellow => &self.paints.yellow,
                Link::Rope => &self.paints.iron,
            };
            let rod = world.spawn((
                Mesh3d(self.rod.clone()),
                MeshMaterial3d(paint.clone()),
                place,
            ));
            self.links.push(rod.id());
            changed = true;
        }
        // Rods that nothing needs now.
        for &spare in self.links.iter().skip(links.len()) {
            if let Some(mut now) = world.get_mut::<Transform>(spare)
                && now.scale != Vec3::ZERO
            {
                now.scale = Vec3::ZERO;
                changed = true;
            }
        }
        changed
    }

    fn scatter(
        &mut self,
        world: &mut World,
        crash: &Crash,
        now: f32,
        (eye, turn): (Vec3, Quat),
    ) -> bool {
        let eye_bits = [eye.x.to_bits(), eye.y.to_bits(), eye.z.to_bits()];
        let turn_bits = [
            turn.x.to_bits(),
            turn.y.to_bits(),
            turn.z.to_bits(),
            turn.w.to_bits(),
        ];
        let state = |visible| GrainsState {
            clock: now.to_bits(),
            count: crash.grains.len(),
            eye: eye_bits,
            turn: turn_bits,
            visible,
        };
        if crash.grains.is_empty() {
            if self.grains.is_none() {
                return false;
            }
            if matches!(self.grains_state, Some(GrainsState { visible: false, .. })) {
                return false;
            }
        } else if let Some(was) = self.grains_state
            && was.clock == now.to_bits()
            && was.count == crash.grains.len()
            && (!was.visible || (was.eye == eye_bits && was.turn == turn_bits))
        {
            return false;
        }
        let mut settled_count = 0usize;
        let mut first_born = 0u32;
        let mut last_born = 0u32;
        let mut active: Vec<(f32, &Grain)> = Vec::new();
        for grain in &crash.grains {
            if grain.born > now || now >= grain.born + grain.life || grain.matter.billows() {
                continue;
            }
            let is_crumb = matches!(
                grain.matter,
                Matter::Glass | Matter::Plastic(_) | Matter::Splinter
            );
            if is_crumb && now - grain.born >= 2.0 {
                if settled_count == 0 {
                    first_born = grain.born.to_bits();
                }
                last_born = grain.born.to_bits();
                settled_count += 1;
                continue;
            }
            let far = grain.place(now).distance_squared(eye);
            if grain.matter == Matter::Ember && far <= 20.0 {
                continue;
            }
            active.push((far, grain));
        }

        let mut changed = false;

        // Rebuild settled ground crumbs only when their set changes (throttled to 4 Hz while new
        // crumbs are still landing, immediate on rewind or clear).
        let settled_visible = settled_count > 0;
        let next_settled = SettledState {
            count: settled_count,
            first_born,
            last_born,
            visible: settled_visible,
        };
        let need_settled = match self.settled_state {
            None => settled_visible,
            Some(prev) if prev == next_settled => false,
            Some(_)
                if !settled_visible || now < self.settled_at || now - self.settled_at >= 0.25 =>
            {
                true
            }
            Some(prev) => settled_count < prev.count,
        };
        if need_settled {
            let mut sheet = Sheet::default();
            if settled_visible {
                sheet.points.reserve(settled_count * 4);
                sheet.normals.reserve(settled_count * 4);
                sheet.colors.reserve(settled_count * 4);
                sheet.indices.reserve(settled_count * 6);
                for grain in &crash.grains {
                    if grain.born > now || now >= grain.born + grain.life {
                        continue;
                    }
                    let is_crumb = matches!(
                        grain.matter,
                        Matter::Glass | Matter::Plastic(_) | Matter::Splinter
                    );
                    if is_crumb && now - grain.born >= 2.0 {
                        draw_settled(&mut sheet, grain, now);
                    }
                }
            }
            self.settled_state = Some(next_settled);
            self.settled_at = now;
            let mesh = sheet.mesh(PrimitiveTopology::TriangleList);
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            if let Some((_, old)) = &self.settled {
                let _ = meshes.insert(old, mesh);
            } else {
                let mesh = meshes.add(mesh);
                let entity = world.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(self.paints.grains.clone()),
                    Transform::IDENTITY,
                    NotShadowCaster,
                    NoFrustumCulling,
                ));
                self.settled = Some((entity.id(), mesh));
            }
            changed = true;
        }

        let visible = !active.is_empty();
        if !visible && self.grains.is_none() {
            self.grains_state = Some(state(false));
            return changed;
        }
        if !visible && matches!(self.grains_state, Some(GrainsState { visible: false, .. })) {
            self.grains_state = Some(state(false));
            return changed;
        }
        // The farthest first, for they show through each other.
        active.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut sheet = Sheet::default();
        for (_, grain) in active {
            draw(&mut sheet, grain, now, turn);
        }
        self.grains_state = Some(state(visible));
        let mesh = sheet.mesh(PrimitiveTopology::TriangleList);
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        if let Some((_, old)) = &self.grains {
            let _ = meshes.insert(old, mesh);
            return true;
        }
        let mesh = meshes.add(mesh);
        let grains = world.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(self.paints.grains.clone()),
            Transform::IDENTITY,
            NotShadowCaster,
            NoFrustumCulling,
        ));
        self.grains = Some((grains.id(), mesh));
        true
    }

    /// Shows tire marks.
    fn mark(&mut self, world: &mut World, crash: &Crash, laid: usize) -> bool {
        if self.marks.as_ref().is_some_and(|marks| marks.2 == laid) {
            return false;
        }
        let mut sheet = Sheet::default();
        // The last of them is number `crash.laid`.
        let later = (crash.laid - laid).min(crash.skids.len());
        for &(corners, dark) in crash.skids.iter().take(crash.skids.len() - later) {
            sheet.quad(corners, dark.map(|dark| [0.012, 0.012, 0.014, dark]));
        }
        let mesh = sheet.mesh(PrimitiveTopology::TriangleList);
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        if let Some((_, old, shown)) = &mut self.marks {
            *shown = laid;
            let _ = meshes.insert(&*old, mesh);
            return true;
        }
        let mesh = meshes.add(mesh);
        let marks = world.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(self.paints.marks.clone()),
            Transform::IDENTITY,
            NotShadowCaster,
            NoFrustumCulling,
        ));
        self.marks = Some((marks.id(), mesh, laid));
        true
    }
}

/// Cache key for props whose mesh depends only on `(prop, shape, variant)` and not arbitrary
/// per-instance seeds or world coordinates.
fn prop_cache_key(prop: Prop, half: Vec3, at: Vec3, seed: usize) -> Option<PropCacheKey> {
    let variant = match prop {
        Prop::Container => (seed % 2) as u8,
        Prop::Barrel => (seed % 3) as u8,
        Prop::Street(Thing::Lamp) => u8::from(at.x < 0.0),
        Prop::Street(Thing::Bagel) => (seed % 3) as u8,
        Prop::Street(
            Thing::Post
            | Thing::Stop
            | Thing::Limit
            | Thing::Plate
            | Thing::MailPost
            | Thing::Cone
            | Thing::Barricade
            | Thing::Hydrant
            | Thing::LampPost
            | Thing::Fence
            | Thing::Cart
            | Thing::News
            | Thing::Bench
            | Thing::Gnome
            | Thing::Pumpkin,
        ) => 0,
        Prop::Street(_) | Prop::Ground | Prop::Wheel => return None,
        _ => 0,
    };
    Some((
        prop,
        [half.x.to_bits(), half.y.to_bits(), half.z.to_bits()],
        variant,
    ))
}

/// Draws a settled crumb on the ground as one top-facing quad with sunlit glint.
fn draw_settled(sheet: &mut Sheet, grain: &Grain, now: f32) {
    let at = grain.place(now);
    let spin = grain.luck * 9.0;
    let (s, c) = spin.sin_cos();
    let size = grain.size
        * match grain.matter {
            Matter::Glass => vec3(1.0, 0.45, 0.8) * (0.5 + grain.luck),
            Matter::Splinter => vec3(1.0, 0.08, 0.14),
            _ => vec3(1.0, 0.09, 0.7),
        };
    let a = vec3(c, 0.0, -s) * size.x;
    let b = vec3(s, 0.0, c) * size.z;
    let at = at.with_y(at.y.max(0.011 + 0.002 * grain.luck));
    // Slight deterministic sparkle variation so crumbs catch sunlight on the asphalt.
    let glint = (grain.luck * 17.3).fract().powi(6) * 1.4;
    let (color, alpha) = match grain.matter {
        Matter::Glass => (vec3(0.55, 0.72, 0.7) * 0.88 + glint, 0.48),
        Matter::Splinter => (vec3(0.52, 0.36, 0.2) * 0.85, 1.0),
        Matter::Plastic(color) => (linear(color) * 0.85 + glint * 0.25, 0.92),
        _ => (Vec3::ONE, 1.0),
    };
    let color = color.extend(alpha).to_array();
    sheet.quad([at - a - b, at + a - b, at + a + b, at - a + b], [color; 4]);
}

/// Draws a puff facing the eye, or a bit that tumbles.
fn draw(sheet: &mut Sheet, grain: &Grain, now: f32, eye: Quat) {
    let at = grain.place(now);
    let age = ((now - grain.born) / grain.life).clamp(0.0, 1.0);
    let puff = |sheet: &mut Sheet, size: f32, color: Vec3, alpha: f32| {
        // It rests on the ground, for the ground would cut it off.
        let at = at.with_y(at.y.max(size * 0.8));
        // A soft disk: a ring that fades around a middle that does not.
        const SIDES: usize = 9;
        let spoke = |k: usize| {
            let (y, x) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            at + eye * vec3(x, y, 0.0) * size
        };
        let (middle, edge) = (color.extend(alpha).to_array(), color.extend(0.0).to_array());
        for k in 0..SIDES {
            sheet.quad(
                [at, spoke(k), spoke(k + 1), at],
                [middle, edge, edge, middle],
            );
        }
    };
    match grain.matter {
        Matter::Dust => {
            let size = grain.size * (0.6 + 1.8 * age);
            puff(sheet, size, vec3(0.42, 0.4, 0.37), 0.22 * (1.0 - age));
        }
        Matter::Steam => {
            let size = grain.size * (0.5 + 2.4 * age);
            puff(
                sheet,
                size,
                Vec3::splat(0.86),
                0.11 * (1.0 - age) * (age * 5.0).min(1.0),
            );
        }
        Matter::Smoke => {
            let size = grain.size * (0.5 + 2.0 * age);
            puff(sheet, size, Vec3::splat(0.62), 0.16 * (1.0 - age));
        }
        Matter::Spark => {
            // As long as it flies in a blink.
            let from = grain.place(now - 0.012);
            let along = at - from;
            let side = along.cross(eye * Vec3::Z).normalize_or(Vec3::X) * grain.size * 0.45;
            let hot = vec3(2.6, 1.5, 0.5).lerp(vec3(1.6, 0.35, 0.05), age);
            let (head, tail) = (hot.extend(1.0 - age).to_array(), hot.extend(0.0).to_array());
            sheet.quad(
                [from - side, from + side, at + side, at - side],
                [tail, tail, head, head],
            );
        }
        Matter::Ember => {
            let from = grain.place(now - 0.016);
            let along = at - from;
            let side = along.cross(eye * Vec3::Z).normalize_or(Vec3::X) * grain.size * 0.5;
            let hot = vec3(6.0, 2.6, 0.6).lerp(vec3(1.4, 0.2, 0.02), age);
            let (head, tail) = (hot.extend(1.0 - age * age), hot.extend(0.0));
            let (head, tail) = (head.to_array(), tail.to_array());
            let ahead = along.normalize_or(Vec3::Y) * grain.size * 0.5;
            sheet.quad(
                [
                    from - side * 0.2,
                    from + side * 0.2,
                    at + side + ahead,
                    at - side + ahead,
                ],
                [tail, tail, head, head],
            );
        }
        Matter::Tracer => {
            let from = grain.place(now - 0.0004);
            let side = (at - from).cross(eye * Vec3::Z).normalize_or(Vec3::X) * grain.size * 0.5;
            let hot = vec3(2.6, 2.2, 1.5);
            let (head, tail) = (hot.extend(0.8), hot.extend(0.0));
            let (head, tail) = (head.to_array(), tail.to_array());
            sheet.quad(
                [from - side, from + side, at + side, at - side],
                [tail, tail, head, head],
            );
        }
        Matter::Flash => {
            let left = 1.0 - age;
            let size = grain.size * (0.35 + 0.65 * age.sqrt());
            let from = at;
            for (r, color, alpha) in [
                (1.7, vec3(3.0, 1.3, 0.35), 0.4),
                (1.0, vec3(8.0, 5.0, 2.2), 0.9),
                (0.55, vec3(12.0, 11.0, 9.0), 1.0),
            ] {
                disk(sheet, from, eye, size * r, color, alpha * left.sqrt());
            }
        }
        Matter::Shock => {
            let t = now - grain.born;
            let r = front(t);
            let much = grain.size * 0.34 * (1.0 - age).powi(2) / (1.0 + r * 0.25);
            bubble(sheet, at, eye, r, much);
        }
        Matter::Fire | Matter::Flame | Matter::Soot | Matter::Powder | Matter::Dirt => {}
        Matter::Water => {
            let size = grain.size * (0.6 + 1.9 * age);
            let color = vec3(0.72, 0.8, 0.86);
            puff(sheet, size, color, 0.34 * (1.0 - age * age));
        }
        Matter::Glass | Matter::Plastic(_) | Matter::Splinter => {
            let t = now - grain.born;
            let still = at.y <= 0.0081;
            let spin = grain.luck * 9.0;
            let turn = if still {
                Quat::from_rotation_y(spin)
            } else {
                let spin = spin + t * 13.0;
                Quat::from_rotation_y(spin) * Quat::from_rotation_x(spin * 1.7)
            };
            // How long, high and wide it is.
            let size = grain.size
                * match grain.matter {
                    Matter::Glass => vec3(1.0, 0.45, 0.8) * (0.5 + grain.luck),
                    Matter::Splinter => vec3(1.0, 0.08, 0.14),
                    _ => vec3(1.0, 0.09, 0.7),
                };
            let at = at.with_y(at.y.max(size.y));
            let [u, v, w] = [turn * Vec3::X, turn * Vec3::Y, turn * Vec3::Z];
            const SUN: Vec3 = vec3(-0.49, 0.79, -0.37);
            let look = eye * Vec3::Z;
            // One oriented tumbling quad per tiny crumb cuts flying debris geometry 3x.
            let out = if v.dot(look) < 0.0 { -v } else { v };
            let lit = 0.35 + 0.65 * out.dot(SUN).max(0.0);
            let glint = (out + look).normalize_or_zero().dot(SUN);
            let glint = (2.0 * out.dot(SUN).max(0.0) * out.dot(look) - 0.2).max(0.0) * 0.3
                + glint.max(0.0).powi(24) * 2.2;
            let (color, alpha) = match grain.matter {
                Matter::Glass => (vec3(0.55, 0.72, 0.7) * lit + glint * 1.8, 0.45),
                Matter::Splinter => (vec3(0.52, 0.36, 0.2) * lit, 1.0),
                Matter::Plastic(color) => (linear(color) * lit + glint * 0.4, 0.92),
                _ => (Vec3::ONE, 1.0),
            };
            let color = color.extend(alpha).to_array();
            let (a, b) = (u * size.x, w * size.z);
            sheet.quad([at - a - b, at + a - b, at + a + b, at - a + b], [color; 4]);
        }
    }
}

/// A disk that faces the eye and fades to its edge.
fn disk(sheet: &mut Sheet, at: Vec3, eye: Quat, r: f32, color: Vec3, alpha: f32) {
    const SIDES: usize = 20;
    let spoke = |k: usize| {
        let (y, x) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        at + eye * vec3(x, y, 0.0) * r
    };
    let (middle, edge) = (color.extend(alpha).to_array(), color.extend(0.0).to_array());
    for k in 0..SIDES {
        sheet.quad(
            [at, spoke(k), spoke(k + 1), at],
            [middle, edge, edge, middle],
        );
    }
}

/// The front of a blast: a thin bubble, which shows only where one looks along it, and the line
/// where it meets the ground.
fn bubble(sheet: &mut Sheet, at: Vec3, eye: Quat, r: f32, alpha: f32) {
    const SIDES: usize = 64;
    let white = |alpha: f32| [1.0, 1.0, 1.0, alpha];
    let ring = |k: usize| {
        let (y, x) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        (eye * vec3(x, y, 0.0), vec3(x, 0.0, y))
    };
    let low = (r * r - at.y * at.y).max(0.0).sqrt();
    for k in 0..SIDES {
        let ((a, c), (b, d)) = (ring(k), ring(k + 1));
        let skin = |way: Vec3, share: f32| {
            let at = at + way * (r * share);
            at.with_y(at.y.max(0.02))
        };
        for (from, to, near, far) in [(0.8, 0.97, 0.0, 1.0), (0.97, 1.0, 1.0, 0.0)] {
            sheet.quad(
                [skin(a, from), skin(b, from), skin(b, to), skin(a, to)],
                [near, near, far, far].map(|share| white(alpha * share)),
            );
        }
        let ground = |way: Vec3, share: f32| at.with_y(0.02) + way * (low * share);
        for (from, to, near, far) in [(0.78, 0.98, 0.0, 1.0), (0.98, 1.0, 1.0, 0.0)] {
            sheet.quad(
                [
                    ground(c, from),
                    ground(d, from),
                    ground(d, to),
                    ground(c, to),
                ],
                [near, near, far, far].map(|share| white(alpha * 1.3 * share)),
            );
        }
    }
}

/// Where a point of a tire goes once the air is out: the bottom spreads on the ground.
fn sag(at: Vec3, &Figures { flat, tire, .. }: &Figures) -> Vec3 {
    let deep = (-flat - at.y).max(0.0);
    // It bulges to both sides, but not where the rim holds it.
    let loose = smooth(tire - 0.094, tire - 0.049, at.y.hypot(at.z));
    let bulge = (smooth(-flat + 0.14, -flat, at.y) * 0.022 + deep * 0.12) * loose;
    vec3(at.x + at.x.signum() * bulge, at.y.max(-flat), at.z)
}

/// Whether a box is in the way of an eye that looks at a spot, or closer than `aside` to that line.
pub fn between(eye: Vec3, spot: Vec3, aside: f32, at: Vec3, turn: Quat, half: Vec3) -> bool {
    /// What is this close to the spot, in meters, is part of the picture.
    const CLOSE: f32 = 0.6;
    let back = turn.inverse();
    let from = back * (eye - at);
    let way = back * (spot - eye);
    let half = (half + aside).max(Vec3::ZERO);
    let sides = [(-half - from) / way, (half - from) / way];
    let enters = sides[0].min(sides[1]).max_element();
    let leaves = sides[0].max(sides[1]).min_element();
    enters.max(0.0) < leaves.min(1.0) && way.length() * enters.max(0.0) < way.length() - CLOSE
}

pub fn show(world: &mut World, entity: Entity, seen: bool) -> bool {
    let seen = if seen {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    if let Some(mut now) = world.get_mut::<Visibility>(entity)
        && *now != seen
    {
        *now = seen;
        return true;
    }
    false
}

fn place(world: &mut World, entity: Entity, at: Vec3, turn: Quat) {
    if let Some(mut now) = world.get_mut::<Transform>(entity)
        && (now.translation != at || now.rotation != turn)
    {
        now.translation = at;
        now.rotation = turn;
    }
}

impl Shown {
    fn place_parts(&mut self, world: &mut World, to: &Shot, xray: bool, paints: &Paints) {
        let wear = &*to.wear;
        let pose = &self.pose;
        place(world, self.root, pose.at, pose.turn);
        for (k, [wheel, caliper]) in self.wheels.iter().enumerate() {
            let (at, turn, roll) = pose.wheels[k];
            let at = pose.at + pose.turn * at;
            let turn = pose.turn * turn;
            place(world, *wheel, at, turn * roll);
            place(world, *caliper, at, turn);
            show(world, *wheel, !wear.lost[k]);
            show(world, *caliper, !wear.lost[k]);
            let flat = to.health.flat[k] && !wear.lost[k];
            show(world, self.tires[k][1], flat);
            show(world, self.tires[k][0], !flat && !wear.lost[k]);
        }
        let lattice = lattice(self.make);
        let panels = panels(self.make, self.coarse);
        let motor = lattice.motor.iter().map(|&k| k as usize);
        let count = lattice.motor.len() as f32;
        let mut middle = motor.clone().map(|k| pose.nodes[k]).sum::<Vec3>() / count;
        // It gives way with the nose, as it cannot bend itself.
        const REACH: f32 = 0.34;
        let nose = lattice.nodes.iter().zip(&pose.nodes);
        let nose = nose.filter(|(node, _)| {
            node.class == Class::Bumper && node.at.z > 0.0 && node.at.x.abs() < 0.4
        });
        let nose = nose.map(|(_, at)| at.z).fold(f32::MAX, f32::min);
        middle.z = middle.z.min(nose - REACH);
        let turn = motor.fold(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), |all, k| {
            let turn = pose.turns[k];
            all + if turn.w < 0.0 { -turn } else { turn }
        });
        place(
            world,
            self.motor,
            pose.at + pose.turn * middle,
            pose.turn * turn.normalize(),
        );
        if self.seen == xray {
            self.seen = !xray;
            show(world, self.root, !xray);
            for (panel, ..) in &self.panels {
                show(world, *panel, !xray);
            }
        }
        let braking = to.braking;
        if braking != self.braking {
            self.braking = braking;
            for ((entity, ..), panel) in self.panels.iter().zip(panels) {
                if panel.piece.finish == Finish::Brakelight {
                    let dark = &paints.finishes[Finish::Brakelight as usize];
                    let paint = if braking { &paints.lit[1] } else { dark };
                    world
                        .entity_mut(*entity)
                        .insert(MeshMaterial3d(paint.clone()));
                }
            }
        }
        bone(
            lattice,
            &mut self.bones,
            world,
            (&wear.flow, pose),
            xray,
            paints,
        );
    }
}

/// Shows the beams that hold the car together, the redder the further they gave.
fn bone(
    lattice: &Lattice,
    shown: &mut Option<(Entity, Handle<Mesh>)>,
    world: &mut World,
    (flow, pose): (&[u8], &Pose),
    xray: bool,
    paints: &Paints,
) {
    if !xray {
        if let Some((bones, _)) = shown.take() {
            world.despawn(bones);
        }
        return;
    }
    let turn = Mat3::from_quat(pose.turn);
    let mut sheet = Sheet {
        points: pose
            .nodes
            .iter()
            .map(|&node| (pose.at + turn * node).to_array())
            .collect(),
        ..Sheet::default()
    };
    // Each beam has corners of its own, for its color.
    let nodes = std::mem::take(&mut sheet.points);
    let computed_flow = flow.is_empty();
    for (idx, (beam, kind)) in lattice.soft.beams.iter().zip(&lattice.kinds).enumerate() {
        if *kind == Kind::Bend {
            continue;
        }
        let (a, b) = (beam.a as usize, beam.b as usize);
        let far = pose.nodes[a].distance(pose.nodes[b]);
        // What only presses holds nothing back, so it never snaps: gone with the panel it was on.
        if *kind != Kind::Arm && far > 3.0 * beam.first + 0.1 {
            continue;
        }
        let flow = if computed_flow {
            let off = far / beam.first - 1.0;
            (off.abs() * 254.0).min(254.0) as u8
        } else {
            flow[idx]
        };
        if flow == 255 {
            continue;
        }
        let strong = matches!(lattice.nodes[a].class, Class::Rail | Class::Motor)
            && matches!(lattice.nodes[b].class, Class::Rail | Class::Motor);
        let calm = match kind {
            Kind::Glass => vec3(0.08, 0.27, 0.33),
            Kind::Arm => vec3(0.75, 0.6, 0.1),
            Kind::Mount => vec3(0.2, 0.5, 0.2),
            _ if strong => vec3(0.42, 0.5, 0.62),
            _ => vec3(0.12, 0.17, 0.26),
        };
        let flow = f32::from(flow) / 254.0;
        let share = (flow * 2.4).min(1.0);
        let hot = vec3(1.0, 0.62, 0.05).lerp(vec3(0.95, 0.06, 0.03), share);
        let color = calm.lerp(hot, smooth(0.01, 0.12, flow));
        let k = sheet.points.len() as u32;
        sheet.points.extend([nodes[a], nodes[b]]);
        sheet.colors.extend([color.extend(1.0).to_array(); 2]);
        sheet.normals.extend([[0.0, 1.0, 0.0]; 2]);
        sheet.indices.extend([k, k + 1]);
    }
    let mesh = sheet.mesh(PrimitiveTopology::LineList);
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    if let Some((_, old)) = &*shown {
        let _ = meshes.insert(old, mesh);
        return;
    }
    let mesh = meshes.add(mesh);
    let bones = world.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(paints.bones.clone()),
        Transform::IDENTITY,
        NotShadowCaster,
        NoFrustumCulling,
    ));
    *shown = Some((bones.id(), mesh));
}
