//! Bevy as a renderer without a window: it draws a scene into a texture on demand.

use bevy::{
    DefaultPlugins,
    app::{App, PluginGroup},
    asset::{Assets, Handle, RenderAssetUsages},
    camera::{
        Camera3d, ClearColorConfig, ManualTextureViewHandle, PerspectiveProjection, Projection,
        RenderTarget,
    },
    color::{Color, ColorToComponents, LinearRgba},
    ecs::{
        component::Component,
        entity::Entity,
        query::With,
        resource::Resource,
        schedule::IntoScheduleConfigs,
        system::{Res, ResMut},
    },
    light::{
        CascadeShadowConfigBuilder, DirectionalLight, DirectionalLightShadowMap,
        GlobalAmbientLight, NotShadowCaster,
    },
    material::AlphaMode,
    math::{Quat, UVec2, Vec3},
    mesh::{Indices, Mesh, Mesh3d, Meshable, PrimitiveTopology},
    pbr::{MeshMaterial3d, StandardMaterial},
    prelude::{Camera, Transform},
    prelude::{Capsule3d, Cuboid, Cylinder, MeshBuilder, Sphere, Visibility},
    render::{
        RenderApp, RenderPlugin,
        render_resource::{PipelineCache, TextureView},
        renderer::{
            PendingCommandBuffers, RenderAdapter, RenderAdapterInfo, RenderDevice, RenderGraph,
            RenderGraphSystems, RenderInstance, RenderQueue,
        },
        settings::RenderCreation,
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
    scene::{PALE, Shape},
    settings::{Paint, Tweaks},
    sim::Sim,
    worlds::Cloth,
};

const TARGET: ManualTextureViewHandle = ManualTextureViewHandle(1);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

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
    materials: Vec<Handle<StandardMaterial>>,
    /// One for each body, with the material it wears.
    props: Vec<(Entity, usize)>,
    /// White, so that a cloth's own colors show.
    fabric: Handle<StandardMaterial>,
    /// One for each piece of cloth.
    cloths: Vec<(Entity, Handle<Mesh>)>,
    /// Boxes for ropes and for the parts that ride on bodies.
    boxes: Vec<Entity>,
    /// Hidden in scenes without any.
    water: Entity,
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
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..Default::default()
                })
                .set(render)
                .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
                .disable::<bevy::app::TerminalCtrlCHandlerPlugin>()
                // The app has a logger already.
                .disable::<bevy::log::LogPlugin>(),
        );
        app.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.75, 0.83, 1.0),
            brightness: 420.0,
            ..Default::default()
        });
        app.insert_resource(DirectionalLightShadowMap { size: 2048 });
        if let Some(timer) = GpuTimer::new(&gpu.device, &gpu.queue)
            && let Some(render) = app.get_sub_app_mut(RenderApp)
        {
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
        app.finish();
        app.cleanup();
        gpu.restore_watch();

        let world = app.world_mut();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let cube = meshes.add(Cuboid::new(2.0, 2.0, 2.0));
        let sphere = meshes.add(Sphere::new(1.0).mesh().ico(4).expect("4 is a small count"));
        let wheel = meshes.add(
            Cylinder::new(1.0, 2.0)
                .mesh()
                .resolution(28)
                .build()
                .rotated_by(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
        );
        let mut paints = world.resource_mut::<Assets<StandardMaterial>>();
        let materials = (0..palette::COUNT)
            .map(|slot| {
                paints.add(StandardMaterial {
                    base_color: rgb(palette::color(slot)),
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
        world.spawn((
            DirectionalLight {
                illuminance: 9_000.0,
                shadow_maps_enabled: true,
                ..Default::default()
            },
            CascadeShadowConfigBuilder {
                num_cascades: 1,
                maximum_distance: 60.0,
                ..Default::default()
            }
            .build(),
            Transform::from_xyz(7.0, 16.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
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
            // The filmic curves need lookup tables this build leaves out.
            Tonemapping::Reinhard,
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
            materials,
            props: Vec::new(),
            fabric,
            cloths: Vec::new(),
            boxes: Vec::new(),
            water,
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
        for (prop, _) in self.props.drain(..) {
            self.app.world_mut().despawn(prop);
        }
        for part in self.boxes.drain(..) {
            self.app.world_mut().despawn(part);
        }
        self.strip(0);
    }

    /// Takes down all but the first `keep` cloths.
    fn strip(&mut self, keep: usize) {
        for (cloth, _) in self.cloths.drain(keep.min(self.cloths.len())..) {
            self.app.world_mut().despawn(cloth);
        }
    }

    /// Shows ropes, water and the parts that ride on bodies.
    fn furnish(&mut self, sim: &Sim) {
        let parts = sim.trims.iter().map(|trim| {
            let (at, turn) = sim.pose(trim.body);
            let place = Transform::from_translation(at + turn * trim.at)
                .with_rotation(turn)
                .with_scale(trim.half);
            (place, trim.color as usize)
        });
        let ropes = sim.ropes().into_iter().map(|[a, b]| {
            let place = Transform::from_translation((a + b) / 2.0)
                .with_rotation(Quat::from_rotation_arc(
                    Vec3::Y,
                    (b - a).normalize_or(Vec3::Y),
                ))
                .with_scale(Vec3::new(0.035, a.distance(b) / 2.0, 0.035));
            (place, PALE as usize)
        });
        let world = self.app.world_mut();
        for (k, (place, color)) in parts.chain(ropes).enumerate() {
            if let Some(&part) = self.boxes.get(k) {
                world.entity_mut(part).insert(place);
                continue;
            }
            let part = world.spawn((
                Mesh3d(self.cube.clone()),
                MeshMaterial3d(self.materials[color].clone()),
                place,
            ));
            self.boxes.push(part.id());
        }
        let (seen, place) = match sim.water() {
            Some(water) => {
                // Just inside the walls, which would flicker through it otherwise.
                let half = (water.high - water.low) / 2.0 - Vec3::new(0.01, 0.0, 0.01);
                let middle = Transform::from_translation((water.high + water.low) / 2.0);
                (Visibility::Visible, middle.with_scale(half))
            }
            None => (Visibility::Hidden, Transform::IDENTITY),
        };
        world.entity_mut(self.water).insert((seen, place));
    }

    /// Shows the cloths as they hang now.
    fn drape(&mut self, cloths: &[Cloth], paint: Paint) {
        self.strip(cloths.len());
        let world = self.app.world_mut();
        for (k, cloth) in cloths.iter().enumerate() {
            let mesh = fabric(cloth, paint);
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            if let Some((_, handle)) = self.cloths.get(k) {
                if let Some(mut worn) = meshes.get_mut(handle) {
                    *worn = mesh;
                }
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
        }
    }

    /// Draws `sim` at `size` pixels and gives the texture that holds it.
    pub fn draw(
        &mut self,
        sim: &Sim,
        tweaks: &Tweaks,
        camera: &camera::Camera,
        size: UVec2,
    ) -> (&wgpu::Texture, &wgpu::TextureView) {
        self.aim(size);
        for body in self.props.len()..sim.bodies.len() {
            self.dress(sim, body);
        }
        self.drape(&sim.cloths(), tweaks.paint);
        self.furnish(sim);
        let world = self.app.world_mut();
        for (body, (prop, worn)) in self.props.iter_mut().enumerate() {
            let (at, turn) = sim.pose(body);
            if let Some(mut transform) = world.get_mut::<Transform>(*prop) {
                transform.translation = at;
                transform.rotation = turn;
            }
            let slot = palette::slot(sim, body, tweaks);
            if slot != *worn {
                *worn = slot;
                world
                    .entity_mut(*prop)
                    .insert(MeshMaterial3d(self.materials[slot].clone()));
            }
        }
        let (eye, turn) = camera.eye().unwrap_or((Vec3::ZERO, Quat::IDENTITY));
        let samples = Msaa::from_samples(tweaks.samples);
        let mut eyes = world.query_filtered::<(&mut Transform, &mut Msaa), With<Eye>>();
        for (mut transform, mut msaa) in eyes.iter_mut(world) {
            *transform = Transform::from_translation(eye).with_rotation(turn);
            if *msaa != samples {
                *msaa = samples;
            }
        }
        let mut suns = world.query::<&mut DirectionalLight>();
        for mut sun in suns.iter_mut(world) {
            if sun.shadow_maps_enabled != tweaks.shadows {
                sun.shadow_maps_enabled = tweaks.shadows;
            }
        }
        self.app.update();
        let (texture, view) = self.target.as_ref().expect("aim made the target");
        (texture, view)
    }

    /// Points the eye at a texture of `size`.
    fn aim(&mut self, size: UVec2) {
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
            return;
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
    }

    fn dress(&mut self, sim: &Sim, body: usize) {
        let (mesh, scale) = match sim.bodies[body].shape {
            Shape::Ball(r) | Shape::Polygon(_, r) | Shape::Gear(_, _, r) | Shape::Cup(r, _) => {
                (self.sphere.clone(), Vec3::splat(r))
            }
            Shape::Cuboid(half) => (self.cube.clone(), half),
            Shape::Capsule(half, r) => (self.capsule(half, r), Vec3::ONE),
            Shape::Wheel(half, r) => (self.wheel.clone(), Vec3::new(half, r, r)),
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
        self.props.push((prop, slot));
    }
}

impl Stage {
    fn capsule(&mut self, half: f32, radius: f32) -> Handle<Mesh> {
        if let Some((_, mesh)) = self.capsules.iter().find(|(key, _)| *key == (half, radius)) {
            return mesh.clone();
        }
        let shape = Capsule3d::new(radius, half * 2.0);
        let mesh = self
            .app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(shape.mesh().latitudes(12).longitudes(20));
        self.capsules.push(((half, radius), mesh.clone()));
        mesh
    }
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
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, list(&cloth.points))
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, list(&normals))
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(cloth.triangles.concat()))
}

fn rgb(color: u32) -> Color {
    let [_, r, g, b] = color.to_be_bytes();
    Color::srgb_u8(r, g, b)
}
