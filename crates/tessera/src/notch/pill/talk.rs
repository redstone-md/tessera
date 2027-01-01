// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the pill shows of the assistant: that it listens and what it
//! heard, that it thinks, and its answer.

use gpui::{App, Context};

use super::Pill;
use crate::assistant::Phase;
use crate::i18n::Language;
use crate::notch::form::Form;
use crate::notch::news::News;
use crate::popup::Popups;

const ICON_MICROPHONE: &str = "\u{e720}";
const ICON_ASSISTANT: &str = "\u{e99a}";

impl Pill {
    /// Takes over what the assistant does. Its answer stays as long as it
    /// takes to read; where a popup is open, it is read there.
    pub(super) fn follow_assistant(&mut self, cx: &mut Context<Self>) {
        let language = Language::of(cx);
        let assistant = self.assistant.read(cx);
        let phase = assistant.phase().clone();
        let last = { assistant.last() }.map(|line| line.text.clone());
        let hears = matches!(phase, Phase::Listening(_));
        self.voice
            .update(cx, |voice, cx| voice.set_playing(hears, cx));
        let was_talking = std::mem::replace(&mut self.talking, phase != Phase::Idle);
        let (glyph, text) = match phase {
            Phase::Idle if !was_talking => return,
            Phase::Listening(heard) if heard.is_empty() => {
                (ICON_MICROPHONE, language.say("Listening…").into())
            }
            Phase::Listening(heard) => (ICON_MICROPHONE, heard),
            Phase::Thinking => (ICON_ASSISTANT, language.say("Thinking…").into()),
            Phase::Idle | Phase::Speaking => (ICON_ASSISTANT, last.unwrap_or_default()),
        };
        self.turning_form = None;
        if Popups::is_open(cx) {
            self.turn(Form::Small, cx);
            return;
        }
        let news = News::Talk { glyph, text };
        let stay = news.stay();
        self.turn(Form::News(news), cx);
        if !self.talking {
            self.turn_after(stay, cx, |this, cx| this.turn(Form::Small, cx));
        }
    }

    /// Whether the assistant listens now.
    pub(super) fn hears(&self, cx: &App) -> bool {
        matches!(self.assistant.read(cx).phase(), Phase::Listening(_))
    }
}
