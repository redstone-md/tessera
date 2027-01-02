// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `nixie-clock`: the time in tubes whose digits glow, as the
//! clocks of the sixties had them.

use chrono::Local;
use gpui::{
    BoxShadow, Context, Div, Hsla, IntoElement, ParentElement, Render, Styled, Window, black, div,
    hsla, linear_color_stop, linear_gradient, point, px, relative, white,
};

use crate::module::WidgetContext;
use crate::modules::clock::follow_formats;
use crate::theme::{Theme, parse_color};

/// The smallest and the highest a tube gets.
const LEAST: f32 = 40.;
const MOST: f32 = 260.;
const HEIGHT: f64 = 108.;

/// The sizes of the parts of a tube, in parts of its height.
const WIDE: f32 = 0.56;
const DIGIT: f32 = 0.66;
const FOOT: f32 = 0.1;

/// How strongly the digits behind show.
const BEHIND: f32 = 0.05;

/// The glow of neon.
fn neon() -> Hsla {
    hsla(0.066, 1., 0.6, 1.)
}

pub(super) struct NixieClock {
    height: f32,
    format: &'static str,
    glow: Hsla,
}

impl NixieClock {
    pub(super) fn new(context: &WidgetContext, cx: &mut Context<Self>) -> Self {
        let asked = |key: &str| context.flag(key).unwrap_or(false);
        let height = context.number("height").unwrap_or(HEIGHT) as f32;
        let color = context
            .text("color")
            .and_then(|text| parse_color(text).ok());
        let this = Self {
            height: height.clamp(LEAST, MOST),
            format: match (asked("twelve"), asked("seconds")) {
                (false, false) => "%H:%M",
                (false, true) => "%H:%M:%S",
                (true, false) => "%I:%M",
                (true, true) => "%I:%M:%S",
            },
            glow: color.unwrap_or_else(neon),
        };
        follow_formats(&[this.format], cx);
        this
    }

    /// A digit in the glass, before the one that is not lit.
    fn tube(&self, digit: char, theme: &Theme) -> Div {
        let high = self.height;
        let wide = high * WIDE;
        let line = |color: Hsla| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(high * DIGIT))
                .line_height(relative(1.))
                .text_color(color)
        };
        let glow = BoxShadow {
            color: self.glow.opacity(0.35),
            offset: point(px(0.), px(0.)),
            blur_radius: px(high * 0.28),
            spread_radius: px(-high * 0.06),
        };
        let glass = linear_gradient(
            90.,
            linear_color_stop(white().opacity(0.13), 0.),
            linear_color_stop(white().opacity(0.02), 1.),
        );
        let light = div()
            .absolute()
            .top(px(high * 0.28))
            .left(px(wide * 0.3))
            .w(px(wide * 0.4))
            .h(px(high * 0.4))
            .rounded_full()
            .shadow(vec![glow]);
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .relative()
                    .w(px(wide))
                    .h(px(high))
                    .overflow_hidden()
                    .rounded_t(px(wide / 2.))
                    .rounded_b(px(wide * 0.16))
                    .border_1()
                    .border_color(white().opacity(0.22))
                    .bg(black().opacity(0.5))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded_t(px(wide / 2.))
                            .rounded_b(px(wide * 0.16))
                            .bg(glass),
                    )
                    .child(light)
                    .child(line(white().opacity(BEHIND)).child("8"))
                    .child(line(self.glow.opacity(0.95)).child(digit.to_string())),
            )
            .child(
                div()
                    .w(px(wide * 0.84))
                    .h(px(high * FOOT))
                    .rounded_b(theme.shape.small)
                    .bg(hsla(0.07, 0.35, 0.2, 1.)),
            )
    }

    fn dots(&self) -> Div {
        let side = self.height * 0.07;
        let dot = || {
            div()
                .size(px(side))
                .rounded_full()
                .bg(self.glow)
                .shadow(vec![BoxShadow {
                    color: self.glow.opacity(0.7),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(side * 1.5),
                    spread_radius: px(0.),
                }])
        };
        let dots = div().flex().flex_col().gap(px(self.height * 0.16));
        dots.child(dot()).child(dot())
    }
}

impl Render for NixieClock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let time = Local::now().format(self.format).to_string();
        let signs = time.chars().map(|sign| match sign.is_ascii_digit() {
            true => self.tube(sign, &theme),
            false => self.dots(),
        });
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(self.height * 0.06))
            .children(signs)
    }
}
