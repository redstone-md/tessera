// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Scenes: whole desktops to choose at once, each an arrangement with its
//! Start menu, the cards that lie on the desktop and a theme.

use std::fs;

use super::arrangements::{DESKS, LAYOUTS, same_bars};
use super::edit::ConfigFile;
use super::{Config, config_dir};

/// A theme of a scene, by the name of its file, with what the file holds:
/// it is written where the user does not have it.
type SceneTheme = (&'static str, &'static str);

/// A whole desktop, put together from what can be chosen by itself.
pub struct Scene {
    pub name: &'static str,
    /// The arrangement of [`LAYOUTS`] it takes.
    layout: &'static str,
    /// The cards of [`DESKS`] it lays out.
    desk: &'static str,
    /// `None` for the built-in theme.
    theme: Option<SceneTheme>,
}

macro_rules! theme {
    ($name:literal) => {
        Some((
            $name,
            include_str!(concat!("../../../../themes/", $name, ".toml")),
        ))
    };
}

pub const SCENES: [Scene; 6] = [
    Scene {
        name: "Tessera",
        layout: "Tessera",
        desk: "My day",
        theme: None,
    },
    Scene {
        name: "macOS",
        layout: "macOS",
        desk: "Tiles",
        theme: theme!("macos"),
    },
    Scene {
        name: "Windows 11",
        layout: "Windows",
        desk: "Clock",
        theme: theme!("fluent"),
    },
    Scene {
        name: "Neon",
        layout: "Island",
        desk: "Overview",
        theme: theme!("synthwave"),
    },
    Scene {
        name: "Control room",
        layout: "Side dock",
        desk: "System",
        theme: theme!("graphite"),
    },
    Scene {
        name: "Quiet",
        layout: "Focus",
        desk: "Clock",
        theme: theme!("forest"),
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

    /// Has `file` show the scene. What is pinned stays; the cards and the
    /// theme are replaced.
    pub fn apply(&self, file: &mut ConfigFile) -> bool {
        file.set_theme(self.theme.map(|(name, _)| name));
        file.set_layout(named(&LAYOUTS, self.layout)) && file.set_cards(named(&DESKS, self.desk))
    }

    /// Writes the file of the theme, unless the user has one of that name.
    pub fn bring_theme(&self) -> Result<(), String> {
        let Some((name, text)) = self.theme else {
            return Ok(());
        };
        let directory = config_dir().ok_or("there is no configuration directory")?;
        let directory = directory.join("themes");
        let file = directory.join(name).with_extension("toml");
        if file.exists() {
            return Ok(());
        }
        fs::create_dir_all(&directory)
            .and_then(|()| fs::write(&file, text))
            .map_err(|error| format!("{}: {error}", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
