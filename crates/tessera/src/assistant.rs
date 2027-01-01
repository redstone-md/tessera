// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The assistant: it is asked by voice or in writing, answers with a model
//! of the user's choice and does things in Tessera. The widget
//! `assistant` holds the conversation, and the island shows what goes on.
//!
//! Nothing leaves the machine before the user has given a key or chosen a
//! model of their own, and the microphone is open only while the island
//! says so.

mod claude;
mod compatible;
mod config;
mod hearing;
mod model;
mod module;
mod talk;
mod tools;
mod view;

use std::sync::Arc;

use gpui::{App, AppContext, AsyncApp, Context, Entity, Global, SharedString, Task, WeakEntity};

use crate::i18n::Language;
use crate::platform::Secret;
use crate::platform::speech::{self, Dictation};
use config::Speak;
pub use config::{AssistantConfig, Provider};
use model::Talk;
pub use module::AssistantModule;
use talk::{Failure, Said};

/// How often the model may have things done for one question.
const STEPS: usize = 8;

/// How many lines of the conversation are shown.
const LINES: usize = 60;

/// What the assistant does now.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    /// It listens; what it heard so far.
    Listening(SharedString),
    Thinking,
    /// It reads its answer out.
    Speaking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    User,
    Assistant,
    /// Tessera, which tells why there is no answer.
    Shell,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub who: Who,
    pub text: SharedString,
}

#[derive(Default)]
pub struct Assistant {
    config: AssistantConfig,
    phase: Phase,
    lines: Vec<Line>,
    talk: Option<Talk>,
    /// Whether the provider has what it needs to answer.
    ready: bool,
    ear: Option<Arc<Dictation>>,
    /// What goes on; dropping it gives the question up.
    working: Option<Task<()>>,
}

struct SharedAssistant(Entity<Assistant>);

impl Global for SharedAssistant {}

impl Assistant {
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<SharedAssistant>() {
            return shared.0.clone();
        }
        let assistant = cx.new(|_| Self::default());
        cx.set_global(SharedAssistant(assistant.clone()));
        assistant
    }

    /// Takes over what the configuration says. Another model begins another
    /// conversation.
    pub fn configure(config: &AssistantConfig, cx: &mut App) {
        Self::shared(cx).update(cx, |this, cx| {
            let same = this.config == *config;
            this.config = config.clone();
            this.find_key();
            if !same {
                this.forget(cx);
            }
        });
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// What was said last, by whom.
    pub fn last(&self) -> Option<&Line> {
        self.lines.last()
    }

    fn find_key(&mut self) {
        let provider = self.config.provider;
        self.ready = !provider.needs_key() || Secret::named(provider.name()).read().is_some();
    }

    /// Keeps `key` for the provider, or forgets the one it has.
    fn set_key(&mut self, key: Option<&str>, cx: &mut Context<Self>) {
        let secret = Secret::named(self.config.provider.name());
        let set = match key.map(str::trim).filter(|key| !key.is_empty()) {
            Some(key) => secret.keep(key),
            None => secret.forget(),
        };
        if let Err(error) = set {
            report!("the key of the assistant: {error:#}");
        }
        self.talk = None;
        self.find_key();
        cx.notify();
    }

    fn turn(&mut self, phase: Phase, cx: &mut Context<Self>) {
        self.phase = phase;
        cx.notify();
    }

    fn write(&mut self, who: Who, text: impl Into<SharedString>) {
        let text = text.into();
        self.lines.push(Line { who, text });
        let over = self.lines.len().saturating_sub(LINES);
        self.lines.drain(..over);
    }

    /// Ends what goes on.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(ear) = self.ear.take() {
            ear.end();
        }
        speech::hush();
        self.working = None;
        self.turn(Phase::Idle, cx);
    }

    /// Begins a new conversation.
    fn forget(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
        self.talk = None;
        self.lines.clear();
    }

    /// Ends with `text`, which tells the user why.
    fn give_up(&mut self, text: String, cx: &mut Context<Self>) {
        self.write(Who::Shell, text);
        self.ear = None;
        self.turn(Phase::Idle, cx);
    }

    /// Asks the model `text`, which was `spoken` or written.
    pub fn ask(&mut self, text: String, spoken: bool, cx: &mut Context<Self>) {
        let (text, language) = (text.trim().to_owned(), Language::of(cx));
        if text.is_empty() {
            return;
        }
        speech::hush();
        self.write(Who::User, text.clone());
        let started = match self.talk.clone() {
            Some(talk) => Ok(talk),
            None => Talk::start(&self.config, cx),
        };
        let mut talk = match started {
            Ok(talk) => talk,
            Err(Failure::Key) => {
                let missing = language.say("The assistant needs a key first");
                return self.give_up(missing.to_owned(), cx);
            }
            Err(failure) => return self.give_up(why(&failure, language), cx),
        };
        self.turn(Phase::Thinking, cx);
        self.working = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let mut said = Said::Words(text);
                let mut result = Err(Failure::Unfinished);
                for _ in 0..STEPS {
                    let (back, reply) = { cx.background_executor() }
                        .spawn(async move {
                            let reply = talk.answer(said).await;
                            (talk, reply)
                        })
                        .await;
                    talk = back;
                    match reply {
                        Ok(reply) if !reply.calls.is_empty() => {
                            let run = |cx: &mut App| {
                                { reply.calls.into_iter() }
                                    .map(|call| tools::run(call, cx))
                                    .collect()
                            };
                            match cx.update(run) {
                                Ok(outcomes) => said = Said::Done(outcomes),
                                Err(_) => return,
                            }
                        }
                        Ok(reply) => {
                            result = Ok((talk, reply.text));
                            break;
                        }
                        Err(failure) => {
                            result = Err(failure);
                            break;
                        }
                    }
                }
                let answer = this.update(cx, |this, cx| match result {
                    Ok((talk, text)) => this.take_answer(talk, text, spoken, cx),
                    Err(failure) => {
                        report!("the assistant: {failure}");
                        this.give_up(why(&failure, Language::of(cx)), cx);
                        None
                    }
                });
                if let Ok(Some((text, language))) = answer {
                    { cx.background_executor() }
                        .spawn(async move {
                            if let Err(error) = speech::speak(&text, language) {
                                report!("the answer is not read out: {error}");
                            }
                        })
                        .await;
                    this.update(cx, |this, cx| this.turn(Phase::Idle, cx)).ok();
                }
            }),
        );
    }

    /// Writes the answer down; what comes back is to be read out.
    fn take_answer(
        &mut self,
        talk: Talk,
        text: String,
        spoken: bool,
        cx: &mut Context<Self>,
    ) -> Option<(String, &'static str)> {
        let language = Language::of(cx);
        self.talk = Some(talk);
        let text = match text.is_empty() {
            true => language.say("Done").to_owned(),
            false => text,
        };
        self.write(Who::Assistant, text.clone());
        let aloud = match self.config.speak {
            Speak::Spoken => spoken,
            Speak::Always => true,
            Speak::Never => false,
        };
        self.turn(if aloud { Phase::Speaking } else { Phase::Idle }, cx);
        aloud.then(|| (text, language.code()))
    }
}

/// What the user is told of `failure`.
fn why(failure: &Failure, language: Language) -> String {
    let told = language.say(failure.told());
    match failure {
        Failure::Other(details) => format!("{told}: {details}"),
        _ => told.to_owned(),
    }
}
