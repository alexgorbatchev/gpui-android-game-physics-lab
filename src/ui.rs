//! The interface around the scene.

use bevy::math::Vec2;
use ely_core::{
    forms::{Slider, Switch},
    primitives::{Icon, IconName, Tooltip},
    theme::{ActiveTheme, Density, IconSize, Mode, Radius, TextSize, Theme},
};
use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Entity, IntoElement, KeyDownEvent, KeyUpEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, ScrollEvent,
    TouchDragEvent, TouchPhase, Window, canvas, div, fill, point, prelude::*, px, relative, rgb,
    size,
};

use crate::{
    games::{Key, Wind},
    lab::{Lab, Reach, Tab, Tool, supports},
    scene::Scene,
    settings::{Engine, Paint, Route, Space, Tweaks},
    sim::Tape,
    stats::{Bar, GRAPH},
};

/// How tall a control is, in points: about a fingertip.
const TARGET: f32 = 40.0;
/// Behind a button that is on.
const CHOSEN: u32 = 0x2f_6f_de;

/// The dark theme, with controls large enough for a finger.
pub fn init(cx: &mut App) -> anyhow::Result<()> {
    ely_core::init(cx)?;
    Theme::set_mode_now(Mode::Dark, cx);
    Theme::update(cx, |theme| {
        theme.density = Density::Comfortable;
        // Slider tracks, which the theme draws too close to the panel's own color.
        theme.colors.border = rgb(0x74_74_74).into();
        // Rings the knobs, and fills a switch that is off, where the knob is light.
        theme.colors.border_strong = rgb(0x6c_6c_6c).into();
    });
    Ok(())
}

/// Space the system's own bars take from the top and bottom, in points.
fn insets() -> (f32, f32) {
    #[cfg(target_os = "android")]
    return crate::android::insets();
    #[cfg(not(target_os = "android"))]
    (0.0, 0.0)
}

impl Render for Lab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A phone stops drawing an app it has put away, and an idle scene waits for input.
        if self.animates() && (window.is_window_active() || !cfg!(target_os = "android")) {
            window.request_animation_frame();
        }
        let (top, bottom) = insets();
        let colors = cx.theme().colors.clone();
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .font_family(cx.theme().font_family.clone())
            .text_size(cx.theme().text_size(TextSize::Base))
            .text_color(colors.fg)
            .child(self.header(cx).pt(px(top + 8.0)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.keyboard(window, cx).child(scene(cx.entity())))
                    .when(self.show_stats, |area| area.child(self.nerd_stats(cx)))
                    .when_some(self.notice(), |area, notice| {
                        area.bg(rgb(crate::palette::BACKDROP)).child(
                            div()
                                .absolute()
                                .inset_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(colors.fg_muted)
                                .child(notice),
                        )
                    })
                    .when(self.rendered.is_some(), |area| {
                        area.when(self.sim.records() && self.sim.game.is_none(), |area| {
                            area.child(self.recorder(cx))
                        })
                    })
                    .when(self.notice().is_none(), |area| {
                        area.children(self.score(cx)).children(self.reeler(cx))
                    })
                    .children(self.updates.view(&cx.entity(), cx)),
            )
            .when(self.show_tweaks, |root| root.child(self.tweak_sheet(cx)))
            .child(self.toolbar(cx).pb(px(bottom + 8.0)))
            .when(self.show_scenes, |root| {
                root.child(self.scene_sheet(top, cx))
            })
    }
}

impl Lab {
    fn notice(&self) -> Option<&'static str> {
        (self.space() == Space::Solid && self.rendered.is_none())
            .then(|| self.trouble.unwrap_or("Starting Bevy…"))
    }

    fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let lab = cx.entity();
        let space = self.space();
        let engine = self.sim.engine;
        let theme = cx.theme();
        let colors = &theme.colors;
        let trigger = div()
            .id("scenes-menu")
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .h(px(TARGET + 4.0))
            .px(px(10.0))
            .rounded(theme.radius(Radius::Lg))
            .bg(if self.show_scenes {
                colors.active
            } else {
                colors.sunken
            })
            .border_1()
            .border_color(if self.show_scenes {
                colors.border
            } else {
                gpui::transparent_black()
            })
            .cursor_pointer()
            .on_click(update(&lab, |lab, _: &gpui::ClickEvent| {
                lab.toggle_scenes();
            }))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.0))
                    .child(Icon::new(IconName::LayoutGrid).size(IconSize::Sm).color(
                        if self.show_scenes {
                            colors.fg
                        } else {
                            colors.fg_muted
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(theme.text_size(TextSize::Xs))
                                    .line_height(relative(1.0))
                                    .text_color(colors.fg_muted)
                                    .child(self.tab().name()),
                            )
                            .child(
                                div()
                                    .text_size(theme.text_size(TextSize::Sm))
                                    .line_height(relative(1.15))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(colors.fg)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(self.sim.scene.name()),
                            ),
                    ),
            )
            .child(
                Icon::new(if self.show_scenes {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                })
                .size(IconSize::Sm)
                .color(colors.fg_muted),
            );
        let engines = segments(
            &lab,
            "engine",
            Engine::ALL
                .into_iter()
                .filter(|engine| engine.space() == space)
                .map(|engine| (engine.name(), engine)),
            engine,
            |engine| !supports(engine, self.sim.scene),
            |lab, engine| lab.show(engine, lab.sim.scene),
            cx,
        );
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .px(px(12.0))
            .pb(px(8.0))
            .bg(colors.surface)
            .border_b_1()
            .border_color(colors.active)
            .child(trigger)
            .child(div().flex_none().child(engines))
    }

    /// Overlay menu anchored flush below the header, dimming both scene and bottom toolbar.
    fn scene_sheet(&self, top: f32, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let lab = cx.entity();
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let engine = self.sim.engine;
        let current = self.sim.scene;
        let tab = self.picker_tab;
        let spaces = div()
            .id("space")
            .flex()
            .p(px(2.0))
            .rounded(theme.radius(Radius::Lg))
            .bg(colors.sunken)
            .children(Tab::ALL.into_iter().map(|item| {
                let on = item == tab;
                div()
                    .id(item.name())
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_center()
                    .h(px(TARGET))
                    .rounded(theme.radius(Radius::Md))
                    .cursor_pointer()
                    .text_color(if on { colors.fg } else { colors.fg_muted })
                    .when(on, |seg| {
                        seg.bg(colors.active)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                    })
                    .on_click(update(&lab, move |lab, _: &gpui::ClickEvent| {
                        lab.picker_tab = item;
                    }))
                    .child(item.name())
            }));
        let tile = |scene: Scene| {
            let on = scene == current;
            let faint = !scene.toy() && scene.space() == engine.space() && !supports(engine, scene);
            let hint = faint.then(|| scene.engines()[0].name());
            div()
                .id(("pick", scene as usize))
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .h(px(TARGET))
                .px(px(10.0))
                .rounded(theme.radius(Radius::Md))
                .cursor_pointer()
                .bg(if on {
                    rgb(CHOSEN).into()
                } else {
                    colors.sunken
                })
                .active(|tile| tile.bg(colors.active))
                .text_color(if on {
                    rgb(0xff_ff_ff).into()
                } else if faint {
                    colors.fg_muted
                } else {
                    colors.fg
                })
                .when(on, |tile| tile.font_weight(gpui::FontWeight::SEMIBOLD))
                .on_click(update(&lab, move |lab, _: &gpui::ClickEvent| {
                    lab.open(scene);
                }))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(scene.name()),
                )
                .when_some(hint, |tile, need| {
                    tile.child(
                        div()
                            .flex_none()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(theme.radius(Radius::Sm))
                            .bg(colors.surface)
                            .text_size(theme.text_size(TextSize::Xs))
                            .text_color(colors.fg_muted.opacity(0.75))
                            .child(need),
                    )
                })
        };
        let grid = |title: Option<&'static str>, list: Vec<Scene>| {
            let rows = list.chunks(2).map(|pair| {
                let mut row = div().flex().gap(px(8.0)).child(tile(pair[0]));
                if let Some(&second) = pair.get(1) {
                    row = row.child(tile(second));
                } else {
                    row = row.child(div().flex_1().min_w_0());
                }
                row
            });
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .when_some(title, |group, label| {
                    group.child(
                        div()
                            .text_size(theme.text_size(TextSize::Xs))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(colors.fg_muted)
                            .child(label),
                    )
                })
                .children(rows)
        };
        let all: Vec<Scene> = Lab::scenes_in(tab).collect();
        let groups = match tab {
            Tab::Games => {
                let side_start = all
                    .iter()
                    .position(|&s| s == Scene::Tumbler)
                    .unwrap_or(all.len());
                let (classic, side) = all.split_at(side_start);
                vec![
                    grid(Some("Physics games"), classic.to_vec()),
                    grid(Some("2.5D side-scrollers"), side.to_vec()),
                ]
            }
            Tab::Wreck => {
                let side_start = all
                    .iter()
                    .position(|&s| s == Scene::Cliff)
                    .unwrap_or(all.len());
                let drive_start = all
                    .iter()
                    .position(|&s| s == Scene::Street)
                    .unwrap_or(all.len());
                let machines = all[..side_start].to_vec();
                let side = all[side_start..drive_start].to_vec();
                let driving = all[drive_start..].to_vec();
                vec![
                    grid(Some("Crash machines"), machines),
                    grid(Some("Side-view mayhem"), side),
                    grid(Some("Driving"), driving),
                ]
            }
            _ => vec![grid(None, all)],
        };
        // Header height: top inset + 8 pt top padding + 44 pt row + 8 pt bottom padding + 1 pt border.
        let header_h = top + 61.0;
        div()
            .id("scene-backdrop")
            .absolute()
            .top(px(header_h))
            .left_0()
            .right_0()
            .bottom_0()
            .bg(gpui::hsla(0.0, 0.0, 0.0, 0.62))
            .on_mouse_down(
                MouseButton::Left,
                update(&lab, |lab, _: &MouseDownEvent| {
                    lab.show_scenes = false;
                }),
            )
            .child(shield())
            .child(
                div()
                    .id("scene-sheet")
                    .relative()
                    .flex()
                    .flex_col()
                    .w_full()
                    .max_h(relative(0.84))
                    .px(px(12.0))
                    .pt(px(10.0))
                    .pb(px(12.0))
                    .gap(px(10.0))
                    .rounded_b(theme.radius(Radius::Lg))
                    .bg(colors.surface)
                    .border_b_1()
                    .border_color(colors.active)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(spaces)
                    .child(
                        div()
                            .id("scene-list")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .gap(px(12.0))
                            .overflow_y_scroll()
                            .children(groups),
                    ),
            )
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let lab = cx.entity();
        let picker = segments(
            &lab,
            "tool",
            [
                ("Grab", Tool::Grab),
                ("Spawn", Tool::Spawn),
                ("Blast", Tool::Blast),
            ],
            self.tool,
            |_| false,
            |lab, tool| lab.tool = tool,
            cx,
        );
        let colors = cx.theme().colors.clone();
        let button = |id: &'static str, icon, name: &'static str, on: bool, act: fn(&mut Lab)| {
            icon_button(&lab, id, icon, name, on, act, cx)
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(2.0))
            .px(px(12.0))
            .pt(px(8.0))
            .bg(colors.surface)
            .border_t_1()
            .border_color(colors.active)
            .child(div().min_w_0().child(match &self.sim.game {
                Some(_) => self.level_picker(cx).into_any_element(),
                None => picker.into_any_element(),
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(2.0))
                    .child(if self.paused {
                        button("run", IconName::Play, "Run", false, |lab| {
                            lab.paused = false
                        })
                    } else {
                        button("run", IconName::Pause, "Pause", false, |lab| {
                            lab.paused = true
                        })
                    })
                    .child(button(
                        "step",
                        IconName::StepForward,
                        "Step once",
                        false,
                        Lab::single_step,
                    ))
                    .child(button(
                        "reset",
                        IconName::RotateCcw,
                        "Reset the scene",
                        false,
                        Lab::reset,
                    ))
                    .child(button(
                        "stats",
                        IconName::Activity,
                        "Nerd stats",
                        self.show_stats,
                        |lab| lab.show_stats = !lab.show_stats,
                    ))
                    .child(button(
                        "tweaks",
                        IconName::SlidersHorizontal,
                        "Tweaks",
                        self.show_tweaks,
                        |lab| {
                            lab.show_tweaks = !lab.show_tweaks;
                            if lab.show_tweaks {
                                lab.show_scenes = false;
                            }
                        },
                    )),
            )
    }

    /// Records the scene and plays it back, in an engine that can.
    fn recorder(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lab = cx.entity();
        let theme = cx.theme();
        let bar = div()
            .absolute()
            .bottom(px(12.0))
            .map(|bar| {
                // The stick takes the left.
                if self.sticks() {
                    bar.right(px(12.0))
                } else {
                    bar.left(px(12.0))
                }
            })
            .flex()
            .items_center()
            .rounded(theme.radius(Radius::Lg))
            .bg(gpui::hsla(0.61, 0.28, 0.06, 0.85))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(shield());
        let press = |act: fn(&mut Lab)| update(&lab, move |lab, _: &gpui::ClickEvent| act(lab));
        let clock = |shown: String| {
            div()
                .flex_none()
                .pr(px(14.0))
                .font_family(theme.mono_family.clone())
                .text_size(theme.text_size(TextSize::Sm))
                .child(shown)
        };
        match self.sim.tape() {
            Tape::Off => bar.child(
                button("record", "Record", Look::Plain, cx).on_click(press(|lab| lab.sim.record())),
            ),
            Tape::Recording(seconds) => bar
                .pl(px(14.0))
                .child(
                    div()
                        .flex_none()
                        .size(px(10.0))
                        .mr(px(8.0))
                        .rounded_full()
                        .bg(rgb(0xff_5a_4a)),
                )
                .child(clock(format!("{seconds:.1} s")))
                .child(
                    button("rewind", "Stop and watch", Look::Plain, cx)
                        .on_click(press(|lab| lab.sim.rewind(1.0 / lab.tweaks.hertz as f32))),
                ),
            Tape::Playing { at, steps, dt } => {
                let (at, steps) = (f64::from(at.floor()), f64::from(steps));
                let scrub = {
                    let lab = lab.clone();
                    move |value: f64, _: &mut Window, cx: &mut App| {
                        lab.update(cx, |lab, cx| {
                            lab.wake();
                            lab.sim.scrub((value / steps) as f32);
                            cx.notify();
                        });
                    }
                };
                bar.right(px(12.0))
                    .child(
                        button("resume", "End replay", Look::Plain, cx)
                            .on_click(press(|lab| lab.sim.resume())),
                    )
                    .child(div().flex_1().min_w_0().pr(px(12.0)).child(slider(
                        "replay",
                        "Replay",
                        at,
                        (0.0, steps, 1.0),
                        scrub,
                    )))
                    .child(clock(format!(
                        "{:.1} / {:.1} s",
                        at * f64::from(dt),
                        steps * f64::from(dt)
                    )))
            }
        }
    }

    /// Goes back through the last while, in a game that keeps it.
    fn reeler(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let reel = self.sim.reel()?;
        let lab = cx.entity();
        let theme = cx.theme();
        let length = f64::from(reel.length.max(0.1));
        let scrub = {
            let lab = lab.clone();
            move |value: f64, _: &mut Window, cx: &mut App| {
                lab.update(cx, |lab, cx| {
                    lab.wake();
                    lab.sim.wind(Wind::To(value as f32));
                    cx.notify();
                });
            }
        };
        let marks: Vec<f32> = reel.marks.iter().map(|at| at / reel.length).collect();
        // Where something hit hard.
        let ticks = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window, _| {
                for share in &marks {
                    let inset = px(8.0);
                    let x = bounds.left() + inset + (bounds.size.width - inset * 2.0) * *share;
                    let corner = point(x - px(1.5), bounds.top() + px(2.0));
                    let tick = Bounds::new(corner, size(px(3.0), px(7.0)));
                    window.paint_quad(fill(tick, rgb(0xff_c8_57)).corner_radii(px(1.5)));
                }
            },
        );
        let play = if reel.plays {
            icon_button(
                &lab,
                "hold",
                IconName::Pause,
                "Hold the replay",
                false,
                |lab| lab.sim.wind(Wind::Pause),
                cx,
            )
            .into_any_element()
        } else {
            let (icon, name) = match reel.live {
                true => (IconName::History, "Replay the last hit"),
                false => (IconName::Play, "Play on"),
            };
            let act = |lab: &mut Lab| {
                lab.paused = false;
                lab.sim.wind(Wind::Play);
            };
            icon_button(&lab, "replay", icon, name, false, act, cx).into_any_element()
        };
        let at = if reel.live {
            length
        } else {
            f64::from(reel.at)
        };
        let shown = format!("{:.1} s", reel.at);
        Some(
            div()
                .absolute()
                .left(px(12.0))
                .right(px(12.0))
                .bottom(px(10.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(4.0))
                .rounded(theme.radius(Radius::Lg))
                .bg(gpui::hsla(0.61, 0.28, 0.06, 0.85))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(shield())
                .child(play)
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .child(slider(
                            "reel",
                            "Go back in time",
                            at,
                            (0.0, length, 0.01),
                            scrub,
                        ))
                        .child(ticks.absolute().inset_0()),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(58.0))
                        .text_right()
                        .font_family(theme.mono_family.clone())
                        .text_size(theme.text_size(TextSize::Sm))
                        .child(shown),
                )
                // Always there, as the slider must not move away from the finger on it.
                .child(
                    button("live", "Live", Look::Plain, cx)
                        .px(px(8.0))
                        .border_1()
                        .border_color(if reel.live {
                            gpui::transparent_black()
                        } else {
                            theme.colors.fg_muted
                        })
                        .child(
                            div()
                                .ml(px(6.0))
                                .size(px(7.0))
                                .rounded_full()
                                .bg(if reel.live {
                                    rgb(0xff_54_4a).into()
                                } else {
                                    theme.colors.fg_muted
                                }),
                        )
                        .on_click(update(&lab, |lab, _: &gpui::ClickEvent| {
                            lab.sim.wind(Wind::Live);
                        })),
                ),
        )
    }

    /// The panel over the scene. Shorter while the tweak sheet is open.
    fn nerd_stats(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let rows = self.figures(self.show_tweaks);
        div()
            .absolute()
            .top(px(8.0))
            .left(px(12.0))
            .w(px(276.0))
            .p(px(8.0))
            .rounded(theme.radius(Radius::Lg))
            .bg(gpui::hsla(0.61, 0.28, 0.06, 0.8))
            .font_family(theme.mono_family.clone())
            .text_size(px(10.0))
            .line_height(px(14.0))
            .child(graph(self.stats.graph()))
            .children(rows.into_iter().map(move |(name, value)| {
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_none()
                            .w(px(54.0))
                            .text_color(colors.fg_muted)
                            .child(name),
                    )
                    .child(div().flex_1().min_w_0().child(value))
            }))
    }

    fn figures(&self, short: bool) -> Vec<(&'static str, String)> {
        let (stats, counts) = (&self.stats, &self.counts);
        let (pace, costs, process) = (stats.pace, stats.costs, stats.process);
        let solid = self.space() == Space::Solid;
        let mut rows = vec![
            ("fps", format!("{:.1}", pace.fps)),
            ("cpu", percent(process.cpu)),
            ("gpu", process.gpu.map_or("n/a".into(), percent)),
            (
                "frame ms",
                format!(
                    "p50 {:.1}  p95 {:.1}  p99 {:.1}",
                    pace.median, pace.p95, pace.p99
                ),
            ),
            ("work ms", format!("{:.1} a frame", process.work)),
            (
                "physics",
                format!(
                    "{:.2} ms  ({:.1} steps of {:.1} ms)",
                    costs.physics,
                    costs.steps,
                    1000.0 / self.tweaks.hertz as f32
                ),
            ),
        ];
        let shared = self.tweaks.route == Route::Shared && cfg!(target_os = "android");
        rows.push((
            "draw ms",
            match (solid, shared) {
                // Layout, text and handing the frame to the GPU, which nothing times directly.
                (false, _) => format!(
                    "scene {:.2}  gpui {:.1}",
                    costs.paint,
                    (process.work - costs.physics - costs.paint).max(0.0)
                ),
                (true, true) => format!("bevy {:.1}  marks {:.2}", costs.stage, costs.paint),
                (true, false) => format!(
                    "bevy {:.1}  copy {:.1}  marks {:.2}",
                    costs.stage, costs.copy, costs.paint
                ),
            },
        ));
        rows.push((
            "bodies",
            format!("{}  awake {}", self.sim.moving(), counts.awake),
        ));
        if short {
            return rows;
        }
        rows.push((
            "contacts",
            format!("{}  joints {}", counts.contacts, counts.joints),
        ));
        rows.push((
            "solver",
            format!(
                "{} substeps  islands {}",
                self.tweaks.substeps,
                counts.islands.map_or("n/a".into(), |n| n.to_string())
            ),
        ));
        rows.push(("dropped", format!("{} steps", stats.dropped)));
        rows.push((
            "memory",
            match counts.memory {
                Some(engine) => format!(
                    "{} MB  engine {:.1} MB",
                    process.memory >> 20,
                    engine as f64 / 1_048_576.0
                ),
                None => format!("{} MB", process.memory >> 20),
            },
        ));
        rows.push(("threads", process.threads.to_string()));
        rows.push(("engine", self.sim.engine.package().into()));
        if solid {
            if let Some(gpu) = self.gpu() {
                let info = gpu.adapter.get_info();
                rows.push(("chip", format!("{}  {:?}", info.name, info.backend)));
            }
            if let Some(size) = self.rendered {
                rows.push((
                    "target",
                    format!("{}×{}  MSAA {}×", size.x, size.y, self.tweaks.samples),
                ));
            }
            rows.push((
                "route",
                if shared {
                    "shared GPU texture".into()
                } else {
                    "CPU readback".into()
                },
            ));
        }
        rows
    }

    fn tweak_sheet(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lab = cx.entity();
        let tweaks = &self.tweaks;
        let solid = self.space() == Space::Solid;
        let slide = |id, label, shown: String, value: f32, range, reach, set| {
            slider_row(&lab, id, label, shown, value, range, reach, set, cx)
        };
        let flip =
            |id: &'static str, label: &'static str, on, reach, set: fn(&mut Tweaks, bool)| {
                let switch = Switch::new(id, on).label(label).on_change({
                    let lab = lab.clone();
                    move |on, _, cx| {
                        lab.update(cx, |lab, cx| {
                            lab.wake();
                            lab.tweak(reach, |tweaks| set(tweaks, on));
                            cx.notify();
                        });
                    }
                });
                // The only cell of a grid stretches the switch, so the whole row takes a tap.
                div()
                    .grid()
                    .grid_cols(1)
                    .grid_rows(1)
                    .h(px(TARGET))
                    .child(switch)
                    .into_any_element()
            };
        let world = vec![
            slide(
                "bodies",
                "Bodies",
                tweaks.bodies.to_string(),
                tweaks.bodies as f32,
                (10.0, 800.0, 10.0),
                Reach::Scene,
                |t, v| t.bodies = v as u32,
            ),
            slide(
                "gravity",
                "Gravity",
                format!("{:.1}", tweaks.gravity),
                tweaks.gravity,
                (-10.0, 30.0, 0.2),
                Reach::World,
                |t, v| t.gravity = v,
            ),
            slide(
                "wind",
                "Sideways pull",
                format!("{:.1}", tweaks.wind),
                tweaks.wind,
                (-15.0, 15.0, 0.5),
                Reach::World,
                |t, v| t.wind = v,
            ),
            slide(
                "bounce",
                "Bounce",
                format!("{:.2}", tweaks.bounce),
                tweaks.bounce,
                (0.0, 1.0, 0.05),
                Reach::World,
                |t, v| t.bounce = v,
            ),
            slide(
                "friction",
                "Friction",
                format!("{:.2}", tweaks.friction),
                tweaks.friction,
                (0.0, 1.5, 0.05),
                Reach::World,
                |t, v| t.friction = v,
            ),
            slide(
                "speed",
                "Time scale",
                format!("{:.2}×", tweaks.speed),
                tweaks.speed,
                (0.05, 2.0, 0.05),
                Reach::Frame,
                |t, v| t.speed = v,
            ),
        ];
        let solver = vec![
            slide(
                "substeps",
                "Substeps",
                tweaks.substeps.to_string(),
                tweaks.substeps as f32,
                (1.0, 16.0, 1.0),
                Reach::Frame,
                |t, v| t.substeps = v as u32,
            ),
            slide(
                "hertz",
                "Step rate",
                format!("{} Hz", tweaks.hertz),
                tweaks.hertz as f32,
                (20.0, 240.0, 10.0),
                Reach::Frame,
                |t, v| t.hertz = v as u32,
            ),
            flip(
                "sleeping",
                "Let resting bodies sleep",
                tweaks.sleeping,
                Reach::World,
                |t, on| t.sleeping = on,
            ),
            flip(
                "tearing",
                "Ropes and cloth tear",
                tweaks.tearing,
                Reach::World,
                |t, on| t.tearing = on,
            ),
        ];
        let picture = vec![
            row(
                "Color by",
                segments(
                    &lab,
                    "paint",
                    [
                        ("Palette", Paint::Palette),
                        ("Speed", Paint::Speed),
                        ("Sleep", Paint::Sleep),
                    ],
                    tweaks.paint,
                    |_| false,
                    |lab, v| lab.tweak(Reach::Frame, |t| t.paint = v),
                    cx,
                ),
            )
            .into_any_element(),
            flip(
                "contacts",
                "Contact points",
                tweaks.contacts,
                Reach::Frame,
                |t, on| {
                    t.contacts = on;
                },
            ),
            flip(
                "velocities",
                "Velocities",
                tweaks.velocities,
                Reach::Frame,
                |t, on| {
                    t.velocities = on;
                },
            ),
            flip(
                "bounds",
                "Bounding boxes",
                tweaks.bounds,
                Reach::Frame,
                |t, on| {
                    t.bounds = on;
                },
            ),
        ];
        let mut sections = vec![("World", world), ("Solver", solver), ("Picture", picture)];
        if solid {
            let mut render = vec![
                slide(
                    "zoom",
                    "Zoom",
                    format!("{:.2}×", tweaks.zoom),
                    tweaks.zoom,
                    (0.4, 3.0, 0.05),
                    Reach::Frame,
                    |t, v| t.zoom = v,
                ),
                slide(
                    "resolution",
                    "Resolution",
                    format!("{:.0}%", tweaks.resolution * 100.0),
                    tweaks.resolution,
                    (0.2, 1.0, 0.05),
                    Reach::Frame,
                    |t, v| t.resolution = v,
                ),
                row(
                    "Antialiasing",
                    segments(
                        &lab,
                        "samples",
                        [("Off", 1), ("2×", 2), ("4×", 4)],
                        tweaks.samples,
                        |_| false,
                        |lab, v| lab.tweak(Reach::Frame, |t| t.samples = v),
                        cx,
                    ),
                )
                .into_any_element(),
                flip(
                    "shadows",
                    "Shadows",
                    tweaks.shadows,
                    Reach::Frame,
                    |t, on| {
                        t.shadows = on;
                    },
                ),
            ];
            if cfg!(target_os = "android") {
                render.push(
                    row(
                        "Frame route",
                        segments(
                            &lab,
                            "route",
                            [("Shared GPU", Route::Shared), ("Readback", Route::Readback)],
                            tweaks.route,
                            |_| false,
                            |lab, v| lab.tweak(Reach::Frame, |t| t.route = v),
                            cx,
                        ),
                    )
                    .into_any_element(),
                );
            }
            sections.push(("3D rendering", render));
        }
        let colors = &cx.theme().colors;
        div()
            .id("tweak-sheet")
            .flex_none()
            .h(relative(0.42))
            .overflow_y_scroll()
            .bg(colors.surface)
            .border_t_1()
            .border_color(colors.active)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .p(px(12.0))
                    .children(sections.into_iter().map(|(title, rows)| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(title))
                            .children(rows)
                    }))
                    .child(div().flex().child(
                        button("defaults", "Restore defaults", Look::Outlined, cx).on_click(
                            update(&lab, |lab, _: &gpui::ClickEvent| {
                                lab.tweak(Reach::Scene, |tweaks| *tweaks = Tweaks::default());
                            }),
                        ),
                    ))
                    .child(self.updates.about(&lab, cx))
                    // The license of the model asks for this.
                    .children(self.sim.scene.wreck().then(|| {
                        div().text_color(colors.fg_muted).child(
                            "Car model made from \"Hyundai ix35 (Tucson)\" by savelliy07, CC BY 4.0",
                        )
                    })),
            )
    }
}

/// A handler that changes the lab and draws it again.
pub fn update<T: ?Sized + 'static>(
    lab: &Entity<Lab>,
    act: impl Fn(&mut Lab, &T) + 'static,
) -> impl Fn(&T, &mut Window, &mut App) + 'static {
    let lab = lab.clone();
    move |value, _, cx| {
        lab.update(cx, |lab, cx| {
            lab.wake();
            act(lab, value);
            cx.notify();
        });
    }
}

fn row(label: &'static str, control: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(div().flex_none().w(px(96.0)).child(label))
        .child(div().flex_1().min_w_0().child(control))
}

/// How much a button stands out.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Filled,
    Outlined,
    Plain,
}

/// A button tall enough for a finger, which the library's largest is not.
pub fn button(
    id: &'static str,
    label: &'static str,
    look: Look,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let colors = &theme.colors;
    let filled = look == Look::Filled;
    let (rest, pressed) = if filled {
        (colors.accent, colors.accent_hover)
    } else {
        (gpui::transparent_black(), colors.active)
    };
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(TARGET))
        .px(px(18.0))
        .rounded(theme.radius(Radius::Md))
        .cursor_pointer()
        .font_weight(gpui::FontWeight::MEDIUM)
        .bg(rest)
        .active(move |button| button.bg(pressed))
        .text_color(if filled { colors.on_accent } else { colors.fg })
        .when(look == Look::Outlined, |button| {
            button.border_1().border_color(colors.border)
        })
        .child(label)
}

/// A button that a game asks for.
pub fn key(lab: &Entity<Lab>, key: Key, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = &theme.colors;
    let (rest, fg) = match (key.main, key.on) {
        (true, _) if key.live => (colors.accent, colors.on_accent),
        // Has to stand out from the ones that are off, over any scene.
        (_, true) => (rgb(CHOSEN).into(), gpui::white()),
        _ => (gpui::transparent_black(), colors.fg),
    };
    let pressed = if key.main {
        colors.accent_hover
    } else {
        colors.active
    };
    let id = key.id;
    div()
        .id(("key", id))
        .role(gpui::Role::Button)
        .aria_label(key.label.clone())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(TARGET))
        .px(px(13.0))
        .rounded(theme.radius(Radius::Lg))
        .font_weight(gpui::FontWeight::MEDIUM)
        .bg(rest)
        .text_color(fg)
        .when(!key.live, |button| button.opacity(0.45))
        .when(key.live, |button| {
            button
                .cursor_pointer()
                .active(move |button| button.bg(pressed))
                .on_click(update(lab, move |lab, _: &gpui::ClickEvent| {
                    lab.sim.strike(id);
                }))
        })
        .child(key.label)
}

/// A square button with an icon. `on` keeps it lit.
pub fn icon_button(
    lab: &Entity<Lab>,
    id: &'static str,
    icon: IconName,
    name: &'static str,
    on: bool,
    act: fn(&mut Lab),
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (fg, active) = (theme.colors.fg, theme.colors.active);
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(name)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(TARGET))
        .rounded(theme.radius(Radius::Md))
        .cursor_pointer()
        .when(on, |button| button.bg(active))
        .child(Icon::new(icon).size(IconSize::Md).color(fg))
        .tooltip(Tooltip::text(name))
        .on_click(update(lab, move |lab, _: &gpui::ClickEvent| act(lab)))
}

/// Keeps a finger on what lies over the scene from reaching the scene, which takes hold of
/// whatever a finger lands on.
pub fn shield() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |bounds, (), window, _| {
            window.on_mouse_event(move |event: &TouchDragEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && bounds.contains(&event.start_position) {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// One choice of a few, side by side. `faint` ones lead elsewhere. Labels keep their full width, and the strip scrolls
/// sideways when they need more than the screen has.
fn segments<T: Copy + PartialEq + 'static>(
    lab: &Entity<Lab>,
    id: &'static str,
    options: impl IntoIterator<Item = (&'static str, T)>,
    chosen: T,
    faint: impl Fn(T) -> bool,
    choose: fn(&mut Lab, T),
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let colors = &theme.colors;
    let options = options.into_iter().map(|(name, value)| {
        let on = value == chosen;
        let muted = colors
            .fg_muted
            .opacity(if faint(value) { 0.6 } else { 1.0 });
        div()
            .id(name)
            .flex()
            .flex_grow_1()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(TARGET))
            .px(px(9.0))
            .rounded(theme.radius(Radius::Md))
            .cursor_pointer()
            .text_color(if on { colors.fg } else { muted })
            .when(on, |segment| {
                segment
                    .bg(colors.active)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
            })
            .on_click(update(lab, move |lab, _: &gpui::ClickEvent| {
                if !on {
                    choose(lab, value);
                }
            }))
            .child(name)
    });
    div()
        .id(id)
        .flex()
        .p(px(2.0))
        .overflow_x_scroll()
        .rounded(theme.radius(Radius::Lg))
        .bg(colors.sunken)
        .children(options.collect::<Vec<_>>())
}

#[expect(clippy::too_many_arguments, reason = "one call site, one row each")]
fn slider_row(
    lab: &Entity<Lab>,
    id: &'static str,
    label: &'static str,
    shown: String,
    value: f32,
    (least, most, grain): (f64, f64, f64),
    reach: Reach,
    set: fn(&mut Tweaks, f32),
    cx: &App,
) -> AnyElement {
    let change = {
        let lab = lab.clone();
        move |value: f64, _: &mut Window, cx: &mut App| {
            lab.update(cx, |lab, cx| {
                lab.wake();
                lab.tweak(reach, |tweaks| set(tweaks, value as f32));
                cx.notify();
            });
        }
    };
    row(
        label,
        slider(id, label, f64::from(value), (least, most, grain), change),
    )
    .child(
        div()
            .flex_none()
            .w(px(52.0))
            .text_right()
            .font_family(cx.theme().mono_family.clone())
            .text_size(cx.theme().text_size(TextSize::Sm))
            .child(shown),
    )
    .into_any_element()
}

/// A slider that a finger can drag as well.
pub fn slider(
    id: &'static str,
    label: &'static str,
    value: f64,
    (least, most, grain): (f64, f64, f64),
    change: impl Fn(f64, &mut Window, &mut App) + Clone + 'static,
) -> gpui::Div {
    let track = {
        let change = change.clone();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let shown = window.content_mask().bounds.intersect(&bounds);
                window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || !shown.contains(&event.start_position) {
                        return;
                    }
                    if event.phase == TouchPhase::Started {
                        window.prevent_default();
                    }
                    // The thumb's middle stops this far short of either end.
                    let inset = px(8.0);
                    let share = (event.position.x - bounds.left() - inset)
                        / (bounds.size.width - inset * 2.0);
                    let value = least + f64::from(share.clamp(0.0, 1.0)) * (most - least);
                    let value = least + ((value - least) / grain).round() * grain;
                    change(value.clamp(least, most), window, cx);
                });
            },
        )
    };
    div()
        .relative()
        .py(px(6.0))
        .child(
            Slider::new(id, value)
                .label(label)
                .range(least, most)
                .step(grain)
                .on_change(change),
        )
        // GPUI turns a finger's drag into scrolling unless something claims it, and the
        // slider alone answers only a mouse.
        .child(track.absolute().inset_0())
}

impl Lab {
    /// Passes keys on to a game that can be driven with them.
    fn keyboard(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let focus = window.use_keyed_state("keyboard", cx, |_, cx| cx.focus_handle());
        let focus = focus.read(cx).clone();
        if self
            .sim
            .game
            .as_ref()
            .is_some_and(|game| game.cab().is_some() || game.reel().is_some() && game.stick())
        {
            window.focus(&focus, cx);
        }
        let typed = |lab: &mut Self, key: &str, down: bool, cx: &mut Context<Self>| {
            let game = lab.sim.game.as_mut();
            if game.is_some_and(|game| game.typed(key, down)) {
                lab.wake();
                cx.notify();
                cx.stop_propagation();
            }
        };
        div()
            .id("keyboard")
            .size_full()
            .track_focus(&focus)
            .on_key_down(cx.listener(move |lab, event: &KeyDownEvent, _, cx| {
                typed(lab, &event.keystroke.key, true, cx);
            }))
            .on_key_up(cx.listener(move |lab, event: &KeyUpEvent, _, cx| {
                typed(lab, &event.keystroke.key, false, cx);
            }))
    }
}

/// The scene itself, and every way to touch it.
fn scene(lab: Entity<Lab>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| {
            lab.update(cx, |lab, cx| lab.frame(bounds, window, cx));
            let local = move |at: gpui::Point<Pixels>| {
                let at = at - bounds.origin;
                Vec2::new(at.x.into(), at.y.into())
            };
            let act = move |lab: &Entity<Lab>, cx: &mut App, act: &dyn Fn(&mut Lab)| {
                lab.update(cx, |lab, cx| {
                    lab.wake();
                    act(lab);
                    cx.notify();
                });
            };
            let touched = lab.clone();
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || !bounds.contains(&event.start_position) {
                    return;
                }
                let at = local(event.position);
                match event.phase {
                    TouchPhase::Started => {
                        window.prevent_default();
                        act(&touched, cx, &|lab| lab.press(at));
                    }
                    TouchPhase::Moved => act(&touched, cx, &|lab| lab.drag(at)),
                    TouchPhase::Ended => act(&touched, cx, &Lab::release),
                    TouchPhase::Cancelled => act(&touched, cx, &Lab::cancel),
                }
            });
            let pressed = lab.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && bounds.contains(&event.position)
                {
                    act(&pressed, cx, &|lab| lab.press(local(event.position)));
                }
            });
            let moved = lab.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.dragging() {
                    act(&moved, cx, &|lab| lab.drag(local(event.position)));
                }
            });
            let released = lab.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble {
                    act(&released, cx, &Lab::release);
                }
            });
            window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && bounds.contains(&event.position) {
                    let by = f32::from(event.delta.pixel_delta(px(16.0)).y);
                    act(&lab, cx, &|lab| {
                        lab.tweak(Reach::Frame, |tweaks| {
                            tweaks.zoom = (tweaks.zoom * (by * 0.004).exp()).clamp(0.4, 3.0);
                        });
                    });
                }
            });
        },
    )
    .size_full()
}

/// Recent frame times as bars, against the time one frame has at 60 a second. Each bar is
/// the typical frame of its second, with the slowest in a fainter shade above it.
fn graph(bars: Vec<Bar>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let width = bounds.size.width / GRAPH as f32;
            // The top of the graph is two frames at 60 Hz.
            let most = 1000.0 / 30.0;
            for (k, bar) in bars.iter().enumerate() {
                for (interval, strength) in [(bar.worst, 0.6), (bar.median, 1.0)] {
                    let height = bounds.size.height * (interval / most).clamp(0.03, 1.0);
                    let color = match interval {
                        ms if ms < 18.0 => 0x4f_d1_a5,
                        ms if ms < 34.0 => 0xff_c8_57,
                        _ => 0xff_5c_5c,
                    };
                    let corner = point(bounds.left() + width * k as f32, bounds.bottom() - height);
                    window.paint_quad(fill(
                        Bounds::new(corner, size(width * 0.8, height)),
                        gpui::Hsla::from(rgb(color)).opacity(strength),
                    ));
                }
            }
            let middle = point(bounds.left(), bounds.top() + bounds.size.height / 2.0);
            window.paint_quad(fill(
                Bounds::new(middle, size(bounds.size.width, px(1.0))),
                gpui::hsla(0.0, 0.0, 1.0, 0.35),
            ));
        },
    )
    .w_full()
    .h(px(34.0))
    .mb(px(6.0))
}

/// A share as 0 to 100%. Clocks that disagree a little cannot push it past that.
fn percent(share: f32) -> String {
    format!("{:.0}%", share.clamp(0.0, 1.0) * 100.0)
}
