// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A chip: one answer of a row of them, rounded at both sides.

use gpui::{
    Div, ElementId, InteractiveElement, ParentElement, Pixels, SharedString, Stateful, Styled, div,
    px,
};

use super::{InstantStates, one_line};
use crate::theme::{Controls, Theme};

const HEIGHT: Pixels = px(32.);

/// A chip saying `text`, filled while `chosen`.
pub fn chip(
    id: impl Into<ElementId>,
    theme: &Theme,
    text: impl Into<SharedString>,
    chosen: bool,
) -> Stateful<Div> {
    let colors = theme.colors;
    let (ground, color) = match chosen {
        true if theme.controls == Controls::Material => {
            (colors.secondary_container, colors.on_surface)
        }
        true => theme.chosen(),
        false => (colors.surface_container, colors.on_surface_variant),
    };
    div()
        .id(id)
        .flex_none()
        .h(HEIGHT)
        .px(theme.spacing.medium)
        .flex()
        .items_center()
        .rounded(theme.control_radius())
        .bg(ground)
        .text_color(color)
        .text_size(theme.typography.label_size)
        .instant_states(ground, color)
        .child(one_line(text))
}
