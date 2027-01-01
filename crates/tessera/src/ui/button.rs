// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A small round button that is a character of the icon font.

use gpui::{
    Div, ElementId, Hsla, InteractiveElement, ParentElement, Pixels, Stateful, Styled, div, px,
    transparent_black,
};

use super::{InstantStates, icon};
use crate::theme::Theme;

/// The side of the button.
const ROUND_BUTTON: Pixels = px(28.);

/// A round button showing `glyph` in `color`.
pub fn round_button(
    id: impl Into<ElementId>,
    theme: &Theme,
    glyph: &'static str,
    color: Hsla,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(ROUND_BUTTON)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.shape.full)
        .text_color(color)
        .instant_states(transparent_black(), color)
        .child(icon(theme, glyph))
}
