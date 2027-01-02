// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What Tessera itself declares can be set: the keys of each table of the
//! configuration file and the options of each widget, in the files of
//! `own/`, written as an extension declares its settings. They are drawn
//! by the same controls.

use gpui::{App, SharedString};

pub(super) use self::declared::{
    Entries, Findable, Of, OwnCard, cards, entry_card, findable, set_of_widget, shelf_of,
    widget_names,
};
use super::Settings;
use super::owners::Owner;
use crate::actions::Actions;
use crate::i18n::Language;
use crate::options::{Choice, OptionDecl, OptionSet, text_of};

mod declared;
#[cfg(test)]
mod tests;

/// The choices that stand for what there is while Tessera runs.
const POPUPS: &str = "@popups";
const ACTIONS: &str = "@actions";

impl Settings {
    /// What Tessera declares of `key` for `owner`.
    pub(super) fn own_declaration(&self, owner: &Owner, key: &str, cx: &App) -> Option<OptionDecl> {
        let of_table = |path: &str| {
            let of = cards()
                .iter()
                .filter(|card| matches!(&card.of, Of::Table(table) if *table == path));
            of.filter_map(|card| card.set.get(key)).next().cloned()
        };
        let decl = match owner {
            Owner::Table(path) => of_table(path),
            Owner::Entry(path, _) => entry_card(path)?.0.set.get(key).cloned(),
            Owner::Placed(_, name) => set_of_widget(name).get(key).cloned(),
            Owner::Every(name) => set_of_widget(name).get(key).cloned(),
            Owner::Extension(_) | Owner::Theme(_) => None,
        };
        Some(self.filled(decl?, cx))
    }

    /// `decl` with what there is to choose now in place of what stands for
    /// it.
    pub(super) fn filled(&self, mut decl: OptionDecl, cx: &App) -> OptionDecl {
        let choice = |name: &String| Choice {
            value: name.clone().into(),
            label: None,
            overlay: None,
        };
        let stands = |choice: &Choice, name: &str| choice.value.as_str() == Some(name);
        let filled = decl.choices.iter().flat_map(|one| {
            if stands(one, POPUPS) {
                self.popups.iter().map(choice).collect()
            } else if stands(one, ACTIONS) {
                let names = { cx.try_global::<Actions>() }.map(Actions::names);
                names.unwrap_or_default().iter().map(choice).collect()
            } else {
                vec![one.clone()]
            }
        });
        decl.choices = filled.collect();
        decl
    }

    pub(super) fn filled_set(&self, set: &OptionSet, cx: &App) -> OptionSet {
        let decls = set.decls.iter().cloned();
        OptionSet {
            decls: decls.map(|decl| self.filled(decl, cx)).collect(),
        }
    }
}

impl Entries {
    /// What the entry `entry`, at `index`, is called on `card`.
    pub(super) fn title(
        &self,
        card: &OwnCard,
        index: usize,
        entry: &toml::Table,
        language: Language,
    ) -> SharedString {
        let said = |key: &String| {
            let value = entry.get(key)?;
            let decl = card.set.get(key);
            let choice = decl.and_then(|decl| decl.choices.get(decl.chosen(Some(value))?));
            Some(choice.map_or_else(|| text_of(value), |choice| choice.label(language)))
        };
        let said: Vec<String> = self.named_by.iter().filter_map(said).collect();
        match said.is_empty() {
            true => (index + 1).to_string().into(),
            false => format!("{}. {}", index + 1, said.join(" \u{b7} ")).into(),
        }
    }
}
