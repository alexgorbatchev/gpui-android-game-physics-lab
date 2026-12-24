//! The card that offers a new version of the app and follows it to the end.

use ely_core::theme::{ActiveTheme, Radius, TextSize};
use gpui::{
    App, ClickEvent, DispatchPhase, Entity, IntoElement, MouseButton, TouchDragEvent, canvas, div,
    prelude::*, px, relative,
};
use gpui_mobile_updater::{Reason, State};

use crate::{
    lab::Lab,
    ui::{self, Look, update},
};

/// What the card asks of the updater.
#[derive(Clone, Copy, Debug)]
pub enum Ask {
    Check,
    Install,
    Cancel,
}

#[derive(Default)]
pub struct Updates {
    state: State,
    /// The version put off until the app starts again.
    declined: Option<String>,
    /// Reaches the updater. A desktop build has none.
    pub drive: Option<Box<dyn Fn(Ask)>>,
}

struct Card {
    title: String,
    text: String,
    /// Bytes received, and how many there are.
    progress: Option<(u64, u64)>,
    act: Option<&'static str>,
    dismiss: Option<&'static str>,
}

impl Updates {
    pub fn report(&mut self, state: State) {
        self.state = state;
    }

    fn ask(&self, ask: Ask) {
        if let Some(drive) = &self.drive {
            drive(ask);
        }
    }

    /// Looks for a new version now, and shows even one that was put off.
    fn check(&mut self) {
        self.declined = None;
        self.ask(Ask::Check);
    }

    fn dismiss(&mut self) {
        self.declined = self.state.update().map(|update| update.version.clone());
        // Nothing to stop unless it has started.
        if !matches!(self.state, State::Available(_)) {
            self.ask(Ask::Cancel);
        }
    }

    fn accept(&mut self) {
        self.declined = None;
        self.ask(Ask::Install);
    }

    fn card(&self) -> Option<Card> {
        let update = self.state.update()?;
        if self.declined.as_ref() == Some(&update.version) {
            return None;
        }
        let card = |title: &str, text: &str, act, dismiss| Card {
            title: title.into(),
            text: text.into(),
            progress: None,
            act,
            dismiss,
        };
        Some(match &self.state {
            State::Idle | State::Checking | State::Current | State::Unreachable => return None,
            State::Available(_) => card(
                &format!("Version {} is ready", update.version),
                &update.notes,
                Some("Update"),
                Some("Not now"),
            ),
            State::Permission(_) => card(
                "Allow updates",
                "Android needs your permission before this app can update itself. Turn on \
                 \"Allow from this source\", then come back.",
                Some("Open settings"),
                Some("Not now"),
            ),
            State::Downloading { done, .. } => Card {
                progress: Some((*done, update.size)),
                ..card(
                    &format!("Downloading {}", update.version),
                    "You can use other apps meanwhile. Return here to finish.",
                    None,
                    Some("Cancel"),
                )
            },
            State::Installing(_) => card(
                &format!("Installing {}", update.version),
                "The app closes to finish. Open it again afterwards.",
                None,
                None,
            ),
            State::Confirming(_) => card(
                "Confirm the update",
                "Android is asking whether to install it.",
                Some("Ask again"),
                Some("Not now"),
            ),
            State::Failed(_, reason) => card(
                "Not updated",
                match reason {
                    Reason::Network => "The download stopped. Check your connection.",
                    Reason::Storage => "There is not enough free space on this device.",
                    Reason::Damaged => "The download arrived damaged.",
                    Reason::Rejected => "The download is not a newer version of this app.",
                    Reason::Blocked => "This device does not allow the update.",
                    Reason::Incompatible => "The new version does not run on this device.",
                    Reason::System => "Android refused the update.",
                },
                Some("Try again"),
                Some("Not now"),
            ),
        })
    }

    /// The version in use, what the last check found, and a button to check again.
    pub fn about(&self, lab: &Entity<Lab>, cx: &App) -> impl IntoElement + use<> {
        let found = match &self.state {
            State::Idle => None,
            State::Checking => Some("Checking…".to_owned()),
            State::Current => Some("Up to date".to_owned()),
            State::Unreachable => Some("Could not check. Are you online?".to_owned()),
            state => state
                .update()
                .map(|update| format!("Version {} is ready", update.version)),
        };
        let muted = cx.theme().colors.fg_muted;
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(concat!("Version ", env!("CARGO_PKG_VERSION")))
                    .children(found.map(|found| div().text_color(muted).child(found))),
            )
            // A desktop build cannot update itself.
            .when(self.drive.is_some(), |row| {
                row.child(
                    ui::button("check", "Check for updates", Look::Outlined, cx)
                        .on_click(update(lab, |lab, _: &ClickEvent| lab.updates.check())),
                )
            })
    }

    /// The card, over the lower edge of the scene.
    pub fn view(&self, lab: &Entity<Lab>, cx: &App) -> Option<impl IntoElement + use<>> {
        let card = self.card()?;
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let small = theme.text_size(TextSize::Sm);
        let button = |id, name, look, act: fn(&mut Updates)| {
            ui::button(id, name, look, cx).on_click(update(lab, move |lab, _: &ClickEvent| {
                act(&mut lab.updates);
            }))
        };
        Some(
            div()
                .absolute()
                .left(px(12.0))
                .right(px(12.0))
                .bottom(px(12.0))
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .rounded(theme.radius(Radius::Lg))
                .bg(colors.surface)
                .border_1()
                .border_color(colors.border)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // The scene takes hold of whatever a finger lands on, even below the card.
                .child(
                    canvas(
                        |_, _, _| {},
                        |bounds, (), window, _| {
                            window.on_mouse_event(move |event: &TouchDragEvent, phase, _, cx| {
                                if phase == DispatchPhase::Bubble
                                    && bounds.contains(&event.start_position)
                                {
                                    cx.stop_propagation();
                                }
                            });
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(
                    div()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(card.title),
                )
                .child(
                    div()
                        .id("update-text")
                        .max_h(px(180.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .text_color(colors.fg_muted)
                        .children(card.text.lines().map(|line| {
                            // Wrapped lines of a bullet start below its text.
                            let (bullet, text) = match line.strip_prefix("• ") {
                                Some(text) => (Some("•"), text),
                                None => (None, line),
                            };
                            div()
                                .flex()
                                .gap(px(6.0))
                                .children(bullet)
                                .child(div().flex_1().min_w_0().child(text.to_owned()))
                        })),
                )
                .when_some(card.progress, |body, (done, size)| {
                    let megabytes = |bytes: u64| bytes as f64 / 1e6;
                    let share = (done as f32 / size.max(1) as f32).min(1.0);
                    body.child(
                        div()
                            .h(px(6.0))
                            .rounded_full()
                            .overflow_hidden()
                            .bg(colors.border)
                            .child(div().h_full().w(relative(share)).bg(colors.accent)),
                    )
                    .child(div().text_size(small).child(format!(
                        "{:.1} of {:.1} MB",
                        megabytes(done),
                        megabytes(size)
                    )))
                })
                .when(card.act.is_some() || card.dismiss.is_some(), |body| {
                    body.child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .children(
                                card.dismiss.map(|name| {
                                    button("put-off", name, Look::Plain, Updates::dismiss)
                                }),
                            )
                            .children(
                                card.act.map(|name| {
                                    button("accept", name, Look::Filled, Updates::accept)
                                }),
                            ),
                    )
                }),
        )
    }
}
