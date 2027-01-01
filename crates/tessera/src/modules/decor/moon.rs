// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `moon`: the moon as it is lit now, the name of its phase
//! and the days until it is full.

use chrono::{DateTime, Duration, Utc};
use gpui::{
    Bounds, Context, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Render, Styled, Window,
    canvas, div, fill, point, px, size,
};

use crate::i18n::Language;
use crate::modules::clock::follow_minutes;
use crate::motion::mix;
use crate::theme::Theme;
use crate::ui::STRONG;

/// The dark plains of the moon: where each lies, of a disc that reaches
/// from -1 to 1, and how wide it is.
const PLAINS: [(f32, f32, f32); 6] = [
    (-0.35, -0.38, 0.30),
    (0.22, -0.42, 0.20),
    (0.42, -0.10, 0.24),
    (-0.50, 0.10, 0.26),
    (-0.18, 0.46, 0.14),
    (0.10, 0.12, 0.12),
];

/// How many lines the edge of the shadow is made of.
const STEPS: usize = 48;

pub(super) struct MoonCard {
    /// Whether it is seen from the southern half of the earth, where it is
    /// the other way round.
    south: bool,
}

impl MoonCard {
    pub(super) fn new(south: bool, cx: &mut Context<Self>) -> Self {
        follow_minutes(cx);
        Self { south }
    }
}

/// How far the moon is ahead of the sun, in degrees from 0, when it is
/// new, over 180, when it is full, to 360. After chapter 48 of Jean Meeus,
/// Astronomical Algorithms; it is right to a fraction of a degree.
fn elongation(at: DateTime<Utc>) -> f64 {
    // Centuries since noon of the first of January 2000.
    const EPOCH: f64 = 946_728_000.;
    let t = (at.timestamp() as f64 - EPOCH) / 86_400. / 36_525.;
    let apart = 297.850_192 + 445_267.111_403 * t;
    let sun = (357.529_109 + 35_999.050_291 * t).to_radians();
    let moon = (134.963_396 + 477_198.867_505 * t).to_radians();
    let d = apart.to_radians();
    let ahead = apart + 6.289 * moon.sin() - 2.100 * sun.sin()
        + 1.274 * (2. * d - moon).sin()
        + 0.658 * (2. * d).sin()
        + 0.214 * (2. * moon).sin()
        + 0.110 * d.sin();
    ahead.rem_euclid(360.)
}

/// When the moon is full next after `now`, to the hour.
fn next_full(now: DateTime<Utc>) -> DateTime<Utc> {
    // It is full at least once in thirty days.
    { (1..=30 * 24).map(|hours| now + Duration::hours(hours)) }
        .find(|&at| {
            let before = elongation(at - Duration::hours(1));
            before < 180. && elongation(at) >= 180.
        })
        .unwrap_or(now)
}

fn phase_name(ahead: f64) -> &'static str {
    const NAMES: [&str; 8] = [
        "New moon",
        "Waxing crescent",
        "First quarter",
        "Waxing gibbous",
        "Full moon",
        "Waning gibbous",
        "Last quarter",
        "Waning crescent",
    ];
    // A named moment holds for the day round it, in which the moon goes
    // about twelve degrees on.
    let quarter = (ahead / 90.).round();
    if (ahead - quarter * 90.).abs() <= 6. {
        return NAMES[quarter as usize % 4 * 2];
    }
    NAMES[(ahead / 90.) as usize % 4 * 2 + 1]
}

fn paint(
    bounds: Bounds<Pixels>,
    ahead: f32,
    south: bool,
    light: Hsla,
    dark: Hsla,
    window: &mut Window,
) {
    let radius = bounds.size.width.min(bounds.size.height) / 2.;
    let middle = bounds.center();
    let turn = if south { -1. } else { 1. };
    let at = |x: f32, y: f32| point(middle.x + radius * x * turn, middle.y + radius * y * turn);
    let disc = |x: f32, y: f32, radius: Pixels, color: Hsla| {
        let corner = at(x, y) - point(radius, radius);
        fill(Bounds::new(corner, size(radius * 2., radius * 2.)), color).corner_radii(radius)
    };
    window.paint_quad(disc(0., 0., radius, light));
    for (x, y, share) in PLAINS {
        window.paint_quad(disc(x, y, radius * share, mix(light, dark, 0.14)));
    }
    // The shadow lies between the edge of the disc on the unlit side and
    // the line the light ends at.
    let (waxing, line) = (ahead < 180., ahead.to_radians().cos());
    let side = if waxing { -1. } else { 1. };
    let height = |step: usize| -1. + 2. * step as f32 / STEPS as f32;
    let width = |y: f32| (1. - y * y).max(0.).sqrt();
    let mut path = PathBuilder::fill();
    path.move_to(at(0., -1.));
    for step in 1..=STEPS {
        let y = height(step);
        path.line_to(at(side * width(y), y));
    }
    for step in (0..STEPS).rev() {
        let y = height(step);
        path.line_to(at(-side * line * width(y), y));
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, dark);
    }
}

impl Render for MoonCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let (now, south) = (Utc::now(), self.south);
        let ahead = elongation(now);
        let light = gpui::rgb(0xe9e6dc).into();
        let dark = gpui::rgb(0x23252e).into();
        let drawn = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| paint(bounds, ahead as f32, south, light, dark, window),
        );
        let days = (next_full(now) - now).num_hours().div_euclid(24) as u64;
        let until = match days {
            0 => language.say("Full within a day").to_owned(),
            _ => format!("{} {days} {}", language.say("Full in"), language.days(days)),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(theme.spacing.medium)
            .child(drawn.size(px(84.)).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.tiny)
                    .child(
                        div()
                            .text_size(theme.typography.title_medium())
                            .font_weight(STRONG)
                            .child(language.say(phase_name(ahead))),
                    )
                    .child(div().text_color(colors.on_surface_variant).child(until)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn the_moon_is_new_at_an_eclipse_of_the_sun() {
        // The eclipse of the 8th of April 2024 was at its greatest at 18:17.
        let ahead = elongation(at("2024-04-08T18:20:00Z"));
        assert!(!(0.5..=359.5).contains(&ahead), "{ahead}");
        assert_eq!(phase_name(ahead), "New moon");
    }

    #[test]
    fn the_next_full_moon_is_found() {
        // It was full on the 21st of January 2000 at 04:40.
        let full = next_full(at("2000-01-06T18:14:00Z"));
        let off = (full - at("2000-01-21T04:40:00Z")).num_minutes().abs();
        assert!(off <= 90, "{full}");
        assert_eq!(
            phase_name(elongation(at("2000-01-12T00:00:00Z"))),
            "Waxing crescent"
        );
    }
}
