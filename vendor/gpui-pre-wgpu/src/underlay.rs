// Added for gpui-android-game-physics-lab; not part of the upstream crate.
//! A texture drawn beneath the whole GPUI scene.
//!
//! GPUI's wgpu renderer has no element for an external texture. An app that renders on
//! GPUI's own device (see [`crate::WgpuContext`]) can hand its texture over here, leave
//! that part of its element tree unpainted, and have the interface drawn on top. The
//! texture never leaves the GPU.

use std::cell::{Cell, RefCell};

/// The texture to draw and where, in physical pixels of the window.
#[derive(Clone)]
pub struct Underlay {
    /// Sampled as linear color, so an sRGB texture needs an sRGB view.
    pub view: wgpu::TextureView,
    /// Left, top, width and height.
    pub bounds: [f32; 4],
}

thread_local! {
    static UNDERLAY: RefCell<Option<Underlay>> = const { RefCell::new(None) };
    static DRAWN: Cell<u64> = const { Cell::new(0) };
}

/// Draws `underlay` below every later frame on this thread, until replaced by `None`.
pub fn set_underlay(underlay: Option<Underlay>) {
    UNDERLAY.with(|slot| *slot.borrow_mut() = underlay);
}

/// Whether an underlay is currently set on this thread.
pub(crate) fn has_underlay() -> bool {
    UNDERLAY.with(|slot| slot.borrow().is_some())
}

/// How many frames drew an underlay on this thread.
pub fn underlay_frames() -> u64 {
    DRAWN.get()
}

pub(crate) struct UnderlayPipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    cached: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

impl UnderlayPipeline {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("underlay_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("underlay.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("underlay_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("underlay_pipeline_layout"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("underlay"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if format.is_srgb() { "linear" } else { "encoded" }),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("underlay_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            sampler,
            cached: None,
        }
    }

    /// Draws the current underlay into `pass`, whose target is `target` pixels in size,
    /// and restores the full viewport.
    pub(crate) fn draw(
        slot: &mut Option<Self>,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        target: wgpu::Extent3d,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        let Some(underlay) = UNDERLAY.with(|underlay| underlay.borrow().clone()) else {
            return;
        };
        let (width, height) = (target.width as f32, target.height as f32);
        let [left, top, w, h] = underlay.bounds;
        let (x, y) = (left.clamp(0.0, width), top.clamp(0.0, height));
        let (w, h) = (w.min(width - x), h.min(height - y));
        if w < 1.0 || h < 1.0 {
            return;
        }
        let this = slot.get_or_insert_with(|| Self::new(device, format));
        let hit = this
            .cached
            .as_ref()
            .is_some_and(|(view, _)| *view == underlay.view);
        if !hit {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("underlay_group"),
                layout: &this.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&underlay.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&this.sampler),
                    },
                ],
            });
            this.cached = Some((underlay.view, group));
        }
        let (_, group) = this.cached.as_ref().expect("cached just set");
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        pass.set_pipeline(&this.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
        pass.set_viewport(0.0, 0.0, width, height, 0.0, 1.0);
        DRAWN.set(DRAWN.get() + 1);
    }
}
