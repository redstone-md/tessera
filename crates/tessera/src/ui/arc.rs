// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A part of a ring, as a meter shows its level with.

use std::f32::consts::TAU;

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Window, fill, point, size};

/// How many straight pieces a whole ring is drawn with.
const PIECES: f32 = 96.;

/// Paints the first `share` of a ring in `bounds`, from its top, with round
/// ends; its line is `line` wide, in parts of the ring.
pub fn paint_arc(bounds: Bounds<Pixels>, line: f32, share: f32, color: Hsla, window: &mut Window) {
    let across = bounds.size.width.min(bounds.size.height);
    let (middle, width) = (bounds.center(), across * line);
    let radius = (across - width) / 2.;
    let at = |turn: f32| {
        let (sine, cosine) = (turn * TAU).sin_cos();
        point(middle.x + radius * sine, middle.y - radius * cosine)
    };
    if share <= 0. {
        return;
    }
    let pieces = (share * PIECES).ceil().max(1.);
    let mut arc = PathBuilder::stroke(width);
    arc.move_to(at(0.));
    for piece in 1..=pieces as usize {
        arc.line_to(at(share * piece as f32 / pieces));
    }
    if let Ok(path) = arc.build() {
        window.paint_path(path, color);
    }
    for end in [at(0.), at(share)] {
        let corner = point(end.x - width / 2., end.y - width / 2.);
        let cap = Bounds::new(corner, size(width, width));
        window.paint_quad(fill(cap, color).corner_radii(width / 2.));
    }
}
