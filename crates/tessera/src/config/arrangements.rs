// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The arrangements that come with Tessera: ready sets of bars to choose
//! from in the settings.

use super::SurfaceConfig;

/// The layout of an arrangement: its own bars, and the popups they share.
macro_rules! layout {
    ($bars:literal) => {
        concat!(include_str!($bars), include_str!("../layouts/popups.toml"))
    };
}

/// The arrangements, by name: the surfaces and popups of a layout. The
/// first is the built-in one.
pub const LAYOUTS: [(&str, &str); 7] = [
    ("Tessera", layout!("../layouts/tessera.toml")),
    ("Windows", layout!("../layouts/windows.toml")),
    ("macOS", layout!("../layouts/macos.toml")),
    ("Void", layout!("../layouts/void.toml")),
    ("Side dock", layout!("../layouts/side.toml")),
    ("Island", layout!("../layouts/island.toml")),
    ("Focus", layout!("../layouts/focus.toml")),
];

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
            assert!(opens("settings"), "{name} does not open the settings");
            assert!(opens("launcher"), "{name} does not open the launcher");
            for (other, later) in &layouts[index + 1..] {
                let same = same_bars(&layout.surfaces, &later.surfaces);
                assert!(!same, "{name} and {other} look the same");
            }
        }
    }
}
