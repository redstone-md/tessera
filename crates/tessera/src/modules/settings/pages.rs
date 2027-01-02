// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The pages of the settings: a part with the lines that open its topics,
//! a topic with its cards, and how one gives way to the other.

use gpui::{
    AnyElement, Context, Div, ElementId, IntoElement, KeyDownEvent, ParentElement, Styled, Window,
    div,
};

use super::handlers::Handled;
use super::map::{Route, Section};
use super::page::{ground, heading, note, ruled, title};
use super::parts::Piece;
use super::{MARKETPLACE_WIDGET, Settings};
use crate::config::Config;
use crate::i18n::Language;
use crate::theme::Theme;
use crate::ui::{Arriving, arriving};

/// How far beside its place a topic starts as it opens, and the page it
/// was opened from as it comes back.
const SLIDE: f32 = 36.;
/// How far below or above its place a part starts as it is chosen.
const RISE: f32 = 22.;

/// Where a page comes from as it is opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Entrance {
    across: f32,
    down: f32,
}

impl Default for Entrance {
    fn default() -> Self {
        Self {
            across: 0.,
            down: RISE,
        }
    }
}

impl Entrance {
    /// How `to` comes after `from`: a topic from the right, what it was
    /// opened from from the left, a part from the side of the rail it is
    /// further along to.
    pub(super) fn between(from: Route, to: Route) -> Self {
        if from.section != to.section {
            let below = to.section.place() > from.section.place();
            return Self {
                across: 0.,
                down: if below { RISE } else { -RISE },
            };
        }
        Self {
            across: if to.topic.is_some() { SLIDE } else { -SLIDE },
            down: 0.,
        }
    }
}

impl Settings {
    /// Whether `event` is the key that goes back: Alt+Left, or Backspace
    /// while no field is typed into.
    pub(super) fn goes_back(&self, event: &KeyDownEvent, window: &Window) -> bool {
        let pressed = &event.keystroke;
        let back = pressed.key == "left" && pressed.modifiers.alt
            || pressed.key == "backspace" && self.focus.is_focused(window);
        back && self.route.topic.is_some()
    }

    /// The name of the page over it, with the way back from a topic.
    pub(super) fn page_title(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let route = self.route;
        let name = title(language.say(route.title()));
        let name = arriving(("title", self.opened), name).from(self.entrance.across, 0.);
        if route.topic.is_none() {
            return name.into_any_element();
        }
        let back = self.way_back(window, cx);
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(theme.spacing.tiny)
            // The text of the way back begins where that of a part does.
            .ml(-theme.spacing.small)
            .child(back)
            .child(name)
            .into_any_element()
    }

    /// The cards of the page shown, from the top down.
    pub(super) fn cards(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let route = self.route;
        let mut cards = Vec::new();
        if route.topic.is_some() {
            self.lay(&route.pieces(), &mut cards, config, window, cx);
        } else {
            let part = route.section.part();
            self.lay(part.above, &mut cards, config, window, cx);
            cards.extend(self.topics(route.section, config, window, cx));
            self.lay(part.below, &mut cards, config, window, cx);
        }
        // A page that sets only widgets is left empty without them.
        if cards.is_empty() {
            let theme = *cx.global::<Theme>();
            let lacking = "None of the widgets set here is in the layout.";
            cards.push(note(&theme, Language::of(cx).say(lacking)).into_any_element());
        }
        cards
    }

    /// Puts the cards of `pieces` after `cards`, where those of settings
    /// that follow each other are told of together.
    fn lay(
        &mut self,
        pieces: &[Piece],
        cards: &mut Vec<AnyElement>,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for piece in pieces {
            match *piece {
                Piece::Card(name) => cards.extend(self.setting_card(name, config, window, cx)),
                Piece::Own(group) => cards.extend(self.own_cards(group, window, cx)),
                Piece::Touches => cards.extend(self.touch_cards(window, cx)),
                Piece::EveryWidget => cards.push(self.every_widget(config, window, cx)),
                Piece::Popups => cards.extend(self.popup_cards(config, window, cx)),
                Piece::Now => cards.push(self.desktop_now(config, window, cx)),
                Piece::Scenes => cards.push(self.scenes(config, window, cx)),
                Piece::Looks => cards.push(self.looks(config, window, cx)),
                Piece::Themes => {
                    cards.push(self.themes(config.theme.as_deref(), window, cx));
                    let first = cards.len();
                    cards.extend(self.theme_cards(config, first, window, cx));
                }
                Piece::IconPacks => cards.push(self.icon_packs_card(config, window, cx)),
                Piece::AppIcons => cards.push(self.app_icons(cx)),
                Piece::Market(_) => {
                    let market = self.markets.get(&self.route).cloned();
                    if market.is_some() {
                        self.seek(MARKETPLACE_WIDGET, cards.len());
                    }
                    cards.extend(market.map(IntoElement::into_any_element));
                }
                Piece::Desks => cards.push(self.desks(config, window, cx)),
                Piece::DeskWidgets => cards.push(self.desk_widgets(config, window, cx)),
                Piece::DeskCards => {
                    cards.push(self.desk(window, cx));
                    for index in 0..config.cards.len() {
                        cards.push(self.desk_card(index, config, window, cx));
                    }
                }
                Piece::Arrangements => cards.push(self.arrangements(config, window, cx)),
                Piece::Bars => cards.extend(self.bar_cards(config, window, cx)),
                // Applications are pinned to the `windows` widget.
                Piece::Pins => {
                    cards.extend(config.pinned().map(|pins| self.pins(&pins, window, cx)));
                }
                Piece::Starts => cards.push(self.start_menus(config, window, cx)),
                Piece::Keys => cards.push(self.keys(&config.keys, window, cx)),
                Piece::FileManager => cards.push(self.file_manager(config, window, cx)),
                Piece::Extensions => {
                    let first = cards.len();
                    cards.extend(self.extension_cards(first, window, cx));
                }
                Piece::Startup => {
                    let theme = *cx.global::<Theme>();
                    let own = "Start Tessera with Windows";
                    let own = self.handled_line(Handled::SignIn, own, window, cx);
                    cards.push(ground(&theme).child(own).into_any_element());
                    cards.push(self.startup(&theme, cx));
                }
                Piece::Language => cards.push(self.languages(window, cx)),
                Piece::Links => cards.push(self.links_card(window, cx)),
            }
        }
    }

    /// The card of the topics of `section`, each on a line that says what
    /// is set there and opens it.
    fn topics(
        &mut self,
        section: Section,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut rows = Vec::new();
        for (index, topic) in section.part().topics.iter().enumerate() {
            if !self.is_met(topic, config) {
                continue;
            }
            let summary = self.summary(topic, config, language);
            let route = Route {
                section,
                topic: Some(index),
            };
            rows.push(self.topic_row(route, summary, window, cx));
        }
        if rows.is_empty() {
            return None;
        }
        let rows = ruled(&theme, rows);
        Some(list(&theme).children(rows).into_any_element())
    }

    /// `cards` on their way to their places, one after another.
    pub(super) fn arriving(&self, cards: Vec<AnyElement>) -> impl Iterator<Item = Arriving> {
        let (opened, Entrance { across, down }) = (self.opened, self.entrance);
        { cards.into_iter().enumerate() }.map(move |(index, card)| {
            let id = ElementId::NamedInteger("page".into(), (opened << 8 | index) as u64);
            arriving(id, card).after(index).from(across, down)
        })
    }

    /// A card with `name` over it, in English here; without it on the page
    /// of the same name, which says it already.
    pub(super) fn card(&self, theme: &Theme, language: Language, name: &'static str) -> Div {
        let titled = name != self.route.title() || self.query.is_some();
        let title = titled.then(|| heading(theme, language.say(name)));
        ground(theme).children(title)
    }
}

/// The rounded field of lines that are pressed.
pub(super) fn list(theme: &Theme) -> Div {
    ground(theme)
        .p(theme.spacing.small)
        .gap(theme.spacing.tiny / 2.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_comes_from_where_it_stands() {
        let part = Route::of(Section::Bars);
        let topic = Route {
            topic: Some(0),
            ..part
        };
        assert!(Entrance::between(part, topic).across > 0.);
        assert!(Entrance::between(topic, part).across < 0.);
        let (above, below) = (Route::of(Section::Look), Route::of(Section::System));
        assert!(Entrance::between(part, below).down > 0.);
        assert!(Entrance::between(part, above).down < 0.);
        assert_eq!(Entrance::between(topic, above).across, 0.);
    }
}
