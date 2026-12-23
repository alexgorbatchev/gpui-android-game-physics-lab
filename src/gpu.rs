//! The device 3D renders on, and the slow way to bring a frame back from it.

use std::sync::Arc;

use gpui::RenderImage;
use gpui_wgpu::{DeviceErrorState, wgpu};

#[derive(Clone)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// GPUI's own error watch, when the device is GPUI's.
    watch: Option<Arc<DeviceErrorState>>,
}

impl Gpu {
    /// The device GPUI draws with. `None` until its window has one.
    #[cfg(target_os = "android")]
    pub fn open() -> Option<Self> {
        let context = gpui_mobile::android::jni::platform()?.gpu_context();
        let context = context.borrow();
        let context = context.as_ref()?;
        Some(Self {
            instance: context.instance.clone(),
            adapter: context.adapter.clone(),
            device: (*context.device).clone(),
            queue: (*context.queue).clone(),
            watch: Some(context.errors().clone()),
        })
    }

    /// A device of our own: GPUI draws with Metal here and has none to share.
    #[cfg(not(target_os = "android"))]
    pub fn open() -> Option<Self> {
        use std::sync::OnceLock;

        static OWN: OnceLock<Option<Gpu>> = OnceLock::new();
        OWN.get_or_init(|| {
            let instance =
                wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            let adapter = gpui::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            }))
            .inspect_err(|error| log::error!("no GPU adapter for 3D: {error}"))
            .ok()?;
            let (device, queue) = gpui::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("lab"),
                // Bevy builds storage textures that the portable formats do not allow.
                required_features: adapter.features()
                    & wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES,
                required_limits: adapter.limits(),
                ..Default::default()
            }))
            .inspect_err(|error| log::error!("no GPU device for 3D: {error}"))
            .ok()?;
            Some(Gpu {
                instance,
                adapter,
                device,
                queue,
                watch: None,
            })
        })
        .clone()
    }

    /// Takes device errors back from Bevy, which reports them where nothing listens.
    pub fn restore_watch(&self) {
        match &self.watch {
            Some(watch) => DeviceErrorState::watch(watch, &self.device),
            None => self.device.on_uncaptured_error(Arc::new(|error| {
                log::error!("3D rendering: {error}");
            })),
        }
    }
}

/// Copies `texture` to memory and wraps it as an image GPUI can paint. It blocks until
/// the GPU has finished the frame.
pub fn read_back(gpu: &Gpu, texture: &wgpu::Texture) -> anyhow::Result<Arc<RenderImage>> {
    let size = texture.size();
    let row = size.width * 4;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("read back"),
        size: u64::from(padded) * u64::from(size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        size,
    );
    gpu.queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
    gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
    receive.recv()??;
    let mut pixels = Vec::with_capacity((row * size.height) as usize);
    {
        let mapped = buffer.slice(..).get_mapped_range()?;
        for line in mapped.chunks_exact(padded as usize) {
            // GPUI's images are BGRA.
            for pixel in line[..row as usize].as_chunks::<4>().0 {
                pixels.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
            }
        }
    }
    let image = image::RgbaImage::from_raw(size.width, size.height, pixels)
        .ok_or_else(|| anyhow::anyhow!("the frame has the wrong size"))?;
    Ok(Arc::new(RenderImage::new([image::Frame::new(image)])))
}
