// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The button of the launcher in a dock of glass: a tile as large as the
//! icons beside it, with a small grid of applications on it.

use gpui::{
    Div, Hsla, ParentElement, Pixels, Styled, div, linear_color_stop, linear_gradient, rgb,
};

/// How many applications are in a row of the grid, and their colors.
const ACROSS: usize = 3;
const COLORS: [u32; 9] = [
    0xff5f57, 0xfebc2e, 0x28c840, 0x2f9bff, 0xa76bf3, 0xff7eb6, 0x35c8c1, 0xff9f43, 0x7d8596,
];

/// The side of the tile, the curve of its corners, and the side and the
/// curve of an application on it, each in parts of the icon.
const TILE: f32 = 0.84;
const CURVE: f32 = 0.2;
const APP: f32 = 0.15;
const APP_CURVE: f32 = 0.04;

/// The tile for an icon `size` large.
pub(super) fn apps_tile(size: Pixels) -> Div {
    let color = |color: u32| Hsla::from(rgb(color));
    let app = |index: usize| {
        div()
            .size(size * APP)
            .rounded(size * APP_CURVE)
            .bg(color(COLORS[index]))
    };
    let gap = size * 0.06;
    let row = |row: usize| {
        let apps = (0..ACROSS).map(|column| app(row * ACROSS + column));
        div().flex().gap(gap).children(apps)
    };
    div()
        .size(size * TILE)
        .rounded(size * CURVE)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(gap)
        .bg(linear_gradient(
            180.,
            linear_color_stop(color(0xffffff), 0.),
            linear_color_stop(color(0xdfe3ea), 1.),
        ))
        .children((0..ACROSS).map(row))
}
