// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How the track of a slider and its handle are drawn in each style of the
//! controls.

use gpui::{
    AnyElement, BoxShadow, Hsla, IntoElement, ParentElement, Pixels, Styled, black, div, hsla,
    linear_color_stop, linear_gradient, point, px, relative, white,
};

use crate::theme::{Controls, Theme};

/// A track in two parts with the handle between them, as Material 3 has it.
pub(super) fn split_track(
    theme: &Theme,
    travel: Pixels,
    shown: f32,
    active: Hsla,
    inactive: Hsla,
) -> Vec<AnyElement> {
    let slider = theme.slider;
    let part = |length: Pixels, color: Hsla| {
        let part = div().flex_none().w(length).bg(color);
        part.h(slider.track_height)
    };
    let full = theme.shape.full;
    let reached = part(travel * shown, active)
        .rounded_l(full)
        .rounded_r(slider.inner_radius);
    let handle = part(slider.handle_width, active)
        .h(slider.handle_height)
        .rounded(full);
    let rest = part(travel * (1. - shown), inactive)
        .rounded_l(slider.inner_radius)
        .rounded_r(full);
    [reached, handle, rest]
        .map(|part| part.into_any_element())
        .into()
}

/// How large the knob of macOS is while it is held, in parts of its size.
const LENS_WIDE: f32 = 1.5;
const LENS_HIGH: f32 = 1.5;

/// How high the line of a level is on macOS.
const LEVEL: Pixels = px(8.);

/// The level of macOS: a thick line in the color of the text, with nothing
/// at the end of what is reached.
pub(super) fn level_track(theme: &Theme, shown: f32, dimmed: bool) -> Vec<AnyElement> {
    let ink = theme.colors.on_surface;
    let reached = div()
        .h_full()
        .w(relative(shown))
        .rounded(theme.shape.full)
        .bg(ink.opacity(if dimmed { 0.4 } else { 0.92 }));
    let line = div()
        .w_full()
        .h(LEVEL)
        .rounded(theme.shape.full)
        .overflow_hidden()
        .bg(ink.opacity(0.2))
        .child(reached);
    vec![line.into_any_element()]
}

/// A whole track with a knob on it: a white capsule for macOS, a ring
/// around a dot of the accent for Fluent.
pub(super) fn knobbed_track(
    theme: &Theme,
    travel: Pixels,
    shown: f32,
    held: bool,
    (active, inactive): (Hsla, Hsla),
) -> Vec<AnyElement> {
    let slider = theme.slider;
    let light = theme.colors.surface_container.l > 0.5 || theme.colors.on_surface.l < 0.5;
    let line = div()
        .absolute()
        .left_0()
        .h(slider.track_height)
        .rounded(theme.shape.full);
    let rest = line.bg(inactive).right_0();
    let line = div()
        .absolute()
        .left_0()
        .h(slider.track_height)
        .rounded(theme.shape.full);
    let reached = line.bg(active).w(travel * shown + slider.handle_width / 2.);
    let knob = div()
        .absolute()
        .left(travel * shown)
        .w(slider.handle_width)
        .h(slider.handle_height)
        .rounded(theme.shape.full);
    let knob = match theme.controls {
        Controls::Fluent => knob
            .flex()
            .items_center()
            .justify_center()
            .bg(if light {
                white()
            } else {
                hsla(0., 0., 0.27, 1.)
            })
            .border_1()
            .border_color(black().opacity(0.14))
            .child(
                div()
                    .size(slider.handle_height * 0.6)
                    .rounded(theme.shape.full)
                    .bg(active),
            ),
        // While it is held it is a drop of glass the line shows through.
        _ if held => knob
            .left(travel * shown - slider.handle_width * (LENS_WIDE - 1.) / 2.)
            .top((slider.height() - slider.handle_height * LENS_HIGH) / 2.)
            .w(slider.handle_width * LENS_WIDE)
            .h(slider.handle_height * LENS_HIGH)
            .bg(linear_gradient(
                180.,
                linear_color_stop(white().opacity(0.5), 0.),
                linear_color_stop(white().opacity(0.16), 1.),
            ))
            .border_1()
            .border_color(white().opacity(0.75))
            .shadow(vec![BoxShadow {
                color: black().opacity(0.3),
                offset: point(px(0.), px(3.)),
                blur_radius: px(9.),
                spread_radius: px(0.),
            }]),
        _ => knob.bg(white()).shadow(vec![BoxShadow {
            color: black().opacity(0.28),
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
        }]),
    };
    [rest, reached, knob]
        .map(|part| part.into_any_element())
        .into()
}
