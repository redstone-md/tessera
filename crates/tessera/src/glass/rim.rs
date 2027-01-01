// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The light along the edge of clear glass: bright at its top, weaker at
//! its bottom and faint at its sides.

use gpui::{
    Background, Bounds, Div, ParentElement, PathBuilder, Pixels, Styled, Window, canvas, div,
    linear_color_stop, linear_gradient, point, px, white,
};

/// How wide the light is.
const WIDTH: Pixels = px(1.);
/// How strong it is at the top, at the sides and at the bottom.
const TOP: f32 = 0.5;
const SIDES: f32 = 0.14;
const BOTTOM: f32 = 0.32;

/// The light along a panel with corners of `radius`, to be its last child.
pub fn rim_ring(radius: Pixels) -> Div {
    let light = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            // A gradient has two colors: the sides have that of one, and
            // each end has the rest of its light laid over them.
            let fade = |angle: f32, strength: f32| {
                linear_gradient(
                    angle,
                    linear_color_stop(white().opacity(strength), 0.),
                    linear_color_stop(white().opacity(0.), 0.6),
                )
            };
            stroke(bounds, radius, white().opacity(SIDES).into(), window);
            stroke(bounds, radius, fade(180., TOP - SIDES), window);
            stroke(bounds, radius, fade(0., BOTTOM - SIDES), window);
        },
    );
    let ring = div().absolute().top_0().left_0().size_full();
    ring.child(light.size_full())
}

/// A line of `color` along the inside of the edge of `bounds`.
fn stroke(bounds: Bounds<Pixels>, radius: Pixels, color: Background, window: &mut Window) {
    let bounds = bounds.inset(WIDTH / 2.);
    let most = bounds.size.width.min(bounds.size.height) / 2.;
    let radius = (radius - WIDTH / 2.).min(most);
    let (left, top) = (bounds.left(), bounds.top());
    let (right, bottom) = (bounds.right(), bounds.bottom());
    let corner = point(radius, radius);
    let mut path = PathBuilder::stroke(WIDTH);
    path.move_to(point(left + radius, top));
    for (straight, turned) in [
        (point(right - radius, top), point(right, top + radius)),
        (point(right, bottom - radius), point(right - radius, bottom)),
        (point(left + radius, bottom), point(left, bottom - radius)),
        (point(left, top + radius), point(left + radius, top)),
    ] {
        path.line_to(straight);
        path.arc_to(corner, px(0.), false, true, turned);
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
