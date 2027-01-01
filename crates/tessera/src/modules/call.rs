// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `call`: which applications use the microphone, for how long,
//! and buttons that mute the microphone and the sound of the computer. It
//! sees no more of a call than Windows tells: who takes part, and hanging
//! up, are for the application that makes it.

use std::time::{Duration, Instant};

use gpui::{
    App, AppContext, AsyncApp, Context, Entity, Global, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, WeakEntity, Window, div, px,
};

use super::privacy::{PrivacyState, users};
use super::timer::written;
use crate::i18n::Language;
use crate::module::{Module, WidgetRegistry};
use crate::platform::{AudioOutput, Capability};
use crate::theme::Theme;
use crate::ui::{STRONG, chip, dot_text, one_line};

/// How often the widget reads what is muted and counts the time on.
const INTERVAL: Duration = Duration::from_secs(1);

pub struct CallModule;

impl Module for CallModule {
    fn name(&self) -> &'static str {
        "call"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("call", |_, cx| cx.new(CallView::new).into())
    }
}

/// The applications that use the microphone now, and since when Tessera
/// has seen one do so.
#[derive(Default)]
pub struct Calls {
    pub apps: Vec<String>,
    since: Option<Instant>,
    _changes: Option<Subscription>,
}

struct SharedCalls(Entity<Calls>);

impl Global for SharedCalls {}

impl Calls {
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<SharedCalls>() {
            return shared.0.clone();
        }
        let state = PrivacyState::shared(cx);
        let calls = cx.new(|cx: &mut Context<Self>| {
            let changes = cx.observe(&state, |this: &mut Self, state, cx| this.follow(&state, cx));
            let mut this = Self::default();
            this.follow(&state, cx);
            this._changes = Some(changes);
            this
        });
        cx.set_global(SharedCalls(calls.clone()));
        calls
    }

    fn follow(&mut self, state: &Entity<PrivacyState>, cx: &mut Context<Self>) {
        let uses = state.read(cx).uses();
        let apps = users(uses, Capability::Microphone);
        let apps: Vec<String> = apps.into_iter().map(str::to_owned).collect();
        if apps == self.apps {
            return;
        }
        self.since = match apps.is_empty() {
            true => None,
            false => self.since.or_else(|| Some(Instant::now())),
        };
        self.apps = apps;
        cx.notify();
    }

    /// For how long the microphone has been in use.
    pub fn time(&self) -> Option<Duration> {
        self.since
            .map(|since| Duration::from_secs(since.elapsed().as_secs()))
    }
}

/// What is muted: the microphone and the output, where there is one.
#[derive(Clone, Copy, Default, PartialEq)]
struct Muted {
    microphone: Option<bool>,
    output: Option<bool>,
}

impl Muted {
    fn read() -> Self {
        let muted = |device: anyhow::Result<AudioOutput>| device.ok()?.is_muted().ok();
        Self {
            microphone: muted(AudioOutput::default_input()),
            output: muted(AudioOutput::default_device()),
        }
    }
}

struct CallView {
    calls: Entity<Calls>,
    muted: Muted,
    _changes: Subscription,
}

impl CallView {
    fn new(cx: &mut Context<Self>) -> Self {
        let calls = Calls::shared(cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let read = cx.background_executor().spawn(async { Muted::read() });
                let muted = read.await;
                let taken = this.update(cx, |this, cx| {
                    // The time goes on while there is one.
                    if this.muted != muted || !this.calls.read(cx).apps.is_empty() {
                        this.muted = muted;
                        cx.notify();
                    }
                });
                if taken.is_err() {
                    break;
                }
                cx.background_executor().timer(INTERVAL).await;
            }
        })
        .detach();
        Self {
            _changes: cx.observe(&calls, |_, _, cx| cx.notify()),
            calls,
            muted: Muted::default(),
        }
    }

    /// Mutes the device `of` opens, or lifts its mute.
    fn mute(
        &mut self,
        of: fn() -> anyhow::Result<AudioOutput>,
        muted: bool,
        cx: &mut Context<Self>,
    ) {
        let done = cx.background_executor().spawn(async move {
            if let Err(error) = of().and_then(|device| device.set_muted(muted)) {
                report!("{error:#}");
            }
            Muted::read()
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let muted = done.await;
            this.update(cx, |this, cx| {
                this.muted = muted;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for CallView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let calls = self.calls.read(cx);
        let time = calls.time();
        let title = match calls.apps.is_empty() {
            true => language
                .say("No application uses the microphone")
                .to_owned(),
            false => calls.apps.join(", "),
        };
        let button = |id: &'static str, text: &'static str, muted: Option<bool>| {
            let on = muted == Some(true);
            muted.map(|_| chip(id, &theme, language.say(text), on))
        };
        let microphone = match self.muted.microphone {
            Some(true) => "Microphone is muted",
            _ => "Mute the microphone",
        };
        let output = match self.muted.output {
            Some(true) => "Sound is muted",
            _ => "Mute the sound",
        };
        let microphone = button("call-mute", microphone, self.muted.microphone).map(|chip| {
            chip.on_click(cx.listener(|this, _, _, cx| {
                let muted = this.muted.microphone == Some(true);
                this.mute(AudioOutput::default_input, !muted, cx);
            }))
        });
        let output = button("call-deafen", output, self.muted.output).map(|chip| {
            chip.on_click(cx.listener(|this, _, _, cx| {
                let muted = this.muted.output == Some(true);
                this.mute(AudioOutput::default_device, !muted, cx);
            }))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme.spacing.medium)
            .children(time.map(|time| dot_text(&written(time), px(48.), colors.primary)))
            .child(
                div()
                    .max_w_full()
                    .font_weight(STRONG)
                    .child(one_line(title)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(theme.spacing.small)
                    .children(microphone)
                    .children(output),
            )
    }
}
