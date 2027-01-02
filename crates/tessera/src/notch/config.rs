// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What `[notch]` says: the shape of the pill, what it shows at rest, when
//! it grows, and what is done by a click, the wheel and its buttons.

use gpui::{Hsla, black, white};
use serde::Deserialize;

use super::NotchTab;
use super::buttons::{Button, Preset};
use super::gestures::Gestures;
use super::readings::ReadingKind;
use crate::config::Displays;
use crate::theme::parse_color;

/// How far the island floats under the edge unless `gap` says otherwise,
/// and the most it may.
const GAP: f32 = 8.;
const MOST_GAP: f32 = 60.;

/// How many tiles of the panel stand side by side unless the keys say
/// otherwise, and the fewest and most that may.
const COLUMNS: u16 = 4;
const COLUMNS_RANGE: (u16, u16) = (2, 6);

/// How the pill stands at the edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// It hangs from the edge and is round below.
    #[default]
    Notch,
    /// It floats under the edge and is round all over.
    Island,
}

impl Shape {
    /// What the configuration calls it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Notch => "notch",
            Self::Island => "island",
        }
    }

    pub const fn other(self) -> Self {
        match self {
            Self::Notch => Self::Island,
            Self::Island => Self::Notch,
        }
    }
}

/// The side of the pill something stands at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Beside {
    Left,
    #[default]
    Right,
}

/// When the pill grows into its card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Expand {
    /// Once the pointer rests on it.
    #[default]
    Hover,
    /// Only when an action asks for it.
    Never,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NotchConfig {
    pub enabled: bool,
    /// The displays it is on; the primary one without the key.
    pub(super) displays: Displays,
    pub shape: Shape,
    /// How far the island is under the edge, in logical pixels.
    gap: Option<f32>,
    /// What it is drawn in, as `#rrggbb`; black without the key.
    color: Option<String>,
    /// What stands at the left and at the right of the pill; with neither
    /// it shows the time.
    pub(super) left: Vec<ReadingKind>,
    pub(super) right: Vec<ReadingKind>,
    /// Whether the title of what plays stands beside its picture.
    pub(super) title: bool,
    pub(super) expand: Expand,
    /// Whether the pill shows a change for a moment: another piece, the
    /// volume and what else the flyouts would show, the power source.
    pub(super) announce: bool,
    /// What is done by a click and the wheel.
    pub(super) gestures: Gestures,
    /// The buttons at the foot of its card.
    pub buttons: Vec<Button>,
    /// The tiles of the tab `actions`.
    pub(super) tiles: Vec<Button>,
    /// How many tiles stand side by side on that tab, and on the first one.
    tile_columns: Option<u16>,
    home_columns: Option<u16>,
    /// The tabs of its panel, in this order.
    pub tabs: Vec<NotchTab>,
    /// Whether a pill with nothing to show looks at the pointer.
    pub(super) eyes: bool,
    /// What they are drawn in, as `#rrggbb`; white without the key.
    eyes_color: Option<String>,
    /// Whether what plays goes into a circle of its own beside the pill
    /// while a timer runs.
    pub(super) bubble: bool,
    /// Where that circle stands.
    pub(super) bubble_side: Beside,
    /// Whether bars beside the title move with the loudness.
    pub(super) equalizer: bool,
    /// Whether the panel takes a tint from the picture of what plays.
    pub(super) tint: bool,
    /// Whether the music tab offers the words of the song, which come from
    /// the internet.
    pub(super) lyrics: bool,
}

impl Default for NotchConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            displays: Displays::Primary,
            shape: Shape::default(),
            gap: None,
            color: None,
            left: Vec::new(),
            right: Vec::new(),
            title: true,
            expand: Expand::default(),
            announce: true,
            gestures: Gestures::default(),
            buttons: Preset::DEFAULT.map(Button::Preset).to_vec(),
            tiles: Preset::TILES.map(Button::Preset).to_vec(),
            tile_columns: None,
            home_columns: None,
            tabs: NotchTab::ALL.to_vec(),
            eyes: false,
            eyes_color: None,
            bubble: true,
            bubble_side: Beside::default(),
            equalizer: true,
            tint: true,
            lyrics: true,
        }
    }
}

impl NotchConfig {
    /// How far the pill is from the edge.
    pub(super) fn gap(&self) -> f32 {
        match self.shape {
            Shape::Notch => 0.,
            Shape::Island => self.gap.unwrap_or(GAP).clamp(0., MOST_GAP),
        }
    }

    pub(super) fn color(&self) -> Hsla {
        color_of(self.color.as_deref(), black())
    }

    pub(super) fn eyes_color(&self) -> Hsla {
        color_of(self.eyes_color.as_deref(), white())
    }

    pub(super) fn tile_columns(&self) -> u16 {
        columns_of(self.tile_columns)
    }

    pub(super) fn home_columns(&self) -> u16 {
        columns_of(self.home_columns)
    }
}

/// The color `text` names, or `built_in` where it names none.
fn color_of(text: Option<&str>, built_in: Hsla) -> Hsla {
    { text.and_then(|text| parse_color(text).ok()) }.unwrap_or(built_in)
}

fn columns_of(asked: Option<u16>) -> u16 {
    asked
        .unwrap_or(COLUMNS)
        .clamp(COLUMNS_RANGE.0, COLUMNS_RANGE.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_that_names_little_keeps_the_rest() {
        let config: NotchConfig = toml::from_str("enabled = true\ntabs = [\"timer\"]").unwrap();
        assert!(config.enabled && config.equalizer);
        assert_eq!(config.tabs, [NotchTab::Timer]);
        assert_eq!(config.displays, Displays::Primary);
        assert_eq!(config.gap(), 0.);
    }

    #[test]
    fn an_island_floats_and_has_what_it_is_given() {
        let config: NotchConfig = toml::from_str(
            r#"
            shape = "island"
            left = ["clock"]
            right = ["battery", "cpu"]
            buttons = ["timer", { icon = "\ue756", title = "Terminal", run = "open wt.exe" }]
            gestures = { double-click = "media toggle", click = "" }
            "#,
        )
        .unwrap();
        assert_eq!(config.gap(), GAP);
        assert_eq!(config.right, [ReadingKind::Battery, ReadingKind::Processor]);
        assert_eq!(config.buttons.len(), 2);
    }
}
