// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The settings of what can be switched on beside the bars: the notch,
//! the cat, the search and how the dock moves.

use super::{Answer, Kind, Section, Setting, Shown, Target};
use crate::notch::{NotchTab, Preset};

/// Something that is off without its key.
const OFF_UNLESS: Kind = Kind::Switch {
    on: Answer::Flag(true),
    off: Answer::Unset,
};

/// Something that is on without its key.
const ON_UNLESS: Kind = Kind::Switch {
    on: Answer::Unset,
    off: Answer::Flag(false),
};

const NOTCH: Shown = Shown::While(|config| config.notch.enabled);
const CAT: Shown = Shown::While(|config| config.cat.enabled);

const fn setting(
    section: Section,
    card: &'static str,
    title: &'static str,
    target: Target,
    shown: Shown,
    kind: Kind,
) -> Setting {
    Setting {
        section,
        card,
        title,
        target,
        shown,
        kind,
    }
}

const fn of_notch(title: &'static str, key: &'static str) -> Setting {
    let target = Target::Table("notch", key);
    setting(Section::Notch, "Notch", title, target, NOTCH, ON_UNLESS)
}

/// Whether the panel of the notch has `tab`.
const fn tab(tab: NotchTab) -> Setting {
    let target = Target::Tab(tab);
    let kind = Kind::Switch {
        on: Answer::Flag(true),
        off: Answer::Flag(false),
    };
    setting(
        Section::Notch,
        "Tabs of the notch",
        tab.title(),
        target,
        NOTCH,
        kind,
    )
}

/// Whether the card of the notch has `preset` among its buttons.
const fn button(preset: Preset) -> Setting {
    let kind = Kind::Switch {
        on: Answer::Flag(true),
        off: Answer::Flag(false),
    };
    let (card, target) = ("Buttons of the notch", Target::Button(preset));
    setting(Section::Notch, card, preset.title(), target, NOTCH, kind)
}

const fn choice_of_notch(
    title: &'static str,
    key: &'static str,
    answers: &'static [(&'static str, Answer)],
) -> Setting {
    let (target, kind) = (Target::Table("notch", key), Kind::Choice(answers));
    setting(Section::Notch, "Notch", title, target, NOTCH, kind)
}

/// What the pill shows at one of its sides.
const READINGS: &[(&str, Answer)] = &[
    ("Nothing", Answer::Unset),
    ("Time", Answer::List(&["clock"])),
    ("Date", Answer::List(&["date"])),
    ("Battery", Answer::List(&["battery"])),
    ("Processor", Answer::List(&["cpu"])),
    ("Memory", Answer::List(&["memory"])),
    ("Processor and memory", Answer::List(&["cpu", "memory"])),
    ("Network", Answer::List(&["network"])),
];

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
    ("Notch or island", Answer::Text("notch shape")),
];

const fn gesture(title: &'static str, key: &'static str) -> Setting {
    let (card, target) = (
        "Gestures of the notch",
        Target::Table("notch.gestures", key),
    );
    setting(
        Section::Notch,
        card,
        title,
        target,
        NOTCH,
        Kind::Choice(DONE),
    )
}

const fn of_cat(title: &'static str, key: &'static str, kind: Kind) -> Setting {
    let target = Target::Table("cat", key);
    setting(Section::Desktop, "Cat", title, target, CAT, kind)
}

const fn of_dock(title: &'static str, key: &'static str, kind: Kind) -> Setting {
    let target = Target::Widget("windows", key);
    let card = "Motion and folders";
    setting(Section::Dock, card, title, target, Shown::Always, kind)
}

const fn of_search(
    card: &'static str,
    widget: &'static str,
    title: &'static str,
    key: &'static str,
) -> Setting {
    let target = Target::Widget(widget, key);
    setting(
        Section::General,
        card,
        title,
        target,
        Shown::Always,
        OFF_UNLESS,
    )
}

pub(super) const EXTRAS: &[Setting] = &[
    setting(
        Section::Notch,
        "Notch",
        "Island or notch at the top of the display",
        Target::Table("notch", "enabled"),
        Shown::Always,
        OFF_UNLESS,
    ),
    choice_of_notch(
        "Shape",
        "shape",
        &[("Notch", Answer::Unset), ("Island", Answer::Text("island"))],
    ),
    choice_of_notch("At its left", "left", READINGS),
    choice_of_notch("At its right", "right", READINGS),
    choice_of_notch(
        "Player and buttons",
        "expand",
        &[
            ("Under the pointer", Answer::Unset),
            ("Only by an action", Answer::Text("never")),
        ],
    ),
    of_notch("Show volume and other changes in it", "announce"),
    of_notch("Title of what plays", "title"),
    of_notch("Bars that move with the sound", "equalizer"),
    of_notch("Color of the cover", "tint"),
    of_notch("Lyrics (asked of lrclib.net)", "lyrics"),
    tab(NotchTab::Music),
    tab(NotchTab::Sound),
    tab(NotchTab::Timer),
    tab(NotchTab::Tasks),
    tab(NotchTab::Clipboard),
    tab(NotchTab::Files),
    tab(NotchTab::Apps),
    tab(NotchTab::Call),
    button(Preset::Timer),
    button(Preset::Quiet),
    button(Preset::NightLight),
    button(Preset::Microphone),
    button(Preset::Screenshot),
    button(Preset::Search),
    button(Preset::Sound),
    button(Preset::Tasks),
    button(Preset::Clipboard),
    button(Preset::Settings),
    button(Preset::Shape),
    gesture("Click", "click"),
    gesture("Double click", "double-click"),
    gesture("Middle button", "middle-click"),
    gesture("Right button", "right-click"),
    gesture("Button held down", "hold"),
    setting(
        Section::Desktop,
        "Cat",
        "Cat that walks on the dock",
        Target::Table("cat", "enabled"),
        Shown::Always,
        OFF_UNLESS,
    ),
    of_cat(
        "Fur",
        "fur",
        Kind::Choice(&[
            ("Ginger", Answer::Unset),
            ("Gray", Answer::Text("gray")),
            ("Black", Answer::Text("black")),
            ("White", Answer::Text("white")),
        ]),
    ),
    of_cat(
        "Size",
        "size",
        Kind::Count {
            min: 2,
            max: 6,
            step: 1,
            start: 3,
            unset: "Default",
        },
    ),
    of_cat("Stays where it is", "still", OFF_UNLESS),
    of_dock(
        "Icons grow under the pointer",
        "magnify",
        Kind::Choice(&[
            ("Off", Answer::Unset),
            ("A little", Answer::Share(1.25)),
            ("Clearly", Answer::Share(1.5)),
            ("A lot", Answer::Share(2.)),
        ]),
    ),
    of_dock("Icons jump while a program starts", "bounce", OFF_UNLESS),
    of_dock(
        "At the end of the dock",
        "folders",
        Kind::Choice(&[
            ("Nothing", Answer::Unset),
            ("Downloads", Answer::List(&["Downloads"])),
            ("Recycle Bin", Answer::List(&["trash"])),
            (
                "Downloads and Recycle Bin",
                Answer::List(&["Downloads", "trash"]),
            ),
        ]),
    ),
    of_search(
        "Search in the Start menu",
        "launcher",
        "Filters by kind",
        "filters",
    ),
    of_search(
        "Search in the Start menu",
        "launcher",
        "Preview of what is chosen",
        "preview",
    ),
    of_search("Search field", "runner", "Filters by kind", "filters"),
    of_search(
        "Search field",
        "runner",
        "Preview of what is chosen",
        "preview",
    ),
];

/// The setting at `index` of all there are.
pub(super) fn setting_at(index: usize) -> Option<&'static Setting> {
    every().nth(index)
}

/// Every setting, each card together.
pub(super) fn every() -> impl DoubleEndedIterator<Item = &'static Setting> + Clone {
    super::SETTINGS.iter().chain(EXTRAS)
}
