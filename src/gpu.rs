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

/// Reusable staging buffer for copying rendered 3D textures back to CPU memory.
#[derive(Default)]
pub struct Readback {
    staging: Option<(wgpu::Buffer, u64)>,
}

impl Readback {
    /// Copies `texture` to memory and wraps it as an image GPUI can paint. It blocks until
    /// the GPU has finished the frame.
    pub fn copy(&mut self, gpu: &Gpu, texture: &wgpu::Texture) -> anyhow::Result<Arc<RenderImage>> {
        let size = texture.size();
        let row = size.width * 4;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let needed = u64::from(padded) * u64::from(size.height);
        let buffer = match &mut self.staging {
            Some((buf, cap)) if *cap >= needed => buf,
            slot => {
                let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("read back"),
                    size: needed,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                &slot.insert((buf, needed)).0
            }
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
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
        let slice = buffer.slice(..needed);
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
        gpu.device.poll(wgpu::PollType::wait_indefinitely())?;
        let map_result = receive.recv()?;
        if let Err(err) = map_result {
            buffer.unmap();
            return Err(err.into());
        }
        let mut pixels = vec![0u8; (row * size.height) as usize];
        {
            let mapped = slice.get_mapped_range()?;
            let row = row as usize;
            let padded = padded as usize;
            for (src_line, dst_line) in mapped
                .chunks_exact(padded)
                .zip(pixels.chunks_exact_mut(row))
            {
                // GPUI's images are BGRA.
                for (src, dst) in src_line[..row]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst_line.as_chunks_mut::<4>().0.iter_mut())
                {
                    *dst = [src[2], src[1], src[0], 255];
                }
            }
        }
        buffer.unmap();
        let image = image::RgbaImage::from_raw(size.width, size.height, pixels)
            .ok_or_else(|| anyhow::anyhow!("the frame has the wrong size"))?;
        Ok(Arc::new(RenderImage::new([image::Frame::new(image)])))
    }
}

/// Copies `texture` to memory and wraps it as an image GPUI can paint. It blocks until
/// the GPU has finished the frame.
pub fn read_back(gpu: &Gpu, texture: &wgpu::Texture) -> anyhow::Result<Arc<RenderImage>> {
    Readback::default().copy(gpu, texture)
}
