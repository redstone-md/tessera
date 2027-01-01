// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `timer`.

use std::time::Duration;

use gpui::{
    Context, Entity, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled,
    Subscription, Window, div, px,
};

use super::{Timer, written};
use crate::i18n::Language;
use crate::theme::Theme;
use crate::ui::{chip, dot_text, wave_bar};

/// The minutes there is a button for.
const LENGTHS: [u64; 5] = [1, 5, 10, 25, 45];

pub(super) struct TimerView {
    timer: Entity<Timer>,
    _changes: Subscription,
}

impl TimerView {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let timer = Timer::shared(cx);
        Self {
            _changes: cx.observe(&timer, |_, _, cx| cx.notify()),
            timer,
        }
    }
}

impl Render for TimerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let timer = self.timer.read(cx);
        let (left, running) = (timer.left(), timer.is_running());
        let time = written(left.map_or(Duration::ZERO, |(left, _)| left));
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
            None => buttons.children(LENGTHS.map(|minutes| {
                let text = format!("{minutes} {}", language.say("min"));
                chip(("timer", minutes as usize), &theme, text, false).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let whole = Duration::from_secs(minutes * 60);
                        this.timer.update(cx, |timer, cx| timer.start(whole, cx));
                    },
                ))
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
            .children(left.map(|(left, whole)| {
                let gone = 1. - left.as_secs_f32() / whole.as_secs_f32().max(1.);
                div()
                    .w(px(220.))
                    .child(wave_bar(&theme, gone.clamp(0., 1.)))
            }))
            .child(buttons)
    }
}
