// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The tabs of the panel of the notch, and the widgets each holds.

use serde::Deserialize;

use crate::config::WidgetSpec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotchTab {
    Music,
    Sound,
    Timer,
    Tasks,
    Clipboard,
    Files,
    Apps,
    Call,
    Assistant,
}

impl NotchTab {
    pub const ALL: [Self; 9] = [
        Self::Music,
        Self::Sound,
        Self::Timer,
        Self::Tasks,
        Self::Clipboard,
        Self::Files,
        Self::Apps,
        Self::Call,
        Self::Assistant,
    ];

    /// The tab the configuration calls `name`.
    pub(super) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.name() == name)
    }

    /// What the configuration calls it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Sound => "sound",
            Self::Timer => "timer",
            Self::Tasks => "tasks",
            Self::Clipboard => "clipboard",
            Self::Files => "files",
            Self::Apps => "apps",
            Self::Call => "call",
            Self::Assistant => "assistant",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Sound => "Sound",
            Self::Timer => "Timer",
            Self::Tasks => "Tasks",
            Self::Clipboard => "Clipboard",
            Self::Files => "Files",
            Self::Apps => "Apps",
            Self::Call => "Call",
            Self::Assistant => "Assistant",
        }
    }

    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Music => "\u{ec4f}",
            Self::Sound => "\u{e767}",
            Self::Timer => "\u{e916}",
            Self::Tasks => "\u{e73e}",
            Self::Clipboard => "\u{e77f}",
            Self::Files => "\u{e8b7}",
            Self::Apps => "\u{e71d}",
            Self::Call => "\u{e717}",
            Self::Assistant => "\u{e99a}",
        }
    }

    /// Its widgets, from the top down; `lyrics` says whether the words of
    /// a song are offered.
    pub(super) fn widgets(self, lyrics: bool) -> Vec<WidgetSpec> {
        let spec = |widget: &str, options: toml::Table| WidgetSpec {
            widget: widget.to_owned(),
            popup: None,
            options,
        };
        let plain = |widget: &str| spec(widget, toml::Table::new());
        let set = |widget: &str, key: &str, value: toml::Value| {
            spec(widget, toml::Table::from_iter([(key.to_owned(), value)]))
        };
        match self {
            Self::Music => vec![set("now-playing", "lyrics", lyrics.into())],
            Self::Sound => vec![plain("volume-slider"), plain("volume-mixer")],
            Self::Timer => vec![plain("timer")],
            Self::Tasks => vec![set("tasks", "write", true.into())],
            Self::Clipboard => vec![plain("clipboard")],
            Self::Files => vec![plain("recommended")],
            Self::Apps => vec![set("apps", "columns", 6.into())],
            Self::Call => vec![plain("call")],
            Self::Assistant => vec![plain("assistant")],
        }
    }
}
