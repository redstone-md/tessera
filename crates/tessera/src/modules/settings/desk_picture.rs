// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The cards of the desktop in the pictures the settings show: each where
//! it lies on a display, with a sketch of what it holds.

use gpui::{Div, Hsla, ParentElement, Pixels, Styled, div, px, relative, white};

use super::pictures::block;
use crate::desk::CardConfig;
use crate::platform::ScreenRect;
use crate::popup::MARGIN;
use crate::theme::Theme;
use crate::ui::STRONG;

/// The room a display leaves to its cards, as the pictures have it.
const ROOM: ScreenRect = ScreenRect {
    left: 0,
    top: 0,
    right: 1366,
    bottom: 700,
};

/// Lays `cards` on the desktop `screen`, above `top` and beside nothing
/// but `bottom` of it, which the bars take.
pub(super) fn with_cards(
    screen: Div,
    theme: &Theme,
    cards: &[CardConfig],
    (top, bottom): (Pixels, Pixels),
) -> Div {
    let share = |length: i32, whole: i32| relative(length as f32 / whole as f32);
    let (wide, high) = (ROOM.right - ROOM.left, ROOM.bottom - ROOM.top);
    let margin = MARGIN as i32;
    let cards = cards.iter().map(|card| {
        // The window reaches a margin beyond the panel.
        let frame = card.frame(ROOM, 1.);
        let (left, right) = (frame.left + margin, frame.right - margin);
        let (above, below) = (frame.top + margin, frame.bottom - margin);
        let place = div()
            .absolute()
            .left(share(left, wide))
            .top(share(above, high))
            .w(share(right - left, wide))
            .h(share(below - above, high))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden();
        let place = match card.panel {
            true => { place.rounded(theme.shape.large / 5.) }.bg(theme.colors.surface_container),
            false => place,
        };
        place.children(card.content.first().map(|widget| {
            let ink = match card.panel {
                true => theme.colors.on_surface,
                false => white(),
            };
            sketch(theme, &widget.widget, ink)
        }))
    });
    let room = div().absolute().left_0().right_0().top(top).bottom(bottom);
    screen.child(room.children(cards))
}

/// The widget `name` from afar on a small panel.
pub(super) fn widget_picture(theme: &Theme, name: &str) -> Div {
    div()
        .w(relative(0.62))
        .h(relative(0.66))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(theme.shape.large / 4.)
        .bg(theme.colors.surface_container)
        .child(sketch(theme, name, theme.colors.on_surface))
}

/// What the widget `name` looks like from afar, its text in `ink`.
fn sketch(theme: &Theme, name: &str, ink: Hsla) -> Div {
    let colors = theme.colors;
    let row = |gap: f32| div().flex().items_center().gap(px(gap));
    let dot = |across: f32, color: Hsla| block(px(across), px(across), px(across), color);
    match name {
        "large-clock" => div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(10.))
                    .line_height(relative(1.))
                    .font_weight(STRONG)
                    .text_color(ink)
                    .child("10:09"),
            )
            .child(block(px(16.), px(2.), px(1.), ink)),
        "analog-clock" => dot(13., colors.surface_container_highest)
            .flex()
            .items_center()
            .justify_center()
            .child(dot(4., colors.primary)),
        "dot-clock" => { div().flex().flex_col().gap(px(2.)) }.children((0..3).map(|line| {
            row(2.).children((0..9).map(move |at| {
                let lit = (at + line) % 4 != 1;
                dot(2., if lit { ink } else { ink.opacity(0.25) })
            }))
        })),
        "now-playing" => row(4.)
            .child(block(px(14.), px(14.), px(3.), colors.primary))
            .child(
                { div().flex().flex_col().gap(px(3.)) }
                    .child(block(px(18.), px(3.), px(1.), ink))
                    .child(block(px(12.), px(2.), px(1.), colors.on_surface_variant)),
            ),
        "tasks" | "habits" => { div().flex().flex_col().gap(px(3.)) }.children((0..3).map(|at| {
            let color = if at == 0 {
                colors.primary
            } else {
                colors.outline
            };
            row(3.)
                .child(dot(4., color))
                .child(block(px(18.), px(2.), px(1.), ink))
        })),
        "water" => row(2.).children((0..5).map(|cup| {
            let color = if cup < 3 {
                colors.primary
            } else {
                colors.outline
            };
            block(px(4.), px(10.), px(1.), color)
        })),
        "moon" => dot(16., ink.opacity(0.25))
            .relative()
            .child(dot(12., ink).absolute().right_0().top(px(2.))),
        "photos" | "mood-board" => row(2.)
            .child(block(px(14.), px(18.), px(2.), colors.primary))
            .child(
                { div().flex().flex_col().gap(px(2.)) }
                    .child(block(px(10.), px(8.), px(2.), colors.tertiary))
                    .child(block(px(10.), px(8.), px(2.), colors.outline)),
            ),
        "timer" | "countdown" => div()
            .size(px(16.))
            .rounded(px(8.))
            .border_2()
            .border_color(colors.primary),
        "rings" => row(3.).children([colors.primary, colors.tertiary, colors.primary].map(
            |color| {
                { div().size(px(8.)).rounded(px(4.)) }
                    .border_2()
                    .border_color(color)
            },
        )),
        "calendar" => { div().flex().flex_col().gap(px(3.)) }.children((0..4).map(|week| {
            row(3.).children((0..6).map(move |day| {
                let today = week == 1 && day == 3;
                let color = if today {
                    colors.primary
                } else {
                    colors.outline
                };
                dot(3., color)
            }))
        })),
        _ => { div().flex().flex_col().gap(px(2.)) }
            .child(block(px(22.), px(3.), px(1.), ink))
            .child(block(px(14.), px(2.), px(1.), colors.on_surface_variant)),
    }
}
