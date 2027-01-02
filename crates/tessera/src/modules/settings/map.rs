// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Where everything stands in the settings: the parts of the rail, and
//! the topics of a part, each on a page of its own, so that a part opens
//! as a short list of what is set.

use super::parts::{
    BARS, DESKTOP, EXTENSIONS, FILES, ISLAND, LOOK, Part, Piece, START, SYSTEM, Topic, WINDOWS,
};
use crate::extension::registry::Kind as OfferKind;

/// A part of the settings, a line of the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Section {
    Look,
    Desktop,
    Bars,
    Island,
    Start,
    Windows,
    Files,
    Extensions,
    System,
}

impl Section {
    pub(super) const ALL: [Self; 9] = [
        Self::Look,
        Self::Desktop,
        Self::Bars,
        Self::Island,
        Self::Start,
        Self::Windows,
        Self::Files,
        Self::Extensions,
        Self::System,
    ];

    pub(super) fn part(self) -> &'static Part {
        match self {
            Self::Look => &LOOK,
            Self::Desktop => &DESKTOP,
            Self::Bars => &BARS,
            Self::Island => &ISLAND,
            Self::Start => &START,
            Self::Windows => &WINDOWS,
            Self::Files => &FILES,
            Self::Extensions => &EXTENSIONS,
            Self::System => &SYSTEM,
        }
    }

    /// Its place in the rail.
    pub(super) fn place(self) -> usize {
        { Self::ALL.iter().position(|other| *other == self) }.unwrap_or_default()
    }
}

/// A page of the settings: a part, or one of its topics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Route {
    pub section: Section,
    /// Counts the topics of the part.
    pub topic: Option<usize>,
}

/// The page of the ready-made desktops.
pub(super) const SCENES_PAGE: Route = Route {
    section: Section::Look,
    topic: Some(0),
};

/// What links and documents written for earlier settings call a page that
/// has another name now.
const FORMER: &[(&str, &str)] = &[
    ("general", "System"),
    ("notch", "Island"),
    ("widgets", "How the widgets look"),
    ("themes", "Theme"),
    ("startup", "Startup apps"),
];

impl Route {
    pub(super) const fn of(section: Section) -> Self {
        Self {
            section,
            topic: None,
        }
    }

    /// Every page, each part before its topics.
    pub(super) fn all() -> impl Iterator<Item = Self> {
        Section::ALL.into_iter().flat_map(|section| {
            let topics = 0..section.part().topics.len();
            let topics = topics.map(move |topic| Self {
                section,
                topic: Some(topic),
            });
            std::iter::once(Self::of(section)).chain(topics)
        })
    }

    /// The page called `name` in any case: a part by its English title or
    /// in one word, a topic by its title, either by its former name.
    pub(super) fn named(name: &str) -> Option<Self> {
        let titled = |name: &str| {
            let parts = Self::all().filter(|page| page.topic.is_none());
            let known = |page: &Self| {
                page.title().eq_ignore_ascii_case(name)
                    || page.topic.is_none()
                        && format!("{:?}", page.section).eq_ignore_ascii_case(name)
            };
            // A part goes before a topic of the same name.
            parts.chain(Self::all()).find(known)
        };
        let former = { FORMER.iter() }.find(|(former, _)| former.eq_ignore_ascii_case(name));
        titled(name).or_else(|| titled(former?.1))
    }

    pub(super) fn topic(self) -> Option<&'static Topic> {
        self.section.part().topics.get(self.topic?)
    }

    pub(super) fn title(self) -> &'static str {
        { self.topic() }.map_or(self.section.part().title, |topic| topic.title)
    }

    /// What stands on the page itself.
    pub(super) fn pieces(self) -> Vec<Piece> {
        let part = self.section.part();
        match self.topic() {
            Some(topic) => topic.pieces.to_vec(),
            None => [part.above, part.below].concat(),
        }
    }

    /// The page the card `name` stands on.
    pub(super) fn of_card(name: &str) -> Option<Self> {
        Self::all().find(|page| {
            { page.pieces().into_iter() }
                .any(|piece| matches!(piece, Piece::Card(card) if card == name))
        })
    }

    /// The page the cards of the group `name` stand on.
    pub(super) fn of_group(name: &str) -> Option<Self> {
        Self::all().find(|page| {
            { page.pieces().into_iter() }
                .any(|piece| matches!(piece, Piece::Own(group) if group == name))
        })
    }

    /// The page whose marketplace offers `kind`.
    pub(super) fn of_offers(kind: OfferKind) -> Option<Self> {
        Self::all().find(|page| page.offers().is_some_and(|kinds| kinds.contains(&kind)))
    }

    /// The kinds the marketplace of the page shows, if it has one.
    pub(super) fn offers(self) -> Option<&'static [OfferKind]> {
        self.pieces().into_iter().find_map(|piece| match piece {
            Piece::Market(kinds) => Some(kinds),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::settings::{extras, own};

    #[test]
    fn every_card_stands_on_one_page() {
        for setting in extras::every() {
            let holds = |page: &Route| page.pieces().contains(&Piece::Card(setting.card));
            let pages = Route::all().filter(holds).count();
            assert_eq!(pages, 1, "the card `{}`", setting.card);
        }
        for page in Route::all() {
            for piece in page.pieces() {
                if let Piece::Card(name) = piece {
                    let known = extras::every().any(|setting| setting.card == name);
                    assert!(known, "no setting stands on `{name}`");
                }
            }
        }
    }

    #[test]
    fn every_group_of_declared_cards_stands_on_one_page() {
        // What opens under a bar, a popup and a card of the desktop.
        const WITHIN: [&str; 3] = ["surface", "popup", "card"];
        let holds = |page: &Route, group| page.pieces().contains(&Piece::Own(group));
        for card in own::cards() {
            let pages = Route::all().filter(|page| holds(page, card.group)).count();
            let wanted = usize::from(!WITHIN.contains(&card.group));
            assert_eq!(pages, wanted, "the group `{}`", card.group);
        }
        for page in Route::all() {
            for piece in page.pieces() {
                if let Piece::Own(group) = piece {
                    let known = own::cards().iter().any(|card| card.group == group);
                    assert!(known, "no card is of `{group}`");
                }
            }
        }
    }

    #[test]
    fn a_link_finds_a_page_by_its_name_and_by_the_one_it_had() {
        let titled = |name: &str| Route::named(name).map(Route::title);
        // The names of the parts of 0.7.
        for (name, title) in [
            ("General", "System"),
            ("startup", "Startup apps"),
            ("bars", "Bars and dock"),
            ("desktop", "Desktop"),
            ("notch", "Island"),
            ("widgets", "How the widgets look"),
            ("dock", "Dock"),
            ("tray", "Tray"),
            ("files", "Files"),
            ("windows", "Windows and keys"),
            ("keys", "Keys"),
            ("themes", "Theme"),
            ("extensions", "Extensions"),
        ] {
            assert_eq!(titled(name), Some(title));
        }
        assert_eq!(titled("window switcher"), Some("Window switcher"));
        assert_eq!(titled("nowhere"), None);
    }
}
