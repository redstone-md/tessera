// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The cards of the marketplace and the grid they stand in. Cards side by
//! side are of one height, with their buttons on one line, and nothing
//! that comes late, such as a picture, moves what is there already.

use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, Pixels, Styled,
    Window, div, prelude::FluentBuilder, px,
};

use super::card_parts::{badge, banner, caption, ground, head, installed_text, mark, widgets_line};
use super::{
    Choice, Marketplace, Stage, asks, kind_question, leave_question, nothing_offered,
    placing_label, theme_in_use,
};
use crate::extension::registry::Kind;
use crate::i18n::Language;
use crate::icons::AppIcons;
use crate::theme::Theme;

/// The most room the question of an offer takes while it unfolds.
const QUESTION_ROOM: Pixels = px(160.);

/// How far below its place an offer starts when it appears.
const ENTRANCE_OFFSET: Pixels = px(12.);

/// How tall the note that stands in for the offers is, so that it reads as
/// the place where they will show.
const NOTE_HEIGHT: Pixels = px(160.);

/// The cards in `columns` columns, those of a row equally tall, or what
/// stands in their place while there are none.
pub(super) fn grid(
    cards: Vec<AnyElement>,
    columns: usize,
    kind: Kind,
    reading: bool,
    theme: &Theme,
    language: Language,
) -> AnyElement {
    if cards.is_empty() {
        let text = match reading {
            true => "Reading the registries…",
            false => nothing_offered(kind),
        };
        return div()
            .h(NOTE_HEIGHT)
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.colors.on_surface_variant)
            .child(language.say(text))
            .into_any_element();
    }
    let columns = u16::try_from(columns).unwrap_or(1).max(1);
    div()
        .w_full()
        .grid()
        .grid_cols(columns)
        .gap(theme.spacing.medium)
        .children(cards)
        .into_any_element()
}

impl Marketplace {
    /// What the row at `index` lets the user do while nothing is under
    /// way.
    fn idle_choices(&self, index: usize, cx: &App) -> Vec<(usize, Choice)> {
        let row = &self.rows[index];
        let mut choices = Vec::new();
        let Some(known) = &row.installed else {
            choices.push((0, Choice::suggested("Install", Self::download)));
            return choices;
        };
        if row.has_update() {
            choices.push((0, Choice::suggested("Update", Self::download)));
        }
        match row.offer.kind() {
            Kind::IconPack => {
                let in_use = cx
                    .global::<AppIcons>()
                    .packs()
                    .ids()
                    .contains(&row.offer.id);
                let label = if in_use { "Stop using" } else { "Use" };
                choices.push((1, Choice::other(label, Self::take_step)));
            }
            Kind::Wallpaper => choices.push((1, Choice::other("Apply", Self::take_step))),
            // An extension with settings or keys has a card in the
            // settings; a theme has one while it is in use.
            Kind::Extension if known.configurable => {
                choices.push((1, Choice::other("Settings", Self::open_settings)));
            }
            Kind::Theme if theme_in_use(&row.offer.id, cx) => {
                choices.push((1, Choice::other("Settings", Self::open_settings)));
            }
            Kind::Extension | Kind::Theme | Kind::TilingLayout => {}
        }
        if known.version.is_some() {
            choices.push((2, Choice::other("Remove", Self::ask_to_remove)));
        }
        choices
    }

    /// What the row at `index` asks, with the answers it takes; nothing
    /// while it asks nothing.
    fn question(&self, index: usize, language: Language) -> Option<(String, Vec<(usize, Choice)>)> {
        let row = &self.rows[index];
        let mut choices = vec![(1, Choice::other("Cancel", Self::cancel))];
        let text = match (&row.stage, row.offer.kind()) {
            (Stage::Offered(package), Kind::Extension) => {
                let mut install = Choice::suggested("Allow and install", Self::confirm);
                let place = package.suggested_widget().map(|(_, place)| place);
                install.prominent = place.is_none();
                choices[0].0 = 2;
                choices.push((1, install));
                if let Some(place) = place {
                    let label = placing_label(place);
                    choices.push((0, Choice::suggested(label, Self::confirm_placing)));
                }
                asks(package, language)
            }
            (Stage::Offered(_), kind) => {
                choices.push((0, Choice::suggested("Install", Self::confirm)));
                language.say(kind_question(kind)).to_owned()
            }
            (Stage::Leaving, kind) => {
                choices.push((0, Choice::suggested("Remove", Self::confirm)));
                language.say(leave_question(kind)).to_owned()
            }
            (Stage::Idle | Stage::Downloading | Stage::Working(_), _) => return None,
        };
        Some((text, choices))
    }

    /// The card of the row at `index`.
    pub(super) fn render_row(
        &mut self,
        index: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let in_use = self.rows[index].offer.kind() == Kind::IconPack && {
            cx.global::<AppIcons>().packs().ids()
        }
        .contains(&self.rows[index].offer.id);
        let question = self.question(index, language);
        let (under_way, choices) = match &self.rows[index].stage {
            Stage::Downloading => (Some("Downloading…"), Vec::new()),
            Stage::Working(text) => (Some(*text), Vec::new()),
            Stage::Idle => (None, self.idle_choices(index, cx)),
            Stage::Offered(_) | Stage::Leaving => (None, Vec::new()),
        };

        let row = &mut self.rows[index];
        let presence = row.presence.value(window).clamp(0., 1.);
        let unfolded = row.question.value(window).clamp(0., 1.);
        let states = row.buttons.each_mut().map(|button| button.state(window));
        // The answers stand where the buttons of the row stood, so that
        // only the text of the question unfolds.
        let choices = match question {
            Some((text, choices)) => {
                row.asked = text.into();
                choices
            }
            None => choices,
        };
        let buttons: Vec<AnyElement> = { choices.into_iter() }
            .map(|(slot, choice)| Self::button(index, slot, choice, states[slot], &theme, cx))
            .collect();
        let row = &self.rows[index];
        let asked = (unfolded > 0.).then(|| {
            div()
                .when(unfolded < 1., |asked| asked.max_h(QUESTION_ROOM * unfolded))
                .flex_none()
                .overflow_hidden()
                .opacity(unfolded)
                .child(caption(row.asked.clone(), &theme).text_color(theme.colors.on_surface))
        });

        let name = &row.offer.name;
        let (picture_across, badge) = match row.offer.kind() {
            Kind::Theme | Kind::IconPack | Kind::Wallpaper => {
                (Some(banner(name, row.picture.clone(), &theme)), None)
            }
            Kind::Extension | Kind::TilingLayout => {
                (None, Some(badge(name, row.picture.clone(), &theme)))
            }
        };
        let origin = format!("{} · {}", row.offer.version, row.offer.registry);
        let known = row.installed.as_ref();
        let mark = known.map(|known| mark(installed_text(known, in_use, language), &theme));
        let layout_name = (row.offer.kind() == Kind::TilingLayout && known.is_some()).then(|| {
            format!(
                "{} {}",
                language.say("Its name for the tiling:"),
                row.offer.id
            )
        });
        let lines = [
            (!row.offer.description.is_empty()).then(|| row.offer.description.clone()),
            known.and_then(|known| widgets_line(known, language)),
            layout_name,
        ];
        let acts = under_way.is_some() || !buttons.is_empty();
        let foot = div()
            .flex_none()
            .min_h(theme.bar.pill_height)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(theme.spacing.small)
            .children(under_way.map(|text| caption(language.say(text), &theme)))
            .children(buttons);
        ground(&theme)
            .id(("offer", index))
            .relative()
            .top(ENTRANCE_OFFSET * (1. - presence))
            .opacity(presence)
            .child(
                // It takes what the tallest card of the row leaves, which
                // puts the buttons of the row on one line.
                div()
                    .flex_none()
                    .flex_grow()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.small)
                    .children(picture_across)
                    .child(head(badge, name, Some(origin), mark, &theme))
                    .children(
                        lines
                            .into_iter()
                            .flatten()
                            .map(|line| caption(line, &theme)),
                    )
                    .children(asked)
                    .children(row.failure.clone().map(|failure| caption(failure, &theme))),
            )
            .children(acts.then_some(foot))
            .into_any_element()
    }
}
