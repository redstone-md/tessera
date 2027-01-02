// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The options of one widget where it stands: a click on its chip opens
//! them under the bar, the popup or the card it is on, with the widgets
//! it holds itself, where it holds some.

use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, Window, div};

use super::owners::Owner;
use super::{
    Control, Face, Holder, ICON_REMOVE, Settings, heading, note, own, widget_name, widget_title,
    wrap,
};
use crate::config::Config;
use crate::config::edit::{Base, Shelf, Stand};
use crate::i18n::Language;
use crate::theme::Theme;

/// A part of a card set apart, as the list of widgets to add is.
pub(super) fn inset(theme: &Theme) -> Div {
    div()
        .p(theme.spacing.small + theme.spacing.tiny)
        .flex()
        .flex_col()
        .gap(theme.spacing.small + theme.spacing.tiny)
        .rounded(theme.in_card_radius())
        .bg(theme.colors.surface_container)
}

impl Settings {
    /// Opens the options of the widget at `stand`, or closes them.
    pub(super) fn tune(&mut self, stand: Stand, cx: &mut Context<Self>) {
        self.tuned = match self.tuned {
            // A widget another one holds gives way to that one.
            Some(open) if open == stand => None,
            _ => Some(stand),
        };
        self.adding = None;
        cx.notify();
    }

    /// Whether the options of the widget at `stand`, or of one it holds,
    /// are open.
    pub(super) fn is_tuned(&self, stand: Stand) -> bool {
        self.tuned == Some(stand) || self.tuned.and_then(holder_of) == Some(stand)
    }

    /// Does what the chips of a shelf and the names of the widgets ask
    /// for; whether `control` is one of them.
    pub(super) fn act_tuning(&mut self, control: &Control, cx: &mut Context<Self>) -> bool {
        match *control {
            Control::Tune(stand) => self.tune(stand, cx),
            Control::ShelfShift(stand, forward) => {
                self.tuned = holder_of(stand);
                self.change(cx, |file| file.shift_standing(stand, forward));
            }
            Control::ShelfTake(stand) => {
                self.tuned = holder_of(stand);
                self.change(cx, |file| file.take_standing(stand));
            }
            Control::Widget(name) => {
                self.every = (self.every != Some(name)).then_some(name);
                cx.notify();
            }
            _ => return false,
        }
        true
    }

    /// The widgets on `shelf` as chips, each with what moves it and takes
    /// it out, and the list of those to add.
    pub(super) fn shelf(
        &mut self,
        shelf: Shelf,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = *cx.global::<Theme>();
        let mut chips = Vec::new();
        for (index, spec) in config.shelf(shelf).iter().enumerate() {
            let stand = Stand { shelf, index };
            chips.push(self.widget_chip(stand, spec, window, cx));
        }
        let holder = Holder::Shelf(shelf);
        chips.push(self.add_chip(holder, window, cx));
        let chips = wrap(&theme).children(chips).into_any_element();
        let offers = self.offers(holder, window, cx);
        std::iter::once(chips)
            .chain(offers.map(IntoElement::into_any_element))
            .collect()
    }

    /// The options of the widget of `base` that are open, those of the
    /// widget that holds it over them.
    pub(super) fn tuning(
        &mut self,
        base: Base,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(tuned) = self.tuned.filter(|stand| stand.shelf.base == base) else {
            return Vec::new();
        };
        let stands = holder_of(tuned).into_iter().chain([tuned]);
        stands
            .filter_map(|stand| self.options_of(stand, config, window, cx))
            .collect()
    }

    /// What can be set on the widget at `stand`, and what it holds.
    fn options_of(
        &mut self,
        stand: Stand,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let spec = config.standing(stand)?;
        let title = widget_title(&spec, &self.widget_labels, language);
        let close = self.control(Control::Tune(stand), Face::Glyph(ICON_REMOVE), window, cx);
        let set = self.filled_set(&own::set_of_widget(&spec.widget), cx);
        let owner = Owner::Placed(stand, spec.widget.clone());
        let rows = self.declared_rows(&owner, &set, window, cx);
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .child(heading(&theme, title))
            .child(close);
        let mut body = inset(&theme).child(head).children(rows);
        // A widget another one holds has none of its own to hold.
        let inner = own::shelf_of(&spec.widget).filter(|_| stand.shelf.inner.is_none());
        if let Some(key) = inner {
            let shelf = Shelf {
                base: stand.shelf.base,
                inner: Some((stand.index, key)),
            };
            let holds = "What it holds; a click on one opens its options.";
            body = body
                .child(note(&theme, language.say(holds)))
                .children(self.shelf(shelf, config, window, cx));
        }
        Some(body.into_any_element())
    }

    /// The widgets in the layout that have options, and the options of the
    /// one chosen, set wherever it stands.
    pub(super) fn every_widget(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let met = own::widget_names().filter(|name| config.widget(name).is_some());
        let mut names: Vec<(String, &'static str)> = met
            .map(|name| (widget_name(name, &self.widget_labels, language), name))
            .collect();
        names.sort();
        let chips: Vec<AnyElement> = { names.into_iter() }
            .map(|(title, name)| {
                let face = Face::Chip {
                    text: title.into(),
                    selected: self.every == Some(name),
                };
                self.control(Control::Widget(name), face, window, cx)
            })
            .collect();
        let remark = "The options of a widget, set wherever it stands. A click on it under Widgets on the bars, Cards or Popups sets one alone.";
        let card = { self.card(&theme, language, "Options of the widgets") }
            .child(note(&theme, language.say(remark)))
            .child(wrap(&theme).children(chips));
        let chosen = self.every.filter(|name| config.widget(name).is_some());
        let options = chosen.map(|name| {
            let set = self.filled_set(&own::set_of_widget(name), cx);
            let rows = self.declared_rows(&Owner::Every(name), &set, window, cx);
            inset(&theme).children(rows)
        });
        card.children(options).into_any_element()
    }
}

/// The widget that holds the one at `stand`, if one does.
fn holder_of(stand: Stand) -> Option<Stand> {
    let (index, _) = stand.shelf.inner?;
    let shelf = Shelf::from(stand.shelf.base);
    Some(Stand { shelf, index })
}
