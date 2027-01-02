// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The cards of what Tessera declares can be set, those of entries there
//! can be several of, such as rules, and the popups with their widgets.

use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, Window, div};

use super::labels::widget_label;
use super::own::{self, Entries, Of, OwnCard};
use super::owners::{Owner, edit_value};
use super::tuning::inset;
use super::{Control, Face, ICON_REMOVE, Settings, card, note, wrap};
use crate::config::edit::{Base, Shelf};
use crate::config::{Config, PopupConfig, WidgetSpec};
use crate::i18n::Language;
use crate::module::WidgetRegistry;
use crate::theme::Theme;

const ICON_EDIT: &str = "\u{e70f}";

/// The entries a popup of the layout is one of.
const POPUP: &str = "popup";

/// `spec` as the file writes it.
fn written(spec: &WidgetSpec) -> toml::Value {
    if spec.options.is_empty() && spec.popup.is_none() {
        return spec.widget.clone().into();
    }
    let mut table = spec.options.clone();
    table.insert("widget".into(), spec.widget.clone().into());
    table.extend(spec.popup.clone().map(|popup| (POPUP.into(), popup.into())));
    table.into()
}

/// `popup` as an entry of the file.
fn entry_of(popup: &PopupConfig) -> Vec<(String, toml_edit::Value)> {
    let widgets = |specs: &[WidgetSpec]| -> toml::Value {
        specs.iter().map(written).collect::<Vec<_>>().into()
    };
    let place = format!("{:?}", popup.place).to_lowercase();
    let mut entry: Vec<(&str, toml::Value)> = vec![
        ("name", popup.name.clone().into()),
        ("place", place.into()),
        ("width", f64::from(popup.width).into()),
        ("height", f64::from(popup.height).into()),
        ("content", widgets(&popup.content)),
    ];
    if !popup.side.is_empty() {
        entry.push(("side", widgets(&popup.side)));
    }
    let entry = entry.into_iter();
    entry
        .map(|(key, value)| (key.to_owned(), edit_value(&value)))
        .collect()
}

impl Settings {
    /// Does what the cards of entries ask for; whether `control` is one of
    /// them.
    pub(super) fn act_entries(&mut self, control: &Control, cx: &mut Context<Self>) -> bool {
        match *control {
            Control::OpenEntry(path, index) => {
                let asked = Some((path, index));
                self.opened_entry = if self.opened_entry == asked {
                    None
                } else {
                    asked
                };
                cx.notify();
            }
            Control::AddEntry(path) => {
                let Some((_, entries)) = own::entry_card(path) else {
                    return true;
                };
                let new: Vec<_> = { entries.new.iter() }
                    .map(|(key, value)| (key.clone(), edit_value(value)))
                    .collect();
                self.opened_entry = Some((path, self.entries(path).len()));
                self.change(cx, |file| file.add_entry(path, &new));
            }
            Control::DropEntry(path, index) => {
                self.opened_entry = None;
                self.tuned = None;
                self.change(cx, |file| file.remove_entry(path, index));
            }
            Control::OwnPopup(index) => {
                let name = self.popups.get(index);
                let registry = cx.global::<WidgetRegistry>();
                let popup = name.and_then(|name| registry.popup(name));
                if let Some(entry) = popup.map(entry_of) {
                    self.change(cx, |file| file.add_entry(POPUP, &entry));
                }
            }
            _ => return false,
        }
        true
    }

    /// The cards of `group`.
    pub(super) fn own_cards(
        &mut self,
        group: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let language = Language::of(cx);
        let mut cards = Vec::new();
        for card in own::cards().iter().filter(|card| card.group == group) {
            cards.push(match &card.of {
                Of::Table(path) => {
                    let set = self.filled_set(&card.set, cx);
                    let title = language.say(card.title).into();
                    let owner = Owner::Table(path);
                    self.declared_card(owner, title, &set, &[], card.remark, None, window, cx)
                }
                Of::Entries(entries) => self.entries_card(card, entries, window, cx),
            });
        }
        cards
    }

    /// The card of the entries of `entries`: a line for each, what the one
    /// that is open holds under it, and the button that adds one.
    fn entries_card(
        &mut self,
        own: &'static OwnCard,
        entries: &'static Entries,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let path = entries.path;
        let mut body = self.card(&theme, language, own.title);
        if let Some(remark) = own.remark {
            body = body.child(note(&theme, language.say(remark)));
        }
        for (index, entry) in self.entries(path).iter().enumerate() {
            let title = entries.title(own, index, entry, language);
            let open = Control::OpenEntry(path, index);
            let drop = Control::DropEntry(path, index);
            let buttons = [(open, ICON_EDIT), (drop, ICON_REMOVE)]
                .map(|(control, glyph)| self.control(control, Face::Glyph(glyph), window, cx));
            let line = div()
                .flex()
                .items_center()
                .gap(theme.spacing.tiny)
                .child(div().flex_1().min_w_0().truncate().child(title))
                .children(buttons);
            body = body.child(line);
            body = body.children(self.open_entry(path, index, window, cx));
        }
        let face = Face::Chip {
            text: language.say("Add").into(),
            selected: true,
        };
        let add = self.control(Control::AddEntry(path), face, window, cx);
        body.child(div().flex().child(add)).into_any_element()
    }

    /// What the entry at `index` of `path` holds, while it is open.
    pub(super) fn open_entry(
        &mut self,
        path: &'static str,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if self.opened_entry != Some((path, index)) {
            return None;
        }
        let theme = *cx.global::<Theme>();
        let (own, _) = own::entry_card(path)?;
        let set = self.filled_set(&own.set, cx);
        let rows = self.declared_rows(&Owner::Entry(path, index), &set, window, cx);
        Some(inset(&theme).children(rows))
    }

    /// The button that opens the rest of what the entry at `index` of
    /// `path` can have set, and that while it is open.
    pub(super) fn more_of(
        &mut self,
        path: &'static str,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let face = Face::Chip {
            text: Language::of(cx).say("More options").into(),
            selected: self.opened_entry == Some((path, index)),
        };
        let more = self.control(Control::OpenEntry(path, index), face, window, cx);
        let more = div().flex().child(more).into_any_element();
        let open = self.open_entry(path, index, window, cx);
        std::iter::once(more)
            .chain(open.map(IntoElement::into_any_element))
            .collect()
    }

    /// A card for each popup of the layout with its widgets, and the
    /// popups that come with Tessera, to change one of them.
    pub(super) fn popup_cards(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut cards = Vec::new();
        for (index, popup) in config.popups.iter().enumerate() {
            let face = Face::Chip {
                text: language.say("Remove the popup").into(),
                selected: false,
            };
            let remove = self.control(Control::DropEntry(POPUP, index), face, window, cx);
            // Widgets and actions open it by its name.
            let title = match widget_label(&popup.name) {
                Some(label) => format!("{} \u{b7} {}", language.say(label), popup.name),
                None => popup.name.clone(),
            };
            let mut body = card(&theme, title);
            for (side, title) in [(false, "Widgets"), (true, "Second column")] {
                let base = Base::Popup(index, side);
                body = body
                    .child(note(&theme, language.say(title)))
                    .children(self.shelf(Shelf::from(base), config, window, cx))
                    .children(self.tuning(base, config, window, cx));
            }
            let body = body
                .children(self.more_of(POPUP, index, window, cx))
                .child(div().flex().justify_end().child(remove));
            cards.push(body.into_any_element());
        }
        let own = |name: &String| config.popups.iter().any(|popup| popup.name == *name);
        let others: Vec<(usize, String)> = { self.popups.iter().cloned().enumerate() }
            .filter(|(_, name)| !own(name))
            .collect();
        let named = |name: String| match widget_label(&name) {
            Some(label) => language.say(label).to_owned(),
            None => name,
        };
        let others: Vec<AnyElement> = { others.into_iter() }
            .map(|(index, name)| {
                let face = Face::Chip {
                    text: named(name).into(),
                    selected: false,
                };
                self.control(Control::OwnPopup(index), face, window, cx)
            })
            .collect();
        let remark = "Popups that come with Tessera. A click on one puts it into your layout, where it can be changed; removed from there, it is again as it comes.";
        let add = Face::Chip {
            text: language.say("New popup").into(),
            selected: true,
        };
        let add = self.control(Control::AddEntry(POPUP), add, window, cx);
        let rest = { self.card(&theme, language, "More popups") }
            .child(note(&theme, language.say(remark)))
            .child(wrap(&theme).children(others))
            .child(div().flex().child(add));
        cards.push(rest.into_any_element());
        cards
    }
}
