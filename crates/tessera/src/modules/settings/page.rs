// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What a page of the settings is laid out with: cards across it, the
//! lines in them, and their texts.

use gpui::{AnyElement, IntoElement, ParentElement, Pixels, SharedString, Styled, Window, div, px};

use super::{CHIP_HEIGHT, RAIL_WIDTH, Settings};
use crate::theme::Theme;
use crate::ui::{STRONG, text_width};

/// The size of the names over the rail and over the page.
pub(super) const TITLE_SIZE: Pixels = px(20.);
/// The height those names stand in, so that they are on one line.
const TITLE_HEIGHT: Pixels = px(32.);

/// How much of the line color a line between two rows has.
const RULE: f32 = 0.6;

/// A name over the rail or over the page.
pub(super) fn title(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex_none()
        .h(TITLE_HEIGHT)
        .flex()
        .items_center()
        .text_size(TITLE_SIZE)
        .font_weight(STRONG)
        .child(text.into())
}

/// A card: a rounded field with the title of what it holds.
pub(super) fn card(theme: &Theme, title: impl Into<SharedString>) -> gpui::Div {
    ground(theme).child(heading(theme, title))
}

/// The rounded field of a card, without a title.
pub(super) fn ground(theme: &Theme) -> gpui::Div {
    div()
        .p(theme.spacing.medium)
        .flex()
        .flex_col()
        .gap(theme.spacing.small + theme.spacing.tiny)
        .rounded(theme.card_radius())
        .bg(theme.colors.surface_container_high)
}

/// The title of a part of the settings.
pub(super) fn heading(theme: &Theme, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .font_weight(STRONG)
        .text_color(theme.colors.on_surface)
        .child(text.into())
}

/// A remark in the quieter color.
pub(super) fn note(theme: &Theme, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(theme.typography.label_medium())
        .text_color(theme.colors.on_surface_variant)
        .child(text.into())
}

/// A row of chips that continues on the next line.
pub(super) fn wrap(theme: &Theme) -> gpui::Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme.spacing.tiny + theme.spacing.tiny)
}

/// `rows` with a line between each two.
pub(super) fn ruled(theme: &Theme, rows: Vec<AnyElement>) -> Vec<AnyElement> {
    let color = theme.colors.outline_variant.opacity(RULE);
    let mut parted = Vec::with_capacity(rows.len() * 2);
    for row in rows {
        if !parted.is_empty() {
            parted.push(div().flex_none().h(px(1.)).bg(color).into_any_element());
        }
        parted.push(row);
    }
    parted
}

/// A line of a card: what is chosen, and the chooser.
pub(super) fn line(theme: &Theme, title: &'static str, chooser: impl IntoElement) -> gpui::Div {
    let label = div().text_color(theme.colors.on_surface).child(title);
    line_of(theme, label, chooser)
}

/// A line of a card with `label` made by the caller. The label and the
/// chooser each stand in a box as high as a chip, so that a label stays
/// beside the first row of a chooser that takes more.
pub(super) fn line_of(theme: &Theme, label: gpui::Div, chooser: impl IntoElement) -> gpui::Div {
    let first_row = || div().min_h(CHIP_HEIGHT).flex().items_center();
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(theme.spacing.small)
        .child(first_row().flex_1().min_w_0().child(label))
        .child(first_row().flex_none().child(chooser))
}

impl Settings {
    /// How wide what stands beside `label` on a line of a card may be.
    pub(super) fn room_beside(
        &self,
        label: impl Into<SharedString>,
        theme: &Theme,
        window: &Window,
    ) -> Pixels {
        let typography = theme.typography;
        let (family, size) = (typography.family, typography.label_size);
        let label = text_width(&label.into(), family, size, window);
        self.room(theme, window) - label - theme.spacing.small
    }

    /// How wide what a card holds may be. The page is as wide as it was
    /// laid out last; before that, it is taken to fill the window beside
    /// the rail.
    pub(super) fn room(&self, theme: &Theme, window: &Window) -> Pixels {
        let laid = self.declared.scroll.bounds().size.width;
        let page = if laid > px(0.) {
            laid
        } else {
            window.viewport_size().width - RAIL_WIDTH - theme.spacing.medium * 3.
        };
        page - theme.spacing.medium * 2.
    }
}
