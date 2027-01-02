// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The ruler of the widget `timer`: an hour in lines, with a mark at what is
//! left. A click starts a timer that ends there.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Bounds, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Styled, canvas, div, fill, point, px, size,
};

use super::view::TimerView;
use crate::theme::Theme;

pub(super) const WIDTH: f32 = 300.;
const HEIGHT: f32 = 26.;
/// How many lines there are at most.
const LINES: u64 = 60;

/// Where `minutes` stand, in parts of a ruler of `whole` minutes.
fn share(minutes: f32, whole: u64) -> f32 {
    (minutes / whole as f32).clamp(0., 1.)
}

/// The minutes a click at `share` asks for; at least one.
fn minutes_at(share: f32, whole: u64) -> u64 {
    ((share * whole as f32).round() as u64).clamp(1, whole)
}

/// The ruler of `whole` minutes with `left` marked on it, which `place` remembers the place
/// of.
pub(super) fn ruler(
    left: Duration,
    whole: u64,
    place: Rc<Cell<Bounds<Pixels>>>,
    theme: &Theme,
    cx: &mut Context<TimerView>,
) -> impl IntoElement + use<> {
    let colors = theme.colors;
    let mark = share(left.as_secs_f32() / 60., whole);
    let set = place.clone();
    let lines = canvas(
        move |bounds, _, _| set.set(bounds),
        move |bounds, (), window, _| {
            let mut line = |share: f32, width: f32, high: f32, color| {
                let high = bounds.size.height * high;
                let at = bounds.left() + bounds.size.width * share - px(width / 2.);
                let line = Bounds::new(point(at, bounds.bottom() - high), size(px(width), high));
                window.paint_quad(fill(line, color).corner_radii(px(width / 2.)));
            };
            let apart = whole.div_ceil(LINES) as usize;
            for minute in (0..=whole).step_by(apart) {
                let high = if minute % 10 == 0 { 0.6 } else { 0.34 };
                let at = share(minute as f32, whole);
                let color = match at <= mark && mark > 0. {
                    true => colors.primary,
                    false => colors.outline,
                };
                line(at, 1.5, high, color);
            }
            line(mark, 4., 1., colors.on_surface);
        },
    );
    let numbers = (0..=whole)
        .step_by(if whole > LINES { 30 } else { 10 })
        .map(|minute| {
            div()
                .absolute()
                .left(px(WIDTH * share(minute as f32, whole) - 12.))
                .w(px(24.))
                .text_center()
                .child(minute.to_string())
        });
    div()
        .id("timer-ruler")
        .w(px(WIDTH))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                let ruler = place.get();
                let share = (event.position.x - ruler.left()) / ruler.size.width.max(px(1.));
                this.start(minutes_at(share, whole), cx);
            }),
        )
        .child(lines.w_full().h(px(HEIGHT)))
        .child(
            div()
                .relative()
                .h(px(18.))
                .text_size(theme.typography.label_medium())
                .text_color(colors.on_surface_variant)
                .children(numbers),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_on_the_ruler_asks_for_whole_minutes() {
        assert_eq!(minutes_at(-0.2, 60), 1);
        assert_eq!(minutes_at(share(25., 60) + 0.004, 60), 25);
        assert_eq!(minutes_at(1.4, 90), 90);
    }
}
