//! A panel of controls that a game lays over part of its scene. The game says what is in it,
//! and is told what the player sets.

use bevy::math::Vec2;
use ely_core::{
    forms::Switch,
    primitives::IconName,
    theme::{ActiveTheme, Radius, TextSize},
};
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, MouseButton, div, prelude::*, px,
    relative,
};

use crate::{
    crumple::health::{Grade, Line},
    games::Key,
    lab::Lab,
    ui,
};

/// What `Game::turn` is told when the player opens another tab, or closes the panel.
pub const TAB: usize = usize::MAX;
pub const CLOSE: usize = usize::MAX - 1;

/// From this width on there is room for the panel beside the scene.
const WIDE: f32 = 640.0;
const SIDE: f32 = 392.0;

#[derive(Clone, Debug)]
pub struct Panel {
    pub tabs: Vec<&'static str>,
    pub tab: usize,
    pub rows: Vec<Row>,
}

/// One row of a panel. The number of a control comes back in `Game::turn`.
#[derive(Clone, Debug)]
pub enum Row {
    Title(String),
    Note(String),
    Slide {
        id: usize,
        label: &'static str,
        shown: String,
        value: f32,
        /// The least, the most and the step.
        range: (f32, f32, f32),
    },
    /// One of several. The value is which, from 0.
    Pick {
        id: usize,
        label: &'static str,
        options: Vec<String>,
        on: usize,
    },
    /// The value is 0 or 1.
    Flip {
        id: usize,
        label: &'static str,
        on: bool,
    },
    /// These go to `Game::strike`.
    Keys(Vec<Key>),
    Facts(Vec<(&'static str, String)>),
    /// Parts of a car, with what is wrong with them.
    List(Vec<Line>),
    /// Bars, each up to 1, a line across each at a second height, and what stands below at even
    /// distances.
    Chart {
        label: String,
        bars: Vec<(f32, f32)>,
        marks: Vec<&'static str>,
    },
}

/// How much of a scene of this size a panel covers: on the right if it is wide, or else at the
/// bottom.
pub fn cover(area: Vec2) -> Vec2 {
    if area.x >= WIDE {
        Vec2::new(SIDE, 0.0)
    } else {
        Vec2::new(0.0, (area.y * 0.47).min(400.0))
    }
}

impl Lab {
    pub fn panel(&self, panel: Panel, cx: &Context<Self>) -> impl IntoElement + use<> {
        let lab = cx.entity();
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let cover = cover(self.area());
        let tabs = panel.tabs.iter().enumerate().map(|(k, name)| {
            let on = k == panel.tab;
            div()
                .id(("tab", k))
                .role(gpui::Role::Tab)
                .aria_label(*name)
                .flex()
                .flex_none()
                .items_center()
                .h(px(40.0))
                .px(px(7.0))
                .rounded(theme.radius(Radius::Md))
                .cursor_pointer()
                .text_color(if on { colors.fg } else { colors.fg_muted })
                .when(on, |tab| {
                    tab.bg(colors.active).font_weight(FontWeight::SEMIBOLD)
                })
                .on_click(turn(&lab, TAB, k as f32))
                .child(*name)
        });
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .border_b_1()
            .border_color(colors.border.opacity(0.4))
            .p(px(4.0))
            .child(
                div()
                    .id("tabs")
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .children(tabs.collect::<Vec<_>>()),
            )
            .child(ui::icon_button(
                &lab,
                "close-panel",
                IconName::X,
                "Close the controls",
                false,
                |lab| lab.sim.turn(CLOSE, 0.0),
                cx,
            ));
        let rows = panel.rows.into_iter().enumerate();
        let rows: Vec<AnyElement> = rows.map(|(k, row)| draw(&lab, k, row, cx)).collect();
        let body = div()
            .id(("panel", panel.tab))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .px(px(12.0))
            .py(px(8.0))
            .children(rows);
        div()
            .absolute()
            .right_0()
            .bottom_0()
            .map(|sheet| {
                if cover.x > 0.0 {
                    sheet.top_0().w(px(cover.x)).border_l_1()
                } else {
                    sheet.left_0().h(px(cover.y + self.reel())).border_t_1()
                }
            })
            .border_color(colors.border.opacity(0.6))
            .bg(colors.surface)
            // The bar that goes back in time stays in reach.
            .pb(px(self.reel()))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(ui::shield())
            .child(head)
            .child(body)
    }
}

/// Tells the game that a control is at `value` now.
fn turn(
    lab: &Entity<Lab>,
    id: usize,
    value: f32,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static {
    ui::update(lab, move |lab, _: &gpui::ClickEvent| {
        lab.sim.turn(id, value);
    })
}

fn draw(lab: &Entity<Lab>, k: usize, row: Row, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = &theme.colors;
    let small = theme.text_size(TextSize::Sm);
    match row {
        Row::Title(text) => div()
            .pt(px(4.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
            .into_any_element(),
        Row::Note(text) => div()
            .text_size(small)
            .text_color(colors.fg_muted)
            .child(text)
            .into_any_element(),
        Row::Slide {
            id,
            label,
            shown,
            value,
            range: (least, most, grain),
        } => {
            let range = (f64::from(least), f64::from(most), f64::from(grain));
            let lab = lab.clone();
            let change = move |value: f64, _: &mut gpui::Window, cx: &mut App| {
                lab.update(cx, |lab, cx| {
                    lab.wake();
                    lab.sim.turn(id, value as f32);
                    cx.notify();
                });
            };
            named(label, cx)
                .child(div().flex_1().min_w_0().child(ui::slider(
                    label,
                    label,
                    f64::from(value),
                    range,
                    change,
                )))
                .child(
                    div()
                        .flex_none()
                        .w(px(80.0))
                        .whitespace_nowrap()
                        .text_right()
                        .font_family(theme.mono_family.clone())
                        .text_size(small)
                        .child(shown),
                )
                .into_any_element()
        }
        Row::Pick {
            id,
            label,
            options,
            on,
        } => {
            let options = options.into_iter().enumerate().map(|(at, name)| {
                let chosen = at == on;
                div()
                    .id(("pick", id * 100 + at))
                    .role(gpui::Role::Button)
                    .aria_label(name.clone())
                    .flex()
                    .flex_grow_1()
                    .items_center()
                    .justify_center()
                    .h(px(40.0))
                    .px(px(10.0))
                    .rounded(theme.radius(Radius::Md))
                    .cursor_pointer()
                    .text_color(if chosen { colors.fg } else { colors.fg_muted })
                    .when(chosen, |option| {
                        option.bg(colors.active).font_weight(FontWeight::SEMIBOLD)
                    })
                    .on_click(turn(lab, id, at as f32))
                    .child(name)
            });
            let options = div()
                .flex()
                .map(|options| match label.is_empty() {
                    true => options.flex_none(),
                    false => options.flex_1(),
                })
                .min_w_0()
                .flex_wrap()
                .p(px(2.0))
                .rounded(theme.radius(Radius::Lg))
                .bg(colors.sunken)
                .children(options.collect::<Vec<_>>());
            if label.is_empty() {
                return options.into_any_element();
            }
            named(label, cx).child(options).into_any_element()
        }
        Row::Flip { id, label, on } => {
            let lab = lab.clone();
            let switch = Switch::new(label, on)
                .label(label)
                .on_change(move |on, _, cx| {
                    lab.update(cx, |lab, cx| {
                        lab.wake();
                        lab.sim.turn(id, f32::from(on));
                        cx.notify();
                    });
                });
            // The only cell of a grid stretches the switch, so the whole row takes a tap.
            div()
                .grid()
                .grid_cols(1)
                .grid_rows(1)
                .h(px(40.0))
                .flex_none()
                .child(switch)
                .into_any_element()
        }
        Row::Keys(keys) => div()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .children(
                keys.into_iter()
                    .map(|key| {
                        div()
                            .rounded(theme.radius(Radius::Lg))
                            .bg(colors.sunken)
                            .child(ui::key(lab, key, cx))
                    })
                    .collect::<Vec<_>>(),
            )
            .into_any_element(),
        Row::Facts(facts) => div()
            .flex()
            .flex_wrap()
            .gap_x(px(16.0))
            .gap_y(px(4.0))
            .children(facts.into_iter().map(|(name, value)| {
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(div().text_color(colors.fg_muted).child(name))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
            }))
            .into_any_element(),
        Row::List(lines) => div()
            .flex()
            .flex_col()
            .children(lines.into_iter().map(|line| {
                let color = match line.grade {
                    Grade::Fine => colors.fg_muted,
                    Grade::Light => gpui::rgb(0xff_c8_57).into(),
                    Grade::Bad => gpui::rgb(0xff_9d_4d).into(),
                    Grade::Gone => gpui::rgb(0xff_7a_70).into(),
                };
                div()
                    .flex()
                    .justify_between()
                    .gap(px(12.0))
                    .py(px(5.0))
                    .border_b_1()
                    .border_color(colors.border.opacity(0.3))
                    .child(div().child(line.part))
                    .child(
                        div()
                            .text_color(color)
                            .when(line.grade != Grade::Fine, |state| {
                                state.font_weight(FontWeight::SEMIBOLD)
                            })
                            .child(line.state),
                    )
            }))
            .into_any_element(),
        Row::Chart { label, bars, marks } => {
            let bars = bars.into_iter().map(|(all, line)| {
                let bar = |share: f32, color: fn(gpui::Div) -> gpui::Div| {
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(relative(share.clamp(0.0, 1.0)))
                        .map(color)
                };
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .child(bar(all, |bar| bar.bg(gpui::rgb(0x4a_a8_ff))))
                    .when(line > 0.0, |both| {
                        both.child(bar(line, |bar| {
                            bar.border_t_2().border_color(gpui::rgb(0xff_c8_57))
                        }))
                    })
            });
            div()
                .id(("chart", k))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .text_size(small)
                .text_color(colors.fg_muted)
                .child(label)
                .child(
                    div()
                        .flex()
                        .gap(px(1.0))
                        .h(px(64.0))
                        .p(px(4.0))
                        .rounded(theme.radius(Radius::Md))
                        .bg(colors.sunken)
                        .children(bars.collect::<Vec<_>>()),
                )
                .child(div().flex().justify_between().children(marks))
                .into_any_element()
        }
    }
}

fn named(label: &'static str, _: &App) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.0))
        .child(div().flex_none().w(px(88.0)).child(label))
}
