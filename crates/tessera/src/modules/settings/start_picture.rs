// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The picture the settings show of a Start menu: its panel on a small
//! desktop, with a sketch of each widget it holds.

use gpui::{Div, ParentElement, Pixels, Styled, div, px};

use super::pictures::{LAYOUT_PICTURE, block, desktop};
use crate::config::{PopupConfig, PopupPlace, WidgetSpec};
use crate::theme::Theme;

/// The side of a tile, a face or a button.
const MARK: Pixels = px(7.);
/// The height of a line of text, and the gap between two marks.
const TEXT: Pixels = px(3.);
const GAP: Pixels = px(4.);

/// A desktop with the Start menu `popup` open on it.
pub(super) fn start_picture(theme: &Theme, popup: &PopupConfig) -> Div {
    let column = |widgets: &[WidgetSpec]| {
        { div().flex_1().min_w_0().flex().flex_col().gap(GAP) }
            .children(widgets.iter().map(|widget| sketch(theme, widget)))
    };
    let two = !popup.side.is_empty();
    let panel = div()
        .p(px(6.))
        .flex()
        .gap(px(6.))
        .overflow_hidden()
        .rounded(theme.shape.large / 3.)
        .bg(theme.colors.surface_container)
        .child(column(&popup.content))
        .children(two.then(|| column(&popup.side)));
    let screen = desktop(theme, LAYOUT_PICTURE).flex().justify_center();
    match popup.place {
        PopupPlace::Surface | PopupPlace::Middle => {
            let start = block(px(20.), px(5.), px(2.), theme.colors.surface_container);
            let panel = panel.w(if two { px(96.) } else { px(72.) }).h(px(74.));
            screen
                .items_end()
                .flex_col()
                .items_center()
                .gap(px(3.))
                .pb(px(3.))
                .justify_end()
                .child(panel)
                .child(start)
        }
        PopupPlace::Center => screen
            .items_center()
            .child(panel.w(gpui::relative(0.8)).h(px(76.))),
        PopupPlace::Top | PopupPlace::Edge => screen.pt(px(12.)).child(panel.w(px(92.)).h(px(44.))),
    }
}

/// What `widget` of a Start menu looks like from afar.
fn sketch(theme: &Theme, widget: &WidgetSpec) -> Div {
    let colors = theme.colors;
    let option = |key: &str| widget.options.get(key).and_then(toml::Value::as_str);
    let stack = || div().flex().flex_col().gap(GAP);
    let field = || block(px(0.), px(7.), px(4.), colors.surface_container_highest).w_full();
    let text = |width: f32| block(px(width), TEXT, px(2.), colors.on_surface_variant);
    let row = |width: f32| {
        { div().flex().items_center().gap(GAP) }
            .child(block(px(5.), px(5.), px(2.), colors.primary))
            .child(text(width))
    };
    let rows =
        |count: usize| stack().children((0..count).map(|at| row(24. - (at % 3) as f32 * 5.)));
    let tiles = |lines: usize, side: Pixels| {
        let tones = [colors.primary, colors.tertiary, colors.on_surface_variant];
        let line = |line: usize| {
            let marks = (0..5).map(move |at| block(side, side, px(2.), tones[(at + line) % 3]));
            div().flex().justify_between().children(marks)
        };
        stack().children((0..lines).map(line))
    };
    match (widget.widget.as_str(), option("view")) {
        ("launcher", Some("home")) => stack()
            .child(field())
            .child(text(16.))
            .child(tiles(2, MARK))
            .child(text(22.))
            .child(row(26.)),
        ("launcher", Some("list")) => stack().child(field()).child(rows(6)),
        ("launcher", Some("categories")) => {
            let rail = stack().children([14., 10., 12., 9.].map(text));
            stack()
                .child(field())
                .child(div().flex().gap(px(8.)).child(rail).child(rows(5)))
        }
        ("launcher", _) if option("tiles") == Some("large") => {
            stack().child(field()).child(tiles(3, px(11.)))
        }
        ("launcher", _) => stack().child(field()).child(tiles(4, MARK)),
        ("runner", _) => stack().child(field()).child(rows(3)),
        ("profile", _) => div()
            .flex()
            .items_center()
            .gap(GAP)
            .child(block(px(12.), px(12.), px(6.), colors.primary))
            .child(text(16.)),
        ("places", _) => rows(4),
        _ => div(),
    }
}
