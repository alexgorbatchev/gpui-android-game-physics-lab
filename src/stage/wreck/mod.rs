//! The cars, the track and the debris in Crash.

mod props;
mod skin;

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
    prelude::{Transform, Visibility},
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
        car::{Car, Pose},
        lattice::{Class, Kind, lattice},
        shell::{Finish, Owner, shell},
    },
    games::crash::{Crash, Grain, Matter, Prop},
    sim::Sim,
};

pub const SUN: f32 = 6_400.0;

/// The player's car, and then the others.
const PAINTS: [u32; 4] = [0xc4_12_0c, 0xe6_e8_ea, 0x1d_4f_a8, 0xe0_a4_10];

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
}

/// One car as it stands on the stage.
struct Shown {
    root: Entity,
    pose: Pose,
    panels: Vec<(Entity, Handle<Mesh>, Fit)>,
    /// Each wheel with what does not roll along with it.
    wheels: [[Entity; 2]; 4],
    motor: Entity,
    bones: Option<(Entity, Handle<Mesh>)>,
    braking: bool,
    seen: bool,
}

pub struct Wreck {
    pub sky: EnvironmentMapLight,
    paints: Paints,
    /// What a wheel is made of, by owner.
    wheel: Vec<(Owner, Handle<Mesh>, Finish)>,
    motor: Handle<Mesh>,
    cars: Vec<Shown>,
    extra: Vec<Entity>,
    grains: Option<(Entity, Handle<Mesh>)>,
    marks: Option<(Entity, Handle<Mesh>, usize)>,
}

fn paints(world: &mut World) -> Paints {
    let mut all = world.resource_mut::<Assets<StandardMaterial>>();
    let finishes = Finish::ALL.map(|finish| {
        let (rough, metallic) = match finish {
            Finish::Paint => (0.32, 0.25),
            Finish::Trim | Finish::Plastic => (0.5, 0.0),
            Finish::Metal | Finish::Rim => (0.28, 0.9),
            Finish::Disc => (0.35, 0.9),
            Finish::Mechanical => (0.55, 0.4),
            Finish::Windshield | Finish::Glass => (0.06, 0.0),
            Finish::Headlight => (0.12, 0.5),
            Finish::Brakelight | Finish::Signal => (0.18, 0.0),
            Finish::Caliper => (0.4, 0.2),
            _ => (0.75, 0.0),
        };
        let glass = matches!(finish, Finish::Windshield | Finish::Glass);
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
    let lit = [
        lit(Vec3::new(3.2, 3.1, 2.8)),
        lit(Vec3::new(3.4, 0.08, 0.05)),
    ];
    let mut plain = |rough: f32, metallic: f32| {
        all.add(StandardMaterial {
            perceptual_roughness: rough,
            metallic,
            ..Default::default()
        })
    };
    let (dull, metal) = (plain(0.8, 0.0), plain(0.42, 0.55));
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
        let wheel = shell().iter().filter(|piece| piece.rolls()).map(|piece| {
            let color = match piece.finish {
                Finish::Rubber => Vec3::splat(0.018),
                Finish::Rim => Vec3::splat(0.55),
                Finish::Disc => Vec3::splat(0.4),
                Finish::Caliper => linear(0xd0_9a_10),
                _ => Vec3::splat(0.08),
            };
            let shades = piece.shade.iter();
            let sheet = Sheet {
                points: piece.points.iter().map(Vec3::to_array).collect(),
                normals: piece.normals.iter().map(Vec3::to_array).collect(),
                colors: shades
                    .map(|&shade| (color * shade).extend(1.0).to_array())
                    .collect(),
                indices: piece.indices.clone(),
            };
            let mesh = meshes.add(sheet.mesh(PrimitiveTopology::TriangleList));
            (piece.owner, mesh, piece.finish)
        });
        let wheel = wheel.collect();
        let motor = meshes.add(props::motor().mesh());
        Self {
            sky,
            paints,
            wheel,
            motor,
            cars: Vec::new(),
            extra: Vec::new(),
            grains: None,
            marks: None,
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
        let marks = self.marks.take().map(|(marks, ..)| marks);
        let all = cars.chain(self.extra.drain(..)).chain(grains).chain(marks);
        for old in all.collect::<Vec<_>>() {
            world.despawn(old);
        }
    }

    /// Makes a body of the engine.
    pub fn spawn(&mut self, world: &mut World, crash: &Crash, sim: &Sim, body: usize) -> Entity {
        let prop = crash.props[body];
        match prop {
            Prop::Ground => {
                self.lay(world);
                world.spawn((Transform::IDENTITY, Visibility::Hidden)).id()
            }
            Prop::Wheel => {
                let root = world.spawn((Transform::IDENTITY, Visibility::Visible)).id();
                self.shoe(world, root, Owner::Wheel);
                root
            }
            _ => {
                let skin = props::prop(prop, sim.bodies[body].shape, body);
                let mesh = world.resource_mut::<Assets<Mesh>>().add(skin.mesh());
                let steel = matches!(
                    prop,
                    Prop::Barrel | Prop::Pole | Prop::Plate | Prop::Post | Prop::Crown
                );
                let paint = if steel {
                    &self.paints.metal
                } else {
                    &self.paints.dull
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

    fn lay(&mut self, world: &mut World) {
        let finishes = [&self.paints.dull, &self.paints.shining];
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let ground = props::ground().map(|skin| meshes.add(skin.mesh()));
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

    /// Hangs the parts of a wheel, or of what holds it, on `root`.
    fn shoe(&self, world: &mut World, root: Entity, owner: Owner) {
        for (_, mesh, finish) in self.wheel.iter().filter(|part| part.0 == owner) {
            world.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(self.paints.finishes[*finish as usize].clone()),
                Transform::IDENTITY,
                ChildOf(root),
            ));
        }
    }

    fn park(&self, world: &mut World) -> Shown {
        let root = world.spawn((Transform::IDENTITY, Visibility::Visible)).id();
        let shown = panels().iter().map(|panel| {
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
            if panel.glass() {
                entity.insert(NotShadowCaster);
            }
            (entity.id(), mesh, Fit::default())
        });
        let panels = shown.collect();
        let wheels = [(); 4].map(|()| {
            [Owner::Wheel, Owner::Caliper].map(|owner| {
                let root = world.spawn((Transform::IDENTITY, Visibility::Visible)).id();
                self.shoe(world, root, owner);
                root
            })
        });
        let motor = world.spawn((
            Mesh3d(self.motor.clone()),
            MeshMaterial3d(self.paints.metal.clone()),
            Transform::IDENTITY,
        ));
        Shown {
            root,
            pose: Pose::default(),
            panels,
            wheels,
            motor: motor.id(),
            bones: None,
            braking: false,
            seen: true,
        }
    }

    /// Brings all of it in line with what the game has now.
    pub fn follow(&mut self, world: &mut World, sim: &Sim, crash: &Crash, eye: (Vec3, Quat)) {
        while self.cars.len() < crash.cars.len() {
            let car = self.park(world);
            self.cars.push(car);
        }
        for (k, (shown, car)) in self.cars.iter_mut().zip(&crash.cars).enumerate() {
            let paint = linear(PAINTS[k % PAINTS.len()]);
            shown.follow(world, car, sim.blend(), paint, crash.xray, &self.paints);
        }
        self.scatter(world, sim, crash, eye);
        self.mark(world, crash);
    }

    fn scatter(&mut self, world: &mut World, sim: &Sim, crash: &Crash, (eye, turn): (Vec3, Quat)) {
        let now = crash.now() + (sim.blend() - 1.0) / 60.0;
        let mut sheet = Sheet::default();
        let mut all: Vec<(f32, &Grain)> = crash
            .grains
            .iter()
            .filter(|grain| grain.born <= now)
            .map(|grain| (grain.place(now).distance_squared(eye), grain))
            .collect();
        // The farthest first, for they show through each other.
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, grain) in all {
            draw(&mut sheet, grain, now, turn);
        }
        let mesh = sheet.mesh(PrimitiveTopology::TriangleList);
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        if let Some((_, old)) = &self.grains {
            if let Some(mut old) = meshes.get_mut(old) {
                *old = mesh;
            }
            return;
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
    }

    /// Shows tire marks.
    fn mark(&mut self, world: &mut World, crash: &Crash) {
        if self
            .marks
            .as_ref()
            .is_some_and(|marks| marks.2 == crash.laid)
        {
            return;
        }
        let mut sheet = Sheet::default();
        for &(corners, dark) in &crash.skids {
            sheet.quad(corners, [[0.012, 0.012, 0.014, dark]; 4]);
        }
        let mesh = sheet.mesh(PrimitiveTopology::TriangleList);
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        if let Some((_, old, laid)) = &mut self.marks {
            *laid = crash.laid;
            if let Some(mut old) = meshes.get_mut(&*old) {
                *old = mesh;
            }
            return;
        }
        let mesh = meshes.add(mesh);
        let marks = world.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(self.paints.marks.clone()),
            Transform::IDENTITY,
            NotShadowCaster,
            NoFrustumCulling,
        ));
        self.marks = Some((marks.id(), mesh, crash.laid));
    }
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
            let size = grain.size * (0.6 + 2.2 * age);
            puff(sheet, size, vec3(0.42, 0.4, 0.37), 0.3 * (1.0 - age));
        }
        Matter::Steam => {
            let size = grain.size * (0.5 + 2.4 * age);
            puff(
                sheet,
                size,
                Vec3::splat(0.86),
                0.17 * (1.0 - age) * (age * 8.0).min(1.0),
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
        Matter::Glass | Matter::Flake(_) => {
            let t = now - grain.born;
            let still = at.y <= 0.011;
            let spin = if still {
                grain.luck * 9.0
            } else {
                t * 14.0 + grain.luck * 9.0
            };
            let turn = if still {
                Quat::from_rotation_y(spin)
            } else {
                Quat::from_rotation_y(spin) * Quat::from_rotation_x(spin * 1.7)
            };
            let (u, v) = (
                turn * Vec3::X * grain.size,
                turn * Vec3::Z * grain.size * 0.7,
            );
            let glint = (turn * Vec3::Y).dot(vec3(-0.49, 0.79, -0.37)).abs().powi(6);
            let (color, alpha) = match grain.matter {
                Matter::Flake(car) => (
                    linear(PAINTS[car as usize % PAINTS.len()]) * (0.35 + 0.6 * glint),
                    1.0,
                ),
                _ => (vec3(0.5, 0.62, 0.62) * (0.5 + 1.8 * glint), 0.75),
            };
            let color = color.extend(alpha * (1.0 - age.powi(6))).to_array();
            sheet.quad([at - u - v, at + u - v, at + u + v, at - u + v], [color; 4]);
        }
    }
}

fn show(world: &mut World, entity: Entity, seen: bool) {
    let seen = if seen {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    if let Some(mut now) = world.get_mut::<Visibility>(entity)
        && *now != seen
    {
        *now = seen;
    }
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
    fn follow(
        &mut self,
        world: &mut World,
        car: &Car,
        part: f32,
        paint: Vec3,
        xray: bool,
        paints: &Paints,
    ) {
        car.pose(part, &mut self.pose);
        let pose = &self.pose;
        place(world, self.root, pose.at, pose.turn);
        for (k, [wheel, caliper]) in self.wheels.iter().enumerate() {
            let (at, turn, roll) = pose.wheels[k];
            let at = pose.at + pose.turn * at;
            let turn = pose.turn * turn;
            place(world, *wheel, at, turn * roll);
            place(world, *caliper, at, turn);
            show(world, *wheel, !car.wheels[k].lost);
            show(world, *caliper, !car.wheels[k].lost);
        }
        let motor = lattice().motor.iter().map(|&k| k as usize);
        let count = lattice().motor.len() as f32;
        let middle = motor.clone().map(|k| pose.nodes[k]).sum::<Vec3>() / count;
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
        let braking = car.stick.y < 0.0 && car.speed() > 0.5 || car.handbrake;
        if braking != self.braking {
            self.braking = braking;
            for ((entity, ..), panel) in self.panels.iter().zip(panels()) {
                if panel.piece.finish == Finish::Brakelight {
                    let dark = &paints.finishes[Finish::Brakelight as usize];
                    let paint = if braking { &paints.lit[1] } else { dark };
                    world
                        .entity_mut(*entity)
                        .insert(MeshMaterial3d(paint.clone()));
                }
            }
        }
        bone(&mut self.bones, world, (car, pose), xray, paints);
        if xray {
            return;
        }
        let frame = Frame::new(car, pose, paint);
        let frame = &frame;
        // Bent panels are many corners, so all cores help.
        let bent: Vec<(usize, Mesh)> = ComputeTaskPool::get()
            .scope(|scope| {
                for (k, (panel, (.., fit))) in panels().iter().zip(&mut self.panels).enumerate() {
                    scope.spawn(async move {
                        panel.moved(frame, fit).then(|| (k, panel.fitted(frame)))
                    });
                }
            })
            .into_iter()
            .flatten()
            .collect();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        for (k, mesh) in bent {
            if let Some(mut old) = meshes.get_mut(&self.panels[k].1) {
                *old = mesh;
            }
        }
    }
}

/// Shows the beams that hold the car together, the redder the further they gave.
fn bone(
    shown: &mut Option<(Entity, Handle<Mesh>)>,
    world: &mut World,
    (car, pose): (&Car, &Pose),
    xray: bool,
    paints: &Paints,
) {
    if !xray {
        if let Some((bones, _)) = shown.take() {
            world.despawn(bones);
        }
        return;
    }
    let lattice = lattice();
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
    for (beam, kind) in car.soft.beams.iter().zip(&lattice.kinds) {
        if !beam.alive || *kind == Kind::Bend {
            continue;
        }
        let (a, b) = (beam.a as usize, beam.b as usize);
        let strong = matches!(lattice.nodes[a].class, Class::Rail | Class::Motor)
            && matches!(lattice.nodes[b].class, Class::Rail | Class::Motor);
        let calm = match kind {
            Kind::Glass => vec3(0.08, 0.27, 0.33),
            Kind::Arm => vec3(0.75, 0.6, 0.1),
            Kind::Mount => vec3(0.2, 0.5, 0.2),
            _ if strong => vec3(0.42, 0.5, 0.62),
            _ => vec3(0.12, 0.17, 0.26),
        };
        let share = (beam.flow * 2.4).min(1.0);
        let hot = vec3(1.0, 0.62, 0.05).lerp(vec3(0.95, 0.06, 0.03), share);
        let color = calm.lerp(hot, smooth(0.01, 0.12, beam.flow));
        let k = sheet.points.len() as u32;
        sheet.points.extend([nodes[a], nodes[b]]);
        sheet.colors.extend([color.extend(1.0).to_array(); 2]);
        sheet.normals.extend([[0.0, 1.0, 0.0]; 2]);
        sheet.indices.extend([k, k + 1]);
    }
    let mesh = sheet.mesh(PrimitiveTopology::LineList);
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    if let Some((_, old)) = &*shown {
        if let Some(mut old) = meshes.get_mut(old) {
            *old = mesh;
        }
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
