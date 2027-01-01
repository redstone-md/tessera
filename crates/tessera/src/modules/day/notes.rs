// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `notes`: short notes, each after a dot of its color.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement,
    Styled, Subscription, Window, div, px,
};

use super::parts::{empty, head, tints};
use super::store::Day;
use crate::i18n::Language;
use crate::theme::Theme;

pub(super) struct Notes {
    _changes: Subscription,
}

impl Notes {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            _changes: Day::follow(cx),
        }
    }
}

impl Render for Notes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let notes = Day::now(cx).notes;
        let tints = tints(&theme);
        let none = notes.is_empty();
        let lines = notes.into_iter().enumerate().map(|(index, note)| {
            let dot = div().size(px(8.)).mt(px(6.)).flex_none();
            div()
                .flex()
                .gap(theme.spacing.small)
                .child(dot.rounded(px(4.)).bg(tints[index % tints.len()]))
                .child(div().flex_1().min_w_0().child(note))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .child(head(&theme, Language::of(cx).say("Notes")))
            .children(none.then(|| empty(&theme, cx, "Nothing is noted")))
            .child(
                div()
                    .id("notes")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.tiny)
                    .children(lines),
            )
    }
}
