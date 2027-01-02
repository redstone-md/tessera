// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The tab `home` of the panel: the other tabs as tiles in their colors,
//! each with what goes on in it.

use chrono::Local;
use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, hsla, linear_color_stop, linear_gradient, px, white,
};

use super::panel::NotchPanel;
use super::tabs::NotchTab;
use crate::i18n::Language;
use crate::modules::call::Calls;
use crate::modules::media::Player;
use crate::modules::timer::{Timer, written};
use crate::notch::Notch;
use crate::theme::Theme;
use crate::ui::{InstantStates, STRONG, arriving, icon, one_line};

const HEIGHT: f32 = 96.;
const ICON: f32 = 22.;

/// What goes on in `tab`, where that is more than its name says.
fn now(tab: NotchTab, cx: &mut App) -> Option<String> {
    match tab {
        NotchTab::Music => {
            let now = Player::shared(cx).read(cx).now.clone()?;
            (!now.title.is_empty()).then_some(now.title)
        }
        NotchTab::Timer => {
            let (left, _) = Timer::shared(cx).read(cx).left()?;
            Some(written(left))
        }
        NotchTab::Day => {
            let now = Local::now().naive_local();
            Some(Language::of(cx).moment(now, "%a %-d %b"))
        }
        NotchTab::Call => Calls::shared(cx).read(cx).apps.first().cloned(),
        _ => None,
    }
}

/// The tiles of `tabs`; a click on one shows its tab.
pub(super) fn tiles(tabs: &[NotchTab], theme: &Theme, cx: &mut Context<NotchPanel>) -> AnyElement {
    let language = Language::of(cx);
    let others = { tabs.iter() }.filter(|tab| **tab != NotchTab::Home);
    let tiles: Vec<_> = { others.copied().enumerate() }
        .map(|(index, tab)| {
            let ground = hsla(tab.hue(), 0.62, 0.42, 1.);
            let deep = hsla(tab.hue(), 0.66, 0.31, 1.);
            let line = now(tab, cx).map(|line| {
                div()
                    .text_size(theme.typography.label_medium())
                    .text_color(white().opacity(0.82))
                    .child(one_line(line))
            });
            let tile = div()
                .id(("notch-home", index))
                .h(px(HEIGHT))
                .p(theme.spacing.medium)
                .flex()
                .flex_col()
                .justify_between()
                .overflow_hidden()
                .rounded(theme.shape.large)
                .instant_states(ground, white())
                .bg(linear_gradient(
                    160.,
                    linear_color_stop(ground, 0.),
                    linear_color_stop(deep, 1.),
                ))
                .text_color(white())
                .on_click(cx.listener(move |this, _, _, cx| this.show(tab, cx)))
                .child(icon(theme, tab.glyph()).text_size(px(ICON)))
                .child(
                    div()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(STRONG)
                                .child(one_line(language.say(tab.title()))),
                        )
                        .children(line),
                );
            arriving(("notch-home-tile", index), tile).after(index)
        })
        .collect();
    div()
        .flex_none()
        .grid()
        .grid_cols(Notch::config(cx).home_columns())
        .gap(theme.spacing.small)
        .children(tiles)
        .into_any_element()
}
