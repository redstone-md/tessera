// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `planner`: the tasks of a week in a column for each day.
//! Tasks are dragged from one day to another.

mod card;

use chrono::{Datelike, Days, NaiveDate, NaiveTime};
use gpui::{
    AnyElement, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use super::file::{DayFile, monday_of, week_from};
use super::parts::{ICON_ADD, field, take, today};
use super::store::Day;
use crate::field::TextField;
use crate::i18n::Language;
use crate::icons::prepared;
use crate::modules::clock::capital;
use crate::pictures::Pictures;
use crate::popup::Popups;
use crate::theme::Theme;
use crate::ui::{STRONG, chip, one_line, panel_title, round_button};
use card::Carried;

const ICON_BACK: &str = "\u{e76b}";
const ICON_ON: &str = "\u{e76c}";

/// The most pixels the picture of a card has on a side.
const PICTURE: u32 = 400;

/// The most dots that count the tasks of a day.
const MOST_DOTS: usize = 10;

pub(super) struct Planner {
    monday: NaiveDate,
    /// The day a task is being written for.
    writing: Option<NaiveDate>,
    field: Entity<TextField>,
    pictures: Pictures,
    _changes: Subscription,
}

impl Planner {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            monday: monday_of(today()),
            writing: None,
            field: field("What is to be done", cx),
            pictures: Pictures::new(|_, image| prepared(image, PICTURE)),
            _changes: Day::follow(cx),
        }
    }

    fn turn(&mut self, monday: NaiveDate, cx: &mut Context<Self>) {
        self.monday = monday;
        self.writing = None;
        cx.notify();
    }

    fn write_for(&mut self, day: NaiveDate, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        self.writing = Some(day);
        self.field.read(cx).focus(window);
        cx.notify();
    }

    /// Adds the task that is written, where there is one.
    fn commit(&mut self, cx: &mut Context<Self>) {
        if let Some(day) = self.writing {
            let text = take(&self.field, cx);
            Day::change(cx, |file| file.add_task(&text, day));
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "enter" => self.commit(cx),
            "escape" if self.writing.take().is_some() => {
                take(&self.field, cx);
                cx.stop_propagation();
                cx.notify();
            }
            "escape" => cx.defer(Popups::close),
            _ => {}
        }
    }

    fn head(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let language = Language::of(cx);
        let color = theme.colors.on_surface_variant;
        let month = language.moment(self.monday.and_time(NaiveTime::MIN), "%B %Y");
        let (back, on) = (self.monday - Days::new(7), self.monday + Days::new(7));
        let turn = |id, glyph, monday| {
            round_button(id, theme, glyph, color)
                .on_click(cx.listener(move |this, _, _, cx| this.turn(monday, cx)))
        };
        let (back, on) = (
            turn("week-back", ICON_BACK, back),
            turn("week-on", ICON_ON, on),
        );
        let this_week = self.monday == monday_of(today());
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(theme.spacing.small)
            .child(panel_title(theme, language.say("Planner")).flex_1())
            .child(div().text_color(color).child(one_line(capital(&month))))
            .child(back)
            .child(
                chip("this-week", theme, language.say("This week"), this_week)
                    .on_click(cx.listener(|this, _, _, cx| this.turn(monday_of(today()), cx))),
            )
            .child(on)
            .into_any_element()
    }

    fn column(&mut self, file: &DayFile, day: NaiveDate, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let tasks: Vec<_> = file.tasks_of(day).collect();
        let mark = match day == today() {
            true => colors.primary,
            false => colors.on_surface_variant,
        };
        let dots = tasks.iter().take(MOST_DOTS).map(|(_, task)| {
            let dot = div().size(px(6.)).rounded(px(3.));
            dot.bg(if task.done {
                colors.primary
            } else {
                colors.outline
            })
        });
        let dots = div().flex().h(px(6.)).gap(px(3.)).children(dots);
        let add = round_button(("add-to", day.day() as usize), &theme, ICON_ADD, mark)
            .on_click(cx.listener(move |this, _, window, cx| this.write_for(day, window, cx)));
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .text_color(mark)
            .child(div().flex_1().font_weight(STRONG).child(format!(
                "{} {}",
                language.weekday(day.weekday()),
                day.day()
            )))
            .child(add);
        let cards: Vec<_> = { tasks.iter() }
            .map(|(index, task)| self.card(&theme, *index, task, cx))
            .collect();
        let writing = (self.writing == Some(day)).then(|| self.field.clone());
        div()
            .id(("day", day.day() as usize))
            .flex_1()
            .min_w_0()
            .h_full()
            .p(theme.spacing.small)
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .rounded(theme.card_radius())
            .bg(colors.surface_container_high)
            .border_1()
            .border_color(colors.surface_container_high)
            .drag_over::<Carried>(move |style, _, _, _| style.border_color(colors.primary))
            .on_drop(cx.listener(move |_, carried: &Carried, _, cx| {
                let index = carried.index;
                Day::change(cx, |file| {
                    if let Some(task) = file.tasks.get_mut(index) {
                        task.day = day;
                    }
                });
            }))
            .child(head)
            .child(dots)
            .children(writing)
            .child(
                div()
                    .id(("tasks-of", day.day() as usize))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.small)
                    .children(cards),
            )
            .into_any_element()
    }
}

impl Render for Planner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let file = Day::now(cx);
        let week = week_from(self.monday);
        let shown: Vec<_> = { file.tasks.iter() }
            .filter(|task| week.contains(&task.day))
            .filter_map(|task| task.picture.clone())
            .collect();
        self.pictures.keep(&shown, cx);
        let columns = week.map(|day| self.column(&file, day, cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.medium)
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .child(self.head(&theme, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(theme.spacing.small)
                    .children(columns),
            )
    }
}
