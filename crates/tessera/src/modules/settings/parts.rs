// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What each part of the settings holds: its topics, and the cards on the
//! pages of both.

use super::updates;
use crate::extension::registry::Kind as OfferKind;
use crate::modules::app_icons;

/// What a page is put together of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// The card of this name, of the settings that stand on it.
    Card(&'static str),
    /// The desktop as it is now, in a picture.
    Now,
    Scenes,
    Looks,
    Themes,
    IconPacks,
    AppIcons,
    /// The marketplace, showing these kinds.
    Market(&'static [OfferKind]),
    Desks,
    DeskWidgets,
    DeskCards,
    Arrangements,
    Bars,
    Pins,
    Starts,
    Keys,
    FileManager,
    Extensions,
    Startup,
    Language,
    Links,
}

/// Something a part opens on a page of its own.
pub(super) struct Topic {
    pub title: &'static str,
    pub glyph: &'static str,
    pub pieces: &'static [Piece],
}

/// What a part holds: what is met at once, above and below its topics.
pub(super) struct Part {
    pub title: &'static str,
    pub glyph: &'static str,
    pub above: &'static [Piece],
    pub topics: &'static [Topic],
    pub below: &'static [Piece],
}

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
        topic("Looks", "\u{e91b}", &[Piece::Looks]),
        topic("Theme", "\u{e771}", &[Piece::Themes]),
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
        topic("Tray", "\u{e712}", &[Piece::Card("Tray")]),
    ],
    below: &[],
};

pub(super) static ISLAND: Part = Part {
    title: "Island",
    glyph: "\u{e75b}",
    above: &[Piece::Card("Island")],
    topics: &[
        topic("What it shows", "\u{e7b3}", &[Piece::Card("What it shows")]),
        topic("Player", "\u{e768}", &[Piece::Card("Player")]),
        topic(
            "Tabs of the notch",
            "\u{e8a9}",
            &[Piece::Card("Tabs of the notch")],
        ),
        topic(
            "Buttons of the notch",
            "\u{e7c9}",
            &[Piece::Card("Buttons of the notch")],
        ),
        topic(
            "Gestures of the notch",
            "\u{e815}",
            &[Piece::Card("Gestures of the notch")],
        ),
        topic("Assistant", "\u{e720}", &[Piece::Card("Assistant")]),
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
            &[Piece::Starts, Piece::Card("Start menu")],
        ),
        topic(
            "Search",
            "\u{e721}",
            &[
                Piece::Card("Search in the Start menu"),
                Piece::Card("Search field"),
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
        topic("Tiling", "\u{ecab}", &[Piece::Card("Tiling")]),
        topic(
            "Window switcher",
            "\u{e7c4}",
            &[Piece::Card("Window switcher")],
        ),
        topic("Workspaces", "\u{e737}", &[Piece::Card("Workspaces")]),
        topic("Keys", "\u{e765}", &[Piece::Keys]),
        topic("Keys of a Mac", "\u{e144}", &[Piece::Card("Keys of a Mac")]),
        topic("Hot corners", "\u{e744}", &[Piece::Card("Hot corners")]),
    ],
    below: &[],
};

pub(super) static FILES: Part = Part {
    title: "Files",
    glyph: "\u{e8b7}",
    above: &[Piece::FileManager, Piece::Card("Folders")],
    topics: &[],
    below: &[],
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
        topic("Updates", "\u{e895}", &[Piece::Card(updates::CARD)]),
        topic("Startup apps", "\u{ec4a}", &[Piece::Startup]),
        topic("Notifications", "\u{ea8f}", &[Piece::Card("Notifications")]),
        topic("Language", "\u{f2b7}", &[Piece::Language]),
    ],
    below: &[Piece::Links],
};
