// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How a question is spoken.

use std::sync::Arc;

use gpui::{AsyncApp, Context, SharedString, WeakEntity};

use super::{Assistant, Phase};
use crate::i18n::Language;
use crate::platform::speech::{Dictation, Unheard};

impl Assistant {
    /// Listens to a question; asked again while it does, it takes what was
    /// said so far, and while it thinks or speaks it ends that.
    pub fn listen(&mut self, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Listening(_) => {
                if let Some(ear) = &self.ear {
                    ear.end();
                }
                return;
            }
            Phase::Thinking => return self.stop(cx),
            Phase::Speaking => self.stop(cx),
            Phase::Idle => {}
        }
        let language = Language::of(cx).code();
        let (hear, heard) = async_channel::unbounded();
        self.turn(Phase::Listening(SharedString::default()), cx);
        self.working = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let open = { cx.background_executor() }
                    .spawn(async move { Dictation::of(language).map(Arc::new) })
                    .await;
                let said = match open {
                    Ok(ear) => {
                        let kept = ear.clone();
                        this.update(cx, |this, _| this.ear = Some(kept)).ok();
                        let listening = cx.background_executor().spawn(async move {
                            ear.listen(move |text| drop(hear.try_send(text)))
                        });
                        while let Ok(text) = heard.recv().await {
                            this.update(cx, |this, cx| {
                                this.turn(Phase::Listening(text.into()), cx);
                            })
                            .ok();
                        }
                        listening.await
                    }
                    Err(unheard) => Err(unheard),
                };
                this.update(cx, |this, cx| {
                    this.ear = None;
                    match said {
                        Ok(text) => this.ask(text, true, cx),
                        Err(Unheard::Silence) => this.turn(Phase::Idle, cx),
                        Err(unheard) => this.give_up(why_unheard(&unheard, Language::of(cx)), cx),
                    }
                })
                .ok();
            }),
        );
    }
}

fn why_unheard(unheard: &Unheard, language: Language) -> String {
    let told = match unheard {
        Unheard::NotAllowed => "Switch on online speech recognition in the settings of Windows",
        Unheard::Microphone => "There is no microphone, or Windows keeps it from programs",
        Unheard::Language => "Windows has no speech recognition for this language",
        Unheard::Silence => "Nothing was heard",
        Unheard::Other(details) => {
            report!("the assistant did not hear: {details}");
            "Speech recognition did not work"
        }
    };
    language.say(told).to_owned()
}
