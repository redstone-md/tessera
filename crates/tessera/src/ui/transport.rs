// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The signs of a player as filled shapes: the icon font of Windows has
//! them in outline only.

use gpui::{
    Bounds, Canvas, Hsla, PathBuilder, Pixels, Point, Styled, Window, canvas, fill, point, px,
};

/// What a button of a player does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Previous,
    Play,
    Pause,
    Next,
}

impl Transport {
    /// How wide the sign is, in parts of its height.
    fn width(self) -> f32 {
        match self {
            Self::Play => 0.9,
            Self::Pause => 0.72,
            Self::Previous | Self::Next => 1.7,
        }
    }
}

/// The sign `sign`, `height` high, in `color`.
pub fn transport(sign: Transport, height: Pixels, color: Hsla) -> Canvas<()> {
    let painted = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| paint(sign, bounds, color, window),
    );
    painted.flex_none().h(height).w(height * sign.width())
}

fn paint(sign: Transport, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let (left, right) = (bounds.left(), bounds.right());
    let middle = bounds.center().x;
    match sign {
        Transport::Play => triangle(bounds, left, right, color, window),
        Transport::Next => {
            triangle(bounds, left, middle, color, window);
            triangle(bounds, middle, right, color, window);
        }
        Transport::Previous => {
            triangle(bounds, middle, left, color, window);
            triangle(bounds, right, middle, color, window);
        }
        Transport::Pause => {
            let wide = bounds.size.width * 0.36;
            for at in [left, right - wide] {
                let bar = Bounds::new(
                    point(at, bounds.top()),
                    gpui::size(wide, bounds.size.height),
                );
                window.paint_quad(fill(bar, color).corner_radii(wide * 0.3));
            }
        }
    }
}

/// A triangle as high as `bounds` from its side at `base` to its point at
/// `tip`, with round corners.
fn triangle(bounds: Bounds<Pixels>, base: Pixels, tip: Pixels, color: Hsla, window: &mut Window) {
    let corners = [
        point(base, bounds.top()),
        point(tip, bounds.center().y),
        point(base, bounds.bottom()),
    ];
    let round = bounds.size.height * 0.12;
    let toward = |from: Point<Pixels>, to: Point<Pixels>| {
        let (x, y) = (f32::from(to.x - from.x), f32::from(to.y - from.y));
        let share = f32::from(round) / x.hypot(y).max(1.);
        point(from.x + px(x * share), from.y + px(y * share))
    };
    let mut path = PathBuilder::fill();
    for (at, corner) in corners.into_iter().enumerate() {
        let (before, after) = (corners[(at + 2) % 3], corners[(at + 1) % 3]);
        match at {
            0 => path.move_to(toward(corner, before)),
            _ => path.line_to(toward(corner, before)),
        }
        path.curve_to(toward(corner, after), corner);
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
