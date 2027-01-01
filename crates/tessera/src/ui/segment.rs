// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A segmented button, as in Material 3: a few answers side by side in one
//! outline, the chosen one filled.

use gpui::{
    Div, ParentElement, Pixels, SharedString, Styled, div, prelude::FluentBuilder, px, white,
};

use super::{layer_share, one_line, state_layer};
use crate::motion::InteractionState;
use crate::theme::{Controls, Shape, Theme};

/// The line round the segments.
const STROKE: Pixels = px(1.);

/// How far the text of a segment keeps from its sides.
fn padding(theme: &Theme) -> Pixels {
    theme.spacing.small + theme.spacing.tiny
}

/// How wide a segmented button is whose texts are `texts` wide.
pub fn segmented_width(theme: &Theme, texts: &[Pixels]) -> Pixels {
    let segments = { texts.iter() }.fold(px(0.), |sum, &text| sum + text + padding(theme) * 2.);
    // Each segment draws the line before it, the last one the line after.
    segments + STROKE * (texts.len() + 1) as f32
}

/// One answer of a segmented button saying `text`, filled while `chosen`.
/// The first and the last of the row are rounded at their outer side; a
/// segment draws the line before it, and the last the line after it too,
/// so that two segments share one line between them.
pub fn segment(
    theme: &Theme,
    text: impl Into<SharedString>,
    chosen: bool,
    first: bool,
    last: bool,
    state: InteractionState,
) -> Div {
    if theme.controls != Controls::Material {
        return tray_segment(theme, text.into(), chosen, first, last, state);
    }
    let (ground, color) = if chosen {
        (theme.colors.secondary_container, theme.colors.primary)
    } else {
        (
            theme.colors.surface_container_highest,
            theme.colors.on_surface,
        )
    };
    let mut segment = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(padding(theme))
        .border_y(STROKE)
        .border_l(STROKE)
        .border_color(theme.colors.outline)
        .bg(state_layer(theme, ground, state))
        .text_color(color)
        .child(one_line(text));
    if first {
        segment = segment
            .rounded_tl(theme.shape.full)
            .rounded_bl(theme.shape.full);
    }
    if last {
        segment = segment
            .border_r(STROKE)
            .rounded_tr(theme.shape.full)
            .rounded_br(theme.shape.full);
    }
    segment
}

/// A segment of a tray on which the chosen one lies raised, as macOS and
/// Fluent have it. It is as wide as one with lines.
fn tray_segment(
    theme: &Theme,
    text: SharedString,
    chosen: bool,
    first: bool,
    last: bool,
    state: InteractionState,
) -> Div {
    /// How far the raised one stays from the edge of the tray.
    const INSET: Pixels = px(2.);

    let colors = theme.colors;
    let radius = theme.control_radius();
    let light = colors.on_surface.l < 0.5;
    let raised = match light {
        true => white(),
        false => white().opacity(0.22),
    };
    let face = match chosen {
        true => raised,
        false => colors.on_surface.opacity(layer_share(state)),
    };
    let mut segment = div()
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(padding(theme))
        .ml(STROKE)
        .text_color(colors.on_surface)
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .left(-STROKE)
                .bg(colors.on_surface.opacity(0.09))
                .when(first, |tray| tray.rounded_l(radius))
                .when(last, |tray| tray.rounded_r(radius)),
        )
        .child(
            div()
                .absolute()
                .inset(INSET)
                .rounded(Shape::within(radius, INSET))
                .bg(face),
        )
        .child(div().relative().child(one_line(text)));
    if last {
        segment = segment.mr(STROKE);
    }
    segment
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_share_the_lines_between_them() {
        let theme = Theme::default();
        let side = padding(&theme) * 2.;
        let one = segmented_width(&theme, &[px(40.)]);
        assert_eq!(one, px(40.) + side + STROKE * 2.);
        let two = segmented_width(&theme, &[px(40.), px(60.)]);
        assert_eq!(two, px(100.) + side * 2. + STROKE * 3.);
    }
}
