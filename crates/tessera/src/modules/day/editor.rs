// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `day-editor`: where habits, notes, the day that is waited
//! for, the book and the cups of a day are written down.

use chrono::NaiveDate;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div,
};

use super::file::{Awaited, Book, DayFile, written};
use super::parts::{ICON_ADD, ICON_CHECK, ICON_LESS, ICON_REMOVE, field, take, today};
use super::store::Day;
use crate::field::TextField;
use crate::i18n::Language;
use crate::popup::Popups;
use crate::theme::Theme;
use crate::ui::{list_title, one_line, panel_title, round_button};

/// What one row of fields writes down.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Habit,
    Note,
    Awaited,
    Book,
}

pub(super) struct Editor {
    habit: Entity<TextField>,
    note: Entity<TextField>,
    /// The name of the day that is waited for, and the day.
    awaited: [Entity<TextField>; 2],
    /// The title, the page and the pages.
    book: [Entity<TextField>; 3],
    /// The row whose fields could not be read.
    wrong: Option<Part>,
    _changes: Subscription,
}

/// The day `text` names: 2027-02-14 or 14.02.2027.
fn day_of(text: &str) -> Option<NaiveDate> {
    let text = text.trim();
    ["%Y-%m-%d", "%d.%m.%Y", "%d/%m/%Y"]
        .iter()
        .find_map(|format| NaiveDate::parse_from_str(text, format).ok())
}

impl Editor {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let file = Day::now(cx);
        let this = Self {
            habit: field("A new habit", cx),
            note: field("A new note", cx),
            awaited: [field("What you wait for", cx), field("YYYY-MM-DD", cx)],
            book: [field("Title", cx), field("Page", cx), field("Pages", cx)],
            wrong: None,
            _changes: Day::follow(cx),
        };
        let mut put = |field: &Entity<TextField>, text: &str| {
            field.update(cx, |field, cx| field.put_text(text, cx));
        };
        if let Some(awaited) = &file.awaited {
            put(&this.awaited[0], &awaited.title);
            put(&this.awaited[1], &awaited.day.to_string());
        }
        if let Some(book) = &file.book {
            put(&this.book[0], &book.title);
            put(&this.book[1], &book.page.to_string());
            put(&this.book[2], &book.pages.to_string());
        }
        this
    }

    /// Writes `part` down as its fields say; a name left empty takes the
    /// day or the book away.
    fn save(&mut self, part: Part, cx: &mut Context<Self>) {
        let text = |field: &Entity<TextField>, cx: &App| field.read(cx).text();
        self.wrong = None;
        match part {
            Part::Habit => {
                let name = take(&self.habit, cx);
                Day::change(cx, |file| file.add_habit(&name));
            }
            Part::Note => {
                let note = take(&self.note, cx);
                Day::change(cx, |file| file.add_note(&note));
            }
            Part::Awaited => {
                let title = written(&text(&self.awaited[0], cx));
                let day = day_of(&text(&self.awaited[1], cx));
                match (title, day) {
                    (None, _) => Day::change(cx, |file| file.awaited = None),
                    (Some(title), Some(day)) => {
                        Day::change(cx, |file| file.awaited = Some(Awaited { title, day }));
                    }
                    _ => self.wrong = Some(part),
                }
            }
            Part::Book => {
                let title = written(&text(&self.book[0], cx));
                let page = text(&self.book[1], cx).trim().parse::<u32>().unwrap_or(0);
                let pages = text(&self.book[2], cx).trim().parse::<u32>().ok();
                match (title, pages.filter(|&pages| pages > 0)) {
                    (None, _) => Day::change(cx, |file| file.book = None),
                    (Some(title), Some(pages)) => {
                        let page = page.min(pages);
                        let book = Book { title, page, pages };
                        Day::change(cx, |file| file.book = Some(book));
                    }
                    _ => self.wrong = Some(part),
                }
            }
        }
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => cx.defer(Popups::close),
            "enter" => {
                let focused = |fields: &[Entity<TextField>]| {
                    { fields.iter() }.any(|field| field.read(cx).is_focused(window))
                };
                let part = if focused(std::slice::from_ref(&self.habit)) {
                    Part::Habit
                } else if focused(std::slice::from_ref(&self.note)) {
                    Part::Note
                } else if focused(&self.awaited) {
                    Part::Awaited
                } else if focused(&self.book) {
                    Part::Book
                } else {
                    return;
                };
                self.save(part, cx);
            }
            _ => {}
        }
    }

    /// The fields of `part` in a row, the first the widest, and the button
    /// that writes them down.
    fn row(&self, part: Part, fields: &[Entity<TextField>], cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let glyph = match part {
            Part::Habit | Part::Note => ICON_ADD,
            Part::Awaited | Part::Book => ICON_CHECK,
        };
        let fields = fields.iter().enumerate().map(|(index, field)| {
            let room = div().min_w_0().child(field.clone());
            match index {
                0 => room.flex_1(),
                _ => room.w(gpui::px(if part == Part::Book { 84. } else { 150. })),
            }
        });
        let save = round_button(("save", part as usize), &theme, glyph, theme.colors.primary)
            .on_click(cx.listener(move |this, _, _, cx| this.save(part, cx)));
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(theme.spacing.small)
            .children(fields)
            .child(save)
            .into_any_element()
    }

    /// Says what is wrong with the fields of `part`, where something is.
    fn fault(&self, part: Part, cx: &App) -> Option<AnyElement> {
        let text = match part {
            Part::Awaited => "Write the day as 2027-02-14",
            _ => "Write how many pages it has",
        };
        let theme = *cx.global::<Theme>();
        (self.wrong == Some(part)).then(|| {
            div()
                .px(theme.spacing.small)
                .text_color(theme.colors.error)
                .child(Language::of(cx).say(text))
                .into_any_element()
        })
    }
}

/// A line that can be taken away, which `taken` does.
fn line(
    theme: &Theme,
    id: (&'static str, usize),
    text: impl Into<SharedString>,
    taken: fn(&mut DayFile, usize),
) -> AnyElement {
    let index = id.1;
    let color = theme.colors.on_surface_variant;
    div()
        .flex_none()
        .pl(theme.spacing.small)
        .flex()
        .items_center()
        .child(div().flex_1().min_w_0().child(one_line(text)))
        .child(
            round_button(id, theme, ICON_REMOVE, color)
                .on_click(move |_, _, cx| Day::change(cx, |file| taken(file, index))),
        )
        .into_any_element()
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let file = Day::now(cx);
        let (cups, goal) = file.cups(today());
        let title = |text: &'static str| list_title(&theme, language.say(text));
        let step = |id: &'static str, glyph: &'static str, goal: u32| {
            round_button(id, &theme, glyph, theme.colors.on_surface_variant).on_click(
                move |_, _, cx| Day::change(cx, |file| file.set_cups(today(), cups, goal)),
            )
        };
        let habits = file.habits.iter().enumerate().map(|(index, habit)| {
            line(
                &theme,
                ("habit-gone", index),
                habit.name.clone(),
                |file, index| {
                    file.habits.remove(index);
                },
            )
        });
        let notes = file.notes.iter().enumerate().map(|(index, note)| {
            line(&theme, ("note-gone", index), note.clone(), |file, index| {
                file.notes.remove(index);
            })
        });
        let body = div()
            .id("my-day")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .child(title("Habits"))
            .children(habits)
            .child(self.row(Part::Habit, std::slice::from_ref(&self.habit), cx))
            .child(title("Countdown"))
            .child(self.row(Part::Awaited, &self.awaited, cx))
            .children(self.fault(Part::Awaited, cx))
            .child(title("Reading"))
            .child(self.row(Part::Book, &self.book, cx))
            .children(self.fault(Part::Book, cx))
            .child(title("Cups of water a day"))
            .child(
                div()
                    .flex_none()
                    .px(theme.spacing.small)
                    .flex()
                    .items_center()
                    .gap(theme.spacing.small)
                    .child(step("goal-less", ICON_LESS, goal - 1))
                    .child(goal.to_string())
                    .child(step("goal-more", ICON_ADD, goal + 1)),
            )
            .child(title("Notes"))
            .children(notes)
            .child(self.row(Part::Note, std::slice::from_ref(&self.note), cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .on_key_down(cx.listener(|this, event, window, cx| this.key_down(event, window, cx)))
            .child(panel_title(&theme, language.say("My day")))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_read_as_people_write_it() {
        let day = NaiveDate::from_ymd_opt(2027, 2, 14);
        assert_eq!(day_of(" 2027-02-14 "), day);
        assert_eq!(day_of("14.02.2027"), day);
        assert_eq!(day_of("tomorrow"), None);
    }
}
