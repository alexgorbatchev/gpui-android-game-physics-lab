//! Bevy as a renderer without a window: it draws a scene into a texture on demand.

mod die;
mod highrise;
mod kit;
mod light;
mod models;
mod semi;
mod sky;
mod truck;
mod wreck;

use std::hash::{DefaultHasher, Hash, Hasher};

use bevy::{
    DefaultPlugins,
    app::{App, PluginGroup, TaskPoolOptions, TaskPoolPlugin, TaskPoolThreadAssignmentPolicy},
    asset::{Assets, Handle, RenderAssetUsages},
    camera::{
        Camera3d, ClearColorConfig, ManualTextureViewHandle, PerspectiveProjection, Projection,
        RenderTarget, visibility::NoFrustumCulling,
    },
    color::{Alpha, Color, ColorToComponents, LinearRgba},
    ecs::{
        component::Component,
        entity::Entity,
        query::With,
        resource::Resource,
        schedule::IntoScheduleConfigs,
        system::{Res, ResMut},
    },
    light::{
        CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLight,
        DirectionalLightShadowMap, EnvironmentMapLight, GlobalAmbientLight, NotShadowCaster,
        PointLight,
    },
    material::AlphaMode,
    math::{Quat, UVec2, Vec2, Vec3},
    mesh::{Indices, Mesh, Mesh3d, Meshable, PrimitiveTopology},
    pbr::{DistanceFog, MeshMaterial3d, PbrPlugin, StandardMaterial},
    prelude::{Camera, Transform},
    prelude::{Capsule3d, Cuboid, Cylinder, MeshBuilder, Sphere, Visibility},
    render::{
        RenderApp, RenderPlugin,
        mesh::allocator::MeshAllocatorSettings,
        render_resource::{PipelineCache, TextureView},
        renderer::{
            PendingCommandBuffers, RenderAdapter, RenderAdapterInfo, RenderDevice, RenderGraph,
            RenderGraphSystems, RenderInstance, RenderQueue,
        },
        settings::RenderCreation,
        slab_allocator::SlabAllocatorSettings,
        texture::{ManualTextureView, ManualTextureViews},
        view::{Msaa, Tonemapping},
    },
    window::{ExitCondition, WindowPlugin},
};
use gpui_wgpu::{GpuTimer, wgpu};

use crate::{
    camera::{self, FIELD_OF_VIEW},
    gpu::Gpu,
    palette,
    scene::{Body, GLASS, GLOW, LAMP, PALE, Prism, Scene, Shape, UNSEEN, land::Land},
    settings::{Paint, Tweaks},
    sim::Sim,
    worlds::Cloth,
};

const TARGET: ManualTextureViewHandle = ManualTextureViewHandle(1);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Where the light comes from over a floor, and in space.
const DAYLIGHT: Vec3 = Vec3::new(7.0, 16.0, 5.0);
const SUNLIGHT: Vec3 = Vec3::new(-7.0, 9.0, 14.0);

/// How bright it is, in lux: outdoors, and through the window of the room dice are in.
const FULL_LIGHT: f32 = 9_000.0;
const ROOMLIGHT: f32 = 2_700.0;

const AMBIENT: f32 = 420.0;

/// The filmic curves need lookup tables this build leaves out.
const FILM: Tonemapping = Tonemapping::Reinhard;

#[derive(Component)]
struct Eye;

#[derive(Resource)]
struct Timer(GpuTimer);

/// Goes ahead of all commands of a frame, in the same submission.
fn start_timer(
    mut timer: ResMut<Timer>,
    device: Res<RenderDevice>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let mut encoder = device.create_command_encoder(&Default::default());
    timer.0.begin(&mut encoder);
    pending.push([encoder.finish()]);
}

/// Goes after them.
fn stop_timer(
    mut timer: ResMut<Timer>,
    device: Res<RenderDevice>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let mut encoder = device.create_command_encoder(&Default::default());
    timer.0.end(&mut encoder);
    pending.push([encoder.finish()]);
}

pub struct Stage {
    app: App,
    gpu: Gpu,
    target: Option<(wgpu::Texture, wgpu::TextureView)>,
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    wheel: Handle<Mesh>,
    /// By half length and radius. Bodies that share a mesh and a color share a draw call.
    capsules: Vec<((f32, f32), Handle<Mesh>)>,
    /// Gears and rocks.
    clumps: Vec<(Shape, Handle<Mesh>)>,
    /// Cached planet meshes by kind.
    globes: Vec<(u8, Handle<Mesh>)>,
    /// These models and their lighting are made on first use.
    dice: Option<die::Dice>,
    truck: Option<truck::Truck>,
    /// Up only while its game is on.
    highrise: Option<highrise::Highrise>,
    kit: Option<kit::Kit>,
    semi: Option<semi::Semi>,
    wreck: Option<wreck::Wreck>,
    materials: Vec<Handle<StandardMaterial>>,
    /// One for each body, with the material it wears.
    props: Vec<(Entity, usize)>,
    /// White, so that a cloth's own colors show.
    fabric: Handle<StandardMaterial>,
    /// One for each piece of cloth.
    cloths: Vec<(Entity, Handle<Mesh>)>,
    /// Ropes and the parts that ride on bodies, with the material each wears.
    boxes: Vec<(Entity, usize)>,
    /// Dark unless something round glows.
    lamp: Entity,
    lamp_at: Option<Vec3>,
    /// Hidden in scenes without any.
    water: Entity,
    water_state: Option<(Visibility, Transform)>,
    /// What is behind and over a game in space, and how much of the stars it was made for.
    heavens: Option<Heavens>,
    /// Painted in their own colors, and lit or shining.
    planets: Handle<StandardMaterial>,
    stars: Handle<StandardMaterial>,
    lights: Handle<StandardMaterial>,
    /// What a game made in code.
    models: models::Models,
    /// Last scene drawn, to drop unused scene subsystems on switch.
    last_scene: Option<Scene>,
    /// True until at least one complete frame has been rendered into the current target.
    fresh: bool,
    /// Hash of the last cloth mesh data uploaded.
    cloths_hash: u64,
    /// Hash of the last space-lights mesh data uploaded.
    lights_hash: u64,
}

struct Heavens {
    stars: Entity,
    lights: Entity,
    mesh: Handle<Mesh>,
    /// `None` when they are all around.
    half: Option<Vec2>,
}

impl Stage {
    pub fn new(gpu: Gpu) -> Self {
        let start = std::time::Instant::now();
        let mut app = App::new();
        let render = RenderPlugin {
            render_creation: RenderCreation::manual(
                RenderDevice::from(gpu.device.clone()),
                RenderQueue::new(gpu.queue.clone()),
                RenderAdapterInfo::new(gpu.adapter.get_info()),
                RenderAdapter::new(gpu.adapter.clone()),
                RenderInstance::new(gpu.instance.clone()),
            ),
            // A scene appears whole, at the price of a pause the first time.
            synchronous_pipeline_compilation: true,
            ..Default::default()
        };
        let single = TaskPoolThreadAssignmentPolicy {
            min_threads: 1,
            max_threads: 1,
            percent: 0.0,
            on_thread_spawn: None,
            on_thread_destroy: None,
        };
        let compute = TaskPoolThreadAssignmentPolicy {
            min_threads: 1,
            max_threads: 4,
            percent: 0.5,
            on_thread_spawn: None,
            on_thread_destroy: None,
        };
        app.add_plugins(
            DefaultPlugins
                .set(TaskPoolPlugin {
                    task_pool_options: TaskPoolOptions {
                        io: single.clone(),
                        async_compute: single,
                        compute,
                        ..Default::default()
                    },
                })
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..Default::default()
                })
                .set(render)
                .set(PbrPlugin {
                    prepass_enabled: false,
                    add_default_deferred_lighting_plugin: false,
                    gltf_enable_standard_materials: false,
                    ..Default::default()
                })
                .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
                .disable::<bevy::app::TerminalCtrlCHandlerPlugin>()
                .disable::<bevy::input::InputPlugin>()
                .disable::<bevy::diagnostic::DiagnosticsPlugin>()
                .disable::<bevy::a11y::AccessibilityPlugin>()
                // The app has a logger already.
                .disable::<bevy::log::LogPlugin>(),
        );
        app.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.75, 0.83, 1.0),
            brightness: AMBIENT,
            ..Default::default()
        });
        app.insert_resource(DirectionalLightShadowMap { size: 2048 });
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(MeshAllocatorSettings {
                slab_allocator_settings: SlabAllocatorSettings {
                    min_slab_size: 256 * 1024,
                    max_slab_size: 16 * 1024 * 1024,
                    large_threshold: 2 * 1024 * 1024,
                    growth_factor: 1.5,
                },
                ..Default::default()
            });
            if let Some(timer) = GpuTimer::new(&gpu.device, &gpu.queue) {
                render.insert_resource(Timer(timer)).add_systems(
                    RenderGraph,
                    (
                        start_timer.in_set(RenderGraphSystems::Begin),
                        stop_timer
                            .after(RenderGraphSystems::Render)
                            .before(RenderGraphSystems::Submit),
                    ),
                );
            }
        }
        app.finish();
        app.cleanup();
        gpu.restore_watch();

        let render_only = |mut mesh: Mesh| {
            mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
            mesh
        };
        let world = app.world_mut();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let cube = meshes.add(render_only(Cuboid::new(2.0, 2.0, 2.0).mesh().build()));
        let sphere = meshes.add(render_only(
            Sphere::new(1.0).mesh().ico(4).expect("4 is a small count"),
        ));
        let wheel = meshes.add(render_only(
            Cylinder::new(1.0, 2.0)
                .mesh()
                .resolution(28)
                .build()
                .rotated_by(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
        ));
        let mut paints = world.resource_mut::<Assets<StandardMaterial>>();
        let materials = (0..palette::COUNT)
            .map(|slot| {
                let color = rgb(palette::color(slot));
                let shine = match slot as u8 {
                    GLOW => 1.6,
                    LAMP => 1.2,
                    _ => 0.0,
                };
                let glass = slot == GLASS as usize;
                paints.add(StandardMaterial {
                    base_color: if glass { color.with_alpha(0.07) } else { color },
                    alpha_mode: if glass {
                        AlphaMode::Blend
                    } else {
                        AlphaMode::Opaque
                    },
                    emissive: color.to_linear() * shine,
                    perceptual_roughness: 0.55,
                    ..Default::default()
                })
            })
            .collect();
        let fabric = paints.add(StandardMaterial {
            perceptual_roughness: 0.8,
            double_sided: true,
            cull_mode: None,
            ..Default::default()
        });
        let planets = paints.add(StandardMaterial {
            perceptual_roughness: 0.75,
            ..Default::default()
        });
        let stars = paints.add(StandardMaterial {
            unlit: true,
            ..Default::default()
        });
        let lights = paints.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..Default::default()
        });
        let clear = paints.add(StandardMaterial {
            base_color: Color::srgba(0.16, 0.5, 0.85, 0.42),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.15,
            ..Default::default()
        });
        let water = world
            .spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(clear),
                Transform::IDENTITY,
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id();
        let lamp = world
            .spawn((
                PointLight {
                    color: rgb(palette::color(GLOW as usize)),
                    intensity: 0.0,
                    range: 14.0,
                    shadow_maps_enabled: false,
                    ..Default::default()
                },
                Transform::IDENTITY,
            ))
            .id();
        world.spawn((
            DirectionalLight {
                illuminance: FULL_LIGHT,
                shadow_maps_enabled: true,
                ..Default::default()
            },
            shadows([0.1, 60.0]),
            Transform::from_translation(DAYLIGHT).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        world.spawn((
            Eye,
            Camera3d::default(),
            Camera {
                clear_color: ClearColorConfig::Custom(rgb(palette::BACKDROP)),
                ..Default::default()
            },
            RenderTarget::TextureView(TARGET),
            Projection::Perspective(PerspectiveProjection {
                fov: FIELD_OF_VIEW,
                ..Default::default()
            }),
            FILM,
            Msaa::Sample4,
        ));
        log::info!("Bevy stage ready in {:?}", start.elapsed());
        Self {
            app,
            gpu,
            target: None,
            cube,
            sphere,
            wheel,
            capsules: Vec::new(),
            clumps: Vec::new(),
            globes: Vec::new(),
            dice: None,
            truck: None,
            highrise: None,
            kit: None,
            semi: None,
            wreck: None,
            materials,
            props: Vec::new(),
            fabric,
            cloths: Vec::new(),
            boxes: Vec::new(),
            lamp,
            lamp_at: None,
            water,
            water_state: Some((Visibility::Hidden, Transform::IDENTITY)),
            heavens: None,
            planets,
            stars,
            lights,
            models: models::Models::default(),
            last_scene: None,
            fresh: true,
            cloths_hash: 0,
            lights_hash: 0,
        }
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// Whether the last frame is whole. Bevy leaves out what still waits for a shader, which
    /// its own threads load.
    pub fn complete(&self) -> bool {
        self.app
            .get_sub_app(RenderApp)
            .and_then(|render| render.world().get_resource::<PipelineCache>())
            .is_some_and(|cache| cache.waiting_pipelines().next().is_none())
    }

    /// Forgets the bodies of the scene before.
    pub fn clear(&mut self) {
        self.fresh = true;
        self.cloths_hash = 0;
        self.lights_hash = 0;
        self.lamp_at = None;
        for (prop, _) in self.props.drain(..) {
            self.app.world_mut().despawn(prop);
        }
        for (part, _) in self.boxes.drain(..) {
            self.app.world_mut().despawn(part);
        }
        self.strip(0);
        if let Some(dice) = &mut self.dice {
            dice.clear(self.app.world_mut());
        }
        if let Some(semi) = &mut self.semi {
            semi.clear(self.app.world_mut());
        }
        if let Some(wreck) = &mut self.wreck {
            wreck.clear(self.app.world_mut());
        }
        if let Some(heavens) = self.heavens.take() {
            self.app.world_mut().despawn(heavens.stars);
            self.app.world_mut().despawn(heavens.lights);
        }
    }

    /// Drops scene-specific GPU subsystems not used by `scene`, freeing textures and meshes.
    fn prune(&mut self, scene: Scene) {
        if self.last_scene == Some(scene) {
            return;
        }
        self.last_scene = Some(scene);
        self.fresh = true;
        self.clumps.clear();
        if !matches!(scene, Scene::Space | Scene::Flight) {
            self.globes.clear();
        }
        let world = self.app.world_mut();
        if scene != Scene::Dice
            && let Some(mut dice) = self.dice.take()
        {
            dice.clear(world);
        }
        if !matches!(scene, Scene::Car | Scene::Race) {
            self.truck = None;
        }
        if scene != Scene::Parking
            && let Some(mut semi) = self.semi.take()
        {
            semi.clear(world);
        }
        if !matches!(scene, Scene::Construction | Scene::Workshop) {
            self.kit = None;
        }
        if !scene.wreck()
            && let Some(mut wreck) = self.wreck.take()
        {
            wreck.clear(world);
        }
    }

    /// Releases scene assets and the 3D render target while a 2D scene is shown.
    pub fn release_scene(&mut self) {
        if self.target.is_none() && self.props.is_empty() && self.last_scene.is_none() {
            return;
        }
        self.clear();
        self.clumps.clear();
        self.globes.clear();
        self.capsules.clear();
        let world = self.app.world_mut();
        if let Some(mut old) = self.highrise.take() {
            old.clear(world);
            let mut eyes = world.query_filtered::<Entity, With<Eye>>();
            if let Ok(eyes) = eyes.single(world) {
                world.entity_mut(eyes).remove::<DistanceFog>();
            }
        }
        if let Some(mut dice) = self.dice.take() {
            dice.clear(world);
        }
        self.truck = None;
        if let Some(mut semi) = self.semi.take() {
            semi.clear(world);
        }
        self.kit = None;
        if let Some(mut wreck) = self.wreck.take() {
            wreck.clear(world);
        }
        let mut eyes = world.query_filtered::<Entity, With<Eye>>();
        if let Ok(eye) = eyes.single(world) {
            world.entity_mut(eye).remove::<EnvironmentMapLight>();
        }
        if self.target.take().is_some() {
            world.resource_mut::<ManualTextureViews>().remove(&TARGET);
        }
        self.last_scene = None;
        self.fresh = true;
    }

    /// Shows the stars and the lights of a game that has them, seen by an eye at `eye`.
    fn light_up(&mut self, sim: &Sim, eye: Vec3, turn: Quat) -> bool {
        let Some(game) = &sim.game else { return false };
        let Some(shine) = game.shine() else {
            return false;
        };
        let half = game.frame();
        let mut hash = DefaultHasher::new();
        for halo in &shine.halos {
            (
                halo.at.to_array().map(f32::to_bits),
                halo.size.to_bits(),
                halo.color.map(f32::to_bits),
            )
                .hash(&mut hash);
        }
        for streak in &shine.streaks {
            streak.color.map(f32::to_bits).hash(&mut hash);
            for &(at, wide, light) in &streak.points {
                (
                    at.to_array().map(f32::to_bits),
                    wide.to_bits(),
                    light.to_bits(),
                )
                    .hash(&mut hash);
            }
        }
        for &(body, size, color) in &shine.near {
            let at = sim.shown(body).0;
            (
                body,
                at.to_array().map(f32::to_bits),
                size.to_bits(),
                color.map(f32::to_bits),
            )
                .hash(&mut hash);
        }
        for &(body, wide, color) in &shine.tails {
            let (at, vel) = (sim.shown(body).0, sim.velocity(body));
            (
                body,
                at.to_array().map(f32::to_bits),
                vel.to_array().map(f32::to_bits),
                wide.to_bits(),
                color.map(f32::to_bits),
            )
                .hash(&mut hash);
        }
        eye.to_array().map(f32::to_bits).hash(&mut hash);
        turn.to_array().map(f32::to_bits).hash(&mut hash);
        half.map(|h| h.to_array().map(f32::to_bits)).hash(&mut hash);
        let key = hash.finish() | 1;
        if let Some(heavens) = &self.heavens
            && heavens.half == half
            && self.lights_hash == key
        {
            return false;
        }
        self.lights_hash = key;
        let mesh = match half {
            Some(half) => sky::lights(&shine, sim, half, eye.z),
            None => sky::lights_around(&shine, sim, eye, turn),
        };
        let world = self.app.world_mut();
        if let (Some(heavens), None) = (&self.heavens, half)
            && let Some(mut place) = world.get_mut::<Transform>(heavens.stars)
            && place.translation != eye
        {
            // No flight gets nearer to the stars.
            place.translation = eye;
        }
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        if let Some(heavens) = &self.heavens
            && heavens.half == half
        {
            let _ = meshes.insert(&heavens.mesh, mesh);
            return true;
        }
        let mesh = meshes.add(mesh);
        let (stars, place) = match half {
            Some(half) => (sky::stars(half, eye.z), Transform::IDENTITY),
            None => (sky::dome(), Transform::from_translation(eye)),
        };
        let stars = (
            Mesh3d(meshes.add(stars)),
            MeshMaterial3d(self.stars.clone()),
            place,
            NotShadowCaster,
            NoFrustumCulling,
        );
        let lights = (
            Mesh3d(mesh.clone()),
            MeshMaterial3d(self.lights.clone()),
            Transform::IDENTITY,
            NotShadowCaster,
            // It changes all the time and is always in view.
            NoFrustumCulling,
        );
        self.heavens = Some(Heavens {
            stars: world.spawn(stars).id(),
            lights: world.spawn(lights).id(),
            mesh,
            half,
        });
        true
    }

    /// Takes down all but the first `keep` cloths.
    fn strip(&mut self, keep: usize) -> bool {
        let mut changed = false;
        for (cloth, _) in self.cloths.drain(keep.min(self.cloths.len())..) {
            self.app.world_mut().despawn(cloth);
            changed = true;
        }
        changed
    }

    /// Shows ropes, water and the parts that ride on bodies.
    fn furnish(&mut self, sim: &Sim) -> bool {
        let mut changed = false;
        let lit = |gadget: usize| sim.works.as_ref().is_some_and(|all| all.gadgets[gadget].on);
        let parts = sim.trims.iter().map(|trim| {
            let (at, turn) = sim.shown(trim.body);
            let place = Transform::from_translation(at + turn * trim.at)
                .with_rotation(turn * trim.turn)
                .with_scale(trim.half);
            let color = if trim.gadget.is_some_and(lit) {
                GLOW
            } else {
                trim.color
            };
            (place, color as usize, trim.round)
        });
        // Lines that a building game draws in the air, which would lay a net of shadows over all.
        let builds = matches!(sim.scene, Scene::Construction | Scene::Workshop);
        let drawn = |k: usize| builds && sim.trims.get(k).is_none_or(|trim| trim.body == 0);
        let ropes = sim.ropes().into_iter().map(|[a, b]| {
            let place = Transform::from_translation((a + b) / 2.0)
                .with_rotation(Quat::from_rotation_arc(
                    Vec3::Y,
                    (b - a).normalize_or(Vec3::Y),
                ))
                .with_scale(Vec3::new(0.035, a.distance(b) / 2.0, 0.035));
            (place, PALE as usize, false)
        });
        let world = self.app.world_mut();
        let mut lamp = None;
        let mut shown = 0;
        for (k, (place, color, round)) in parts.chain(ropes).enumerate() {
            shown = k + 1;
            if color == GLOW as usize && round {
                lamp = Some(place.translation);
            }
            if let Some((part, worn)) = self.boxes.get_mut(k) {
                if let Some(mut now) = world.get_mut::<Transform>(*part)
                    && *now != place
                {
                    *now = place;
                    changed = true;
                }
                if *worn != color {
                    *worn = color;
                    world
                        .entity_mut(*part)
                        .insert(MeshMaterial3d(self.materials[color].clone()));
                    changed = true;
                }
                continue;
            }
            let mesh = if round { &self.sphere } else { &self.cube };
            let part = world.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(self.materials[color].clone()),
                place,
            ));
            let part = part.id();
            if drawn(k) {
                world.entity_mut(part).insert(NotShadowCaster);
            }
            self.boxes.push((part, color));
            changed = true;
        }
        for (part, _) in self.boxes.drain(shown..) {
            world.despawn(part);
            changed = true;
        }
        let shine = if lamp.is_some() { 1_500_000.0 } else { 0.0 };
        if let Some(mut light) = world.get_mut::<PointLight>(self.lamp)
            && light.intensity != shine
        {
            light.intensity = shine;
            changed = true;
        }
        if let Some(at) = lamp
            && self.lamp_at != Some(at)
        {
            self.lamp_at = Some(at);
            world
                .entity_mut(self.lamp)
                .insert(Transform::from_translation(at));
            changed = true;
        }
        let water_next = match sim.water() {
            Some(water) => {
                // Just inside the walls, which would flicker through it otherwise.
                let half = (water.high - water.low) / 2.0 - Vec3::new(0.01, 0.0, 0.01);
                let middle = Transform::from_translation((water.high + water.low) / 2.0);
                (Visibility::Visible, middle.with_scale(half))
            }
            None => (Visibility::Hidden, Transform::IDENTITY),
        };
        if self.water_state != Some(water_next) {
            self.water_state = Some(water_next);
            world.entity_mut(self.water).insert(water_next);
            changed = true;
        }
        changed
    }

    /// Shows the cloths as they hang now.
    fn drape(&mut self, cloths: &[Cloth], paint: Paint) -> bool {
        let mut changed = self.strip(cloths.len());
        if cloths.is_empty() {
            self.cloths_hash = 0;
            return changed;
        }
        let mut hash = DefaultHasher::new();
        (paint as u8, cloths.len()).hash(&mut hash);
        for cloth in cloths {
            (cloth.color, cloth.asleep, cloth.triangles.len()).hash(&mut hash);
            for p in &cloth.points {
                p.to_array().map(f32::to_bits).hash(&mut hash);
            }
            if paint != Paint::Palette {
                for &s in &cloth.speeds {
                    s.to_bits().hash(&mut hash);
                }
            }
        }
        let key = hash.finish() | 1;
        if self.cloths.len() == cloths.len() && self.cloths_hash == key {
            return changed;
        }
        self.cloths_hash = key;
        let world = self.app.world_mut();
        for (k, cloth) in cloths.iter().enumerate() {
            let mesh = fabric(cloth, paint);
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            if let Some((_, handle)) = self.cloths.get(k) {
                let _ = meshes.insert(handle, mesh);
                changed = true;
                continue;
            }
            let handle = meshes.add(mesh);
            let entity = world
                .spawn((
                    Mesh3d(handle.clone()),
                    MeshMaterial3d(self.fabric.clone()),
                    Transform::IDENTITY,
                ))
                .id();
            self.cloths.push((entity, handle));
            changed = true;
        }
        changed
    }

    /// Draws `sim` at `size` pixels and gives the texture that holds it, plus whether a new
    /// frame was actually rendered (false when nothing visible changed and the previous texture
    /// was reused).
    pub fn draw(
        &mut self,
        sim: &Sim,
        tweaks: &Tweaks,
        camera: &camera::Camera,
        size: UVec2,
    ) -> (&wgpu::Texture, &wgpu::TextureView, bool) {
        self.prune(sim.scene);
        let mut changed = self.aim(size) || self.fresh || !self.complete();
        for body in self.props.len()..sim.bodies.len() {
            self.dress(sim, body);
            changed = true;
        }
        changed |= self.drape(&sim.cloths(), tweaks.paint);
        changed |= self.furnish(sim);
        let front = (Vec3::ZERO, Quat::IDENTITY, FIELD_OF_VIEW);
        let (eye, turn, field) = camera.eye().unwrap_or(front);
        changed |= self.light_up(sim, eye, turn);
        changed |= self.models.show(self.app.world_mut(), sim);
        let space = self.heavens.is_some();
        let world = self.app.world_mut();
        if let Some(truck) = &self.truck {
            // The soft spots under the tires lie flat, so they need a flat floor.
            let shades = tweaks.shadows && sim.scene != Scene::Race;
            for car in sim.cars() {
                changed |= truck.suspend(world, sim, car, shades);
            }
        }
        if let Some(semi) = &mut self.semi {
            changed |= semi.follow(world, sim);
        }
        let crash = sim.game.as_ref().and_then(|game| game.crash());
        if let (Some(wreck), Some(crash)) = (&mut self.wreck, crash) {
            changed |= wreck.follow(world, sim, crash, (eye, turn));
        }
        let near = crash.map(|crash| (crash, crash.near(&crash.seen(sim.blend()))));
        for (body, (prop, worn)) in self.props.iter_mut().enumerate() {
            let (at, mut turn) = sim.shown(body);
            let globe = matches!(sim.bodies[body].shape, Shape::Globe(..));
            if globe {
                // It never moves, so only the eye needs to know that it turns.
                turn = Quat::from_rotation_z(0.2) * Quat::from_rotation_y(sim.clock() * 0.07);
            }
            // What did not move is left alone, so Bevy does not go over it again.
            if let Some(mut transform) = world.get_mut::<Transform>(*prop)
                && (transform.translation != at || transform.rotation != turn)
            {
                transform.translation = at;
                transform.rotation = turn;
                changed = true;
            }
            if let Some((crash, near)) = near
                && crash.props[body] != crate::games::crash::Prop::Ground
            {
                let half = sim.bodies[body].shape.half_extents();
                let hides = near.is_some_and(|(_, spot, aside)| {
                    wreck::between(eye, spot, aside, at, turn, half)
                });
                changed |= wreck::show(world, *prop, !hides);
            }
            let slot = palette::slot(sim, body, tweaks);
            // These have colors of their own.
            let painted = matches!(
                sim.bodies[body].shape,
                Shape::Globe(..) | Shape::Land(_) | Shape::Semi(_)
            ) || crash.is_some();
            if slot != *worn && !painted {
                *worn = slot;
                let paint = match (&mut self.dice, sim.bodies[body].shape) {
                    (Some(dice), Shape::Die(_)) => dice.paint(world, slot),
                    _ if slot == sim.bodies[body].color as usize
                        && let (Some(truck), Some((order, mount))) =
                            (&self.truck, truck::Mount::for_body(sim, body)) =>
                    {
                        truck.finish(order, mount)
                    }
                    (_, shape)
                        if slot == sim.bodies[body].color as usize
                            && let Some(paint) = self
                                .kit
                                .as_ref()
                                .and_then(|kit| kit.finish(sim.scene, shape, slot as u8)) =>
                    {
                        paint
                    }
                    _ => self.materials[slot].clone(),
                };
                world.entity_mut(*prop).insert(MeshMaterial3d(paint));
                changed = true;
            }
        }
        let (air, air_changed) = self.raise(sim, eye);
        changed |= air_changed;
        let (environment, env_changed) = self.settle(sim);
        changed |= env_changed;
        let world = self.app.world_mut();
        // An eye that goes around a planet would see its night side black.
        let around = self.heavens.as_ref().is_some_and(|all| all.half.is_none());
        let glow = match (around, environment) {
            (true, _) => 1500.0,
            // The environment already provides indirect light.
            (_, true) => 0.0,
            _ => AMBIENT,
        };
        let mut ambient = world.resource_mut::<GlobalAmbientLight>();
        if ambient.brightness != glow {
            ambient.brightness = glow;
            changed = true;
        }
        let samples = Msaa::from_samples(tweaks.samples);
        let film = if environment {
            // It keeps the colors of what is lit like in a photograph.
            Tonemapping::KhronosPbrNeutral
        } else {
            FILM
        };
        let eye_pose = Transform::from_translation(eye).with_rotation(turn);
        let mut eyes = world.query_filtered::<(
            &mut Transform,
            &mut Msaa,
            &mut Projection,
            &mut Tonemapping,
        ), With<Eye>>();
        for (mut transform, mut msaa, mut lens, mut tones) in eyes.iter_mut(world) {
            if *tones != film {
                *tones = film;
                changed = true;
            }
            if *transform != eye_pose {
                *transform = eye_pose;
                changed = true;
            }
            let now = match &*lens {
                Projection::Perspective(lens) => lens.fov,
                _ => field,
            };
            if (now - field).abs() > 1e-4
                && let Projection::Perspective(lens) = &mut *lens
            {
                lens.fov = field;
                changed = true;
            }
            if *msaa != samples {
                *msaa = samples;
                changed = true;
            }
        }
        // Shadows are the sharper the less they have to cover, and a tray is all in one place.
        let still = sim.game.as_ref().is_some_and(|game| game.sight().is_some());
        let reach = match sim.scene {
            _ if let Some(air) = &air => shadows(air.reach),
            // What falls on the felt and on dice that lie there. Those that fly shade it too.
            Scene::Dice => shadows([eye.z - 4.0, eye.z + 3.0]),
            // A wide river is seen from far away.
            Scene::Span if still => shadows([(eye.z - 25.0).max(0.1), eye.z + 25.0]),
            Scene::Span => {
                // In steps, or the shadows would crawl as the eye moves.
                let far = (eye.length() / 12.0).ceil() * 12.0;
                shadows([(far - 48.0).max(0.1), far + 24.0])
            }
            // The eye is right in front of these.
            _ if (still || self.heavens.is_some()) && sim.scene != Scene::Parking => {
                shadows([0.1, 60.0])
            }
            _ => overlook(eye, turn, camera),
        };
        let bright = match sim.scene {
            _ if let Some(air) = &air => air.lux,
            Scene::Dice => ROOMLIGHT,
            Scene::Car | Scene::Race => 4_500.0,
            Scene::Parking if semi::night(sim) => semi::MOON,
            Scene::Parking => semi::SUN,
            _ if sim.scene.wreck() => wreck::SUN,
            _ => FULL_LIGHT,
        };
        let mut suns = world.query::<(
            &mut DirectionalLight,
            &mut Transform,
            &mut CascadeShadowConfig,
        )>();
        for (mut sun, mut place, mut cover) in suns.iter_mut(world) {
            if (cover.minimum_distance, &cover.bounds) != (reach.minimum_distance, &reach.bounds) {
                *cover = reach.clone();
                changed = true;
            }
            if sun.illuminance != bright {
                sun.illuminance = bright;
                changed = true;
            }
            let color = air.as_ref().map_or(Color::WHITE, |air| air.color);
            if sun.color != color {
                sun.color = color;
                changed = true;
            }
            // In space, rocks would cast theirs on planets far behind them.
            let shadows = tweaks.shadows && !space;
            if sun.shadow_maps_enabled != shadows {
                sun.shadow_maps_enabled = shadows;
                changed = true;
            }
            let sun = sim.game.as_ref().and_then(|game| game.sun());
            let sun = air.as_ref().map(|air| air.sun).or(sun);
            let from = sun.unwrap_or(if space { SUNLIGHT } else { DAYLIGHT });
            let from = Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y);
            if *place != from {
                *place = from;
                changed = true;
            }
        }
        if changed {
            self.app.update();
            if self.complete() {
                self.fresh = false;
            }
        }
        let (texture, view) = self.target.as_ref().expect("aim made the target");
        (texture, view, changed)
    }

    /// Points the eye at a texture of `size`. Returns whether a new target was created.
    fn aim(&mut self, size: UVec2) -> bool {
        let extent = wgpu::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        };
        if self
            .target
            .as_ref()
            .is_some_and(|(texture, _)| texture.size() == extent)
        {
            return false;
        }
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stage"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.app
            .world_mut()
            .resource_mut::<ManualTextureViews>()
            .insert(
                TARGET,
                ManualTextureView {
                    texture_view: TextureView::from(view.clone()),
                    size,
                    view_format: FORMAT,
                },
            );
        self.target = Some((texture, view));
        true
    }

    fn dress(&mut self, sim: &Sim, body: usize) {
        let Body {
            shape,
            fixed,
            color,
            ..
        } = sim.bodies[body];
        if let Some((order, mount)) = truck::Mount::for_body(sim, body) {
            let world = self.app.world_mut();
            let truck = self.truck.get_or_insert_with(|| truck::Truck::new(world));
            let part = truck.spawn(world, order, mount);
            self.props.push((part, color as usize));
            return;
        }
        if let Some(part) = semi::part(sim, body) {
            let world = self.app.world_mut();
            let semi = self.semi.get_or_insert_with(|| semi::Semi::new(world));
            let prop = semi.spawn(world, sim, body, part);
            self.props.push((prop, color as usize));
            return;
        }
        if let Some(crash) = sim.game.as_ref().and_then(|game| game.crash()) {
            let world = self.app.world_mut();
            let wreck = self.wreck.get_or_insert_with(|| wreck::Wreck::new(world));
            let prop = wreck.spawn(world, crash, sim, body);
            self.props.push((prop, color as usize));
            return;
        }
        if let (Shape::Cuboid(half), true) = (shape, fixed)
            && sim.scene == Scene::Dice
        {
            self.dice();
            let world = self.app.world_mut();
            let tray = self.dice.as_mut().expect("it was just made");
            if let Some((mesh, paint)) = tray.tray(world, color, half) {
                let part = world.spawn((Mesh3d(mesh), MeshMaterial3d(paint), Transform::IDENTITY));
                self.props.push((part.id(), color as usize));
                return;
            }
        }
        if matches!(sim.scene, Scene::Construction | Scene::Workshop) {
            let world = self.app.world_mut();
            let kit = self.kit.get_or_insert_with(|| kit::Kit::new(world));
            if let Some(mesh) = kit.mesh(world, sim.scene, shape, color) {
                let paint = kit.finish(sim.scene, shape, color);
                let paint = paint.expect("what has a mesh has a finish");
                let part = world.spawn((Mesh3d(mesh), MeshMaterial3d(paint), Transform::IDENTITY));
                self.props.push((part.id(), color as usize));
                return;
            }
        }
        let (mesh, scale) = match sim.bodies[body].shape {
            Shape::Ball(r) | Shape::Polygon(_, r) | Shape::Cup(r, _) => {
                (self.sphere.clone(), Vec3::splat(r))
            }
            shape @ (Shape::Gear(..)
            | Shape::Rock(..)
            | Shape::Tile(..)
            | Shape::Bin(..)
            | Shape::Cab(..)
            | Shape::Semi(_)
            | Shape::Land(_)) => (self.clump(shape), Vec3::ONE),
            Shape::Globe(kind, r) => (self.globe(kind), Vec3::splat(r)),
            Shape::Die(half) => (self.dice().mesh.clone(), Vec3::splat(half)),
            Shape::Cuboid(half) => (self.cube.clone(), half),
            Shape::Capsule(half, r) => (self.capsule(half, r), Vec3::ONE),
            Shape::Wheel(half, r) => (self.wheel.clone(), Vec3::new(half, r, r)),
            // The kit dressed these already, in the scenes that have any.
            Shape::Wedge(half) => (self.cube.clone(), half),
            Shape::Drum(half, r) => (self.sphere.clone(), Vec3::new(r, r, half)),
        };
        let slot = 0;
        let prop = self
            .app
            .world_mut()
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(self.materials[slot].clone()),
                Transform::from_scale(scale),
            ))
            .id();
        if let Shape::Globe(..) | Shape::Land(_) = sim.bodies[body].shape {
            let paint = MeshMaterial3d(self.planets.clone());
            self.app.world_mut().entity_mut(prop).insert(paint);
        }
        if sim.bodies[body].color == GLASS {
            self.app
                .world_mut()
                .entity_mut(prop)
                .insert(NotShadowCaster);
        }
        if sim.bodies[body].color == UNSEEN {
            self.app
                .world_mut()
                .entity_mut(prop)
                .insert(Visibility::Hidden);
        }
        self.props.push((prop, slot));
    }
}

impl Stage {
    fn capsule(&mut self, half: f32, radius: f32) -> Handle<Mesh> {
        if let Some((_, mesh)) = self.capsules.iter().find(|(key, _)| *key == (half, radius)) {
            return mesh.clone();
        }
        let shape = Capsule3d::new(radius, half * 2.0);
        let mut built = shape.mesh().latitudes(12).longitudes(20).build();
        built.asset_usage = RenderAssetUsages::RENDER_WORLD;
        let mesh = self
            .app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(built);
        self.capsules.push(((half, radius), mesh.clone()));
        mesh
    }
}

impl Stage {
    fn dice(&mut self) -> &mut die::Dice {
        let world = self.app.world_mut();
        self.dice.get_or_insert_with(|| die::Dice::new(world))
    }

    /// Shows the building of a game that has one, or takes it down.
    fn raise(&mut self, sim: &Sim, eye: Vec3) -> (Option<highrise::Air>, bool) {
        let world = self.app.world_mut();
        let mut eyes = world.query_filtered::<Entity, With<Eye>>();
        let eyes = eyes.single(world).expect("there is one eye");
        let Some(tower) = sim.game.as_ref().and_then(|game| game.tower()) else {
            if let Some(mut old) = self.highrise.take() {
                old.clear(world);
                world.entity_mut(eyes).remove::<DistanceFog>();
                return (None, true);
            }
            return (None, false);
        };
        let highrise = self
            .highrise
            .get_or_insert_with(|| highrise::Highrise::new(world));
        let (air, changed) = highrise.show(world, tower, eye, eyes);
        (Some(air), changed)
    }

    /// Switch reflections with the scene. Returns whether the environment supplies light and
    /// whether anything changed.
    fn settle(&mut self, sim: &Sim) -> (bool, bool) {
        let world = self.app.world_mut();
        let light = match sim.scene {
            Scene::Dice => self.dice.as_ref().map(|dice| &dice.room),
            Scene::Car | Scene::Race => self.truck.as_ref().map(|truck| &truck.sky),
            Scene::Parking => self.semi.as_ref().map(|semi| semi.sky(semi::night(sim))),
            Scene::Elevators => self.highrise.as_ref().map(|house| &house.sky),
            _ if sim.scene.wreck() => self.wreck.as_ref().map(|wreck| &wreck.sky),
            _ => None,
        };
        let mut changed = false;
        let mut eyes = world.query_filtered::<(Entity, Option<&EnvironmentMapLight>), With<Eye>>();
        let (eye, current) = eyes.single(world).expect("there is one eye");
        let looks = |map: &EnvironmentMapLight| (map.specular_map.clone(), map.intensity);
        if current.map(looks) != light.map(looks) {
            if let Some(light) = light {
                world.entity_mut(eye).insert(light.clone());
            } else {
                world.entity_mut(eye).remove::<EnvironmentMapLight>();
            }
            changed = true;
        }
        let lit = light.is_some();
        if let Some(dice) = &mut self.dice
            && sim.scene == Scene::Dice
        {
            let places: Vec<_> = sim.dice().map(|(k, half)| (sim.shown(k), half)).collect();
            changed |= dice.ground(world, &places);
        }
        (lit, changed)
    }

    fn globe(&mut self, kind: u8) -> Handle<Mesh> {
        if let Some((_, mesh)) = self.globes.iter().find(|(k, _)| *k == kind) {
            return mesh.clone();
        }
        let mut meshes = self.app.world_mut().resource_mut::<Assets<Mesh>>();
        let mesh = meshes.add(sky::globe(kind));
        self.globes.push((kind, mesh.clone()));
        mesh
    }

    fn clump(&mut self, shape: Shape) -> Handle<Mesh> {
        if let Some((_, mesh)) = self.clumps.iter().find(|(known, _)| *known == shape) {
            return mesh.clone();
        }
        let mesh = match shape {
            Shape::Land(land) => ground(land),
            _ => solid(&shape.prisms()),
        };
        let mut meshes = self.app.world_mut().resource_mut::<Assets<Mesh>>();
        let mesh = meshes.add(mesh);
        self.clumps.push((shape, mesh.clone()));
        mesh
    }
}

/// A land in its own colors.
fn ground(land: &Land) -> Mesh {
    let list = |all: &[Vec3]| all.iter().map(Vec3::to_array).collect::<Vec<_>>();
    let colors = land.colors.iter();
    let colors: Vec<[f32; 4]> = colors
        .map(|&color| LinearRgba::from(rgb(color)).to_f32_array())
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, list(&land.points))
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, list(&land.normals))
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(land.triangles.concat()))
}

/// One mesh with flat faces from several prisms.
fn solid(prisms: &[Prism]) -> Mesh {
    let (mut points, mut normals) = (Vec::new(), Vec::new());
    let mut face = |corners: [Vec3; 3]| {
        let [a, b, c] = corners;
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Z);
        points.extend(corners.map(|at| at.to_array()));
        normals.extend([normal.to_array(); 3]);
    };
    for prism in prisms {
        let count = prism.corners.len();
        let at = |k: usize, z: f32| prism.corners[k % count].extend(z);
        for k in 0..count {
            let [a, b] = [at(k, prism.back), at(k + 1, prism.back)];
            let [c, d] = [at(k, prism.front), at(k + 1, prism.front)];
            face([a, b, d]);
            face([a, d, c]);
        }
        for k in 1..count - 1 {
            face([0, k, k + 1].map(|k| at(k, prism.front)));
            face([0, k + 1, k].map(|k| at(k, prism.back)));
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

/// A cloth's mesh, smooth and with a color for each point.
fn fabric(cloth: &Cloth, paint: Paint) -> Mesh {
    let mut normals = vec![Vec3::ZERO; cloth.points.len()];
    for corners in &cloth.triangles {
        let [a, b, c] = corners.map(|k| cloth.points[k as usize]);
        // Its length is the triangle's area, so large ones count for more.
        let normal = (b - a).cross(c - a);
        for k in corners {
            normals[*k as usize] += normal;
        }
    }
    let colors: Vec<[f32; 4]> = cloth
        .speeds
        .iter()
        .map(|&speed| {
            let slot = palette::moving(paint, cloth.color, || speed, || cloth.asleep);
            LinearRgba::from(rgb(palette::color(slot))).to_f32_array()
        })
        .collect();
    let list = |all: &[Vec3]| all.iter().map(Vec3::to_array).collect::<Vec<_>>();
    let normals: Vec<Vec3> = normals.iter().map(|n| n.normalize_or(Vec3::Z)).collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, list(&cloth.points))
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, list(&normals))
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(cloth.triangles.concat()))
}

/// Shadow maps for all the ground that the eye sees from above: a sharp one for what it looks at
/// and one for what is behind that. However far out it stands, nothing in view goes without.
fn overlook(eye: Vec3, turn: Quat, camera: &crate::camera::Camera) -> CascadeShadowConfig {
    /// How high above the ground anything stands.
    const TALL: f32 = 10.0;
    let down = |at: Vec2, floor: f32| {
        let ray = camera.ray(at * camera.size).along;
        // How far ahead of the eye it meets that height, and not how far along the ray.
        let ahead = ray.dot(turn * Vec3::NEG_Z);
        if ray.y < -1e-3 {
            (eye.y - floor) / -ray.y * ahead
        } else {
            f32::MAX
        }
    };
    if eye.y < 0.5 {
        return shadows([0.1, 60.0]);
    }
    // In steps, or the shadows would crawl whenever the eye moves.
    let step = |far: f32| 1.25_f32.powf((far.ln() / 1.25_f32.ln()).ceil());
    let middle = down(Vec2::splat(0.5), 0.0).clamp(16.0, 150.0);
    let [top, bottom] = [0.0, 1.0].map(|y| [0.0, 1.0].map(|x| Vec2::new(x, y)));
    let far = top.map(|at| down(at, 0.0)).into_iter().fold(0.0, f32::max);
    let far = step(far.min(middle * 5.0));
    let near = bottom
        .map(|at| down(at, TALL))
        .into_iter()
        .fold(f32::MAX, f32::min);
    let near = if eye.y > TALL { near / 1.25 } else { 0.0 };
    let near = if near > 1.0 { step(near) / 1.25 } else { 0.1 };
    let split = step(middle * 1.4);
    if far < split * 1.3 {
        return shadows([near, far]);
    }
    CascadeShadowConfigBuilder {
        num_cascades: 2,
        minimum_distance: near,
        first_cascade_far_bound: split,
        maximum_distance: far,
        ..Default::default()
    }
    .build()
}

/// One shadow map for what is this near and this far from the eye.
fn shadows([near, far]: [f32; 2]) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder {
        num_cascades: 1,
        minimum_distance: near,
        maximum_distance: far,
        ..Default::default()
    }
    .build()
}

fn rgb(color: u32) -> Color {
    let [_, r, g, b] = color.to_be_bytes();
    Color::srgb_u8(r, g, b)
}
