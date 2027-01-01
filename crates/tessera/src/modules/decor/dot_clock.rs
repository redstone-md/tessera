// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `dot-clock`: the time in the dots of a display over the
//! date.

use chrono::Local;
use gpui::{
    AnyElement, Context, Div, Hsla, IntoElement, ParentElement, Pixels, Render, Styled, Window,
    black, div, px, white,
};

use crate::i18n::Language;
use crate::module::WidgetContext;
use crate::modules::clock::{capital, follow_minutes};
use crate::theme::Theme;
use crate::ui::dot_text;

/// How strong the shadow on the wallpaper is, and how far it lies.
const SHADOW: f32 = 0.35;
const SHIFT: Pixels = px(2.);

pub(super) struct DotClock {
    /// How the time is written; what is no digit, colon or dash is left out.
    format: String,
    date: String,
    height: f32,
    /// Whether it is white over a shadow, for the wallpaper itself.
    on_wallpaper: bool,
}

impl DotClock {
    pub(super) fn of(context: &WidgetContext) -> Self {
        let text = |key, usual: &str| context.text(key).unwrap_or(usual).to_owned();
        Self {
            format: text("format", "%H:%M"),
            date: text("date", "%A, %-d %B"),
            height: context.number("height").unwrap_or(64.).clamp(14., 240.) as f32,
            on_wallpaper: context.flag("on_wallpaper") == Some(true),
        }
    }

    /// What `drawn` draws in `ink`, over its shadow on the wallpaper.
    fn shaded(&self, ink: Hsla, drawn: impl Fn(Hsla) -> AnyElement) -> Div {
        let shadow = self.on_wallpaper.then(|| {
            let under = div().absolute().top(SHIFT).left(SHIFT);
            under.child(drawn(black().opacity(SHADOW)))
        });
        div().relative().children(shadow).child(drawn(ink))
    }

    pub(super) fn follow(self, cx: &mut Context<Self>) -> Self {
        follow_minutes(cx);
        self
    }
}

impl Render for DotClock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (now, language) = (Local::now().naive_local(), Language::of(cx));
        let time = language.moment(now, &self.format);
        let date = language.moment(now, &self.date);
        let (ink, quiet) = match self.on_wallpaper {
            true => (white(), white().opacity(0.9)),
            false => (theme.colors.on_surface, theme.colors.on_surface_variant),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap(theme.spacing.medium)
            .child(self.shaded(ink, |ink| {
                dot_text(&time, px(self.height), ink).into_any_element()
            }))
            .children((!date.is_empty()).then(|| {
                self.shaded(quiet, |ink| {
                    div()
                        .text_color(ink)
                        .child(capital(&date))
                        .into_any_element()
                })
            }))
    }
}
