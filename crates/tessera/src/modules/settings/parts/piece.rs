// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the parts of the settings, their topics and their pages are made of.

use crate::extension::registry::Kind as OfferKind;

/// What a page is put together of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::modules::settings) enum Piece {
    /// The card of this name, of the settings that stand on it.
    Card(&'static str),
    /// The cards of this group Tessera declares ([`super::super::own`]).
    Own(&'static str),
    /// The options of each widget of the layout.
    EveryWidget,
    /// The popups of the layout with their widgets.
    Popups,
    /// The desktop as it is now, in a picture.
    Now,
    Scenes,
    Looks,
    Themes,
    /// The colors, sizes and springs of the theme, one by one.
    Touches,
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
pub(in crate::modules::settings) struct Topic {
    pub title: &'static str,
    pub glyph: &'static str,
    pub pieces: &'static [Piece],
}

/// What a part holds: what is met at once, above and below its topics.
pub(in crate::modules::settings) struct Part {
    pub title: &'static str,
    pub glyph: &'static str,
    pub above: &'static [Piece],
    pub topics: &'static [Topic],
    pub below: &'static [Piece],
}
