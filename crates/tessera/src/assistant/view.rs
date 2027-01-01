// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `assistant`: the conversation over a field to write in, with
//! a button to speak; without a key, the field takes that first.

use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, ScrollHandle, StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use super::{Assistant, Line, Phase, Who};
use crate::field::TextField;
use crate::i18n::Language;
use crate::modules::day::{field, focus_once, take};
use crate::theme::Theme;
use crate::ui::round_button;

const ICON_MICROPHONE: &str = "\u{e720}";
const ICON_STOP: &str = "\u{e71a}";
const ICON_NEW: &str = "\u{e70f}";
const ICON_KEY: &str = "\u{e8d7}";

pub(super) struct Conversation {
    assistant: Entity<Assistant>,
    question: Entity<TextField>,
    key: Entity<TextField>,
    focused: bool,
    scroll: ScrollHandle,
    _changes: Subscription,
}

impl Conversation {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let assistant = Assistant::shared(cx);
        let key = field("Paste the key and press Enter", cx);
        key.update(cx, |key, cx| key.hide(true, cx));
        Self {
            _changes: cx.observe(&assistant, |this: &mut Self, _, cx| {
                this.scroll.scroll_to_bottom();
                cx.notify();
            }),
            assistant,
            question: field("Ask something", cx),
            key,
            focused: false,
            scroll: ScrollHandle::new(),
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key != "enter" {
            return;
        }
        if self.assistant.read(cx).ready {
            let text = take(&self.question, cx);
            self.assistant
                .update(cx, |assistant, cx| assistant.ask(text, false, cx));
        } else {
            let key = take(&self.key, cx);
            self.assistant
                .update(cx, |assistant, cx| assistant.set_key(Some(&key), cx));
            self.focused = false;
        }
        cx.stop_propagation();
    }

    /// The conversation, or what the assistant is for before it began.
    fn lines(&self, theme: &Theme, cx: &App) -> Vec<AnyElement> {
        let (assistant, language) = (self.assistant.read(cx), Language::of(cx));
        let hint = |text: String| {
            div()
                .text_color(theme.colors.on_surface_variant)
                .child(text)
                .into_any_element()
        };
        let mut lines: Vec<_> = assistant
            .lines
            .iter()
            .map(|line| bubble(theme, line))
            .collect();
        if lines.is_empty() {
            let provider = assistant.config.provider.name();
            lines.push(hint(match assistant.ready {
                true => language
                    .say(
                        "Ask about anything, or have it play music, set a timer or open a program.",
                    )
                    .to_owned(),
                false => format!(
                    "{} {provider}. {}",
                    language.say("The assistant answers with"),
                    language.say(
                        "It needs a key of your account there, which Windows keeps encrypted. \
                         Your questions go to that service."
                    ),
                ),
            }));
        }
        match &assistant.phase {
            Phase::Listening(heard) if heard.is_empty() => {
                lines.push(hint(language.say("Listening…").to_owned()));
            }
            Phase::Listening(heard) => lines.push(hint(heard.to_string())),
            Phase::Thinking => lines.push(hint(language.say("Thinking…").to_owned())),
            Phase::Idle | Phase::Speaking => {}
        }
        lines
    }

    fn buttons(&self, theme: &Theme, cx: &App) -> Vec<AnyElement> {
        let color = theme.colors.on_surface_variant;
        let button =
            |id: &'static str, glyph, color, done: fn(&mut Assistant, &mut Context<Assistant>)| {
                let assistant = self.assistant.clone();
                round_button(id, theme, glyph, color)
                    .on_click(move |_, _, cx| assistant.update(cx, done))
                    .into_any_element()
            };
        let assistant = self.assistant.read(cx);
        if !assistant.ready {
            return Vec::new();
        }
        let mut buttons = vec![match assistant.phase {
            Phase::Idle => button(
                "assistant-speak",
                ICON_MICROPHONE,
                theme.colors.primary,
                Assistant::listen,
            ),
            Phase::Listening(_) => button(
                "assistant-heard",
                ICON_STOP,
                theme.colors.primary,
                Assistant::listen,
            ),
            _ => button("assistant-stop", ICON_STOP, color, Assistant::stop),
        }];
        if assistant.lines.is_empty() {
            if assistant.config.provider.needs_key() {
                buttons.push(button("assistant-key", ICON_KEY, color, |assistant, cx| {
                    assistant.set_key(None, cx);
                }));
            }
        } else {
            buttons.push(button("assistant-new", ICON_NEW, color, Assistant::forget));
        }
        buttons
    }
}

fn bubble(theme: &Theme, line: &Line) -> AnyElement {
    let colors = theme.colors;
    let (ground, color) = match line.who {
        Who::User => (colors.primary, colors.on_primary),
        Who::Assistant => (colors.surface_container_high, colors.on_surface),
        Who::Shell => (colors.surface_container_high, colors.error),
    };
    let row = div().flex_none().w_full().flex();
    let row = match line.who {
        Who::User => row.justify_end(),
        _ => row,
    };
    let bubble = div()
        .max_w(gpui::relative(0.85))
        .px(px(12.))
        .py(px(7.))
        .rounded(px(14.))
        .bg(ground)
        .text_color(color)
        .child(line.text.clone());
    row.child(bubble).into_any_element()
}

impl Render for Conversation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let field = match self.assistant.read(cx).ready {
            true => self.question.clone(),
            false => self.key.clone(),
        };
        focus_once(&mut self.focused, &field, window, cx);
        let (lines, buttons) = (self.lines(&theme, cx), self.buttons(&theme, cx));
        div()
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(theme.spacing.medium)
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .child(
                div()
                    .id("assistant-lines")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.small)
                    .children(lines),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.small)
                    .child(div().flex_1().min_w_0().child(field))
                    .children(buttons),
            )
    }
}
