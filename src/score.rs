//! What a game shows over the scene: its figures, what to do, and how a level ended.

use ely_core::{
    primitives::IconName,
    theme::{ActiveTheme, Radius, TextSize},
};
use gpui::{
    ClickEvent, Context, FontWeight, IntoElement, MouseButton, div, linear_color_stop,
    linear_gradient, prelude::*, px, relative, rgb, svg,
};

use crate::{
    games::{self, Key, Verdict},
    lab::Lab,
    panel,
    ui::{self, Look, update},
};

/// Behind what lies over the scene.
fn dark() -> gpui::Hsla {
    gpui::hsla(0.61, 0.28, 0.06, 0.88)
}

const GOLD: u32 = 0xff_c8_57;

/// The icon font has it as an outline only, which looks like a star that was not earned.
const STAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 2l3.1 6.3 6.9 1-5 4.9 1.2 6.8L12 17.8 5.8 21 7 14.2 2 9.3l6.9-1z"/></svg>"#;

impl Lab {
    /// All of it, in a game.
    pub fn score(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let Some(game) = &self.sim.game else {
            return Vec::new();
        };
        let hud = game.hud();
        let verdict = game.verdict();
        let keys = game.keys();
        let theme = cx.theme();
        let muted = theme.colors.fg_muted;
        let mut facts = hud.facts;
        if let Some(best) = self.records.best(self.sim.scene, self.sim.level) {
            facts.push(("Best", games::figure(self.sim.scene, best)));
        }
        let names = games::levels(self.sim.scene);
        let panel = game.panel().filter(|_| verdict.is_none());
        // What an open panel takes on the right.
        let beside = match panel {
            Some(_) => panel::cover(self.area()).x,
            None => 0.0,
        };
        let mut all = Vec::new();
        // The stats take the same place.
        if !self.show_stats {
            let bar = div()
                .absolute()
                .top_0()
                .left_0()
                .right(px(beside))
                .pt(px(10.0))
                .pb(px(22.0))
                .px(px(12.0))
                // The scene may be bright behind it.
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(dark(), 0.6),
                    linear_color_stop(dark().opacity(0.0), 1.0),
                ))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(*names.get(self.sim.level).unwrap_or(&self.sim.scene.name())),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .gap(px(16.0))
                        .children(facts.into_iter().map(|(name, value)| {
                            div()
                                .flex()
                                .gap(px(6.0))
                                .child(div().text_color(muted).child(name))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
                        })),
                );
            all.push(bar.into_any_element());
        }
        if let Some(verdict) = verdict {
            all.push(self.card(verdict, cx).into_any_element());
        } else if let Some(hint) = hud.hint {
            // The buttons of the game, or the stick, take the bottom.
            let cab = self
                .sim
                .game
                .as_ref()
                .is_some_and(|game| game.cab().is_some());
            let high = !keys.is_empty() || self.sticks() || cab;
            let hint = div()
                .absolute()
                .map(|hint| {
                    if high {
                        hint.top(px(46.0))
                    } else {
                        hint.bottom(px(16.0))
                    }
                })
                .left(px(12.0))
                .right(px(12.0 + beside))
                .flex()
                .justify_center()
                .child(
                    div()
                        .min_w_0()
                        .px(px(14.0))
                        .py(px(8.0))
                        .rounded(theme.radius(Radius::Lg))
                        .bg(dark())
                        .text_center()
                        .child(hint),
                );
            all.push(hint.into_any_element());
        }
        if verdict.is_none() && !keys.is_empty() && (panel.is_none() || beside > 0.0) {
            let deck = div()
                .absolute()
                .inset_0()
                .right(px(beside))
                .child(self.deck(keys, cx));
            all.push(deck.into_any_element());
        }
        if let Some(panel) = panel {
            all.push(self.panel(panel, cx).into_any_element());
        }
        all
    }

    /// The buttons a game shows, along the bottom of the scene.
    fn deck(&self, rows: Vec<Vec<Key>>, cx: &Context<Self>) -> impl IntoElement + use<> {
        let lab = cx.entity();
        let radius = cx.theme().radius(Radius::Lg);
        let edge = cx.theme().colors.border.opacity(0.6);
        // Clear of the stick, near the other thumb.
        let beside = self.sticks().then(|| {
            let (middle, radius) = self.stick();
            middle.x + radius + 12.0
        });
        let rows = rows.into_iter().map(|row| {
            let many = row.len() > 3;
            let keys = row.into_iter().map(|key| {
                div()
                    // Beside the stick there are a few rows, whose ends line up.
                    .when(beside.is_some(), |key| key.flex_grow_1())
                    // Two to a row, as wide as each other.
                    .when(beside.is_some() && many, |key| {
                        key.flex_basis(relative(0.4))
                    })
                    .when(key.apart, |key| key.ml(px(10.0)))
                    .rounded(radius)
                    .bg(dark())
                    // The scene may be as dark.
                    .border_1()
                    .border_color(edge)
                    .child(ui::key(&lab, key, cx))
            });
            div()
                .flex()
                .flex_wrap()
                .when(beside.is_some(), |row| row.justify_end())
                .gap(px(6.0))
                .children(keys.collect::<Vec<_>>())
        });
        div()
            .absolute()
            .left(px(beside.unwrap_or(12.0)))
            .right(px(12.0))
            .bottom(px(12.0 + self.reel()))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(ui::shield())
            .children(rows.collect::<Vec<_>>())
    }

    /// How the level ended, and what to do next.
    fn card(&self, verdict: &Verdict, cx: &Context<Self>) -> impl IntoElement + use<> {
        let lab = cx.entity();
        let theme = cx.theme();
        let colors = theme.colors.clone();
        let record = match (verdict.score, self.broke) {
            (Some(_), _) if !games::fair(&self.tweaks) => {
                Some("Not a record, because the tweaks changed the world.")
            }
            (Some(_), Some(true)) => Some("Your best yet."),
            _ => None,
        };
        let won = verdict.stars.is_some_and(|stars| stars > 0);
        let next = won && !games::levels(self.sim.scene).is_empty();
        let again = self.sim.game.as_ref().map(|game| game.again());
        let again = ui::button(
            "again",
            again.unwrap_or_default(),
            if next { Look::Plain } else { Look::Filled },
            cx,
        )
        .on_click(update(&lab, |lab, _: &ClickEvent| lab.reset()));
        div()
            .absolute()
            .left(px(12.0))
            .right(px(12.0))
            .bottom(px(12.0))
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .rounded(theme.radius(Radius::Lg))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(ui::shield())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(theme.text_size(TextSize::Xl))
                            .font_weight(FontWeight::BOLD)
                            .child(verdict.title.clone()),
                    )
                    .children(verdict.stars.map(|stars| {
                        div().flex().gap(px(4.0)).children((0..3).map(|k| {
                            let color = if k < stars {
                                rgb(GOLD).into()
                            } else {
                                colors.border
                            };
                            svg()
                                .data(STAR)
                                .size(px(22.0))
                                .flex_none()
                                .text_color(color)
                        }))
                    })),
            )
            .child(
                div()
                    .text_color(colors.fg_muted)
                    .child(verdict.text.clone())
                    .children(record.map(|record| div().text_color(rgb(GOLD)).child(record))),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .pt(px(6.0))
                    .child(again)
                    .when(next, |row| {
                        row.child(
                            ui::button("next", "Next", Look::Filled, cx)
                                .on_click(update(&lab, |lab, _: &ClickEvent| lab.turn_to(1))),
                        )
                    }),
            )
    }

    /// Takes the place of the tools, which would be cheating.
    pub fn level_picker(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let lab = cx.entity();
        let count = games::levels(self.sim.scene).len();
        let shown = format!(
            "{} {} of {count}",
            games::unit(self.sim.scene),
            self.sim.level + 1
        );
        // As high as the tools, so that the bar stays as it is.
        div()
            .h(px(44.0))
            .flex()
            .items_center()
            .when(count > 0, |row| {
                row.child(ui::icon_button(
                    &lab,
                    "back",
                    IconName::ChevronLeft,
                    "Previous level",
                    false,
                    |lab| lab.turn_to(-1),
                    cx,
                ))
                .child(div().w(px(92.0)).flex().justify_center().child(shown))
                .child(ui::icon_button(
                    &lab,
                    "on",
                    IconName::ChevronRight,
                    "Next level",
                    false,
                    |lab| lab.turn_to(1),
                    cx,
                ))
            })
    }
}
