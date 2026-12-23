//! Measures the app while it runs.

use std::{collections::VecDeque, time::Instant};

use crate::sim::Tick;

/// Frames the graph shows.
pub const GRAPH: usize = 120;
/// Frames the percentiles cover.
const WINDOW: usize = 300;

/// What the operating system says about this process.
#[derive(Clone, Copy, Debug, Default)]
pub struct Process {
    /// Resident memory in bytes.
    pub memory: u64,
    pub threads: u32,
    /// Processor cores kept busy, averaged since the sample before.
    pub cores: f32,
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

pub struct Stats {
    intervals: VecDeque<f32>,
    pub costs: Costs,
    pub dropped: u32,
    pub pace: Pace,
    pub process: Process,
    sampled: Instant,
    busy: f64,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            intervals: VecDeque::with_capacity(WINDOW),
            costs: Costs::default(),
            dropped: 0,
            pace: Pace::default(),
            process: Process::default(),
            sampled: Instant::now(),
            busy: processor_seconds(),
        }
    }
}

impl Stats {
    /// Starts over, so a change of scene is not judged by the frames before it.
    pub fn restart(&mut self) {
        self.intervals.clear();
        self.costs = Costs::default();
        self.dropped = 0;
    }

    /// Takes in one frame. True when the figures that read as text are due a refresh.
    pub fn record(&mut self, interval: f32, tick: Tick, costs: Costs) -> bool {
        if self.intervals.len() == WINDOW {
            self.intervals.pop_front();
        }
        self.intervals.push_back(interval);
        if self.intervals.len() == 1 {
            self.costs = costs;
        }
        self.costs.blend(costs);
        self.dropped += tick.dropped;
        let elapsed = self.sampled.elapsed().as_secs_f64();
        if elapsed < 0.5 {
            return false;
        }
        self.sampled = Instant::now();
        let busy = processor_seconds();
        let (memory, threads) = memory_and_threads();
        self.process = Process {
            memory,
            threads,
            cores: ((busy - self.busy) / elapsed) as f32,
        };
        self.busy = busy;
        self.pace = self.measure();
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

    /// The latest frame intervals in milliseconds, oldest first.
    pub fn graph(&self) -> Vec<f32> {
        let skip = self.intervals.len().saturating_sub(GRAPH);
        self.intervals.iter().skip(skip).copied().collect()
    }
}

/// User and system time this process has used.
fn processor_seconds() -> f64 {
    // SAFETY: `getrusage` fills the struct it is given and keeps no pointer to it.
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut usage);
        usage
    };
    [usage.ru_utime, usage.ru_stime]
        .iter()
        .map(|time| time.tv_sec as f64 + time.tv_usec as f64 / 1e6)
        .sum()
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
