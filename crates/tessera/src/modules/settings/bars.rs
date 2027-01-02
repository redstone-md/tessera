// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The Bars part of the settings: the way to arrange the widgets on the
//! bars themselves; a card for each bar with its widgets, the options its
//! menu offers too, and its removal, which asks first; and a bar added for
//! every display at an edge no bar holds on any of them.

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div};

use super::choose::Offer;
use super::{Control, Face, Holder, Menu, Settings, card, ground, held, line, note, wrap};
use crate::bar_options::{BarOption, BarSetting, add_bar, bar_options, edge_label, free_edges};
use crate::config::edit::{Base, Slot};
use crate::config::{Config, Displays, SurfaceConfig};
use crate::i18n::Language;
use crate::platform::ScreenEdge;
use crate::shell::KnownDisplays;
use crate::theme::Theme;

impl Settings {
    /// The cards of the part, in order down the page.
    pub(super) fn bar_cards(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        self.bar_answers.clear();
        let mut cards = vec![self.arranging(window, cx)];
        let removable = config.surfaces.len() > 1;
        for (index, surface) in config.surfaces.iter().enumerate() {
            cards.push(self.surface(index, surface, removable, config, window, cx));
        }
        cards.extend(self.new_bar(config, window, cx));
        cards
    }

    /// Writes the answer at `at` of the option for `setting` of the bar
    /// at `surface`.
    pub(super) fn answer_bar(
        &mut self,
        surface: usize,
        setting: BarSetting,
        at: usize,
        cx: &mut Context<Self>,
    ) {
        let answers = self.bar_answers.get(&(surface, setting));
        // What was shown, though the displays may have changed since.
        if let Some(change) = answers.and_then(|answers| answers.get(at)).cloned() {
            self.change(cx, |file| change.write(surface, file));
        }
    }

    /// Adds a bar for every display at `edge`.
    pub(super) fn add_bar(&mut self, edge: ScreenEdge, cx: &mut Context<Self>) {
        let known = KnownDisplays::all(cx).to_vec();
        self.change(cx, |file| add_bar(file, edge, &Displays::All, &known));
    }

    pub(super) fn remove_bar(&mut self, surface: usize, cx: &mut Context<Self>) {
        // The bars after it are counted anew.
        if matches!(self.adding, Some(Holder::Slot(..))) {
            self.adding = None;
        }
        self.tuned = None;
        self.opened_entry = None;
        self.change(cx, |file| file.remove_surface(surface));
    }

    /// The way to arrange the widgets on the bars themselves.
    fn arranging(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let face = Face::Chip {
            text: language.say("Arrange on the bars").into(),
            selected: true,
        };
        let start = self.control(Control::Arrange, face, window, cx);
        let remark = "Drag a widget to another place of its bar, or off the bar to take it out; the plus adds one.";
        ground(&theme)
            .child(wrap(&theme).child(start))
            .child(note(&theme, language.say(remark)))
            .into_any_element()
    }

    /// A bar as it is laid out: its three slots side by side, the list of
    /// widgets to add while one of them has it open, its options, and its
    /// removal where it is not the only bar.
    fn surface(
        &mut self,
        index: usize,
        surface: &SurfaceConfig,
        removable: bool,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        // A drag that ended anywhere is over.
        if self.lifted.is_some() && !cx.has_active_drag() {
            self.lifted = None;
        }
        let mut zones = Vec::new();
        let mut tuning = Vec::new();
        let mut offers = None;
        for slot in Slot::ALL {
            zones.push(self.zone(index, slot, held(surface, slot), window, cx));
            let list = self.offers(Holder::Slot(index, slot), window, cx);
            offers = offers.or(list);
            tuning.extend(self.tuning(Base::Slot(index, slot), config, window, cx));
        }
        let mut section = card(&theme, surface_title(surface, language))
            .child(div().flex().gap(theme.spacing.small).children(zones))
            .children(offers)
            .children(tuning);
        for option in bar_options(surface, KnownDisplays::all(cx), language) {
            section = section.child(self.bar_option(index, option, window, cx));
        }
        section = section.children(self.more_of("surface", index, window, cx));
        if removable {
            section = section.child(self.bar_removal(index, window, cx));
        }
        section.into_any_element()
    }

    /// The line of `option` of the bar at `index`.
    fn bar_option(
        &mut self,
        index: usize,
        option: BarOption,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = *cx.global::<Theme>();
        let title = Language::of(cx).say(option.setting.title());
        let mut changes = Vec::new();
        let mut offers = Vec::new();
        for (at, answer) in option.answers.into_iter().enumerate() {
            changes.push(answer.change);
            offers.push(Offer {
                text: answer.label,
                control: Control::BarAnswer(index, option.setting, at),
                chosen: answer.chosen,
            });
        }
        self.bar_answers.insert((index, option.setting), changes);
        let room = self.room_beside(title, &theme, window);
        let menu = Control::Menu(Menu::Bar(index, option.setting));
        let chooser = self.one_of(menu, offers, room, window, cx);
        line(&theme, title, chooser)
    }

    /// What removes the bar at `index`: a button, and once it is pressed
    /// the question whether to, with the answers.
    fn bar_removal(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let chip = |text: &'static str, selected: bool| Face::Chip {
            text: language.say(text).into(),
            selected,
        };
        let row = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(theme.spacing.small);
        if self.removing_bar != Some(index) {
            let ask = Control::AskRemoveBar(Some(index));
            return row.child(self.control(ask, chip("Remove bar", false), window, cx));
        }
        let cancel = Control::AskRemoveBar(None);
        let cancel = self.control(cancel, chip("Cancel", false), window, cx);
        let remove = Control::RemoveBar(index);
        let remove = self.control(remove, chip("Remove", true), window, cx);
        row.child(note(&theme, language.say("Remove this bar?")))
            .child(cancel)
            .child(remove)
    }

    /// The card that adds a bar for every display at an edge no bar
    /// holds on any display, while there is one.
    fn new_bar(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let edges = free_edges(config, &Displays::All, KnownDisplays::all(cx));
        if edges.is_empty() {
            return None;
        }
        let mut chips = Vec::new();
        for edge in edges {
            let face = Face::Chip {
                text: language.say(edge_label(edge)).into(),
                selected: true,
            };
            chips.push(self.control(Control::AddBar(edge), face, window, cx));
        }
        let card = self
            .card(&theme, language, "Add bar")
            .child(wrap(&theme).children(chips));
        Some(card.into_any_element())
    }
}

/// What a surface is called.
fn surface_title(surface: &SurfaceConfig, language: Language) -> String {
    let edge = match surface.edge {
        ScreenEdge::Top => "Top bar",
        ScreenEdge::Bottom => "Bottom bar",
        ScreenEdge::Left => "Left bar",
        ScreenEdge::Right => "Right bar",
    };
    let displays = match surface.displays {
        Displays::All => "every display",
        Displays::Primary => "the primary display",
        Displays::Others => "the other displays",
        Displays::Chosen(_) => "the chosen displays",
    };
    format!("{} \u{b7} {}", language.say(edge), language.say(displays))
}
