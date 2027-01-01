// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `book`: what is being read and how far it is read, with
//! buttons that turn its pages.

use gpui::{
    Context, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, Subscription,
    Window, div,
};

use super::parts::{ICON_ADD, ICON_LESS, empty, head};
use super::store::Day;
use crate::i18n::Language;
use crate::motion::Spring;
use crate::theme::Theme;
use crate::ui::{round_button, wave_bar};

pub(super) struct Reading {
    level: Spring,
    _changes: Subscription,
}

impl Reading {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            level: Spring::new(cx.global::<Theme>().motion.effects, 0.),
            _changes: Day::follow(cx),
        }
    }
}

impl Render for Reading {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let frame = div().size_full().flex().flex_col().justify_between();
        let Some(book) = Day::now(cx).book else {
            return frame
                .child(head(&theme, language.say("Reading")))
                .child(empty(&theme, cx, "Write down the book you read"));
        };
        let pages = book.pages.max(1);
        self.level.animate_to(book.page as f32 / pages as f32);
        let level = self.level.value(window).clamp(0., 1.);
        let turn = |id: &'static str, glyph: &'static str, page: u32| {
            let color = theme.colors.on_surface_variant;
            round_button(id, &theme, glyph, color).on_click(move |_, _, cx| {
                Day::change(cx, |file| {
                    if let Some(book) = &mut file.book {
                        book.page = page.min(book.pages);
                    }
                });
            })
        };
        let said = format!(
            "{} {} / {}",
            language.say("Page"),
            book.page.min(pages),
            pages
        );
        frame
            .child(head(&theme, book.title))
            .child(wave_bar(&theme, level))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.tiny)
                    .text_color(theme.colors.on_surface_variant)
                    .child(div().flex_1().child(said))
                    .child(turn("page-back", ICON_LESS, book.page.saturating_sub(1)))
                    .child(turn("page-on", ICON_ADD, book.page + 1)),
            )
    }
}
