// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The pictures the settings show of a theme and of an arrangement: a
//! small desktop, drawn rather than photographed.

use gpui::{Div, Hsla, ParentElement, Pixels, Styled, div, px};

use crate::config::{SpanAlign, SurfaceConfig, WidgetSpec};
use crate::motion::mix;
use crate::platform::ScreenEdge;
use crate::theme::Theme;

/// The heights of the pictures.
const THEME_PICTURE: Pixels = px(76.);
pub(super) const LAYOUT_PICTURE: Pixels = px(92.);

/// How much of the accent the desktop in a picture has.
const DESKTOP_TINT: f32 = 0.2;

/// A length of the screen drawn, in lengths of the picture.
const SCALE: f32 = 0.2;

/// The widgets drawn as a row of applications.
const APPLICATIONS: &str = "windows";

/// A field `width` by `height` in `color`, with corners of `radius`.
pub(super) fn block(width: Pixels, height: Pixels, radius: Pixels, color: Hsla) -> Div {
    { div().flex_none().w(width).h(height) }
        .rounded(radius.min(height / 2.))
        .bg(color)
}

/// The desktop in a picture.
pub(super) fn desktop(theme: &Theme, height: Pixels) -> Div {
    let colors = theme.colors;
    div()
        .relative()
        .w_full()
        .h(height)
        .overflow_hidden()
        .bg(mix(colors.surface_container, colors.primary, DESKTOP_TINT))
}

/// A desktop as `look` draws it: a bar, a panel with a button and two
/// lines of text, and a dock.
pub(super) fn theme_picture(look: &Theme) -> Div {
    let colors = look.colors;
    let radius = look.shape.large / 3.;
    let pill = |width| block(width, px(8.), look.shape.full, colors.surface_container);
    let text = |width, color| block(width, px(3.), px(2.), color);
    let dot = |color| block(px(6.), px(6.), look.shape.medium / 4., color);
    let lines = { div().flex().flex_col().gap(px(3.)) }
        .child(text(px(30.), colors.on_surface))
        .child(text(px(20.), colors.on_surface_variant));
    let panel = div()
        .p(px(6.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(radius)
        .bg(colors.surface_container)
        .child(block(
            px(14.),
            px(14.),
            look.shape.medium / 3.,
            colors.primary,
        ))
        .child(lines);
    let dock = div()
        .p(px(3.))
        .flex()
        .gap(px(4.))
        .rounded(radius)
        .bg(colors.surface_container)
        .child(dot(colors.primary))
        .child(dot(colors.on_surface_variant))
        .child(dot(colors.tertiary));
    desktop(look, THEME_PICTURE)
        .p(px(5.))
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .child(
            div()
                .w_full()
                .flex()
                .justify_between()
                .child(pill(px(16.)))
                .child(pill(px(26.)))
                .child(pill(px(16.))),
        )
        .child(panel)
        .child(dock)
}

/// What the bars above and below take of the picture of a desktop.
pub(super) fn taken(bars: &[SurfaceConfig]) -> (Pixels, Pixels) {
    let across = |edge| {
        { bars.iter() }
            .filter(|bar| bar.edge == edge)
            .map(|bar| px(bar.thickness * SCALE))
            .fold(px(0.), |all, one| all + one)
    };
    (across(ScreenEdge::Top), across(ScreenEdge::Bottom))
}

/// A desktop with `bars` where they stand.
pub(super) fn layout_picture(theme: &Theme, bars: &[SurfaceConfig]) -> Div {
    let mut screen = desktop(theme, LAYOUT_PICTURE);
    // A bar at a side stands between those above and below it.
    let (above, below) = taken(bars);
    for bar in bars {
        let thick = px(bar.thickness * SCALE);
        let edge = aligned(div().absolute().flex(), bar.align);
        let edge = match bar.edge {
            ScreenEdge::Top => edge.top_0().left_0().right_0().h(thick),
            ScreenEdge::Bottom => edge.bottom_0().left_0().right_0().h(thick),
            ScreenEdge::Left => edge.left_0().top(above).bottom(below).w(thick).flex_col(),
            ScreenEdge::Right => edge.right_0().top(above).bottom(below).w(thick).flex_col(),
        };
        screen = screen.child(edge.child(strip(theme, bar)));
    }
    screen
}

/// The bar itself, with what stands at its start, middle and end. One
/// that hides is seen through.
fn strip(theme: &Theme, bar: &SurfaceConfig) -> Div {
    let upright = matches!(bar.edge, ScreenEdge::Left | ScreenEdge::Right);
    let solid = bar.floating == Some(false);
    let ink = match solid {
        true => theme.colors.on_surface_variant,
        false => theme.colors.surface_container,
    };
    let slot = |widgets: &[WidgetSpec]| {
        let marks = widgets.iter().take(MOST_MARKS);
        let slot = div().flex_none().flex().items_center().gap(px(2.));
        let slot = if upright { slot.flex_col() } else { slot };
        slot.children(marks.map(|widget| mark(theme, widget, ink, upright)))
    };
    let strip = div()
        .p(px(2.))
        .flex()
        .items_center()
        .justify_between()
        .opacity(if bar.hide.hides() { HIDDEN } else { 1. })
        .children([&bar.start, &bar.center, &bar.end].map(|widgets| slot(widgets)));
    let strip = match upright {
        true => strip.w_full().h(gpui::relative(bar.length)).flex_col(),
        false => strip.h_full().w(gpui::relative(bar.length)),
    };
    match solid {
        true => strip.rounded(px(2.)).bg(theme.colors.surface_container),
        false => strip,
    }
}

/// The most widgets of a slot that are drawn.
const MOST_MARKS: usize = 3;
/// How much is seen of a bar that hides.
const HIDDEN: f32 = 0.5;

/// A widget in the picture of a bar: a dot, or a row of applications.
fn mark(theme: &Theme, widget: &WidgetSpec, ink: Hsla, upright: bool) -> Div {
    if widget.widget != APPLICATIONS {
        return block(px(8.), px(5.), px(3.), ink);
    }
    let icons = [
        theme.colors.primary,
        theme.colors.on_surface_variant,
        theme.colors.tertiary,
    ];
    let dock = { div().flex_none().p(px(2.)).flex().gap(px(2.)) }
        .rounded(px(3.))
        .bg(theme.colors.surface_container)
        .children(icons.map(|color| block(px(6.), px(6.), px(2.), color)));
    if upright { dock.flex_col() } else { dock }
}

/// `edge` with what it holds where `align` says along it.
fn aligned(edge: Div, align: SpanAlign) -> Div {
    match align {
        SpanAlign::Start => edge.justify_start(),
        SpanAlign::Center => edge.justify_center(),
        SpanAlign::End => edge.justify_end(),
    }
}
