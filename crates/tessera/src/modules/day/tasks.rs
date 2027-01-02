// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `tasks`: what is to be done today, each with a circle that
//! marks it as done. With `write = true`, for a popup, it has a field for
//! new ones.

use chrono::NaiveDate;
use gpui::{
    AnyElement, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, StatefulInteractiveElement, Styled, Subscription, Window, div, prelude::FluentBuilder,
    px,
};

use super::file::Task;
use super::parts::{ICON_CHECK, ICON_REMOVE, empty, field, focus_once, pencil, take, today};
use super::store::Day;
use crate::field::TextField;
use crate::i18n::Language;
use crate::modules::clock::{capital, follow_minutes};
use crate::theme::Theme;
use crate::ui::{STRONG, one_line, round_button};

/// How high the row of a task is at least.
const ROW: f32 = 28.;

pub(super) struct Tasks {
    field: Option<Entity<TextField>>,
    /// How many tasks there is room for at least, where the height is that
    /// of what is held, as in a popup.
    rows: usize,
    focused: bool,
    _changes: Subscription,
}

impl Tasks {
    pub(super) fn new(writes: bool, rows: usize, cx: &mut Context<Self>) -> Self {
        // For the day to change at midnight.
        follow_minutes(cx);
        Self {
            field: writes.then(|| field("Add a task for today", cx)),
            rows,
            focused: false,
            _changes: Day::follow(cx),
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if let Some(field) = self
            .field
            .as_ref()
            .filter(|_| event.keystroke.key == "enter")
        {
            let text = take(field, cx);
            Day::change(cx, |file| file.add_task(&text, today()));
        }
    }
}

/// The circle that says whether the task at `index` is done, and changes
/// it with a click.
pub(super) fn check(theme: &Theme, index: usize, done: bool) -> AnyElement {
    let colors = theme.colors;
    let circle = div()
        .id(("task-done", index))
        .size(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.shape.full)
        .border_1()
        .border_color(if done { colors.primary } else { colors.outline })
        .text_size(px(10.))
        .font_family(theme.typography.icon_family)
        .cursor_pointer();
    let circle = match done {
        true => { circle.bg(colors.primary).text_color(colors.on_primary) }.child(ICON_CHECK),
        false => circle,
    };
    circle
        .on_click(move |_, _, cx| {
            Day::change(cx, |file| {
                if let Some(task) = file.tasks.get_mut(index) {
                    task.done = !task.done;
                }
            });
        })
        .into_any_element()
}

/// A button that takes the task at `index` away.
pub(super) fn remove(theme: &Theme, index: usize) -> AnyElement {
    let color = theme.colors.on_surface_variant;
    round_button(("task-remove", index), theme, ICON_REMOVE, color)
        .on_click(move |_, _, cx| {
            Day::change(cx, |file| {
                if index < file.tasks.len() {
                    file.tasks.remove(index);
                }
            });
        })
        .into_any_element()
}

fn row(theme: &Theme, index: usize, task: &Task, removes: bool) -> AnyElement {
    let color = match task.done {
        true => theme.colors.on_surface_variant,
        false => theme.colors.on_surface,
    };
    let text = div().flex_1().min_w_0().text_color(color);
    let text = if task.done { text.line_through() } else { text };
    div()
        .flex_none()
        .min_h(px(ROW))
        .flex()
        .items_center()
        .gap(theme.spacing.small)
        .child(check(theme, index, task.done))
        .child(text.child(one_line(task.text.clone())))
        .children(removes.then(|| remove(theme, index)))
        .into_any_element()
}

/// The day over the tasks, and how many of them are done.
fn head(theme: &Theme, language: Language, day: NaiveDate, count: (usize, usize)) -> AnyElement {
    let date = language.moment(day.and_time(chrono::NaiveTime::MIN), "%A, %-d %B");
    let (done, all) = count;
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(theme.spacing.small)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(STRONG)
                .child(one_line(capital(&date))),
        )
        .children((all > 0).then(|| {
            div()
                .text_color(theme.colors.on_surface_variant)
                .child(format!("{done}/{all}"))
        }))
        .child(pencil(theme, "planner"))
        .into_any_element()
}

impl Render for Tasks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        if let Some(field) = self.field.clone() {
            focus_once(&mut self.focused, &field, window, cx);
        }
        let file = Day::now(cx);
        let mut tasks: Vec<_> = file.tasks_of(today()).collect();
        let done = tasks.iter().filter(|(_, task)| task.done).count();
        // What is left to do comes first.
        tasks.sort_by_key(|(_, task)| task.done);
        let none = tasks.is_empty();
        div()
            .map(|whole| match self.rows {
                0 => whole.size_full().min_h_0(),
                _ => whole.w_full().flex_none(),
            })
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .child(head(&theme, language, today(), (done, tasks.len())))
            .children(
                self.field
                    .clone()
                    .map(|field| div().flex_none().child(field)),
            )
            .children(none.then(|| empty(&theme, cx, "Nothing is planned for today")))
            .child(
                div()
                    .id("tasks")
                    .map(|list| match self.rows {
                        0 => list.flex_1().min_h_0(),
                        rows => list.flex_none().h(px(ROW * rows.min(tasks.len()) as f32)),
                    })
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(
                        { tasks.iter() }
                            .map(|(index, task)| row(&theme, *index, task, self.field.is_some())),
                    ),
            )
    }
}
