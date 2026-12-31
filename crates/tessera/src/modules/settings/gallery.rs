// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Pictures to choose by: a tile for each theme in its own colors, and
//! one for each arrangement with its bars where they stand.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Pixels, SharedString, Styled, Window,
    div, px,
};

use super::page::{card, note};
use super::pictures::{layout_picture, theme_picture};
use super::{Control, Face, Settings};
use crate::config::Config;
use crate::config::arrangements::{LAYOUTS, same_bars};
use crate::i18n::Language;
use crate::motion::{InteractionState, mix};
use crate::theme::{BUILTIN_THEME, Theme};
use crate::ui::{layer_share, one_line};

/// How many tiles stand side by side.
const THEME_COLUMNS: u16 = 5;
const LAYOUT_COLUMNS: u16 = 4;

/// The frame of a tile, as thick when it is chosen as when it is not, so
/// that choosing moves nothing.
const FRAME: Pixels = px(2.);

impl Settings {
    /// The themes that can be the base theme, each in its own colors; those
    /// made to lie over others are offered as layers instead, except for
    /// one that is the base theme all the same.
    pub(super) fn themes(
        &mut self,
        current: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let bases = { self.themes.ids.iter().enumerate() }
            .filter(|(_, id)| !self.themes.is_layer(id) || current == Some(id.as_str()))
            .map(|(index, id)| (Some(index), id.clone()));
        let builtin = (None, BUILTIN_THEME.to_owned());
        let themes: Vec<_> = std::iter::once(builtin).chain(bases).collect();
        let mut tiles = Vec::new();
        for (index, id) in themes {
            let look = self.themes.look(&id).map_or(theme, |look| look.theme);
            let face = Face::Tile {
                picture: Box::new(theme_picture(&look)),
                text: self.themes.title(&id, language),
                chosen: current == index.is_some().then_some(id.as_str()),
            };
            tiles.push(self.control(Control::Theme(index), face, window, cx));
        }
        card(&theme, language.say("Theme"))
            .child(grid(&theme, THEME_COLUMNS).children(tiles))
            .into_any_element()
    }

    /// The arrangements Tessera comes with, the one in use marked.
    pub(super) fn arrangements(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut tiles = Vec::new();
        for (index, (name, _)) in LAYOUTS.iter().enumerate() {
            let bars = self.layouts.get(index).map_or(&[][..], Vec::as_slice);
            let face = Face::Tile {
                picture: Box::new(layout_picture(&theme, bars)),
                text: match *name {
                    // The system; as a word it is a section of the settings.
                    "Windows" => "Windows".into(),
                    name => language.say(name).into(),
                },
                chosen: same_bars(bars, &config.surfaces),
            };
            tiles.push(self.control(Control::Layout(index), face, window, cx));
        }
        let remark = "Replaces the bars and popups of the layout; pinned applications stay.";
        card(&theme, language.say("Arrangement"))
            .child(grid(&theme, LAYOUT_COLUMNS).children(tiles))
            .child(note(&theme, language.say(remark)))
            .into_any_element()
    }
}

/// Tiles in `columns` of one width.
fn grid(theme: &Theme, columns: u16) -> Div {
    div()
        .grid()
        .grid_cols(columns)
        .gap(theme.spacing.small + theme.spacing.tiny)
}

/// A tile: `picture` in a frame, the frame in the accent while it is
/// `chosen`, and what it is called under it.
pub(super) fn tile(
    theme: &Theme,
    picture: Div,
    text: SharedString,
    chosen: bool,
    state: InteractionState,
) -> Div {
    let colors = theme.colors;
    let share = layer_share(state).clamp(0., 1.);
    let (frame, label) = match chosen {
        true => (colors.primary, colors.primary),
        false => (
            mix(colors.outline_variant, colors.on_surface, share * 2.),
            colors.on_surface,
        ),
    };
    let radius = theme.in_card_radius();
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(theme.spacing.tiny)
        .child(
            div()
                .p(FRAME)
                .rounded(radius)
                .border(FRAME)
                .border_color(frame)
                .child(picture.rounded((radius - FRAME * 2.).max(px(0.)))),
        )
        .child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .text_size(theme.typography.label_medium())
                .text_color(label)
                .child(one_line(text)),
        )
}
