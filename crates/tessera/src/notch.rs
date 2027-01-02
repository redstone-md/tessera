// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The notch: a black pill at the middle of the top edge, which hangs from
//! it or floats under it as an island. It shows what plays, a timer that
//! runs, a use of the microphone and the readings it is given, or else the
//! time; what changes shows in it for a moment, and under the pointer it
//! grows into a card with a player and buttons. A click opens it into a
//! panel of tabs, the popup `notch`, which the widget `notch-panel` fills;
//! a key can open that as any other popup, and the action `notch` does
//! what the pill can do.
//!
//! The pill is a window of its own over the other windows (notch/pill.rs),
//! one for each display `displays` names, and goes below an application
//! that fills its display.

mod actions;
mod buttons;
mod card;
mod config;
mod eyes;
mod face;
mod form;
mod gestures;
mod home;
mod loudness;
mod news;
mod panel;
mod pill;
mod readings;
mod tabs;
mod tiles;
mod tint;

use gpui::{App, Context, DisplayId, Global, Window, WindowHandle};

use crate::config::edit::ConfigFile;
use crate::modules::media::Player;
use crate::shell::{KnownDisplays, Shell};
use crate::theme::Theme;

pub use actions::NotchModule;
pub use buttons::Button;
pub use config::{NotchConfig, Shape};
pub use news::News;
use pill::Pill;
pub use tabs::NotchTab;
use tint::Tint;

/// The popup the pill opens.
pub const POPUP: &str = "notch";

/// The height of the small pill, and the least width it has.
pub const HEIGHT: f32 = 32.;
const IDLE_WIDTH: f32 = 120.;

/// The pills that are open, and what the configuration says.
#[derive(Default)]
pub struct Notch {
    config: NotchConfig,
    pills: Vec<(DisplayId, WindowHandle<Pill>)>,
    /// The tab the panel showed last, and the one it is asked to show.
    shown: Option<NotchTab>,
    asked: Option<NotchTab>,
    tint: Tint,
}

impl Global for Notch {}

impl Notch {
    /// Takes over what the configuration says: the pills open and close as
    /// it has them, and those that stay go over into what it says.
    pub fn configure(config: &NotchConfig, cx: &mut App) {
        let this = cx.default_global::<Self>();
        if this.config == *config {
            return;
        }
        let stays =
            this.config.enabled == config.enabled && this.config.displays == config.displays;
        this.config = config.clone();
        if config.enabled {
            Self::check(config, cx);
        }
        if !stays {
            Self::arrange(cx);
            return;
        }
        for (_, pill) in cx.global::<Self>().pills.clone() {
            pill.update(cx, |pill, _, cx| pill.configure(config.clone(), cx))
                .ok();
        }
    }

    /// Reports the gestures and buttons that name what cannot be done.
    fn check(config: &NotchConfig, cx: &App) {
        for (name, order) in config.gestures.all() {
            if let Some(problem) = order.problem(cx) {
                report!("`{name}` of `[notch]` does nothing: {problem}");
            }
        }
        for problem in { config.buttons.iter() }.filter_map(|button| button.order().problem(cx)) {
            report!("a button of `[notch]` does nothing: {problem}");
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
            match Pill::open(&display, config.clone(), cx) {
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
            .map_or(IDLE_WIDTH, Pill::width)
    }

    /// How far the pill is from the edge; 0 for one that hangs from it.
    pub fn gap(cx: &App) -> f32 {
        { cx.try_global::<Self>() }.map_or(0., |this| this.config.gap())
    }

    /// Shows `news` in the pills that are seen; whether there was one, as
    /// otherwise it is to be told elsewhere.
    pub fn announce(news: &News, cx: &mut App) -> bool {
        let Some(this) = cx.try_global::<Self>() else {
            return false;
        };
        if !this.config.enabled || !this.config.announce {
            return false;
        }
        let mut told = false;
        for (_, pill) in this.pills.clone() {
            let shown = pill.update(cx, |pill, _, cx| {
                // The pill finds out by itself which piece plays.
                pill.is_seen() && (*news == News::Track || pill.tell(news.clone(), cx))
            });
            told |= shown.unwrap_or(false);
        }
        told
    }

    /// Does `done` with the pill of the first display that has one.
    fn with_pill(cx: &mut App, done: impl FnOnce(&mut Pill, &mut Window, &mut Context<Pill>)) {
        let pill = { cx.try_global::<Self>() }.and_then(|this| this.pills.first());
        match pill.map(|(_, pill)| *pill) {
            Some(pill) => drop(pill.update(cx, done)),
            None => report!("the notch is switched off: `[notch] enabled = true` has it shown"),
        }
    }

    /// Writes the shape into the configuration, which the pill follows.
    fn reshape(shape: Shape, cx: &mut App) {
        let written = ConfigFile::change(|file| {
            let value = (shape != Shape::default()).then(|| shape.name().into());
            match file.set_in("notch", "shape", value) {
                true => Ok(()),
                false => Err("`notch` in the configuration is no table".to_owned()),
            }
        });
        match written {
            Ok(()) => cx.defer(Shell::config_changed),
            Err(error) => report!("{error}"),
        }
    }

    /// The theme of the notch: the one in use on its color, with those of
    /// the picture of what plays where the notch takes its tint.
    pub fn theme(cx: &mut App) -> Theme {
        let tint = Self::tint(cx);
        let ground = Self::config(cx).color();
        cx.global::<Theme>().on_ground(ground, tint)
    }

    /// The color of the picture of what plays.
    pub fn tint(cx: &mut App) -> Option<[u8; 3]> {
        if !cx.default_global::<Self>().config.tint {
            return None;
        }
        let player = Player::shared(cx).read(cx);
        player.now.as_ref()?;
        let cover = player.cover.clone();
        cx.global_mut::<Self>().tint.of(&cover)
    }
}
