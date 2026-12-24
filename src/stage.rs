//! Bevy as a renderer without a window: it draws a scene into a texture on demand.

use bevy::{
    DefaultPlugins,
    app::{App, PluginGroup},
    asset::{Assets, Handle},
    camera::{
        Camera3d, ClearColorConfig, ManualTextureViewHandle, PerspectiveProjection, Projection,
        RenderTarget,
    },
    color::Color,
    ecs::{component::Component, entity::Entity, query::With},
    light::{
        CascadeShadowConfigBuilder, DirectionalLight, DirectionalLightShadowMap, GlobalAmbientLight,
    },
    math::{Quat, UVec2, Vec3},
    mesh::{Mesh, Mesh3d, Meshable},
    pbr::{MeshMaterial3d, StandardMaterial},
    prelude::{Camera, Transform},
    prelude::{Capsule3d, Cuboid, Sphere},
    render::{
        RenderApp, RenderPlugin,
        render_resource::{PipelineCache, TextureView},
        renderer::{RenderAdapter, RenderAdapterInfo, RenderDevice, RenderInstance, RenderQueue},
        settings::RenderCreation,
        texture::{ManualTextureView, ManualTextureViews},
        view::{Msaa, Tonemapping},
    },
    window::{ExitCondition, WindowPlugin},
};
use gpui_wgpu::wgpu;

use crate::{
    camera::{self, FIELD_OF_VIEW},
    gpu::Gpu,
    palette,
    scene::Shape,
    settings::Tweaks,
    sim::Sim,
};

const TARGET: ManualTextureViewHandle = ManualTextureViewHandle(1);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

#[derive(Component)]
struct Eye;

pub struct Stage {
    app: App,
    gpu: Gpu,
    target: Option<(wgpu::Texture, wgpu::TextureView)>,
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    /// By half length and radius. Bodies that share a mesh and a color share a draw call.
    capsules: Vec<((f32, f32), Handle<Mesh>)>,
    materials: Vec<Handle<StandardMaterial>>,
    /// One for each body, with the material it wears.
    props: Vec<(Entity, usize)>,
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
        app.finish();
        app.cleanup();
        gpu.restore_watch();

        let world = app.world_mut();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let cube = meshes.add(Cuboid::new(2.0, 2.0, 2.0));
        let sphere = meshes.add(Sphere::new(1.0).mesh().ico(4).expect("4 is a small count"));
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
            capsules: Vec::new(),
            materials,
            props: Vec::new(),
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
            Shape::Ball(r) | Shape::Polygon(_, r) => (self.sphere.clone(), Vec3::splat(r)),
            Shape::Cuboid(half) => (self.cube.clone(), half),
            Shape::Capsule(half, r) => (self.capsule(half, r), Vec3::ONE),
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

fn rgb(color: u32) -> Color {
    let [_, r, g, b] = color.to_be_bytes();
    Color::srgb_u8(r, g, b)
}
