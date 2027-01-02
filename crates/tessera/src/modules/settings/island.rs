// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The settings of the island and of the assistant it shows.

use super::extras::{OFF_UNLESS, ON_UNLESS, setting};
use super::{Answer, Kind, Setting, Shown, Target};
use crate::assistant::Provider;

const NOTCH: Shown = Shown::While(|config| config.notch.enabled);

/// The card of what the pill has on it.
const SHOWN: &str = "What it shows";

/// Something of the pill that is on from the start, on `card`.
const fn of_notch(card: &'static str, title: &'static str, key: &'static str) -> Setting {
    let target = Target::Table("notch", key);
    setting(card, title, target, NOTCH, ON_UNLESS)
}

const fn choice_of_notch(
    card: &'static str,
    title: &'static str,
    key: &'static str,
    answers: &'static [(&'static str, Answer)],
) -> Setting {
    let (target, kind) = (Target::Table("notch", key), Kind::Choice(answers));
    setting(card, title, target, NOTCH, kind)
}

/// What a gesture on the pill can do.
const DONE: &[(&str, Answer)] = &[
    ("Default", Answer::Unset),
    ("Nothing", Answer::Text("")),
    ("Open the panel", Answer::Text("notch open")),
    ("Show the player", Answer::Text("notch expand")),
    ("Play or pause", Answer::Text("media toggle")),
    ("Next track", Answer::Text("media next")),
    ("Mute the sound", Answer::Text("volume mute")),
    ("Do not disturb", Answer::Text("quiet toggle")),
    ("Search", Answer::Text("search")),
    ("Screenshot", Answer::Text("screenshot")),
    ("Record the screen", Answer::Text("record")),
    ("Feed the cat", Answer::Text("cat feed")),
    ("Pick a color", Answer::Text("pick-color")),
    ("New look", Answer::Text("look next")),
    ("Notch or island", Answer::Text("notch shape")),
    ("Ask the assistant", Answer::Text("assistant listen")),
];

const fn gesture(title: &'static str, key: &'static str) -> Setting {
    let (card, target) = (
        "Gestures of the notch",
        Target::Table("notch.gestures", key),
    );
    setting(card, title, target, NOTCH, Kind::Choice(DONE))
}

/// A setting of the assistant, whose answers the island shows.
const fn of_assistant(title: &'static str, key: &'static str, shown: Shown, kind: Kind) -> Setting {
    let target = Target::Table("assistant", key);
    setting("Assistant", title, target, shown, kind)
}

pub(super) const ISLAND: &[Setting] = &[
    setting(
        "Island",
        "Island or notch at the top of the display",
        Target::Table("notch", "enabled"),
        Shown::Always,
        OFF_UNLESS,
    ),
    choice_of_notch(
        "Island",
        "Shape",
        "shape",
        &[("Notch", Answer::Unset), ("Island", Answer::Text("island"))],
    ),
    choice_of_notch(
        SHOWN,
        "Player and buttons",
        "expand",
        &[
            ("Under the pointer", Answer::Unset),
            ("Only by an action", Answer::Text("never")),
        ],
    ),
    of_notch(SHOWN, "Show volume and other changes in it", "announce"),
    setting(
        SHOWN,
        "Eyes while nothing goes on",
        Target::Table("notch", "eyes"),
        NOTCH,
        OFF_UNLESS,
    ),
    of_notch(SHOWN, "Picture beside it while a timer runs", "bubble"),
    of_notch("Player", "Title of what plays", "title"),
    of_notch("Player", "Bars that move with the sound", "equalizer"),
    of_notch("Player", "Color of the cover", "tint"),
    of_notch("Player", "Lyrics (asked of lrclib.net)", "lyrics"),
    gesture("Click", "click"),
    gesture("Double click", "double-click"),
    gesture("Middle button", "middle-click"),
    gesture("Right button", "right-click"),
    gesture("Button held down", "hold"),
    of_assistant(
        "Answers come from",
        "provider",
        Shown::Always,
        Kind::Choice(&[
            ("Claude", Answer::Unset),
            ("OpenAI", Answer::Text("openai")),
            ("Ollama, on this computer", Answer::Text("ollama")),
        ]),
    ),
    of_assistant(
        "Model",
        "model",
        Shown::While(|config| config.assistant.provider == Provider::Claude),
        Kind::Choice(&[
            ("Opus", Answer::Unset),
            ("Sonnet", Answer::Text("claude-sonnet-5-6")),
            ("Haiku, the quickest", Answer::Text("claude-haiku-5-5")),
        ]),
    ),
    of_assistant(
        "Answers read out",
        "speak",
        Shown::Always,
        Kind::Choice(&[
            ("After a spoken question", Answer::Unset),
            ("Always", Answer::Text("always")),
            ("Never", Answer::Text("never")),
        ]),
    ),
    of_assistant(
        "It may open programs and switch things",
        "actions",
        Shown::Always,
        ON_UNLESS,
    ),
];
