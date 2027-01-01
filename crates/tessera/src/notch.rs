// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The notch: a black pill at the middle of the top edge that shows what
//! plays, a timer that runs and a use of the microphone, or else the time.
//! A click opens it into a panel of tabs, the popup `notch`, which the
//! widget `notch-panel` fills; a key can open that as any other popup.
//!
//! The pill is a window of its own over the other windows (notch/pill.rs),
//! one for each display `displays` names, and goes below an application
//! that fills its display.

mod loudness;
mod panel;
mod pill;
mod tabs;

use gpui::{App, DisplayId, Global, WindowHandle};
use serde::Deserialize;

use crate::config::{Displays, PopupConfig, PopupPlace, WidgetSpec};
use crate::icons::Icon;
use crate::module::{Module, WidgetRegistry};
use crate::modules::media::Player;
use crate::shell::KnownDisplays;
use crate::theme::Theme;
use gpui::AppContext;

pub use pill::HEIGHT as PILL_HEIGHT;
use pill::Pill;
pub use tabs::NotchTab;

/// The popup the pill opens.
pub const POPUP: &str = "notch";

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NotchConfig {
    pub enabled: bool,
    /// The displays it is on; the primary one without the key.
    displays: Displays,
    /// The tabs of its panel, in this order.
    pub tabs: Vec<NotchTab>,
    /// Whether bars beside the title move with the loudness.
    equalizer: bool,
    /// Whether the panel takes a tint from the picture of what plays.
    tint: bool,
    /// Whether the music tab offers the words of the song, which come from
    /// the internet.
    lyrics: bool,
}

impl Default for NotchConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            displays: Displays::Primary,
            tabs: NotchTab::ALL.to_vec(),
            equalizer: true,
            tint: true,
            lyrics: true,
        }
    }
}

/// The pills that are open, and what the configuration says.
#[derive(Default)]
pub struct Notch {
    config: NotchConfig,
    pills: Vec<(DisplayId, WindowHandle<Pill>)>,
    /// The tab the panel showed last.
    shown: Option<NotchTab>,
}

impl Global for Notch {}

impl Notch {
    /// Takes over what the configuration says: the pills open, close and
    /// show anew as it has them.
    pub fn configure(config: &NotchConfig, cx: &mut App) {
        let this = cx.default_global::<Self>();
        if this.config != *config {
            this.config = config.clone();
            Self::arrange(cx);
        }
    }

    /// Opens a pill on each display that is to have one. They all open
    /// anew, as a display that changed has its own where it was.
    pub fn arrange(cx: &mut App) {
        let old = std::mem::take(&mut cx.default_global::<Self>().pills);
        let config = cx.global::<Self>().config.clone();
        let wanted: Vec<_> = { cx.displays().into_iter() }
            .filter(|display| {
                config.enabled && KnownDisplays::includes(&config.displays, display.id(), cx)
            })
            .collect();
        for display in wanted {
            match Pill::open(&display, config.equalizer, cx) {
                Ok(pill) => cx.global_mut::<Self>().pills.push((display.id(), pill)),
                Err(error) => report!("the notch did not open: {error:#}"),
            }
        }
        for (_, pill) in old {
            pill.update(cx, |_, window, _| window.remove_window()).ok();
        }
    }

    fn config(cx: &App) -> NotchConfig {
        { cx.try_global::<Self>() }.map_or_else(NotchConfig::default, |this| this.config.clone())
    }

    /// How wide the pill is now, which the panel grows out of.
    pub fn pill_width(cx: &App) -> f32 {
        let pills = cx.try_global::<Self>().map(|this| &this.pills);
        { pills.and_then(|pills| pills.first()) }
            .and_then(|(_, pill)| pill.read(cx).ok())
            .map_or(pill::IDLE_WIDTH, Pill::width)
    }

    /// The theme of the notch: the one in use on black, with the colors of
    /// the picture of what plays where the notch takes its tint.
    pub fn theme(cx: &mut App) -> Theme {
        let tint = Self::tint(cx);
        cx.global::<Theme>().on_black(tint)
    }

    /// The color of the picture of what plays.
    pub fn tint(cx: &mut App) -> Option<[u8; 3]> {
        if !Self::config(cx).tint {
            return None;
        }
        let player = Player::shared(cx).read(cx);
        player.now.as_ref()?;
        color_of(&player.cover)
    }
}

/// The color a picture is known by: the mean of its pixels, the more
/// colorful ones weighing more; none for a gray picture.
fn color_of(picture: &Icon) -> Option<[u8; 3]> {
    mean_color(picture.as_ref()?.as_bytes(0)?)
}

/// The mean of `pixels`, of four bytes each with the blue one first.
fn mean_color(pixels: &[u8]) -> Option<[u8; 3]> {
    /// Every how manyth pixel is looked at.
    const STEP: usize = 7;
    /// The least weight of all pixels that makes a color, as a share.
    const LEAST: f32 = 0.04;

    let (mut sum, mut weights, mut count) = ([0_f32; 3], 0_f32, 0_f32);
    for pixel in pixels.as_chunks::<4>().0.iter().step_by(STEP) {
        let channels = [pixel[2], pixel[1], pixel[0]];
        let most = channels.into_iter().max().unwrap_or_default();
        let least = channels.into_iter().min().unwrap_or_default();
        let weight = f32::from(most - least) / 255.;
        for (sum, channel) in sum.iter_mut().zip(channels) {
            *sum += f32::from(channel) * weight;
        }
        weights += weight;
        count += 1.;
    }
    (weights > count * LEAST).then(|| sum.map(|sum| (sum / weights).round() as u8))
}

pub struct NotchModule;

impl Module for NotchModule {
    fn name(&self) -> &'static str {
        "notch"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("notch-panel", |context, cx| {
            let display = context.display;
            cx.new(|cx| panel::NotchPanel::new(display, cx)).into()
        })?;
        widgets.fill("notch-panel");
        widgets.register_popup(PopupConfig {
            name: POPUP.to_owned(),
            place: PopupPlace::Edge,
            width: 560.,
            height: 350.,
            side: Vec::new(),
            content: vec![WidgetSpec {
                widget: "notch-panel".to_owned(),
                popup: None,
                options: toml::Table::new(),
            }],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_known_by_its_color_and_a_gray_one_by_none() {
        // Mostly gray pixels and a few that are red.
        let mut pixels = [90, 90, 90, 255].repeat(700);
        pixels.extend([10, 20, 200, 255].repeat(300));
        let [red, green, blue] = mean_color(&pixels).unwrap();
        assert!(red > 190 && green < 30 && blue < 30);
        assert_eq!(mean_color(&[90, 90, 90, 255].repeat(700)), None);
    }

    #[test]
    fn a_table_that_names_little_keeps_the_rest() {
        let config: NotchConfig = toml::from_str("enabled = true\ntabs = [\"timer\"]").unwrap();
        assert!(config.enabled && config.equalizer);
        assert_eq!(config.tabs, [NotchTab::Timer]);
        assert_eq!(config.displays, Displays::Primary);
    }
}
