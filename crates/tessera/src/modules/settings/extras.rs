// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The settings of what can be switched on beside the bars: the cat, the
//! search and how the dock moves.

use super::island::ISLAND;
use super::{Answer, Kind, Setting, Shown, Target};
use crate::corners::Spot;

/// Something that is off without its key.
pub(super) const OFF_UNLESS: Kind = Kind::Switch {
    on: Answer::Flag(true),
    off: Answer::Unset,
};

/// Something that is on without its key.
pub(super) const ON_UNLESS: Kind = Kind::Switch {
    on: Answer::Unset,
    off: Answer::Flag(false),
};

const CAT: Shown = Shown::While(|config| config.cat.enabled);

pub(super) const fn setting(
    card: &'static str,
    title: &'static str,
    target: Target,
    shown: Shown,
    kind: Kind,
) -> Setting {
    Setting {
        card,
        title,
        target,
        shown,
        kind,
    }
}

const fn of_cat(title: &'static str, key: &'static str, kind: Kind) -> Setting {
    let target = Target::Table("cat", key);
    setting("Cat", title, target, CAT, kind)
}

const fn of_dock(title: &'static str, key: &'static str, kind: Kind) -> Setting {
    let target = Target::Widget("windows", key);
    let card = "Motion and folders";
    setting(card, title, target, Shown::Always, kind)
}

const fn of_search(
    card: &'static str,
    widget: &'static str,
    title: &'static str,
    key: &'static str,
) -> Setting {
    let target = Target::Widget(widget, key);
    setting(card, title, target, Shown::Always, OFF_UNLESS)
}

const fn of_corner(title: &'static str, at: Spot) -> Setting {
    let deeds = Kind::Choice(&[
        ("Nothing", Answer::Unset),
        ("Task View", Answer::Text("taskview")),
        (
            "Windows of the program",
            Answer::Text("present-windows app"),
        ),
        ("Desktop", Answer::Text("desktop")),
        ("Start menu", Answer::Text("start")),
        ("Search", Answer::Text("search")),
        ("Notifications", Answer::Text("notification-center")),
        ("Quick settings", Answer::Text("quick-settings")),
        ("Screenshot", Answer::Text("screenshot")),
    ]);
    let card = "Hot corners";
    setting(card, title, Target::Corner(at), Shown::Always, deeds)
}

pub(super) const EXTRAS: &[Setting] = &[
    setting(
        "Keys of a Mac",
        "Alt does what Command does on a Mac",
        Target::Key("mac_keys"),
        Shown::Always,
        OFF_UNLESS,
    ),
    of_corner("Top left", Spot::TopLeft),
    of_corner("Top right", Spot::TopRight),
    of_corner("Bottom left", Spot::BottomLeft),
    of_corner("Bottom right", Spot::BottomRight),
    setting(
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
    super::SETTINGS.iter().chain(ISLAND).chain(EXTRAS)
}
