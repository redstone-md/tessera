// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The buttons of the pill as they are drawn: a row at the foot of its card
//! and, in the tab `actions` of the panel, tiles with their names.

use std::time::Duration;

use gpui::{
    App, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::Notch;
use super::buttons::Button;
use crate::i18n::Language;
use crate::popup::Popups;
use crate::theme::Theme;
use crate::ui::{InstantStates, icon, tooltip};

pub(super) const WIDGET: &str = "notch-tiles";

const HEIGHT: f32 = 92.;
const ICON: f32 = 24.;

/// How long the panel takes to be gone from the screen.
const GONE: Duration = Duration::from_millis(400);

pub(super) struct Tiles;

impl Render for Tiles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let config = Notch::config(cx);
        let columns = config.tile_columns();
        let tiles = config.tiles.into_iter().enumerate().map(|(index, tile)| {
            let (ground, color) = tile.colors(&theme, cx);
            let (order, clears) = (tile.order(), tile.clears());
            div()
                .id(("notch-tile", index))
                .h(px(HEIGHT))
                .p(theme.spacing.small)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(theme.spacing.small)
                .rounded(theme.shape.large)
                .bg(ground)
                .text_color(color)
                .text_size(theme.typography.label_medium())
                .text_center()
                .instant_states(ground, color)
                .on_click(move |_, _, cx| {
                    if !clears {
                        return order.run(cx);
                    }
                    cx.defer(Popups::close);
                    let order = order.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(GONE).await;
                        cx.update(|cx| order.run(cx)).ok();
                    })
                    .detach();
                })
                .child(icon(&theme, tile.glyph()).text_size(px(ICON)))
                .child(div().line_clamp(2).child(tile.said(language)))
        });
        div()
            .grid()
            .grid_cols(columns)
            .gap(theme.spacing.small)
            .children(tiles)
    }
}

/// How high the row of buttons is.
pub(super) const ROW: f32 = 36.;

/// The row of `buttons`, spread over the width there is.
pub(super) fn row(buttons: &[Button], theme: &Theme, cx: &App) -> impl IntoElement + use<> {
    let language = Language::of(cx);
    let buttons: Vec<_> = { buttons.iter().enumerate() }
        .map(|(index, button)| {
            let order = button.order();
            let (ground, color) = button.colors(theme, cx);
            div()
                .id(("notch-button", index))
                .size(px(ROW))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(ground)
                .text_color(color)
                .instant_states(ground, color)
                .tooltip(tooltip(button.said(language).into()))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    order.run(cx);
                })
                .child(icon(theme, button.glyph()))
        })
        .collect();
    div()
        .flex_none()
        .h(px(ROW))
        .flex()
        .justify_center()
        .gap(theme.spacing.small)
        .children(buttons)
}
