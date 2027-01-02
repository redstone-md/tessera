// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The search over the settings: the pages whose name has what is typed,
//! and the settings themselves, to be changed where they are found.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, KeyDownEvent, ParentElement, Styled,
    div,
};

use super::controls::RowKey;
use super::map::Route;
use super::own::{self, Findable};
use super::owners::Owner;
use super::page::{line_of, note, ruled};
use super::pages::{Entrance, list};
use super::touches::touch;
use super::{RAIL_ITEM, Settings, extras, ground, widget_label, widget_name};
use crate::config::Config;
use crate::field::TextField;
use crate::i18n::Language;
use crate::options::{Label, OptionSet};
use crate::theme::Theme;

const ICON_SEARCH: &str = "\u{e721}";

/// The page of the tokens of the theme.
const TOUCHES_PAGE: &str = "Colors, sizes and motion";

/// The most pages and the most settings that are listed.
const MOST_PAGES: usize = 6;
const MOST_SETTINGS: usize = 14;

/// Whether each word of `query` is in one of `texts`, said in `language`
/// or in English.
fn matches(query: &str, texts: &[&str], language: Language) -> bool {
    let said: Vec<String> = { texts.iter() }
        .flat_map(|text| [text.to_lowercase(), language.translate(text).to_lowercase()])
        .collect();
    { query.split_whitespace() }.all(|word| said.iter().any(|text| text.contains(word)))
}

/// What `query`, in small letters, finds: pages, and settings by their
/// place among all.
fn found(query: &str, language: Language) -> (Vec<Route>, Vec<usize>) {
    let pages = Route::all()
        .filter(|page| matches(query, &[page.title()], language))
        .collect();
    let settings = { extras::every().enumerate() }
        .filter(|(_, setting)| matches(query, &[setting.title, setting.card], language))
        .map(|(index, _)| index)
        .collect();
    (pages, settings)
}

/// The declared settings `query` finds.
fn found_declared(query: &str, language: Language) -> impl Iterator<Item = Findable> {
    own::findable().filter(move |one| {
        let of = match (one.card, &one.owner) {
            (Some(card), _) => card.title,
            (None, Owner::Every(widget)) => widget_label(widget).unwrap_or(widget),
            _ => TOUCHES_PAGE,
        };
        matches(query, &[&one.decl.label.english(), of], language)
    })
}

impl Settings {
    /// Where `found` stands, if it can be set now: what it depends on is
    /// set, and the widget it is of is in the layout.
    fn place_of(&self, found: &Findable, config: &Config, language: Language) -> Option<String> {
        let written = self.values_of(&found.owner).unwrap_or_default();
        let set = match (found.card, &found.owner) {
            (Some(card), _) => card.set.clone(),
            (None, Owner::Every(name)) => own::set_of_widget(name),
            _ => OptionSet::default(),
        };
        if !OptionSet::visible(found.decl, &set.resolve_table(&written).values) {
            return None;
        }
        match (found.card, &found.owner) {
            (Some(card), _) => {
                let page = Route::of_group(card.group)?;
                let (page, card) = (page.title(), card.title);
                Some(match page == card {
                    true => language.say(card).to_owned(),
                    false => format!("{} · {}", language.say(page), language.say(card)),
                })
            }
            (None, Owner::Every(name)) => {
                config.widget(name)?;
                Some(widget_name(name, &self.widget_labels, language))
            }
            _ => {
                let section = found.decl.section.as_ref()?.text(language);
                Some(format!("{} \u{b7} {section}", language.say(TOUCHES_PAGE)))
            }
        }
    }

    /// The field the search is typed into.
    pub(super) fn search_field(cx: &mut Context<Self>) -> Entity<TextField> {
        let hint = Language::of(cx).say("Search settings");
        let field = cx.new(|cx| {
            { TextField::new(hint.into(), cx).with_height(RAIL_ITEM) }.with_glyph(ICON_SEARCH)
        });
        cx.observe(&field, |this: &mut Self, field, cx| {
            let typed = field.read(cx).text().trim().to_lowercase();
            let query = (!typed.is_empty()).then_some(typed);
            if this.query != query {
                // What is found comes in once, not with every letter.
                if this.query.is_some() != query.is_some() {
                    this.come_in(Entrance::default());
                }
                this.query = query;
                this.declared.scroll.set_offset(gpui::Point::default());
                cx.notify();
            }
        })
        .detach();
        field
    }

    /// Leaves the search, if one is under way.
    pub(super) fn end_search(&mut self, cx: &mut App) -> bool {
        let searching = self.query.take().is_some();
        if searching {
            self.search.update(cx, |field, cx| field.clear(cx));
        }
        searching
    }

    /// Opens the first page that was found.
    pub(super) fn open_first_found(&mut self, cx: &mut Context<Self>) {
        let Some(query) = &self.query else { return };
        let (pages, settings) = found(query, Language::of(cx));
        let of_setting = || {
            let setting = extras::setting_at(*settings.first()?)?;
            Route::of_card(setting.card)
        };
        if let Some(page) = pages.first().copied().or_else(of_setting) {
            self.show(page, cx);
        }
    }

    /// Has a letter typed while no control has the keyboard begin a
    /// search; whether it did.
    pub(super) fn begin_search(
        &mut self,
        event: &KeyDownEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let pressed = &event.keystroke;
        let held = pressed.modifiers;
        let letter = { pressed.key_char.as_ref() }
            .filter(|text| text.chars().all(char::is_alphanumeric) && !text.is_empty())
            .filter(|_| !(held.control || held.alt || held.platform));
        let Some(letter) = letter.filter(|_| self.focus.is_focused(window)) else {
            return false;
        };
        self.search.update(cx, |field, cx| {
            field.put_text(letter, cx);
            field.focus(window);
        });
        true
    }

    /// The cards of what `query` finds.
    pub(super) fn found_cards(
        &mut self,
        query: &str,
        config: &Config,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let (pages, settings) = found(query, language);
        let mut cards = Vec::new();
        let mut rows = Vec::new();
        let met = |page: &Route| { page.topic() }.is_none_or(|topic| self.is_met(topic, config));
        let pages: Vec<_> = pages.into_iter().filter(met).take(MOST_PAGES).collect();
        for page in pages {
            let of = page
                .topic
                .map(|_| language.say(page.section.part().title).into());
            rows.push(self.topic_row(page, of, window, cx));
        }
        if !rows.is_empty() {
            let rows = ruled(&theme, rows);
            cards.push(list(&theme).children(rows).into_any_element());
        }
        let mut lines = Vec::new();
        for index in settings {
            let Some(setting) = extras::setting_at(index).filter(|one| one.is_shown(config)) else {
                continue;
            };
            if lines.len() == MOST_SETTINGS {
                break;
            }
            let chooser = self.chooser(index, window, cx);
            let part = Route::of_card(setting.card).map(|page| page.section.part().title);
            let stands = match part {
                Some(part) if part != setting.card => {
                    format!("{} · {}", language.say(part), language.say(setting.card))
                }
                _ => language.say(setting.card).to_owned(),
            };
            let label = div()
                .flex()
                .flex_col()
                .child(language.say(setting.title))
                .child(note(&theme, stands));
            lines.push(line_of(&theme, label, chooser).into_any_element());
        }
        for found in found_declared(query, language) {
            if lines.len() == MOST_SETTINGS {
                break;
            }
            let Some(place) = self.place_of(&found, config, language) else {
                continue;
            };
            let of_theme = matches!(found.owner, Owner::Theme(_));
            let touched = of_theme.then(|| touch(&found.decl.key, &theme)).flatten();
            let decl = touched.unwrap_or_else(|| found.decl.clone());
            let mut decl = self.filled(decl, cx);
            decl.description = Some(Label::Plain(place));
            let row = RowKey {
                key: decl.key.clone(),
                owner: found.owner,
            };
            let written = self.values_of(&row.owner).unwrap_or_default();
            let set = OptionSet {
                decls: vec![decl.clone()],
            };
            let resolved = set.resolve_table(&written).values;
            let (written, resolved) = (written.get(&decl.key), resolved.get(&decl.key));
            lines.push(self.declared_row(&row, &decl, written, resolved, window, cx));
        }
        if !lines.is_empty() {
            let lines = ruled(&theme, lines);
            cards.push(ground(&theme).children(lines).into_any_element());
        }
        if cards.is_empty() {
            cards.push(note(&theme, language.say("Nothing was found.")).into_any_element());
        }
        cards
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_found_by_words_of_its_title_or_card_in_either_language() {
        let titles = |query: &str, language| {
            let (pages, settings) = found(query, language);
            let pages = pages.into_iter().map(Route::title);
            let settings =
                { settings.into_iter() }.filter_map(|index| Some(extras::setting_at(index)?.title));
            pages.chain(settings).collect::<Vec<_>>()
        };
        assert!(titles("gap", Language::English).contains(&"Gap"));
        // The words may stand apart, the one in the card, the other in
        // the title.
        assert_eq!(titles("tiling gap", Language::English), ["Gap"]);
        let russian = titles("трей", Language::Russian);
        assert!(russian.contains(&"Tray") && russian.contains(&"Icons shown"));
        let declared = |query: &str| {
            let found = found_declared(query, Language::Russian);
            found.map(|one| one.decl.key.as_str()).collect::<Vec<_>>()
        };
        assert!(declared("picker").contains(&"zoom"));
        assert!(titles("no such setting", Language::English).is_empty());
    }
}
