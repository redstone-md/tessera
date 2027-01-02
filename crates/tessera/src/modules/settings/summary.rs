// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What is set on a page, in a word or two, as the line that opens the
//! page says it.

use gpui::SharedString;

use super::parts::{Piece, Topic};
use super::{Kind, Setting, Settings, Target, extras, updates};
use crate::config::Config;
use crate::config::arrangements::{DESKS, LAYOUTS, START, STARTS, same_bars, same_start};
use crate::config::gallery::DESK_WIDGETS;
use crate::config::scenes::SCENES;
use crate::i18n::Language;
use crate::looks::{self, LOOKS};
use crate::theme::{BUILTIN_THEME, OWN_TOUCHES};

/// The texts a system or Tessera itself is named by, which are not
/// translated; as a word one of them is a part of the settings.
pub(super) fn named(name: &'static str, language: Language) -> SharedString {
    match name {
        "Windows" => name.into(),
        name => language.say(name).into(),
    }
}

/// What is set by hand rather than taken as it comes.
pub(super) const OWN: &str = "Your own";

impl Setting {
    /// Whether the setting is shown with `config`: what it depends on is
    /// on, and the widget it is of is in the layout.
    pub(super) fn is_shown(&self, config: &Config) -> bool {
        let there = match self.target {
            Target::Widget(widget, _) => config.widget(widget).is_some(),
            _ => true,
        };
        there && self.shown.now(config)
    }
}

impl Settings {
    /// Whether `topic` has anything to show: one of settings alone has
    /// not where none of its widgets is in the layout, or what they depend
    /// on is off.
    pub(super) fn is_met(&self, topic: &Topic, config: &Config) -> bool {
        topic.pieces.iter().any(|piece| match piece {
            Piece::Card(name) => {
                extras::every().any(|setting| setting.card == *name && setting.is_shown(config))
            }
            Piece::Pins => config.pinned().is_some(),
            _ => true,
        })
    }

    /// What is set under `topic`.
    pub(super) fn summary(
        &self,
        topic: &Topic,
        config: &Config,
        language: Language,
    ) -> Option<SharedString> {
        let said = |name: &'static str| SharedString::from(language.say(name));
        let counted = |count: usize| SharedString::from(count.to_string());
        let summary = match topic.pieces.first()? {
            Piece::Looks => looks::current(config).map_or(said(OWN), |look| said(LOOKS[look].name)),
            Piece::Scenes => self.scene_in_use(config).map_or(said(OWN), said),
            Piece::Themes => {
                let id = config.theme.as_deref().unwrap_or(BUILTIN_THEME);
                self.themes.title(id, language)
            }
            Piece::Touches => {
                let own = config.theme_options.get(OWN_TOUCHES);
                own.filter(|own| !own.is_empty())
                    .map_or(said("As the theme says"), |own| counted(own.len()))
            }
            Piece::IconPacks => match config.icon_packs.first() {
                Some(pack) => pack.clone().into(),
                None => said("None"),
            },
            Piece::AppIcons => match config.icons.len() {
                0 => said("None"),
                chosen => counted(chosen),
            },
            Piece::Desks => {
                let desks = { self.offered.desks.iter() }.position(|desk| *desk == config.cards);
                desks.map_or(said(OWN), |index| said(DESKS[index].0))
            }
            Piece::DeskWidgets => {
                let lying = { DESK_WIDGETS.iter() }
                    .filter(|widget| widget.place_in(&config.cards).is_some());
                counted(lying.count())
            }
            Piece::DeskCards => counted(config.cards.len()),
            Piece::Popups => counted(config.popups.len()),
            Piece::Arrangements => {
                let used = self.arrangement_in_use(config);
                used.map_or(said(OWN), |name| named(name, language))
            }
            Piece::Bars => counted(config.surfaces.len()),
            Piece::Pins => counted(config.pinned()?.len()),
            Piece::Starts => {
                let used = config.popups.iter().find(|popup| popup.name == START)?;
                let start = { self.offered.starts.iter() }.position(|own| same_start(used, own));
                start.map_or(said(OWN), |index| named(STARTS[index].0, language))
            }
            Piece::Keys => counted(config.keys.len()),
            Piece::Language => language.name().into(),
            Piece::Card(updates::CARD) => env!("CARGO_PKG_VERSION").into(),
            Piece::Card(_) => return self.summary_of_cards(topic, config, language),
            _ => return None,
        };
        Some(summary)
    }

    /// The scene in use, by its name.
    pub(super) fn scene_in_use(&self, config: &Config) -> Option<&'static str> {
        let scenes = self.offered.scenes.iter().zip(SCENES);
        { scenes.into_iter() }
            .find(|((own, _), scene)| scene.is_in_use(own, config))
            .map(|(_, scene)| scene.name)
    }

    /// The arrangement of the bars in use, by its name.
    pub(super) fn arrangement_in_use(&self, config: &Config) -> Option<&'static str> {
        { self.offered.layouts.iter().zip(LAYOUTS) }
            .find(|(bars, _)| same_bars(bars, &config.surfaces))
            .map(|(_, (name, _))| name)
    }

    /// What the cards of `topic` have set: how many of the switches are on
    /// where there is nothing else, and what is chosen first otherwise.
    fn summary_of_cards(
        &self,
        topic: &Topic,
        config: &Config,
        language: Language,
    ) -> Option<SharedString> {
        let shown: Vec<_> = extras::every()
            .filter(|setting| topic.pieces.contains(&Piece::Card(setting.card)))
            .filter(|setting| setting.is_shown(config))
            .collect();
        let switched = |setting: &Setting| match setting.kind {
            Kind::Switch { on, off } => {
                let current = self.current(setting.target);
                Some(Kind::is_on(on, off, current.as_ref()))
            }
            _ => None,
        };
        let switches: Vec<bool> = shown.iter().filter_map(|one| switched(one)).collect();
        if switches.len() > 1 && switches.len() == shown.len() {
            let on = switches.iter().filter(|on| **on).count();
            return Some(format!("{on} / {}", switches.len()).into());
        }
        // Of several cards no one setting tells more than the others.
        let cards = topic.pieces.iter();
        if cards
            .filter(|piece| matches!(piece, Piece::Card(_)))
            .count()
            > 1
        {
            return None;
        }
        let first = shown.first()?;
        if let Some(on) = switched(first) {
            return Some(language.say(if on { "On" } else { "Off" }).into());
        }
        let current = self.current(first.target);
        if let Kind::Count { unset, .. } = first.kind {
            let number = current.as_ref().and_then(toml::Value::as_integer);
            let unset = || language.say(unset).to_owned();
            return Some(
                number
                    .map_or_else(unset, |number| number.to_string())
                    .into(),
            );
        }
        let answer = { first.kind.offered(language).into_iter() }
            .find(|(_, answer)| answer.is(current.as_ref()));
        Some(answer.map_or_else(|| language.say(OWN).into(), |(text, _)| text))
    }
}
