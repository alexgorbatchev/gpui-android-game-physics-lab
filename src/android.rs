//! The Android entry point.

use std::{
    fs,
    sync::{
        Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    time::Duration,
};

use ::jni::{jni_sig, jni_str, objects::JValue};
use android_activity::AndroidApp;
use bevy::math::{Vec2, Vec3};
use gpui::AppContext as _;
use gpui_mobile::android::{host, jni};
use gpui_mobile_updater::Updater;

use crate::{
    feel::Feel, lab::Lab, records::Records, saves, scene::Scene, settings::Engine,
    settings::Tweaks, ui, update::Ask,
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

/// What pulls at things in the phone, as the bits of three `f32`. `NAN` until a sensor speaks.
static PULL: [AtomicU32; 3] = [const { AtomicU32::new(f32::NAN.to_bits()) }; 3];
/// The angle of the fold, likewise, and whether it runs across the screen.
static FOLD: AtomicU32 = AtomicU32::new(f32::NAN.to_bits());
static ACROSS: AtomicBool = AtomicBool::new(false);
/// Every finger on the screen, by its number, in points.
static FINGERS: Mutex<Vec<(i32, Vec2)>> = Mutex::new(Vec::new());

/// Below this angle the phone counts as shut, and its outer screen is the one in use.
const SHUT: f32 = 40.0;

pub fn feel() -> Feel {
    let known = |bits: &AtomicU32| {
        let value = f32::from_bits(bits.load(Ordering::Relaxed));
        value.is_finite().then_some(value)
    };
    let [x, y, z] = [&PULL[0], &PULL[1], &PULL[2]].map(known);
    let fingers = FINGERS.lock().unwrap_or_else(PoisonError::into_inner);
    let fold = known(&FOLD).filter(|angle| *angle > SHUT);
    Feel {
        pull: x.zip(y).zip(z).map(|((x, y), z)| Vec3::new(x, y, z)),
        fold,
        across: fold.is_some() && ACROSS.load(Ordering::Relaxed),
        fingers: Some(fingers.iter().map(|(_, at)| *at).collect()),
    }
}

/// Called by `LabActivity` on Android's own thread, in the axes of the screen.
#[unsafe(no_mangle)]
extern "system" fn Java_dev_gpui_mobile_LabActivity_pulled(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    x: f32,
    y: f32,
    z: f32,
) {
    for (bits, value) in PULL.iter().zip([x, y, z]) {
        bits.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// Called by `LabActivity` on Android's own thread.
#[unsafe(no_mangle)]
extern "system" fn Java_dev_gpui_mobile_LabActivity_folded(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    angle: f32,
    across: u8,
) {
    FOLD.store(angle.to_bits(), Ordering::Relaxed);
    ACROSS.store(across != 0, Ordering::Relaxed);
}

/// What `LabActivity` should do.
enum Order {
    Listen(bool),
    Buzz(f32),
}

/// Passes `order` on to a thread of its own. GPUI paints on stacks it allocates itself, and Java
/// takes a call from one of those for a stack overflow.
fn tell(order: Order) {
    static ORDERS: OnceLock<mpsc::Sender<Order>> = OnceLock::new();
    let orders = ORDERS.get_or_init(|| {
        let (send, orders) = mpsc::channel();
        std::thread::spawn(move || {
            for order in orders {
                if let Err(error) = carry_out(order) {
                    log::warn!("the activity was not told: {error}");
                }
            }
        });
        send
    });
    let _ = orders.send(order);
}

fn carry_out(order: Order) -> Result<(), String> {
    jni::with_env(|env| {
        let activity = jni::activity(env)?;
        let told = match order {
            Order::Listen(on) => env.call_method(
                &activity,
                jni_str!("listen"),
                jni_sig!("(Z)V"),
                &[JValue::Bool(on)],
            ),
            Order::Buzz(strength) => env.call_method(
                &activity,
                jni_str!("buzz"),
                jni_sig!("(F)V"),
                &[JValue::Float(strength)],
            ),
        };
        if told.is_err() {
            // The log says what Java threw.
            env.exception_describe();
            env.exception_clear();
        }
        told.map(|_| ()).map_err(|error| error.to_string())
    })
}

pub fn listen(on: bool) {
    tell(Order::Listen(on));
}

pub fn buzz(strength: f32) {
    tell(Order::Buzz(strength));
}

/// Keeps count of the fingers, because GPUI follows only one.
fn watch_fingers() {
    let Some(window) = jni::platform().and_then(|platform| platform.primary_window()) else {
        return log::warn!("no window to watch fingers on");
    };
    let scale = std::sync::Arc::downgrade(&window);
    window.observe_touches(move |touch| {
        let Some(window) = scale.upgrade() else {
            return;
        };
        let at = Vec2::new(touch.x, touch.y) / window.scale_factor();
        let mut fingers = FINGERS.lock().unwrap_or_else(PoisonError::into_inner);
        match touch.action {
            // Down and moving. The rest mean that it lifted, or that the system took all.
            0 | 2 => match fingers.iter_mut().find(|(id, _)| *id == touch.id) {
                Some((_, now)) => *now = at,
                None => fingers.push((touch.id, at)),
            },
            1 => fingers.retain(|(id, _)| *id != touch.id),
            _ => fingers.clear(),
        }
    });
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    // `LabActivity` ends a process that is told to start again, and opens another.
    static SPENT: AtomicBool = AtomicBool::new(false);
    if SPENT.swap(true, Ordering::Relaxed) {
        return;
    }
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
    if let Some(directory) = app.internal_data_path() {
        saves::open(directory.join("builds"));
    }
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
            watch_fingers();
            if let Some(marker) = &marker {
                let _ = fs::remove_file(marker);
            }
            cx.activate(true);
        });
}
