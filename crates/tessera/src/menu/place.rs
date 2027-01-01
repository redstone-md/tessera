// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Where the windows of menus stand, in physical pixels.

use crate::platform::{ScreenEdge, ScreenRect};
use crate::popup::{MARGIN, PopupAnchor};

/// How far a further list lies over the menu it belongs to, in logical
/// pixels.
const OVERLAP: f32 = 4.;

/// A panel of a menu: its size in logical pixels.
pub(super) type Extent = (f32, f32);

/// The frame of a window whose panel has its corner at `left` and `top`.
fn around(left: i32, top: i32, (width, height): Extent, scale: f32) -> ScreenRect {
    let physical = |length: f32| (length * scale).round() as i32;
    let margin = physical(MARGIN);
    ScreenRect {
        left: left - margin,
        top: top - margin,
        right: left + physical(width) + margin,
        bottom: top + physical(height) + margin,
    }
}

/// `top`, moved up as far as what is `height` high needs to stay above the
/// bottom of `screen`, though not past its top.
fn kept(top: i32, height: i32, screen: ScreenRect) -> i32 {
    top.min(screen.bottom - height).max(screen.top)
}

/// The frame of the window of a menu that opens at `anchor`. One that hangs
/// from a point has its corner there: the left one, or the right one where
/// the display ends before its other side.
pub(super) fn at_anchor(anchor: &PopupAnchor, extent: Extent) -> ScreenRect {
    if !anchor.is_point() {
        return anchor.frame(extent.0, extent.1);
    }
    let physical = |length: f32| (length * anchor.scale).round() as i32;
    let (width, height) = (physical(extent.0), physical(extent.1));
    let screen = anchor.screen;
    let left = match anchor.x + width <= screen.right {
        true => anchor.x,
        false => (anchor.x - width).max(screen.left),
    };
    let top = match anchor.edge {
        ScreenEdge::Bottom => anchor.surface.top - height,
        _ => anchor.surface.bottom,
    };
    around(left, kept(top, height, screen), extent, anchor.scale)
}

/// The frame of the window of a further list: beside `panel`, the panel of
/// the menu it belongs to, with its first line, which is `padding` below
/// its top, beside the line at `row`. It is on the right where the display
/// has the room.
pub(super) fn beside(
    panel: ScreenRect,
    row: i32,
    padding: f32,
    extent: Extent,
    screen: ScreenRect,
    scale: f32,
) -> ScreenRect {
    let physical = |length: f32| (length * scale).round() as i32;
    let (width, height) = (physical(extent.0), physical(extent.1));
    let over = physical(OVERLAP);
    let right = panel.right - over;
    let left = match right + width <= screen.right {
        true => right,
        false => (panel.left + over - width).max(screen.left),
    };
    let top = kept(row - physical(padding), height, screen);
    around(left, top, extent, scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: ScreenRect = ScreenRect {
        left: 0,
        top: 0,
        right: 1000,
        bottom: 800,
    };

    /// The panel within the frame of its window.
    fn panel(frame: ScreenRect) -> [i32; 4] {
        let margin = MARGIN as i32;
        [
            frame.left + margin,
            frame.top + margin,
            frame.right - margin,
            frame.bottom - margin,
        ]
    }

    fn at(x: i32, y: i32) -> [i32; 4] {
        let point = ScreenRect {
            left: x,
            top: y,
            right: x,
            bottom: y,
        };
        let anchor = PopupAnchor::new(point, ScreenEdge::Top, x, SCREEN, 1., None, None);
        panel(at_anchor(&anchor.at_its_start(), (200., 300.)))
    }

    #[test]
    fn a_menu_has_its_corner_at_the_pointer_and_stays_on_the_display() {
        assert_eq!(at(100, 100), [100, 100, 300, 400]);
        assert_eq!(at(900, 100), [700, 100, 900, 400]);
        assert_eq!(at(100, 700), [100, 500, 300, 800]);
    }

    #[test]
    fn a_further_list_is_on_the_side_that_has_room() {
        let menu = |left: i32| ScreenRect {
            left,
            top: 100,
            right: left + 200,
            bottom: 400,
        };
        let list = |left| panel(beside(menu(left), 150, 5., (200., 100.), SCREEN, 1.));
        assert_eq!(list(100), [296, 145, 496, 245]);
        assert_eq!(list(700), [504, 145, 704, 245]);
    }
}
