//! The Android entry point.

use std::{
    fs,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use android_activity::AndroidApp;
use gpui::AppContext as _;
use gpui_mobile::android::{host, jni};
use gpui_mobile_updater::Updater;

use crate::{
    lab::Lab, records::Records, scene::Scene, settings::Engine, settings::Tweaks, ui, update::Ask,
};

/// The least time between checks for a new version on return to the app.
const RECHECK: Duration = Duration::from_secs(15 * 60);

/// The top and bottom insets, as the bits of an `f32`.
static INSETS: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

/// Space the status and navigation bars cover, in points.
pub fn insets() -> (f32, f32) {
    let read = |inset: &AtomicU32| f32::from_bits(inset.load(Ordering::Relaxed));
    (read(&INSETS[0]), read(&INSETS[1]))
}

/// Called by `LabActivity` on Android's own thread.
#[unsafe(no_mangle)]
extern "system" fn Java_dev_gpui_mobile_LabActivity_insets(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    top: f32,
    bottom: f32,
) {
    INSETS[0].store(top.to_bits(), Ordering::Relaxed);
    INSETS[1].store(bottom.to_bits(), Ordering::Relaxed);
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    jni::install_panic_hook();
    let _ = bevy::android::ANDROID_APP.set(app.clone());
    // Some drivers crash while they compile Vulkan pipelines. The marker outlives such a
    // crash, and the next launch uses OpenGL ES.
    let marker = app
        .internal_data_path()
        .map(|directory| directory.join("renderer-starting"));
    if let Some(marker) = &marker {
        let fallback = fs::read(marker).is_ok_and(|backend| backend == b"auto");
        if fallback {
            log::warn!("the last launch died starting Vulkan; using OpenGL ES");
            host::set_gpu_backend(host::GpuBackend::Gl);
        }
        if let Err(error) = fs::write(marker, if fallback { "gl" } else { "auto" }) {
            log::warn!("no renderer marker: {error}");
        }
    }
    let records = app
        .internal_data_path()
        .map(|directory| directory.join("records"));
    jni::init_platform(&app);
    let (send, states) = async_channel::unbounded();
    // SAFETY: android-activity keeps both pointers valid while the app runs.
    let updater = unsafe {
        Updater::start(app.vm_as_ptr(), app.activity_as_ptr(), move |state| {
            let _ = send.try_send(state);
        })
    }
    .inspect_err(|error| log::warn!("updates are off: {error}"))
    .ok();
    let Some(platform) = jni::shared_platform() else {
        log::error!("no Android platform");
        return;
    };
    gpui::Application::with_platform(platform.into_rc())
        .with_assets(ely_core::Assets)
        .run(move |cx| {
            if let Err(error) = ui::init(cx) {
                log::error!("the interface did not start: {error:#}");
                return;
            }
            if let Err(error) = cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| {
                    // Drawing stops while the app is away and starts again on return.
                    cx.observe_window_activation(window, |_, _, cx| cx.notify())
                        .detach();
                    cx.spawn(async move |lab: gpui::WeakEntity<Lab>, cx| {
                        while let Ok(state) = states.recv().await {
                            let told = lab.update(cx, |lab, cx| {
                                lab.updates.report(state);
                                cx.notify();
                            });
                            if told.is_err() {
                                break;
                            }
                        }
                    })
                    .detach();
                    let now = cx.background_executor().now();
                    let mut lab = Lab::new(Engine::Rapier2d, Scene::Pile, Tweaks::default(), now);
                    if let Some(file) = records {
                        lab.records = Records::open(file);
                    }
                    lab.updates.drive = updater.map(|updater| {
                        // On every launch, and on return after a while away.
                        updater.check_every(RECHECK);
                        updater.check();
                        Box::new(move |ask| match ask {
                            Ask::Check => updater.check(),
                            Ask::Install => updater.install(),
                            Ask::Cancel => updater.cancel(),
                        }) as Box<dyn Fn(Ask)>
                    });
                    lab
                })
            }) {
                log::error!("no window: {error:#}");
                return;
            }
            if let Some(marker) = &marker {
                let _ = fs::remove_file(marker);
            }
            cx.activate(true);
        });
}
