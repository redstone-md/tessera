// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The arrangements that come with Tessera: ready sets of bars to choose
//! from in the settings.

use super::edit::PINNED;
use super::{PopupConfig, SurfaceConfig, WidgetSpec};

/// The layout of an arrangement: its own bars, the Start menu and the
/// quick settings they open, and the popups every arrangement shares.
macro_rules! layout {
    ($bars:literal, $start:literal) => {
        layout!($bars, $start, "windows")
    };
    ($bars:literal, $start:literal, $quick:literal) => {
        concat!(
            include_str!(concat!("../layouts/", $bars, ".toml")),
            include_str!(concat!("../layouts/start/", $start, ".toml")),
            include_str!("../layouts/popups.toml"),
            include_str!(concat!("../layouts/quick/", $quick, ".toml"))
        )
    };
}

/// The arrangements, by name: the surfaces and popups of a layout. The
/// first is the built-in one.
pub const LAYOUTS: [(&str, &str); 12] = [
    ("Tessera", layout!("tessera", "tessera")),
    ("Windows", layout!("windows", "windows")),
    ("macOS", layout!("macos", "grid", "macos")),
    ("Void", layout!("void", "search")),
    ("Side dock", layout!("side", "categories")),
    ("Island", layout!("island", "home")),
    ("Focus", layout!("focus", "search")),
    ("Bento", layout!("bento", "home")),
    ("Dusk", layout!("dusk", "grid")),
    ("GNOME", layout!("gnome", "grid")),
    ("Plasma", layout!("plasma", "categories")),
    ("Xfce", layout!("xfce", "categories")),
];

/// The Start menus to choose from, by name: each the popup `launcher`.
/// The first is the built-in one.
pub const STARTS: [(&str, &str); 7] = [
    ("Tessera", include_str!("../layouts/start/tessera.toml")),
    ("Pinned", include_str!("../layouts/start/home.toml")),
    ("Windows", include_str!("../layouts/start/windows.toml")),
    ("Two columns", include_str!("../layouts/start/classic.toml")),
    (
        "Categories",
        include_str!("../layouts/start/categories.toml"),
    ),
    ("Full screen", include_str!("../layouts/start/grid.toml")),
    ("Search only", include_str!("../layouts/start/search.toml")),
];

/// The sets of cards to lay on the desktop, by name; the first is none.
pub const DESKS: [(&str, &str); 11] = [
    ("Empty", ""),
    ("Clock", include_str!("../layouts/desk/clock.toml")),
    ("Tiles", include_str!("../layouts/desk/tiles.toml")),
    ("My day", include_str!("../layouts/desk/day.toml")),
    ("System", include_str!("../layouts/desk/system.toml")),
    ("Overview", include_str!("../layouts/desk/dashboard.toml")),
    ("Studio", include_str!("../layouts/desk/studio.toml")),
    ("Mood board", include_str!("../layouts/desk/board.toml")),
    ("Both sides", include_str!("../layouts/desk/sides.toml")),
    ("Games", include_str!("../layouts/desk/games.toml")),
    (
        "Day of the week",
        include_str!("../layouts/desk/minimal.toml"),
    ),
];

/// The popup every Start button opens.
pub const START: &str = "launcher";

/// Whether `this` Start menu is built as `that` one is, whatever its size
/// and what is pinned to it.
pub fn same_start(this: &PopupConfig, that: &PopupConfig) -> bool {
    let built = |popup: &PopupConfig| {
        let widget = |spec: &WidgetSpec| {
            let mut spec = spec.clone();
            spec.options.remove(PINNED);
            spec
        };
        let [content, side] = [&popup.content, &popup.side]
            .map(|widgets| widgets.iter().map(widget).collect::<Vec<_>>());
        (popup.place, content, side)
    };
    built(this) == built(that)
}

/// Whether `these` bars stand as `those` do, whatever widgets they hold:
/// an arrangement stays the chosen one when its widgets are changed.
pub fn same_bars(these: &[SurfaceConfig], those: &[SurfaceConfig]) -> bool {
    let stands = |bar: &SurfaceConfig| {
        let look = (bar.floating, bar.length, bar.align);
        (bar.edge, bar.thickness, bar.hide, look)
    };
    these.iter().map(stands).eq(those.iter().map(stands))
}

#[cfg(test)]
mod tests {
    use super::super::{Config, DEFAULT};
    use super::*;
    use crate::platform::ScreenRect;

    fn layouts() -> Vec<(&'static str, Config)> {
        let read = |(name, layout): (&'static str, &str)| (name, toml::from_str(layout).unwrap());
        LAYOUTS.map(read).into()
    }

    #[test]
    fn the_first_arrangement_is_the_built_in_configuration() {
        let builtin: Config = toml::from_str(DEFAULT).unwrap();
        let (_, first) = &layouts()[0];
        assert_eq!(first.surfaces, builtin.surfaces);
        assert_eq!(first.popups, builtin.popups);
    }

    #[test]
    fn the_cards_of_a_desk_lie_beside_one_another() {
        // What the bars leave of a small display.
        let room = ScreenRect {
            left: 0,
            top: 0,
            right: 1366,
            bottom: 620,
        };
        for (name, desk) in DESKS {
            let read: Config = toml::from_str(desk).unwrap();
            let frames: Vec<_> = read.cards.iter().map(|card| card.frame(room, 1.)).collect();
            // The windows reach a margin beyond their panels.
            let inside = |frame: &ScreenRect| {
                frame.left >= 0 && frame.top >= 0 && frame.right <= 1366 && frame.bottom <= 620
            };
            assert!(frames.iter().all(inside), "{name}");
            for (index, one) in frames.iter().enumerate() {
                let apart = |other: &ScreenRect| {
                    one.right <= other.left
                        || other.right <= one.left
                        || one.bottom <= other.top
                        || other.bottom <= one.top
                };
                assert!(frames[index + 1..].iter().all(apart), "{name}");
            }
        }
    }

    #[test]
    fn every_start_menu_is_told_from_the_others() {
        let starts = STARTS.map(|(_, start)| {
            let mut read: Config = toml::from_str(start).unwrap();
            assert_eq!(read.popups.len(), 1);
            read.popups.remove(0)
        });
        for (index, start) in starts.iter().enumerate() {
            assert_eq!(start.name, START);
            let same = starts.iter().filter(|other| same_start(start, other));
            assert_eq!(same.count(), 1, "{}", STARTS[index].0);
        }
    }

    #[test]
    fn every_arrangement_can_be_told_from_the_others_and_left_again() {
        let layouts = layouts();
        for (index, (name, layout)) in layouts.iter().enumerate() {
            let opens = |popup: &str| {
                let widgets = layout.surfaces.iter().flat_map(SurfaceConfig::widgets);
                { widgets }.any(|widget| {
                    let start = widget.options.get("start");
                    widget.popup.as_deref() == Some(popup)
                        || start.and_then(toml::Value::as_str) == Some(popup)
                })
            };
            // The menu of Tessera in a menu bar has the settings, and so
            // does the line under the quick settings.
            let quick = layout
                .popups
                .iter()
                .find(|popup| popup.name == "quick-settings");
            let footer = quick.is_some_and(|popup| {
                popup
                    .widgets()
                    .any(|widget| widget.widget == "quick-footer")
            });
            let menus = layout.widget("menu-bar").is_some() || footer && opens("quick-settings");
            assert!(
                menus || opens("settings"),
                "{name} does not open the settings"
            );
            assert!(opens("launcher"), "{name} does not open the launcher");
            for (other, later) in &layouts[index + 1..] {
                let same = same_bars(&layout.surfaces, &later.surfaces);
                assert!(!same, "{name} and {other} look the same");
            }
        }
    }
}
