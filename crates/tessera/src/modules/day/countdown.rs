// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `countdown`: how many days are left until a day that is
//! waited for, in the dots of a display.

use gpui::{Context, IntoElement, ParentElement, Render, Styled, Subscription, Window, div, px};

use super::parts::{empty, head, today};
use super::store::Day;
use crate::i18n::Language;
use crate::modules::clock::follow_minutes;
use crate::theme::Theme;
use crate::ui::{STRONG, dot_text};

pub(super) struct Countdown {
    _changes: Subscription,
}

impl Countdown {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        // For the day to change at midnight.
        follow_minutes(cx);
        Self {
            _changes: Day::follow(cx),
        }
    }
}

impl Render for Countdown {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let frame = div().size_full().flex().flex_col().justify_between();
        let Some(awaited) = Day::now(cx).awaited else {
            return frame
                .child(head(&theme, language.say("Countdown")))
                .child(empty(&theme, cx, "Choose a day to count down to"));
        };
        let left = (awaited.day - today()).num_days();
        let date = awaited.day.and_time(chrono::NaiveTime::MIN);
        let date = language.moment(date, "%-d %B %Y");
        let counted = match left {
            0 => div().font_weight(STRONG).child(language.say("Today")),
            _ => div()
                .flex()
                .items_end()
                .gap(theme.spacing.small)
                .child(dot_text(
                    &left.unsigned_abs().to_string(),
                    px(44.),
                    colors.primary,
                ))
                .child(div().child(match left > 0 {
                    true => language.days(left.unsigned_abs()).to_owned(),
                    false => format!(
                        "{} {}",
                        language.days(left.unsigned_abs()),
                        language.say("ago")
                    ),
                })),
        };
        let note = div().text_color(colors.on_surface_variant).child(date);
        frame
            .child(head(&theme, awaited.title))
            .child(counted)
            .child(note)
    }
}
