// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The row of a level, as that of the sound or of the brightness: its
//! track between two signs on macOS, and with its value elsewhere.

use gpui::{Div, IntoElement, ParentElement, Pixels, SharedString, Styled, div, px};

use super::{STRONG, icon};
use crate::theme::{Controls, Theme};

/// How large the signs at the ends of a track of macOS are, and how wide
/// the place of each is.
const SIGN: Pixels = px(13.);
const SIGN_ROOM: Pixels = px(18.);

/// A row with `sign` before `track`, and after it `most`, the glyph of the
/// highest level, or `value`, whichever the controls of `theme` have.
pub fn level_row(
    theme: &Theme,
    sign: impl IntoElement,
    track: impl IntoElement,
    most: &'static str,
    value: impl Into<SharedString>,
) -> Div {
    let row = div().w_full().flex().items_center();
    match theme.controls {
        Controls::MacOs => row
            .gap(px(4.))
            .child(sign)
            .child(track)
            .child(level_sign(theme, most)),
        Controls::Material | Controls::Fluent => {
            let value = div()
                .flex_none()
                .w(theme.slider.value_width)
                .flex()
                .justify_end()
                .font_weight(STRONG)
                .child(value.into());
            row.gap(theme.spacing.small)
                .child(sign)
                .child(track)
                .child(value)
        }
    }
}

/// `glyph` in the place it has at an end of a [`level_row`].
pub fn level_sign(theme: &Theme, glyph: &'static str) -> Div {
    let slider = theme.slider;
    let place = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(slider.height());
    match theme.controls {
        Controls::MacOs => place.w(SIGN_ROOM).child(icon(theme, glyph).text_size(SIGN)),
        Controls::Material | Controls::Fluent => place.w(slider.height()).child(icon(theme, glyph)),
    }
}
