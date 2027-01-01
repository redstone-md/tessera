// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The look of a popup that hangs from the top edge of the display: it
//! grows out of the pill of the notch and goes back into it.

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Styled, div,
    linear_color_stop, linear_gradient, px,
};

use super::MARGIN;
use crate::motion::mix;
use crate::notch::{HEIGHT as PILL_HEIGHT, Notch};
use crate::theme_scope::ThemeScope;

/// How much of the tint is at the bottom of the panel.
const TINT: f32 = 0.34;

/// How far from the edge the upper corners are as round as the lower ones.
const GAP_ROUND: f32 = 4.;

/// From which share of the way what is in the panel is seen: before, the
/// panel is too small to hold it.
const CONTENT_FROM: f32 = 0.45;

/// The window of the panel `width` by `height` logical pixels large, which
/// is `visibility` of its way open and holds `content`.
pub(super) fn edge_panel(
    content: impl IntoElement,
    (width, height): (f32, f32),
    visibility: f32,
    cx: &mut App,
) -> AnyElement {
    let theme = Notch::theme(cx);
    let grown = visibility.clamp(0., 1.);
    let between = |from: f32, to: f32| from + (to - from) * grown;
    let from = Notch::pill_width(cx);
    let black = theme.colors.surface_container;
    let tinted = match Notch::tint(cx).is_some() {
        true => mix(black, theme.colors.secondary_container, TINT * 2.),
        false => black,
    };
    // An island lands on the edge as it grows and floats again as it goes.
    let gap = Notch::gap(cx) * (1. - grown);
    let floating = (gap / GAP_ROUND).min(1.);
    let radius = between(PILL_HEIGHT / 2., f32::from(theme.shape.large).min(36.));
    let seen = ((grown - CONTENT_FROM) / (1. - CONTENT_FROM)).clamp(0., 1.);
    // What is in the panel keeps its size while the panel grows over it.
    let content = div()
        .absolute()
        .top_0()
        .left(px((between(from, width) - width) / 2.))
        .w(px(width))
        .h(px(height))
        .p(theme.spacing.medium)
        .opacity(seen)
        .child(content);
    let panel = div()
        .relative()
        .mt(px(gap))
        .occlude()
        .w(px(between(from, width)))
        .h(px(between(PILL_HEIGHT, height)))
        .overflow_hidden()
        .rounded_t(px(radius * floating))
        .rounded_b(px(radius))
        .bg(linear_gradient(
            180.,
            linear_color_stop(black, 0.15),
            linear_color_stop(tinted, 1.),
        ))
        .child(content);
    let window = div()
        .size_full()
        .px(px(MARGIN))
        .flex()
        .justify_center()
        .items_start()
        .font_family(theme.typography.family)
        .text_size(theme.typography.label_size)
        .text_color(theme.colors.on_surface)
        .child(panel);
    ThemeScope {
        theme,
        child: window.into_any_element(),
    }
    .into_any_element()
}
