//! The desktop build, for working on the app without a phone.

#[cfg(not(target_os = "android"))]
fn main() -> anyhow::Result<()> {
    use anyhow::Context as _;
    use gpui::{AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};
    use gpui_android_game_physics_lab::{
        lab::{Lab, supports},
        scene::Scene,
        settings::{Engine, Tweaks},
        ui,
    };

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    // `gpui-android-game-physics-lab avian bridge` opens that engine and scene.
    let mut words = std::env::args().skip(1);
    let (mut engine, mut scene) = (Engine::Rapier2d, Scene::Pile);
    if let Some(word) = words.next() {
        engine = Engine::ALL
            .into_iter()
            .find(|engine| format!("{engine:?}").eq_ignore_ascii_case(&word))
            .with_context(|| format!("no engine {word}; there are {:?}", Engine::ALL))?;
        scene = Scene::ALL
            .into_iter()
            .find(|scene| scene.space() == engine.space())
            .unwrap_or(scene);
    }
    if let Some(word) = words.next() {
        scene = Scene::ALL
            .into_iter()
            .find(|scene| {
                supports(engine, *scene) && format!("{scene:?}").eq_ignore_ascii_case(&word)
            })
            .with_context(|| format!("no scene {word} for that engine"))?;
    }
    gpui_platform::application()
        .with_assets(ely_core::Assets)
        .run(move |cx| {
            if let Err(error) = ui::init(cx) {
                log::error!("the interface did not start: {error:#}");
                return cx.quit();
            }
            // The size of a phone's screen in points.
            let bounds = Bounds::centered(None, size(px(412.0), px(892.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            if let Err(error) = cx.open_window(options, |_, cx| {
                cx.new(|cx| {
                    let now = cx.background_executor().now();
                    Lab::new(engine, scene, Tweaks::default(), now)
                })
            }) {
                log::error!("no window: {error:#}");
                cx.quit();
            }
            cx.on_window_closed(|cx, _| cx.quit()).detach();
        });
    Ok(())
}

/// Android loads the library instead.
#[cfg(target_os = "android")]
fn main() {}
