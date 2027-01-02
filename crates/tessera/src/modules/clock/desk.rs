// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The clocks made for a card of the desktop: `large-clock`, the time in
//! large digits over the date, and `analog-clock`, a dial with hands.

use std::f32::consts::TAU;

use chrono::{Local, NaiveDateTime, Timelike};
use gpui::{
    Bounds, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Point,
    Render, Styled, Window, canvas, div, fill, point, px, relative, size, white,
};

use super::{follow_formats, follow_minutes};
use crate::i18n::Language;
use crate::theme::Theme;

/// How the time and the date are written unless the layout says.
pub(super) const TIME: &str = "%H:%M";
pub(super) const DATE: &str = "%A, %-d %B";

/// The height of the digits unless the layout says, and the size of the
/// date in parts of it.
pub(super) const DIGITS: f32 = 64.;
const DATE_SHARE: f32 = 0.24;

/// What sets a text off from the wallpaper it stands on: how far below it
/// its shadow lies, in parts of its size, and how dark that is.
const SHADOW_DROP: f32 = 0.03;
const SHADOW: f32 = 0.45;

/// How a large clock looks.
pub(super) struct Look {
    pub time: String,
    pub date: String,
    pub digits: Pixels,
    /// Whether it stands on the wallpaper rather than on a card: white,
    /// with a shadow.
    pub on_wallpaper: bool,
}

/// The time in large digits over the date.
pub(super) struct LargeClock(Look);

impl LargeClock {
    pub(super) fn new(look: Look, cx: &mut Context<Self>) -> Self {
        follow_formats(&[&look.time, &look.date], cx);
        Self(look)
    }

    fn text(&self, text: String, size: Pixels, color: Hsla) -> Div {
        let line =
            |color: Hsla| { div().text_color(color).whitespace_nowrap() }.child(text.clone());
        let shadow = self.0.on_wallpaper.then(|| {
            line(gpui::black().opacity(SHADOW))
                .absolute()
                .left_0()
                .top((size * SHADOW_DROP).max(px(1.)))
        });
        div()
            .relative()
            .text_size(size)
            .line_height(relative(1.15))
            .children(shadow)
            .child(line(color))
    }
}

impl Render for LargeClock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let now = Local::now().naive_local();
        let look = &self.0;
        let (time, date) = match look.on_wallpaper {
            true => (white(), white()),
            false => (theme.colors.on_surface, theme.colors.primary),
        };
        let small = (look.digits * DATE_SHARE).max(theme.typography.label_size);
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.text(
                capital(&language.moment(now, &look.time)),
                look.digits,
                time,
            ))
            .child(self.text(capital(&language.moment(now, &look.date)), small, date))
    }
}

/// `text` with a capital first letter: some languages write the days of
/// the week without one, which a line of its own begins with.
pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// A dial with an hour and a minute hand.
pub(super) struct AnalogClock;

impl AnalogClock {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        follow_minutes(cx);
        Self
    }
}

/// The turns, from 0 to 1, of the hour and the minute hand at `now`.
fn turns(now: NaiveDateTime) -> (f32, f32) {
    let minutes = now.minute() as f32 / 60.;
    (((now.hour() % 12) as f32 + minutes) / 12., minutes)
}

impl Render for AnalogClock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let turns = turns(Local::now().naive_local());
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| paint_dial(bounds, turns, &theme, window),
        )
        .size_full()
    }
}

/// The place `reach` away from `middle` after `turn` of a turn from the
/// top.
fn on_circle(middle: Point<Pixels>, reach: Pixels, turn: f32) -> Point<Pixels> {
    let (sine, cosine) = (turn * TAU).sin_cos();
    point(middle.x + reach * sine, middle.y - reach * cosine)
}

fn paint_dial(
    bounds: Bounds<Pixels>,
    (hour, minute): (f32, f32),
    theme: &Theme,
    window: &mut Window,
) {
    let colors = theme.colors;
    let middle = bounds.center();
    let radius = bounds.size.width.min(bounds.size.height) / 2.;
    let dot = |window: &mut Window, at: Point<Pixels>, across: Pixels, color: Hsla| {
        let corner = point(at.x - across / 2., at.y - across / 2.);
        let square = Bounds::new(corner, size(across, across));
        window.paint_quad(fill(square, color).corner_radii(across / 2.));
    };
    dot(
        window,
        middle,
        radius * 2.,
        colors.surface_container_highest,
    );
    for hour in 0..12 {
        let (across, color) = match hour % 3 {
            0 => (radius * 0.09, colors.on_surface),
            _ => (radius * 0.05, colors.on_surface_variant),
        };
        dot(
            window,
            on_circle(middle, radius * 0.84, hour as f32 / 12.),
            across,
            color,
        );
    }
    let hands = [
        (hour, 0.48, 0.11, colors.on_surface),
        (minute, 0.7, 0.07, colors.primary),
    ];
    for (turn, reach, width, color) in hands {
        let (end, width) = (on_circle(middle, radius * reach, turn), radius * width);
        let mut hand = PathBuilder::stroke(width);
        hand.move_to(middle);
        hand.line_to(end);
        if let Ok(path) = hand.build() {
            window.paint_path(path, color);
        }
        dot(window, middle, width, color);
        dot(window, end, width, color);
    }
    dot(window, middle, radius * 0.16, colors.primary);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hour_hand_moves_on_with_the_minutes() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
        assert_eq!(turns(day.and_hms_opt(15, 30, 0).unwrap()), (3.5 / 12., 0.5));
        assert_eq!(turns(day.and_hms_opt(12, 0, 0).unwrap()), (0., 0.));
    }
}
