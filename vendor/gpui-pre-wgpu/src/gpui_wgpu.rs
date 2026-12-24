// Modified for gpui-android-game-physics-lab: exports the underlay and the GPU timer.
mod cosmic_text_system;
mod gpu_timer;
mod underlay;
mod wgpu_atlas;
mod wgpu_context;
mod wgpu_renderer;

pub use cosmic_text_system::*;
pub use gpu_timer::{GpuTimer, TIMER_FEATURES, gpu_seconds};
pub use underlay::{Underlay, set_underlay, underlay_frames};
pub use wgpu;
pub use wgpu_atlas::*;
pub use wgpu_context::*;
#[cfg(all(
    not(target_family = "wasm"),
    any(
        test,
        feature = "bench-support",
        feature = "test-support",
        feature = "offscreen"
    )
))]
pub use wgpu_renderer::WgpuHeadlessRenderer;
pub use wgpu_renderer::{GpuContext, WgpuRenderer, WgpuSurfaceConfig};
