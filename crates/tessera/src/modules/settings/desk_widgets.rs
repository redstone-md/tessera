// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widgets for the desktop one by one: a tile for each, which a click
//! lays there or takes off.

use gpui::{AnyElement, Context, IntoElement, ParentElement, Pixels, Styled, Window, px};

use super::desk_picture::widget_picture;
use super::gallery::grid;
use super::page::{card, note};
use super::pictures::desktop;
use super::{Control, Face, Settings};
use crate::config::Config;
use crate::config::gallery::DESK_WIDGETS;
use crate::i18n::Language;
use crate::theme::Theme;

const WIDGET_COLUMNS: u16 = 6;

/// How high the picture of a widget is.
const WIDGET_PICTURE: Pixels = px(56.);

impl Settings {
    /// The widgets to lay on the desktop one by one, those that lie there
    /// marked.
    pub(super) fn desk_widgets(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut tiles = Vec::new();
        for (index, widget) in DESK_WIDGETS.iter().enumerate() {
            let picture = { desktop(&theme, WIDGET_PICTURE) }
                .flex()
                .items_center()
                .justify_center()
                .child(widget_picture(&theme, widget.widget()));
            let face = Face::Tile {
                picture: Box::new(picture),
                text: language.say(widget.title).into(),
                chosen: widget.place_in(&config.cards).is_some(),
            };
            tiles.push(self.control(Control::DeskWidget(index), face, window, cx));
        }
        let remark = "A click lays a widget where there is room, or takes it off.";
        card(&theme, language.say("Widgets one by one"))
            .child(grid(&theme, WIDGET_COLUMNS).children(tiles))
            .child(note(&theme, language.say(remark)))
            .into_any_element()
    }

    /// Lays the widget `index` of [`DESK_WIDGETS`] on the desktop, or takes
    /// it off where it lies there.
    pub(super) fn lay_or_lift(&mut self, index: usize, cx: &mut Context<Self>) {
        let (Some(widget), Some(config)) = (DESK_WIDGETS.get(index), &self.config) else {
            return;
        };
        let cards = config.cards.clone();
        self.adding = None;
        self.change(cx, |file| match widget.place_in(&cards) {
            Some(at) => file.remove_card(at),
            None => file.add_cards(&widget.card(&cards)),
        });
    }
}
