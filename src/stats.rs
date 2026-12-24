//! Measures the app while it runs.

use std::{collections::VecDeque, time::Instant};

use crate::sim::Tick;

/// Bars the graph shows.
pub const GRAPH: usize = 60;
/// How long the figures stand still, and how much time one bar covers.
const REFRESH: f64 = 1.0;
/// Frames the percentiles cover.
const WINDOW: usize = 300;

/// What the operating system says about this process.
#[derive(Clone, Copy, Debug, Default)]
pub struct Process {
    /// Resident memory in bytes.
    pub memory: u64,
    pub threads: u32,
    /// How much of the whole processor it uses, where 1 is every core all of the time.
    pub cpu: f32,
    /// How much of the time it keeps the GPU at work. `None` when the GPU cannot tell.
    pub gpu: Option<f32>,
    /// Milliseconds the thread that draws works on each frame.
    pub work: f32,
}

/// What a frame takes, in milliseconds unless noted.
#[derive(Clone, Copy, Debug, Default)]
pub struct Costs {
    /// Every physics step of the frame.
    pub physics: f32,
    /// How many of those steps there were.
    pub steps: f32,
    /// Bevy's update, up to handing its commands to the GPU.
    pub stage: f32,
    /// Copying the 3D frame back to memory.
    pub copy: f32,
    /// Building the 2D scene or the overlay for GPUI.
    pub paint: f32,
}

impl Costs {
    fn blend(&mut self, new: Self) {
        for (old, new) in [
            (&mut self.physics, new.physics),
            (&mut self.steps, new.steps),
            (&mut self.stage, new.stage),
            (&mut self.copy, new.copy),
            (&mut self.paint, new.paint),
        ] {
            *old += (new - *old) * 0.08;
        }
    }
}

/// How long recent frames took to come round.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    pub fps: f32,
    pub median: f32,
    pub p95: f32,
    pub p99: f32,
}

/// The frames of one refresh, in milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub median: f32,
    pub worst: f32,
}

pub struct Stats {
    intervals: VecDeque<f32>,
    /// Frames since the last refresh.
    fresh: Vec<f32>,
    bars: VecDeque<Bar>,
    /// Smoothed over the latest frames.
    smooth: Costs,
    /// The same as of the last refresh, slow enough to read.
    pub costs: Costs,
    pub dropped: u32,
    pub pace: Pace,
    pub process: Process,
    sampled: Instant,
    /// Processor seconds of the process and of this thread at the last refresh.
    busy: [f64; 2],
    /// GPU seconds at the last refresh.
    drawn: Option<f64>,
    /// Frames since then.
    frames: u32,
}

impl Stats {
    /// `now` is the time on the app's clock.
    pub fn new(now: Instant) -> Self {
        Self {
            intervals: VecDeque::with_capacity(WINDOW),
            fresh: Vec::new(),
            bars: VecDeque::with_capacity(GRAPH),
            smooth: Costs::default(),
            costs: Costs::default(),
            dropped: 0,
            pace: Pace::default(),
            process: Process::default(),
            sampled: now,
            busy: processor_seconds(),
            drawn: gpu_seconds(),
            frames: 0,
        }
    }

    /// Starts over, so a change of scene is not judged by the frames before it.
    pub fn restart(&mut self) {
        self.intervals.clear();
        self.fresh.clear();
        self.bars.clear();
        self.dropped = 0;
    }

    /// Takes in one frame. True when the figures that read as text are due a refresh.
    pub fn record(&mut self, now: Instant, interval: f32, tick: Tick, costs: Costs) -> bool {
        if self.intervals.len() == WINDOW {
            self.intervals.pop_front();
        }
        self.intervals.push_back(interval);
        self.fresh.push(interval);
        if self.intervals.len() == 1 {
            self.smooth = costs;
            self.costs = costs;
        }
        self.smooth.blend(costs);
        self.dropped += tick.dropped;
        self.frames += 1;
        let elapsed = now.duration_since(self.sampled).as_secs_f64();
        if elapsed < REFRESH {
            return false;
        }
        self.sampled = now;
        let busy = processor_seconds();
        let drawn = gpu_seconds();
        let (memory, threads) = memory_and_threads();
        self.process = Process {
            memory,
            threads,
            cpu: ((busy[0] - self.busy[0]) / elapsed / cores()) as f32,
            gpu: drawn
                .zip(self.drawn)
                .map(|(now, then)| ((now - then) / elapsed) as f32),
            work: ((busy[1] - self.busy[1]) * 1000.0 / f64::from(self.frames)) as f32,
        };
        self.frames = 0;
        self.busy = busy;
        self.drawn = drawn;
        self.pace = self.measure();
        self.costs = self.smooth;
        self.fresh.sort_by(f32::total_cmp);
        if let Some(&worst) = self.fresh.last() {
            if self.bars.len() == GRAPH {
                self.bars.pop_front();
            }
            self.bars.push_back(Bar {
                median: self.fresh[self.fresh.len() / 2],
                worst,
            });
        }
        self.fresh.clear();
        true
    }

    fn measure(&self) -> Pace {
        let mut sorted: Vec<f32> = self.intervals.iter().copied().collect();
        if sorted.is_empty() {
            return Pace::default();
        }
        sorted.sort_by(f32::total_cmp);
        let at = |share: f32| sorted[((sorted.len() - 1) as f32 * share).round() as usize];
        let mean = sorted.iter().sum::<f32>() / sorted.len() as f32;
        Pace {
            fps: 1000.0 / mean.max(0.001),
            median: at(0.5),
            p95: at(0.95),
            p99: at(0.99),
        }
    }

    /// The latest bars, oldest first.
    pub fn graph(&self) -> Vec<Bar> {
        self.bars.iter().copied().collect()
    }
}

/// How many cores the processor has, those asleep included.
fn cores() -> f64 {
    // SAFETY: `sysconf` only looks a number up.
    let cores = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_CONF) };
    cores.max(1) as f64
}

/// GPU time this process has used. Unknown on a desktop, where GPUI draws with Metal or
/// on a device the lab does not see.
fn gpu_seconds() -> Option<f64> {
    if cfg!(target_os = "android") {
        gpui_wgpu::gpu_seconds()
    } else {
        None
    }
}

/// Processor time this process has used, and this thread.
fn processor_seconds() -> [f64; 2] {
    [
        libc::CLOCK_PROCESS_CPUTIME_ID,
        libc::CLOCK_THREAD_CPUTIME_ID,
    ]
    .map(|clock| {
        // SAFETY: `clock_gettime` fills the struct it is given and keeps no pointer to it.
        let time = unsafe {
            let mut time: libc::timespec = std::mem::zeroed();
            libc::clock_gettime(clock, &mut time);
            time
        };
        time.tv_sec as f64 + time.tv_nsec as f64 / 1e9
    })
}

#[cfg(target_os = "macos")]
fn memory_and_threads() -> (u64, u32) {
    // SAFETY: the buffer is the struct this flavor fills, and its size is passed along.
    unsafe {
        let mut info: libc::proc_taskinfo = std::mem::zeroed();
        let size = size_of::<libc::proc_taskinfo>() as i32;
        let read = libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDTASKINFO,
            0,
            (&raw mut info).cast(),
            size,
        );
        if read == size {
            (info.pti_resident_size, info.pti_threadnum as u32)
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn memory_and_threads() -> (u64, u32) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |name: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|number| number.parse::<u64>().ok())
            .unwrap_or_default()
    };
    (field("VmRSS:") * 1024, field("Threads:") as u32)
}
