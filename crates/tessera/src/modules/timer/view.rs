// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `timer`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use chrono::Local;
use gpui::{
    Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use super::ruler::ruler;
use super::{Timer, written};
use crate::i18n::Language;
use crate::shell::Shell;
use crate::theme::Theme;
use crate::ui::{chip, dot_text};

pub(super) struct TimerView {
    timer: Entity<Timer>,
    /// Where the ruler was drawn last.
    ruler: Rc<Cell<Bounds<Pixels>>>,
    _changes: Subscription,
}

impl TimerView {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let timer = Timer::shared(cx);
        Self {
            _changes: cx.observe(&timer, |_, _, cx| cx.notify()),
            timer,
            ruler: Rc::default(),
        }
    }

    pub(super) fn start(&mut self, minutes: u64, cx: &mut Context<Self>) {
        let whole = Duration::from_secs(minutes * 60);
        self.timer.update(cx, |timer, cx| timer.start(whole, cx));
    }
}

impl Render for TimerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let config = Shell::config(cx).timer.clone();
        let timer = self.timer.read(cx);
        let (left, running) = (timer.left(), timer.is_running());
        let shown = left.map_or(Duration::ZERO, |(left, _)| left);
        let time = written(shown);
        let ends = running.then(|| {
            let end = Local::now().naive_local() + shown;
            let end = format!(
                "{} {}",
                language.say("Ends at"),
                language.moment(end, "%H:%M")
            );
            div().text_color(colors.on_surface_variant).child(end)
        });
        let color = match running {
            true => colors.primary,
            false => colors.on_surface_variant,
        };
        let does = |run: fn(&mut Timer, &mut Context<Timer>)| {
            cx.listener(move |this: &mut Self, _, _, cx| this.timer.update(cx, run))
        };
        let buttons = div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(theme.spacing.small);
        let buttons = match left {
            None => buttons.children(config.lengths().map(|minutes| {
                let text = format!("{minutes} {}", language.say("min"));
                chip(("timer", minutes as usize), &theme, text, false)
                    .on_click(cx.listener(move |this, _, _, cx| this.start(minutes, cx)))
            })),
            Some(_) => {
                let pause = language.say(if running { "Pause" } else { "Resume" });
                let more = format!("+1 {}", language.say("min"));
                buttons
                    .child(chip("timer-pause", &theme, pause, true).on_click(does(Timer::pause)))
                    .child(
                        chip("timer-more", &theme, more, false).on_click(does(|timer, cx| {
                            timer.extend(Duration::from_secs(60), cx);
                        })),
                    )
                    .child(
                        chip("timer-stop", &theme, language.say("Stop"), false)
                            .on_click(does(Timer::stop)),
                    )
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme.spacing.medium)
            .child(dot_text(&time, px(56.), color))
            .children(ends)
            .child(ruler(shown, config.ruler(), self.ruler.clone(), &theme, cx))
            .child(buttons)
    }
}
