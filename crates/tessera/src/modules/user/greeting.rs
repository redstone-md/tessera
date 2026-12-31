// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `greeting`, for a card of the desktop: who is signed in is
//! greeted by the time of the day, over the date.

use chrono::{Local, Timelike};
use gpui::{
    AsyncApp, Context, IntoElement, ParentElement, Render, Styled, WeakEntity, Window, div,
};

use crate::i18n::Language;
use crate::modules::clock::{capital, follow_minutes};
use crate::platform::Account;
use crate::theme::Theme;
use crate::ui::{STRONG, one_line};

/// How the date under the greeting is written.
const DATE: &str = "%A, %-d %B";

pub(super) struct Greeting {
    /// `None` until Windows has told.
    name: Option<String>,
}

impl Greeting {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        follow_minutes(cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let account = cx.background_executor().spawn(async { Account::current() });
            let account = account.await;
            this.update(cx, |this, cx| {
                this.name = Some(account.name);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self { name: None }
    }
}

/// What is said at `hour` of the day.
fn greeting(hour: u32) -> &'static str {
    match hour {
        5..12 => "Good morning",
        12..18 => "Good afternoon",
        18..23 => "Good evening",
        _ => "Good night",
    }
}

impl Render for Greeting {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let now = Local::now().naive_local();
        let said = language.say(greeting(now.hour()));
        let text = match self.name.as_deref().map(str::trim) {
            None | Some("") => said.to_owned(),
            Some(name) => format!("{said}, {name}"),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .gap(theme.spacing.tiny)
            .child(
                div()
                    .min_w_0()
                    .text_size(theme.typography.headline_small())
                    .font_weight(STRONG)
                    .child(one_line(text)),
            )
            .child(
                div()
                    .text_size(theme.typography.title_medium())
                    .text_color(theme.colors.on_surface_variant)
                    .child(capital(&language.moment(now, DATE))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_greeting_follows_the_hour() {
        let said = [4, 5, 11, 12, 17, 18, 22, 23].map(greeting);
        let [night, morning, noon, evening] = [
            "Good night",
            "Good morning",
            "Good afternoon",
            "Good evening",
        ];
        assert_eq!(
            said,
            [night, morning, morning, noon, noon, evening, evening, night]
        );
    }
}
