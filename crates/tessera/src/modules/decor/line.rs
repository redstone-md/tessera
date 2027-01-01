// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `line-of-the-day`: one line, another every day, of those the
//! card names in `lines` or of Tessera's own.

use chrono::{Datelike, Local};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div};

use crate::i18n::Language;
use crate::modules::clock::follow_minutes;
use crate::theme::Theme;

const LINES: [&str; 12] = [
    "Begin with the smallest part.",
    "Slow is still moving.",
    "Leave room for a good surprise.",
    "Drink some water, then decide.",
    "Done today beats perfect someday.",
    "Look out of the window for a minute.",
    "One thing at a time, all the way.",
    "Rest is part of the work.",
    "Ask the question you keep avoiding.",
    "Tidy one corner and see what follows.",
    "Say thank you to someone today.",
    "Keep what helps and let the rest go.",
];

pub(super) struct LineOfTheDay {
    own: Vec<String>,
}

impl LineOfTheDay {
    pub(super) fn new(own: Vec<String>, cx: &mut Context<Self>) -> Self {
        follow_minutes(cx);
        Self { own }
    }
}

impl Render for LineOfTheDay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let day = Local::now().num_days_from_ce().unsigned_abs() as usize;
        let line = match self.own.is_empty() {
            true => Language::of(cx).say(LINES[day % LINES.len()]).to_owned(),
            false => self.own[day % self.own.len()].clone(),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(theme.spacing.medium)
            .child(
                div()
                    .flex_none()
                    .w(theme.spacing.tiny)
                    .h_full()
                    .rounded(theme.shape.full)
                    .bg(theme.colors.primary),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(theme.typography.title_medium())
                    .child(line),
            )
    }
}
