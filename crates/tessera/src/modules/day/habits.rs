// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `habits`: the days of this week beside each habit, a heart
//! for every day it was kept on.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use super::file::{monday_of, week_from};
use super::parts::{empty, head, today};
use super::store::Day;
use crate::i18n::Language;
use crate::modules::clock::follow_minutes;
use crate::theme::Theme;
use crate::ui::{DISABLED_OPACITY, one_line};

const HEART: &str = "\u{eb51}";
const HEART_FULL: &str = "\u{eb52}";

/// The room of one day.
const DAY: Pixels = px(26.);

pub(super) struct Habits {
    _changes: Subscription,
}

impl Habits {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        // For the day to change at midnight.
        follow_minutes(cx);
        Self {
            _changes: Day::follow(cx),
        }
    }
}

impl Render for Habits {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let colors = theme.colors;
        let language = Language::of(cx);
        let (today, file) = (today(), Day::now(cx));
        let week = week_from(monday_of(today));
        let cell = || div().w(DAY).flex_none().flex().justify_center();
        let days = week.map(|day| {
            let color = match day == today {
                true => colors.primary,
                false => colors.on_surface_variant,
            };
            cell()
                .text_color(color)
                .text_size(theme.typography.label_small())
                .child(language.weekday(chrono::Datelike::weekday(&day)))
        });
        let line = || div().flex_none().h(DAY).flex().items_center();
        let heart = |habit: usize, at: usize, kept: bool| -> AnyElement {
            let (day, color) = (week[at], if kept { colors.primary } else { colors.outline });
            let mark = cell()
                .id(("habit", habit * week.len() + at))
                .font_family(theme.typography.icon_family)
                .text_size(px(16.))
                .text_color(color)
                .child(if kept { HEART_FULL } else { HEART });
            // A day that has not come cannot have been kept.
            if day > today {
                return mark.opacity(DISABLED_OPACITY).into_any_element();
            }
            mark.cursor_pointer()
                .on_click(move |_, _, cx| Day::change(cx, |file| file.flip_habit(habit, day)))
                .into_any_element()
        };
        let rows = file.habits.iter().enumerate().map(|(index, habit)| {
            line()
                .child(div().flex_1().min_w_0().child(one_line(habit.name.clone())))
                .children(
                    (0..week.len()).map(|at| heart(index, at, habit.kept.contains(&week[at]))),
                )
        });
        let body = div().id("habits").flex_1().min_h_0().overflow_y_scroll();
        let body = match file.habits.is_empty() {
            true => body.child(empty(&theme, cx, "Write down a habit to keep")),
            false => body
                .child(line().child(div().flex_1()).children(days))
                .children(rows),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .child(head(&theme, language.say("This week")))
            .child(body)
    }
}
