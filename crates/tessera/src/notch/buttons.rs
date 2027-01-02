// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The buttons at the foot of the card of the pill: some Tessera knows,
//! and those the configuration makes of an icon, a name and an action.

use gpui::{
    App, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
    px,
};
use serde::Deserialize;

use super::gestures::Order;
use crate::i18n::Language;
use crate::theme::Theme;
use crate::ui::{InstantStates, icon, tooltip};

/// A button Tessera knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    Timer,
    Quiet,
    NightLight,
    Microphone,
    Screenshot,
    Search,
    Sound,
    Tasks,
    Clipboard,
    Settings,
    Shape,
    Assistant,
    Record,
    Cat,
    Look,
    Color,
}

impl Preset {
    #[cfg(test)]
    pub const ALL: [Self; 16] = [
        Self::Timer,
        Self::Quiet,
        Self::NightLight,
        Self::Microphone,
        Self::Screenshot,
        Self::Search,
        Self::Sound,
        Self::Tasks,
        Self::Clipboard,
        Self::Settings,
        Self::Shape,
        Self::Assistant,
        Self::Record,
        Self::Cat,
        Self::Look,
        Self::Color,
    ];

    /// The ones there are unless `buttons` says otherwise.
    pub(super) const DEFAULT: [Self; 6] = [
        Self::Timer,
        Self::Quiet,
        Self::NightLight,
        Self::Microphone,
        Self::Screenshot,
        Self::Settings,
    ];

    /// The tiles of the tab `actions` unless `tiles` says otherwise.
    pub(super) const TILES: [Self; 8] = [
        Self::Record,
        Self::Cat,
        Self::Look,
        Self::Screenshot,
        Self::Timer,
        Self::Quiet,
        Self::NightLight,
        Self::Color,
    ];

    /// What the configuration calls it.
    pub const fn name(self) -> &'static str {
        self.parts().0
    }

    /// What it says, in English.
    pub const fn title(self) -> &'static str {
        self.parts().1
    }

    /// Its name, what it says, its glyph and what it does.
    const fn parts(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Timer => ("timer", "Timer for 5 minutes", "\u{e916}", "timer 5"),
            Self::Quiet => ("quiet", "Do not disturb", "\u{e708}", "quiet toggle"),
            Self::NightLight => (
                "night-light",
                "Night light",
                "\u{f08c}",
                "night-light toggle",
            ),
            Self::Microphone => (
                "microphone",
                "Mute the microphone",
                "\u{ec54}",
                "volume mute-microphone",
            ),
            Self::Screenshot => ("screenshot", "Screenshot", "\u{e722}", "screenshot"),
            Self::Search => ("search", "Search", "\u{e721}", "search"),
            Self::Sound => ("sound", "Sound", "\u{e767}", "notch sound"),
            Self::Tasks => ("tasks", "Tasks", "\u{e73e}", "notch tasks"),
            Self::Clipboard => ("clipboard", "Clipboard", "\u{e77f}", "notch clipboard"),
            Self::Settings => ("settings", "Settings", "\u{e713}", "popup settings"),
            Self::Shape => ("shape", "Notch or island", "\u{e7ad}", "notch shape"),
            Self::Assistant => (
                "assistant",
                "Ask the assistant",
                "\u{e99a}",
                "assistant listen",
            ),
            Self::Record => ("record", "Record the screen", "\u{e7c8}", "record"),
            Self::Cat => ("cat", "Feed the cat", "\u{eb51}", "cat feed"),
            Self::Color => ("color", "Pick a color", "\u{ef3c}", "pick-color"),
            Self::Look => ("look", "New look", "\u{e790}", "look next"),
        }
    }
}

/// A button of the user's own.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    /// A character of the icon font of the theme.
    icon: String,
    title: String,
    /// The action it does and what that is given.
    run: Order,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum Button {
    Preset(Preset),
    Own(Own),
}

impl Button {
    /// As the configuration writes it.
    pub fn value(&self) -> toml_edit::Value {
        match self {
            Self::Preset(preset) => preset.name().into(),
            Self::Own(own) => {
                let mut table = toml_edit::InlineTable::new();
                table.insert("icon", own.icon.as_str().into());
                table.insert("title", own.title.as_str().into());
                table.insert("run", own.run.written().into());
                table.into()
            }
        }
    }

    pub(super) fn order(&self) -> Order {
        match self {
            Self::Preset(preset) => Order::of(preset.parts().3),
            Self::Own(own) => own.run.clone(),
        }
    }

    /// Whether what it does is about the screen, which the panel is then
    /// not to lie over.
    pub(super) fn clears(&self) -> bool {
        self.order()
            .is_one_of(&["record", "screenshot", "pick-color"])
    }

    pub(super) fn glyph(&self) -> String {
        match self {
            Self::Preset(preset) => preset.parts().2.to_owned(),
            Self::Own(own) => own.icon.clone(),
        }
    }

    pub(super) fn said(&self, language: Language) -> String {
        match self {
            Self::Preset(preset) => language.say(preset.title()).to_owned(),
            Self::Own(own) => own.title.clone(),
        }
    }
}

/// How high the row of buttons is.
pub(super) const ROW: f32 = 36.;

/// The row of `buttons`, spread over the width there is.
pub(super) fn row(buttons: &[Button], theme: &Theme, cx: &App) -> impl IntoElement + use<> {
    let (colors, language) = (theme.colors, Language::of(cx));
    let buttons: Vec<_> = { buttons.iter().enumerate() }
        .map(|(index, button)| {
            let order = button.order();
            let (ground, color) = (colors.surface_container_high, colors.on_surface);
            div()
                .id(("notch-button", index))
                .size(px(ROW))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(ground)
                .text_color(color)
                .instant_states(ground, color)
                .tooltip(tooltip(button.said(language).into()))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    order.run(cx);
                })
                .child(icon(theme, button.glyph()))
        })
        .collect();
    div()
        .flex_none()
        .h(px(ROW))
        .flex()
        .justify_center()
        .gap(theme.spacing.small)
        .children(buttons)
}
