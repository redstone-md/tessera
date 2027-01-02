// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What each part of the settings holds: its topics, and the cards on the
//! pages of both.

mod piece;

use super::updates;
use crate::extension::registry::Kind as OfferKind;
use crate::modules::app_icons;

pub(super) use piece::{Part, Piece, Topic};

const fn topic(title: &'static str, glyph: &'static str, pieces: &'static [Piece]) -> Topic {
    Topic {
        title,
        glyph,
        pieces,
    }
}

pub(super) static LOOK: Part = Part {
    title: "Appearance",
    glyph: "\u{e790}",
    above: &[Piece::Now],
    topics: &[
        topic("Ready-made desktops", "\u{e7f4}", &[Piece::Scenes]),
        topic("Looks", "\u{e91b}", &[Piece::Looks, Piece::Own("looks")]),
        topic("Theme", "\u{e771}", &[Piece::Themes]),
        topic("Colors, sizes and motion", "\u{e790}", &[Piece::Touches]),
        topic("Icon packs", "\u{ecaa}", &[Piece::IconPacks]),
        topic(app_icons::PAGE, "\u{e70f}", &[Piece::AppIcons]),
        topic(
            "Marketplace",
            "\u{e719}",
            &[Piece::Market(&[
                OfferKind::Theme,
                OfferKind::IconPack,
                OfferKind::Wallpaper,
            ])],
        ),
    ],
    below: &[Piece::Card("Controls"), Piece::Card("Contrast")],
};

pub(super) static DESKTOP: Part = Part {
    title: "Desktop",
    glyph: "\u{e7f4}",
    above: &[],
    topics: &[
        topic("Widgets on the desktop", "\u{f246}", &[Piece::Desks]),
        topic("Widgets one by one", "\u{e710}", &[Piece::DeskWidgets]),
        topic("Cards", "\u{e8a9}", &[Piece::DeskCards]),
        topic("Wallpaper", "\u{e91b}", &[Piece::Own("wallpaper")]),
        topic("Desktop icons", "\u{e8b7}", &[Piece::Own("desktop-icons")]),
    ],
    below: &[Piece::Card("Cat")],
};

pub(super) static BARS: Part = Part {
    title: "Bars and dock",
    glyph: "\u{e700}",
    above: &[],
    topics: &[
        topic("Arrangement", "\u{e8a1}", &[Piece::Arrangements]),
        topic("Widgets on the bars", "\u{e70f}", &[Piece::Bars]),
        topic("Popups", "\u{e737}", &[Piece::Popups]),
        topic(
            "How the widgets look",
            "\u{e71d}",
            &[
                Piece::Card("Clock"),
                Piece::Card("Calendar"),
                Piece::Card("Processor"),
                Piece::Card("Memory"),
                Piece::Card("Battery"),
                Piece::Card("Network"),
                Piece::EveryWidget,
            ],
        ),
        topic(
            "Dock",
            "\u{e7c4}",
            &[
                Piece::Pins,
                Piece::Card("Dock"),
                Piece::Card("Motion and folders"),
            ],
        ),
        topic(
            "Tray",
            "\u{e712}",
            &[Piece::Card("Tray"), Piece::Own("tray")],
        ),
    ],
    below: &[],
};

pub(super) static ISLAND: Part = Part {
    title: "Island",
    glyph: "\u{e75b}",
    above: &[Piece::Card("Island")],
    topics: &[
        topic(
            "What it shows",
            "\u{e7b3}",
            &[
                Piece::Card("What it shows"),
                Piece::Own("notch-sides"),
                Piece::Own("notch-eyes"),
            ],
        ),
        topic("Place and size", "\u{e740}", &[Piece::Own("notch-place")]),
        topic("Player", "\u{e768}", &[Piece::Card("Player")]),
        topic(
            "Tabs of the notch",
            "\u{e8a9}",
            &[Piece::Own("notch-tabs"), Piece::Own("notch-tiles")],
        ),
        topic(
            "Buttons of the notch",
            "\u{e7c9}",
            &[Piece::Own("notch-buttons")],
        ),
        topic(
            "Gestures of the notch",
            "\u{e815}",
            &[
                Piece::Card("Gestures of the notch"),
                Piece::Own("notch-gestures"),
            ],
        ),
        topic("Timer", "\u{e916}", &[Piece::Own("timer")]),
        topic(
            "Assistant",
            "\u{e720}",
            &[Piece::Card("Assistant"), Piece::Own("assistant")],
        ),
    ],
    below: &[],
};

pub(super) static START: Part = Part {
    title: "Start and search",
    glyph: "\u{e721}",
    above: &[],
    topics: &[
        topic(
            "Start menu",
            "\u{e71d}",
            &[
                Piece::Starts,
                Piece::Card("Start menu"),
                Piece::Own("start-list"),
            ],
        ),
        topic(
            "Search",
            "\u{e721}",
            &[
                Piece::Card("Search in the Start menu"),
                Piece::Card("Search field"),
                Piece::Own("file-search"),
            ],
        ),
    ],
    below: &[Piece::Card("Windows key")],
};

pub(super) static WINDOWS: Part = Part {
    title: "Windows and keys",
    glyph: "\u{e8a7}",
    above: &[],
    topics: &[
        topic(
            "Tiling",
            "\u{ecab}",
            &[Piece::Card("Tiling"), Piece::Own("tiling")],
        ),
        topic(
            "Window switcher",
            "\u{e7c4}",
            &[Piece::Card("Window switcher")],
        ),
        topic(
            "Workspaces",
            "\u{e737}",
            &[Piece::Card("Workspaces"), Piece::Own("workspaces")],
        ),
        topic("Snapping", "\u{f0e2}", &[Piece::Own("snap")]),
        topic("Rules for windows", "\u{e9d5}", &[Piece::Own("rules")]),
        topic("Mouse and windows", "\u{e962}", &[Piece::Own("mouse")]),
        topic("Keys", "\u{e765}", &[Piece::Keys]),
        topic("Keys of a Mac", "\u{e144}", &[Piece::Card("Keys of a Mac")]),
        topic(
            "Hot corners",
            "\u{e744}",
            &[Piece::Card("Hot corners"), Piece::Own("corners")],
        ),
    ],
    below: &[],
};

pub(super) static FILES: Part = Part {
    title: "Files",
    glyph: "\u{e8b7}",
    above: &[Piece::FileManager, Piece::Card("Folders")],
    topics: &[],
    below: &[Piece::Own("files")],
};

pub(super) static EXTENSIONS: Part = Part {
    title: "Extensions",
    glyph: "\u{ea86}",
    above: &[
        Piece::Extensions,
        Piece::Market(&[OfferKind::Extension, OfferKind::TilingLayout]),
    ],
    topics: &[],
    below: &[],
};

pub(super) static SYSTEM: Part = Part {
    title: "System",
    glyph: "\u{e713}",
    above: &[],
    topics: &[
        topic(
            "Updates",
            "\u{e895}",
            &[Piece::Card(updates::CARD), Piece::Own("updates")],
        ),
        topic(
            "Startup apps",
            "\u{ec4a}",
            &[Piece::Startup, Piece::Own("startup")],
        ),
        topic(
            "Notifications",
            "\u{ea8f}",
            &[
                Piece::Card("Notifications"),
                Piece::Own("notifications"),
                Piece::Own("notification-rules"),
            ],
        ),
        topic(
            "Flyouts and notices",
            "\u{e767}",
            &[Piece::Own("flyouts"), Piece::Own("notices")],
        ),
        topic("Night light", "\u{f08c}", &[Piece::Own("night")]),
        topic("Motion and power", "\u{e945}", &[Piece::Own("performance")]),
        topic("Clipboard", "\u{e77f}", &[Piece::Own("clipboard")]),
        topic("Picker of colors", "\u{ef3c}", &[Piece::Own("picker")]),
        topic("Language", "\u{f2b7}", &[Piece::Language]),
    ],
    below: &[Piece::Links],
};
