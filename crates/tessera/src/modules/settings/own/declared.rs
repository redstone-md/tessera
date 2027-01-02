// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Reads what is declared of the configuration.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::modules::settings::owners::Owner;
use crate::options::{OptionDecl, OptionSet};
use crate::theme::{OWN_TOUCHES, touches};

pub(super) const FILES: &[&str] = &[
    include_str!("bars.toml"),
    include_str!("desktop.toml"),
    include_str!("files.toml"),
    include_str!("island.toml"),
    include_str!("looks.toml"),
    include_str!("meters.toml"),
    include_str!("rules.toml"),
    include_str!("start.toml"),
    include_str!("system.toml"),
    include_str!("tiling.toml"),
    include_str!("widgets.toml"),
    include_str!("windows.toml"),
];

/// What every widget can have set besides its own options.
pub(super) const SHARED: &str = include_str!("shared.toml");

/// A file of `own/`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OwnFile {
    #[serde(default)]
    pub(super) card: Vec<CardFile>,
    #[serde(default)]
    pub(super) widget: Vec<WidgetFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CardFile {
    group: String,
    title: String,
    table: Option<String>,
    entries: Option<String>,
    #[serde(default)]
    named_by: Vec<String>,
    #[serde(default)]
    new: toml::Table,
    remark: Option<String>,
    pub(super) setting: Vec<OptionDecl>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WidgetFile {
    names: Vec<String>,
    shelf: Option<String>,
    #[serde(default)]
    pub(super) setting: Vec<OptionDecl>,
}

/// What a card sets.
pub(in crate::modules::settings) enum Of {
    /// The keys of a table, or of the top of the file without a name.
    Table(&'static str),
    /// The entries of a list of tables.
    Entries(Entries),
}

pub(in crate::modules::settings) struct Entries {
    pub path: &'static str,
    /// The keys whose values tell one entry from another.
    pub named_by: Vec<String>,
    /// What an entry holds as it is added.
    pub new: toml::Table,
}

/// A card of settings.
pub(in crate::modules::settings) struct OwnCard {
    /// The piece of a page it is on.
    pub group: &'static str,
    pub title: &'static str,
    pub remark: Option<&'static str>,
    pub of: Of,
    pub set: OptionSet,
}

/// The options of the widgets of these names.
pub(super) struct OwnWidget {
    names: Vec<String>,
    /// The option that lists other widgets.
    shelf: Option<String>,
    pub(super) set: OptionSet,
}

pub(super) struct Declared {
    pub(super) cards: Vec<OwnCard>,
    pub(super) widgets: Vec<OwnWidget>,
    pub(super) shared: OptionSet,
}

fn usable(decls: Vec<OptionDecl>) -> OptionSet {
    let (set, problems) = OptionSet::checked(decls);
    for problem in problems {
        report!("the settings of Tessera: {problem}");
    }
    set
}

/// Keeps `text` for as long as Tessera runs; each is read once.
fn kept(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn read(text: &str) -> OwnFile {
    toml::from_str(text).unwrap_or_else(|error| {
        report!("the settings of Tessera: {error}");
        OwnFile {
            card: Vec::new(),
            widget: Vec::new(),
        }
    })
}

pub(super) fn declared() -> &'static Declared {
    static DECLARED: OnceLock<Declared> = OnceLock::new();
    DECLARED.get_or_init(|| {
        let (mut cards, mut widgets) = (Vec::new(), Vec::new());
        for file in FILES.iter().map(|text| read(text)) {
            cards.extend(file.card.into_iter().map(|card| OwnCard {
                group: kept(card.group),
                title: kept(card.title),
                remark: card.remark.map(kept),
                of: match card.entries {
                    Some(path) => Of::Entries(Entries {
                        path: kept(path),
                        named_by: card.named_by,
                        new: card.new,
                    }),
                    None => Of::Table(card.table.map_or("", kept)),
                },
                set: usable(card.setting),
            }));
            widgets.extend(file.widget.into_iter().map(|widget| OwnWidget {
                names: widget.names,
                shelf: widget.shelf,
                set: usable(widget.setting),
            }));
        }
        let shared = read(SHARED).widget.into_iter().flat_map(|one| one.setting);
        Declared {
            cards,
            widgets,
            shared: usable(shared.collect()),
        }
    })
}

/// Every card, in the order of the files.
pub(in crate::modules::settings) fn cards() -> &'static [OwnCard] {
    &declared().cards
}

/// The card of the entries of `path`.
pub(in crate::modules::settings) fn entry_card(
    path: &str,
) -> Option<(&'static OwnCard, &'static Entries)> {
    cards().iter().find_map(|card| match &card.of {
        Of::Entries(entries) if entries.path == path => Some((card, entries)),
        _ => None,
    })
}

/// The option of the widget `name` that lists other widgets.
pub(in crate::modules::settings) fn shelf_of(name: &str) -> Option<&'static str> {
    { declared().widgets.iter() }
        .filter(|widget| widget.names.iter().any(|known| known == name))
        .find_map(|widget| widget.shelf.as_deref())
}

/// What can be set on the widget `name`: its options, and what every
/// widget has.
pub(in crate::modules::settings) fn set_of_widget(name: &str) -> OptionSet {
    let own = { declared().widgets.iter() }
        .filter(|widget| widget.names.iter().any(|known| known == name))
        .flat_map(|widget| &widget.set.decls);
    let decls = own.chain(&declared().shared.decls).cloned().collect();
    OptionSet { decls }
}

/// A setting the search can find.
pub(in crate::modules::settings) struct Findable {
    pub owner: Owner,
    pub decl: &'static OptionDecl,
    /// The card it is on, or `None` for a token of the theme and for an
    /// option of the widget its owner names.
    pub card: Option<&'static OwnCard>,
}

/// Every setting the search can find: those of the tables, and the options
/// of the widgets.
pub(in crate::modules::settings) fn findable() -> impl Iterator<Item = Findable> {
    let of_cards = cards().iter().filter_map(|card| match card.of {
        Of::Table(path) => Some(card.set.decls.iter().map(move |decl| Findable {
            owner: Owner::Table(path),
            decl,
            card: Some(card),
        })),
        Of::Entries(_) => None,
    });
    let of_widgets = declared().widgets.iter().flat_map(|widget| {
        widget.names.iter().flat_map(|name| {
            widget.set.decls.iter().map(move |decl| Findable {
                owner: Owner::Every(name),
                decl,
                card: None,
            })
        })
    });
    let of_theme = touches().decls.iter().map(|decl| Findable {
        owner: Owner::Theme(OWN_TOUCHES.to_owned()),
        decl,
        card: None,
    });
    of_cards.flatten().chain(of_theme).chain(of_widgets)
}

/// The names of the widgets that have options.
pub(in crate::modules::settings) fn widget_names() -> impl Iterator<Item = &'static str> {
    { declared().widgets.iter() }
        .filter(|widget| !widget.set.is_empty())
        .flat_map(|widget| widget.names.iter().map(String::as_str))
}
