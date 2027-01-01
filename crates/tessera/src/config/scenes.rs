// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Scenes: whole desktops to choose at once, each an arrangement with its
//! Start menu, the cards that lie on the desktop and a theme.

use std::fs;

use sha2::{Digest, Sha256};

use super::arrangements::{DESKS, LAYOUTS, same_bars};
use super::edit::ConfigFile;
use super::{Config, config_dir};

/// A theme of a scene, by the name of its file, with what the file holds:
/// it is written where the user does not have it.
type SceneTheme = (&'static str, &'static str);

/// What a desktop has that looks as one without an island: it would cover
/// the clock or the windows named in the middle of its bar.
const NO_ISLAND: &[(&str, &str, &str)] = &[("notch", "enabled", "false")];

/// A whole desktop, put together from what can be chosen by itself.
pub struct Scene {
    pub name: &'static str,
    /// The arrangement of [`LAYOUTS`] it takes.
    layout: &'static str,
    /// The cards of [`DESKS`] it lays out.
    desk: &'static str,
    /// `None` for the built-in theme.
    theme: Option<SceneTheme>,
    /// What it sets beside the bars, each by its table and key, with the
    /// value as the file writes it.
    extras: &'static [(&'static str, &'static str, &'static str)],
}

/// The checksums of the theme files earlier versions of Tessera wrote, with
/// the line ends of Unix: macOS Light and macOS Dark of 0.7.0, then Fluent,
/// Fluent Light, Void, Terminal, macOS Light and macOS Dark of 0.8.0.
const EARLIER: [&str; 8] = [
    "9f710c81a2eb71220a4c18f1b3fdc5354df77cee527ac9cfe49c169a0bfe9c94",
    "87e1d225f2541fad2b06e6f22ac53872a182be6f5d1aa68c248ca5f839633529",
    "a4b51d4b774118293c5fb930eee1a5a9bae35067acc1b41fb002ec57a1ae42d6",
    "1477e39e6d49eeb69194a5bfa29c5a33dc640ae5e3d50b0839d5df56f06c3255",
    "253907e5c6892a491142201952ef0a8e81f42c61b35c2b2d5dbc1b37298850ff",
    "e47b596bc341918d010952500f555aefa01d49a196f0dd3ad3ae1bcc74e28e10",
    "53b935831721ac8eb354dd2023ce9084f8757eae7404123a9f3026d5238c3e53",
    "1174221e3a22b022271056c0f9ce883adb35c95ca2c8e29eb7a77ef6f57f4166",
];

macro_rules! theme {
    ($name:literal) => {
        Some((
            $name,
            include_str!(concat!("../../../../themes/", $name, ".toml")),
        ))
    };
}

pub const SCENES: [Scene; 17] = [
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
];

/// The text of the entry `name` of `table`.
fn named(table: &[(&str, &'static str)], name: &str) -> &'static str {
    let found = table.iter().find(|(known, _)| *known == name);
    found.map_or("", |(_, text)| text)
}

impl Scene {
    /// The arrangement and the cards of the scene, as a layout holds them.
    pub fn config(&self) -> Option<Config> {
        let parts = [named(&LAYOUTS, self.layout), named(&DESKS, self.desk)];
        toml::from_str(&parts.concat()).ok()
    }

    /// The name of its theme and what its file holds; `None` for the
    /// built-in one.
    pub fn theme(&self) -> Option<SceneTheme> {
        self.theme
    }

    /// Whether `config` shows this scene, whose configuration is `own`.
    pub fn is_in_use(&self, own: &Config, config: &Config) -> bool {
        config.theme.as_deref() == self.theme.map(|(name, _)| name)
            && config.cards == own.cards
            && same_bars(&own.surfaces, &config.surfaces)
    }

    /// Has `file` show the scene. What is pinned stays, and so does what
    /// the user switched on beside it; the cards and the theme are replaced.
    pub fn apply(&self, file: &mut ConfigFile) -> bool {
        file.set_theme(self.theme.map(|(name, _)| name));
        file.set_layout(named(&LAYOUTS, self.layout))
            && file.set_cards(named(&DESKS, self.desk))
            && { self.extras.iter() }.all(|(table, key, value)| {
                value
                    .parse()
                    .is_ok_and(|value| file.set_in(table, key, Some(value)))
            })
    }

    /// Writes the file of the theme, unless the user has one of that name
    /// that is not just as an earlier version of Tessera wrote it.
    pub fn bring_theme(&self) -> Result<(), String> {
        let Some((name, text)) = self.theme else {
            return Ok(());
        };
        let directory = config_dir().ok_or("there is no configuration directory")?;
        let directory = directory.join("themes");
        let file = directory.join(name).with_extension("toml");
        if file.exists() && !fs::read_to_string(&file).is_ok_and(|held| is_one_of(&held, &EARLIER))
        {
            return Ok(());
        }
        fs::create_dir_all(&directory)
            .and_then(|()| fs::write(&file, text))
            .map_err(|error| format!("{}: {error}", file.display()))
    }
}

/// Brings up to date the files of the themes of the scenes an earlier
/// version of Tessera wrote and the user has not changed.
pub fn renew_themes() {
    let Some(directory) = config_dir().map(|directory| directory.join("themes")) else {
        return;
    };
    for (name, text) in SCENES.iter().filter_map(|scene| scene.theme) {
        let file = directory.join(name).with_extension("toml");
        let earlier = fs::read_to_string(&file).is_ok_and(|held| is_one_of(&held, &EARLIER));
        if earlier && let Err(error) = fs::write(&file, text) {
            report!("{}: {error}", file.display());
        }
    }
}

/// Whether `held`, with the line ends of Unix, has one of the checksums
/// `sums`.
fn is_one_of(held: &str, sums: &[&str]) -> bool {
    let sum = Sha256::digest(held.replace('\r', ""));
    let sum: String = sum.iter().map(|byte| format!("{byte:02x}")).collect();
    sums.contains(&sum.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_is_told_by_its_text_whatever_its_line_ends() {
        let sums = ["fe9c2dadb34bee2ae03fc8fe25e26c64ce2f572a53a127db5d6e73899b64fc11"];
        assert!(is_one_of("a = 1\nb = 2\n", &sums));
        assert!(is_one_of("a = 1\r\nb = 2\r\n", &sums));
        assert!(!is_one_of("a = 1\nb = 3\n", &sums));
    }

    #[test]
    fn every_scene_is_told_from_the_others_once_it_is_applied() {
        for scene in &SCENES {
            let mut file = ConfigFile::parse("[[card]]\nwidth = 1\nheight = 1\n").unwrap();
            assert!(scene.apply(&mut file), "{}", scene.name);
            let applied = file.config().unwrap();
            let used = SCENES.iter().filter(|other| {
                let own = other.config().expect("its parts are read");
                assert!(!own.surfaces.is_empty() && !own.cards.is_empty());
                other.is_in_use(&own, &applied)
            });
            let used: Vec<_> = used.map(|scene| scene.name).collect();
            assert_eq!(used, [scene.name]);
        }
    }
}
