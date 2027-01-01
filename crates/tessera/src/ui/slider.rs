// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A track with a handle that sets a share, from 0 to 1, by a drag, a
//! click or the wheel.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, BoxShadow, Context, Div, Hsla, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, ScrollDelta,
    ScrollWheelEvent, Stateful, Styled, Window, black, canvas, div, hsla, point,
    prelude::FluentBuilder, px, relative, white,
};

use crate::motion::Spring;
use crate::theme::{Controls, Theme};

/// The part of the range one notch of the mouse wheel moves the share.
const WHEEL_STEP: f32 = 0.02;

/// The share for a pointer at `x`, on a track that starts at `left` and is
/// `width` wide, with `inset` at each end taken by half the handle.
fn share_at(x: f32, left: f32, width: f32, inset: f32) -> f32 {
    let travel = width - inset * 2.;
    if travel <= 0. {
        return 0.;
    }
    ((x - left - inset) / travel).clamp(0., 1.)
}

/// What a view keeps for a slider it shows.
pub struct Slider {
    /// The share as drawn; it follows the real one.
    shown: Spring,
    dragging: bool,
    /// Drawn in the colors of what is switched off.
    dimmed: bool,
    /// Whether the wheel over the track turns the share.
    wheel: bool,
    /// Whether it shows a level, which macOS draws without a knob.
    level: bool,
    /// Where the track was painted last, in window coordinates.
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Slider {
    /// A slider that starts at `share`.
    pub fn new(theme: &Theme, share: f32) -> Self {
        Self {
            shown: Spring::new(theme.motion.effects, share),
            dragging: false,
            dimmed: false,
            wheel: true,
            level: false,
            bounds: Rc::default(),
        }
    }

    /// Leaves the wheel to the list the slider is a row of, as most of
    /// the list would otherwise change values in place of scrolling.
    pub fn in_list(mut self) -> Self {
        self.wheel = false;
        self
    }

    /// Makes it show a level, as that of the sound, rather than a choice.
    pub fn of_level(mut self) -> Self {
        self.level = true;
        self
    }

    /// Draws the slider in the colors of what is switched off, or in its
    /// own.
    pub fn dim(&mut self, dimmed: bool) {
        self.dimmed = dimmed;
    }

    /// The share under a pointer at `x` of the window.
    fn share_under(&self, x: Pixels, theme: &Theme) -> f32 {
        let track = self.bounds.get();
        let slider = theme.slider;
        let inset = match self.level && theme.controls == Controls::MacOs {
            // Without a knob the share ends under the pointer.
            true => 0.,
            false => f32::from(slider.handle_width) / 2. + f32::from(slider.handle_gap),
        };
        share_at(
            f32::from(x),
            f32::from(track.origin.x),
            f32::from(track.size.width),
            inset,
        )
    }

    /// The track, with the handle at `share`. `of` finds the slider in the
    /// view that shows it, and `set` is told every share the pointer asks
    /// for.
    pub fn track<V: 'static>(
        &mut self,
        id: &'static str,
        share: f32,
        window: &mut Window,
        cx: &mut Context<V>,
        of: fn(&mut V) -> &mut Self,
        set: fn(&mut V, f32, &mut Context<V>),
    ) -> Stateful<Div> {
        let theme = *cx.global::<Theme>();
        let slider = theme.slider;
        self.shown.animate_to(share);
        let shown = self.shown.value(window).clamp(0., 1.);
        let width = self.bounds.get().size.width;
        let travel = (width - slider.handle_width - slider.handle_gap * 2.).max(px(0.));
        let (active, inactive) = if self.dimmed {
            (theme.colors.outline, theme.colors.surface_container_highest)
        } else {
            (theme.colors.primary, theme.groove())
        };
        let follow = move |view: &mut V, x: Pixels, cx: &mut Context<V>| {
            let theme = *cx.global::<Theme>();
            let share = of(view).share_under(x, &theme);
            set(view, share, cx);
        };
        let parts = match theme.controls {
            Controls::Material => split_track(&theme, travel, shown, active, inactive),
            Controls::MacOs if self.level => level_track(&theme, shown, self.dimmed),
            _ => knobbed_track(&theme, travel, shown, active, inactive),
        };
        let painted = self.bounds.clone();
        div()
            .id(id)
            .flex_1()
            // Its parts have the width it had, which is not to hold it open.
            .min_w_0()
            .h(slider.height())
            .relative()
            .flex()
            .items_center()
            .gap(slider.handle_gap)
            .child(
                canvas(move |bounds, _, _| painted.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(parts)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                    of(view).dragging = true;
                    follow(view, event.position.x, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
                if !of(view).dragging {
                    return;
                }
                if event.pressed_button == Some(MouseButton::Left) {
                    follow(view, event.position.x, cx);
                } else {
                    of(view).dragging = false;
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |view, _, _, _| of(view).dragging = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(move |view, _, _, _| of(view).dragging = false),
            )
            .when(self.wheel, |track| {
                track.on_scroll_wheel(cx.listener(
                    move |view, event: &ScrollWheelEvent, window, cx| {
                        // The track may only have come under the pointer.
                        if window.is_wheel_scrolling() {
                            return;
                        }
                        let up = match event.delta {
                            ScrollDelta::Lines(lines) => lines.y,
                            ScrollDelta::Pixels(pixels) => f32::from(pixels.y),
                        };
                        if up != 0. {
                            // What the slider stands in is not to scroll as well.
                            cx.stop_propagation();
                            let share = (share + WHEEL_STEP * up.signum()).clamp(0., 1.);
                            set(view, share, cx);
                        }
                    },
                ))
            })
    }
}

/// A track in two parts with the handle between them, as Material 3 has it.
fn split_track(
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

/// A whole track with a knob on it: a white capsule for macOS, a ring
/// around a dot of the accent for Fluent.
/// How high the line of a level is on macOS.
const LEVEL: Pixels = px(8.);

/// The level of macOS: a thick line in the color of the text, with nothing
/// at the end of what is reached.
fn level_track(theme: &Theme, shown: f32, dimmed: bool) -> Vec<AnyElement> {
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

fn knobbed_track(
    theme: &Theme,
    travel: Pixels,
    shown: f32,
    active: Hsla,
    inactive: Hsla,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_track_maps_the_pointer_to_a_share() {
        assert_eq!(share_at(100., 100., 220., 10.), 0.);
        assert_eq!(share_at(110., 100., 220., 10.), 0.);
        assert_eq!(share_at(210., 100., 220., 10.), 0.5);
        assert_eq!(share_at(310., 100., 220., 10.), 1.);
        assert_eq!(share_at(900., 100., 220., 10.), 1.);
        assert_eq!(share_at(5., 100., 0., 10.), 0.);
    }
}
