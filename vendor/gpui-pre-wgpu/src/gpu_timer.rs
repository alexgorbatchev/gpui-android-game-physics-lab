// Added for gpui-android-game-physics-lab; not part of the upstream crate.
//! How long the GPU works for this app.
//!
//! The GPU notes the time as it starts and finishes a batch of commands. The notes come
//! back a few frames later, without anyone waiting for them. Every renderer of the app
//! keeps a [`GpuTimer`] of its own, and [`gpu_seconds`] adds them all up.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use parking_lot::Mutex;

/// Batches that can wait for their notes at once. Further ones go uncounted.
const SLOTS: u32 = 8;
/// Two times of 8 bytes.
const NOTES: u64 = 16;
/// More than any batch takes, so a longer one means that the GPU's clock started over.
const LONGEST: f64 = 2.0;

static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

#[derive(Default)]
struct Tally {
    /// Seconds the GPU was busy.
    busy: f64,
    /// When it was last known to be, on its own clock.
    until: f64,
}

impl Tally {
    /// Batches can overlap, and time they share counts once.
    fn add(&mut self, start: f64, end: f64) {
        if (0.0..LONGEST).contains(&(end - start)) {
            let start = if (0.0..LONGEST).contains(&(self.until - start)) {
                self.until
            } else {
                start
            };
            self.busy += (end - start).max(0.0);
            self.until = start.max(end);
        }
    }
}

/// Seconds the GPU has worked for this app so far. `None` when it cannot tell.
pub fn gpu_seconds() -> Option<f64> {
    TALLY.lock().as_ref().map(|tally| tally.busy)
}

/// The features a device needs for a [`GpuTimer`].
pub const TIMER_FEATURES: wgpu::Features =
    wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

/// Times batches of commands.
pub struct GpuTimer {
    queries: wgpu::QuerySet,
    slots: Vec<Slot>,
    /// The slot of the batch between [`Self::begin`] and [`Self::end`].
    open: Option<u32>,
    /// Seconds one step of the GPU's clock takes.
    step: f64,
}

struct Slot {
    notes: wgpu::Buffer,
    copy: wgpu::Buffer,
    waiting: Arc<AtomicBool>,
}

impl GpuTimer {
    /// `None` when `device` lacks [`TIMER_FEATURES`].
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(TIMER_FEATURES) {
            return None;
        }
        TALLY.lock().get_or_insert_default();
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gpu_timer"),
                size: NOTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("gpu_timer"),
                ty: wgpu::QueryType::Timestamp,
                count: SLOTS * 2,
            }),
            slots: (0..SLOTS)
                .map(|_| Slot {
                    notes: buffer(
                        wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    ),
                    copy: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
                    waiting: Arc::default(),
                })
                .collect(),
            open: None,
            step: f64::from(queue.get_timestamp_period()) / 1e9,
        })
    }

    /// Call before the first command of a batch.
    pub fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.open = self
            .slots
            .iter()
            .position(|slot| !slot.waiting.load(Ordering::Acquire))
            .map(|slot| slot as u32);
        if let Some(slot) = self.open {
            encoder.write_timestamp(&self.queries, slot * 2);
        }
    }

    /// Call after the last command of the batch, on an encoder that will be submitted.
    pub fn end(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(k) = self.open.take() else {
            return;
        };
        let slot = &self.slots[k as usize];
        encoder.write_timestamp(&self.queries, k * 2 + 1);
        encoder.resolve_query_set(&self.queries, k * 2..k * 2 + 2, &slot.notes, 0);
        encoder.copy_buffer_to_buffer(&slot.notes, 0, &slot.copy, 0, NOTES);
        slot.waiting.store(true, Ordering::Release);
        let (copy, waiting, step) = (slot.copy.clone(), slot.waiting.clone(), self.step);
        encoder.map_buffer_on_submit(&slot.copy, wgpu::MapMode::Read, .., move |mapped| {
            if mapped.is_err() {
                return;
            }
            if let Ok(notes) = copy.slice(..).get_mapped_range() {
                let time = |at: usize| {
                    let ticks: u64 = bytemuck::pod_read_unaligned(&notes[at..at + 8]);
                    ticks as f64 * step
                };
                if let Some(tally) = TALLY.lock().as_mut() {
                    tally.add(time(0), time(8));
                }
            }
            copy.unmap();
            waiting.store(false, Ordering::Release);
        });
    }
}
