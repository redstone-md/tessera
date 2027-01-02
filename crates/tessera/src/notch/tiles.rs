// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The tab `actions` of the panel: what the buttons of the pill do, as
//! tiles with their names.

use std::time::Duration;

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use super::Notch;
use crate::i18n::Language;
use crate::popup::Popups;
use crate::theme::Theme;
use crate::ui::{InstantStates, icon};

pub(super) const WIDGET: &str = "notch-tiles";

const HEIGHT: f32 = 92.;
const ICON: f32 = 24.;

/// How long the panel takes to be gone from the screen.
const GONE: Duration = Duration::from_millis(400);

pub(super) struct Tiles;

impl Render for Tiles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let config = Notch::config(cx);
        let columns = config.tile_columns();
        let tiles = config.tiles.into_iter().enumerate().map(|(index, tile)| {
            let (ground, color) = (colors.surface_container_high, colors.on_surface);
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
