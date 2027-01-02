// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The scenes Tessera has.

use super::Scene;

/// What a desktop has that looks as one without an island: it would cover
/// the clock or the windows named in the middle of its bar.
const NO_ISLAND: &[(&str, &str, &str)] = &[("notch", "enabled", "false")];

macro_rules! theme {
    ($name:literal) => {
        Some((
            $name,
            include_str!(concat!("../../../../../themes/", $name, ".toml")),
        ))
    };
}

pub const SCENES: [Scene; 19] = [
    Scene {
        name: "Tessera",
        layout: "Tessera",
        desk: "My day",
        theme: None,
        extras: &[],
    },
    Scene {
        name: "macOS",
        layout: "macOS",
        desk: "Tiles",
        theme: theme!("macos"),
        extras: &[],
    },
    Scene {
        name: "macOS Dark",
        layout: "macOS",
        desk: "Tiles",
        theme: theme!("macos-dark"),
        extras: &[],
    },
    Scene {
        name: "Windows 11",
        layout: "Windows",
        desk: "Clock",
        theme: theme!("fluent"),
        extras: NO_ISLAND,
    },
    Scene {
        name: "Windows 11 Light",
        layout: "Windows",
        desk: "Clock",
        theme: theme!("fluent-light"),
        extras: NO_ISLAND,
    },
    Scene {
        name: "GNOME",
        layout: "GNOME",
        desk: "Clock",
        theme: theme!("adwaita"),
        extras: NO_ISLAND,
    },
    Scene {
        name: "Plasma",
        layout: "Plasma",
        desk: "Clock",
        theme: theme!("breeze"),
        extras: NO_ISLAND,
    },
    Scene {
        name: "Xfce",
        layout: "Xfce",
        desk: "System",
        theme: theme!("greybird"),
        extras: NO_ISLAND,
    },
    Scene {
        name: "Void",
        layout: "Void",
        desk: "Clock",
        theme: theme!("void"),
        extras: NO_ISLAND,
    },
    Scene {
        name: "Neon",
        layout: "Island",
        desk: "Overview",
        theme: theme!("synthwave"),
        extras: &[],
    },
    Scene {
        name: "Control room",
        layout: "Side dock",
        desk: "System",
        theme: theme!("graphite"),
        extras: &[],
    },
    Scene {
        name: "Quiet",
        layout: "Focus",
        desk: "Clock",
        theme: theme!("forest"),
        extras: &[],
    },
    Scene {
        name: "Studio",
        layout: "Bento",
        desk: "Studio",
        theme: theme!("rosewood"),
        extras: &[("notch", "enabled", "true"), ("cat", "enabled", "true")],
    },
    Scene {
        name: "Board",
        layout: "Bento",
        desk: "Mood board",
        theme: theme!("sandstone"),
        extras: &[("notch", "enabled", "true")],
    },
    Scene {
        name: "Dusk",
        layout: "Dusk",
        desk: "Both sides",
        theme: theme!("dusk"),
        extras: &[
            ("notch", "enabled", "true"),
            ("notch", "shape", "\"island\""),
            ("notch", "left", "[\"clock\", \"date\"]"),
            ("notch", "right", "[\"battery\"]"),
        ],
    },
    Scene {
        name: "Morning",
        layout: "Tessera",
        desk: "Both sides",
        theme: theme!("matcha"),
        extras: &[],
    },
    Scene {
        name: "Terminal",
        layout: "Void",
        desk: "System",
        theme: theme!("terminal"),
        extras: &[],
    },
    Scene {
        name: "Game night",
        layout: "Dusk",
        desk: "Games",
        theme: theme!("nebula"),
        extras: &[("notch", "enabled", "true")],
    },
    Scene {
        name: "Minimal",
        layout: "Focus",
        desk: "Day of the week",
        theme: theme!("graphite"),
        extras: NO_ISLAND,
    },
];
