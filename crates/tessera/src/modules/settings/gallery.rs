// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Pictures to choose by: a tile for each theme in its own colors, and
//! one for each arrangement with its bars where they stand.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Pixels, SharedString, Styled, Window,
    div, px,
};

use super::desk_picture::with_cards;
use super::page::note;
use super::pictures::{LAYOUT_PICTURE, desktop, layout_picture, taken, theme_picture};
use super::start_picture::start_picture;
use super::{Control, Face, Settings};
use crate::config::arrangements::{DESKS, LAYOUTS, START, STARTS, same_bars, same_start};
use crate::config::scenes::{SCENES, Scene};
use crate::config::{Config, PopupConfig, SurfaceConfig};
use crate::desk::CardConfig;
use crate::i18n::Language;
use crate::motion::{InteractionState, mix};
use crate::theme::{BUILTIN_THEME, Theme, look_of_text};
use crate::ui::{layer_share, one_line};

/// The texts a system or Tessera itself is named by, which are not
/// translated; as a word one of them is a part of the settings.
pub(super) fn named(name: &'static str, language: Language) -> SharedString {
    match name {
        "Windows" => name.into(),
        name => language.say(name).into(),
    }
}

/// How many tiles stand side by side.
const THEME_COLUMNS: u16 = 5;
const LAYOUT_COLUMNS: u16 = 3;
const START_COLUMNS: u16 = 3;
const DESK_COLUMNS: u16 = 3;

/// The frame of a tile, as thick when it is chosen as when it is not, so
/// that choosing moves nothing.
const FRAME: Pixels = px(2.);

/// How far the picture of a tile rises under the pointer.
const LIFT: f32 = 3.;

/// What Tessera comes with to choose from, read once, in the order its
/// tables have it.
pub(super) struct Offered {
    pub layouts: Vec<Vec<SurfaceConfig>>,
    pub starts: Vec<PopupConfig>,
    pub desks: Vec<Vec<CardConfig>>,
    /// The parts of each scene, and how its theme looks where it is not
    /// the built-in one.
    pub scenes: Vec<(Config, Theme)>,
}

impl Offered {
    pub(super) fn read() -> Self {
        let config = |text: &str| toml::from_str::<Config>(text).ok();
        let scene = |scene: &Scene| {
            let look = { scene.theme() }.and_then(|(name, text)| look_of_text(name, text));
            Some((
                scene.config()?,
                look.map_or_else(Theme::default, |look| look.theme),
            ))
        };
        Self {
            layouts: { LAYOUTS.iter() }
                .map(|(_, layout)| config(layout).map(|read| read.surfaces).unwrap_or_default())
                .collect(),
            starts: { STARTS.iter() }
                .filter_map(|(_, start)| config(start)?.popups.into_iter().next())
                .collect(),
            desks: { DESKS.iter() }
                .map(|(_, desk)| config(desk).map(|read| read.cards).unwrap_or_default())
                .collect(),
            scenes: SCENES.iter().filter_map(scene).collect(),
        }
    }
}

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
        self.card(&theme, language, "Theme")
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
            let bars = self
                .offered
                .layouts
                .get(index)
                .map_or(&[][..], Vec::as_slice);
            let face = Face::Tile {
                picture: Box::new(layout_picture(&theme, bars)),
                text: named(name, language),
                chosen: same_bars(bars, &config.surfaces),
            };
            tiles.push(self.control(Control::Layout(index), face, window, cx));
        }
        let remark = "Replaces the bars, the Start menu and the popups; pinned applications stay.";
        self.card(&theme, language, "Arrangement")
            .child(grid(&theme, LAYOUT_COLUMNS).children(tiles))
            .child(note(&theme, language.say(remark)))
            .into_any_element()
    }

    /// The Start menus Tessera comes with, the one in use marked.
    pub(super) fn start_menus(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let used = config.popups.iter().find(|popup| popup.name == START);
        let mut tiles = Vec::new();
        for (index, start) in self.offered.starts.clone().iter().enumerate() {
            let face = Face::Tile {
                picture: Box::new(start_picture(&theme, start)),
                text: named(STARTS[index].0, language),
                chosen: used.is_some_and(|used| same_start(used, start)),
            };
            tiles.push(self.control(Control::Start(index), face, window, cx));
        }
        self.card(&theme, language, "Start menu")
            .child(grid(&theme, START_COLUMNS).children(tiles))
            .into_any_element()
    }

    /// The whole desktops Tessera comes with, the one in use marked.
    pub(super) fn scenes(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut tiles = Vec::new();
        for (index, (own, look)) in self.offered.scenes.clone().iter().enumerate() {
            let picture = layout_picture(look, &own.surfaces);
            let picture = with_cards(picture, look, &own.cards, taken(&own.surfaces));
            let face = Face::Tile {
                picture: Box::new(picture),
                text: language.say(SCENES[index].name).into(),
                chosen: SCENES[index].is_in_use(own, config),
            };
            tiles.push(self.control(Control::Scene(index), face, window, cx));
        }
        let remark = "Sets the arrangement, the Start menu, the cards and the theme at once; \
                      pinned applications and the wallpaper stay.";
        self.card(&theme, language, "Ready-made desktops")
            .child(grid(&theme, DESK_COLUMNS).children(tiles))
            .child(note(&theme, language.say(remark)))
            .into_any_element()
    }

    /// Has the scene `index` shown.
    pub(super) fn show_scene(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(scene) = SCENES.get(index) else {
            return;
        };
        self.adding = None;
        self.change(cx, |file| scene.apply(file));
        if let Err(error) = scene.bring_theme() {
            report!("the theme of the desktop was not written: {error}");
        }
    }

    /// The sets of cards Tessera comes with, the one in use marked.
    pub(super) fn desks(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut tiles = Vec::new();
        for (index, cards) in self.offered.desks.clone().iter().enumerate() {
            let screen = desktop(&theme, LAYOUT_PICTURE);
            let face = Face::Tile {
                picture: Box::new(with_cards(screen, &theme, cards, (px(0.), px(0.)))),
                text: language.say(DESKS[index].0).into(),
                chosen: *cards == config.cards,
            };
            tiles.push(self.control(Control::Desk(index), face, window, cx));
        }
        self.card(&theme, language, "Widgets on the desktop")
            .child(grid(&theme, DESK_COLUMNS).children(tiles))
            .child(note(
                &theme,
                language.say("Replaces the cards of the desktop."),
            ))
            .into_any_element()
    }
}

/// Tiles in `columns` of one width.
pub(super) fn grid(theme: &Theme, columns: u16) -> Div {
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
    let label = match chosen {
        true => theme.colors.primary,
        false => theme.colors.on_surface,
    };
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(theme.spacing.tiny)
        .child(framed(theme, picture, chosen, state))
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

/// `picture` in a frame, the frame in the accent while it is `chosen`. It
/// rises under the pointer and gives way as it is pressed.
pub(super) fn framed(theme: &Theme, picture: Div, chosen: bool, state: InteractionState) -> Div {
    let colors = theme.colors;
    let share = layer_share(state).clamp(0., 1.);
    let frame = match chosen {
        true => colors.primary,
        false => mix(colors.outline_variant, colors.on_surface, share * 2.),
    };
    let radius = theme.in_card_radius();
    let rise = (state.hover - state.press).clamp(-1., 1.);
    div()
        .relative()
        .top(px(-LIFT * rise))
        .p(FRAME)
        .rounded(radius)
        .border(FRAME)
        .border_color(frame)
        .child(picture.rounded((radius - FRAME * 2.).max(px(0.))))
}
