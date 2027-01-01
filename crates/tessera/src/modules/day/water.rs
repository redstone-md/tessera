// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `water`: a heart that fills with every cup drunk today. A
//! click on the heart is a cup more.

use gpui::{
    Bounds, Context, Hsla, InteractiveElement, IntoElement, ParentElement, PathBuilder, Pixels,
    Render, StatefulInteractiveElement, Styled, Subscription, Window, canvas, div, point, px,
};

use super::parts::{ICON_ADD, ICON_LESS, today};
use super::store::Day;
use crate::i18n::Language;
use crate::modules::clock::follow_minutes;
use crate::motion::Spring;
use crate::theme::Theme;
use crate::ui::{STRONG, round_button};

/// How many points the outline of the heart has on each side.
const POINTS: usize = 48;

/// How high the waves of the water are, and how many there are across, on
/// a heart that is 4 wide and 4 high.
const WAVE: f32 = 0.09;
const WAVES: f32 = 2.;

pub(super) struct WaterHeart {
    level: Spring,
    _changes: Subscription,
}

impl WaterHeart {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        // For the day to change at midnight.
        follow_minutes(cx);
        Self {
            level: Spring::new(cx.global::<Theme>().motion.effects, 0.),
            _changes: Day::follow(cx),
        }
    }
}

/// The upper and the lower side of a heart at `x` from -2 to 2; it reaches
/// from 1 at its top down to -3.
fn heart(x: f32) -> (f32, f32) {
    let x = x.abs().min(2.);
    let above = (1. - (x - 1.).powi(2)).max(0.).sqrt();
    let below = -3. * (1. - (x / 2.).sqrt()).max(0.).sqrt();
    (above, below)
}

/// Fills the heart in `bounds` up to `level` of its height, with waves
/// where it is neither empty nor full.
fn paint(bounds: Bounds<Pixels>, level: f32, color: Hsla, window: &mut Window) {
    if level <= 0. {
        return;
    }
    let unit = bounds.size.width.min(bounds.size.height) / 4.;
    let middle = bounds.center();
    let at = |x: f32, y: f32| point(middle.x + unit * x, middle.y - unit * (y + 1.));
    let surface = |x: f32| match level < 1. {
        true => -3. + 4. * level + WAVE * (x * WAVES * std::f32::consts::FRAC_PI_2).sin(),
        false => f32::MAX,
    };
    let side = |index: usize| -2. + 4. * index as f32 / POINTS as f32;
    // Where the water does not reach, its surface lies on the lower side.
    let top = |x: f32| {
        let (above, below) = heart(x);
        surface(x).min(above).max(below)
    };
    let mut path = PathBuilder::fill();
    path.move_to(at(-2., top(-2.)));
    for index in 1..=POINTS {
        path.line_to(at(side(index), top(side(index))));
    }
    for index in (0..POINTS).rev() {
        path.line_to(at(side(index), heart(side(index)).1));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

impl Render for WaterHeart {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let (cups, goal) = Day::now(cx).cups(today());
        self.level.animate_to((cups as f32 / goal as f32).min(1.));
        let level = self.level.value(window).clamp(0., 1.);
        let drawn = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                paint(bounds, 1., colors.surface_container_highest, window);
                paint(bounds, level, colors.primary, window);
            },
        );
        let step = |id: &'static str, glyph: &'static str, cups: u32| {
            round_button(id, &theme, glyph, colors.on_surface_variant).on_click(move |_, _, cx| {
                Day::change(cx, |file| file.set_cups(today(), cups, goal));
            })
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(theme.spacing.medium)
            .child(
                div()
                    .id("water-heart")
                    .flex_none()
                    .h_full()
                    .max_h(px(110.))
                    .w(px(96.))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        Day::change(cx, |file| file.set_cups(today(), cups + 1, goal));
                    })
                    .child(drawn.size_full()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.tiny)
                    .child(
                        div()
                            .text_size(theme.typography.headline_small())
                            .font_weight(STRONG)
                            .child(format!("{cups} / {goal}")),
                    )
                    .child(
                        div()
                            .text_color(colors.on_surface_variant)
                            .child(language.say("Cups of water today")),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(theme.spacing.tiny)
                            .child(step("water-less", ICON_LESS, cups.saturating_sub(1)))
                            .child(step("water-more", ICON_ADD, cups + 1)),
                    ),
            )
    }
}
