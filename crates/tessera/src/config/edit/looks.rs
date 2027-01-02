// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What a look writes: its picture as the wallpaper and its colors as the
//! last layer of the theme.

use std::path::Path;

use toml_edit::{DocumentMut, Item, Table};

use super::ConfigFile;
use crate::config::LOOK_LAYER;

/// What `[wallpaper]` says of the pictures shown, which those of a look
/// stand in place of; the rest, as the collections, stays.
const SHOWN: [&str; 20] = [
    "source",
    "images",
    "images_light",
    "images_dark",
    "dark_hours",
    "video",
    "videos",
    "collection",
    "daily",
    "color",
    "gradient",
    "blur",
    "brightness",
    "contrast",
    "saturation",
    "flip",
    "overlay",
    "position",
    "display",
    "workspace",
];

impl ConfigFile {
    /// `[wallpaper]` as the file has it, as a file of its own.
    pub fn wallpaper(&self) -> String {
        let mut held = DocumentMut::new();
        if let Some(wallpaper) = self.document.get("wallpaper") {
            held["wallpaper"] = wallpaper.clone();
        }
        held.to_string()
    }

    /// Shows `picture` alone as the wallpaper, and the colors of the look
    /// over the theme.
    pub fn show_look(&mut self, picture: &Path, colors: bool) -> bool {
        self.clear_wallpaper();
        self.layer_look(colors);
        self.apply_wallpaper(picture)
    }

    /// Shows the wallpaper `held` has, as [`Self::wallpaper`] gave it, in
    /// the colors of the theme.
    pub fn show_own(&mut self, held: &str) -> bool {
        let Ok(mut held) = held.parse::<DocumentMut>() else {
            return false;
        };
        self.clear_wallpaper();
        self.layer_look(false);
        let Some(held) = held.get_mut("wallpaper").and_then(Item::as_table_like_mut) else {
            return true;
        };
        let wallpaper = { self.document.entry("wallpaper") }.or_insert(Item::Table(Table::new()));
        let Some(wallpaper) = wallpaper.as_table_like_mut() else {
            return false;
        };
        for key in SHOWN {
            if let Some(value) = held.remove(key) {
                wallpaper.insert(key, value);
            }
        }
        true
    }

    /// Lays the colors of the look over the theme, or takes them off.
    pub(super) fn layer_look(&mut self, on: bool) {
        let Ok(config) = self.config() else {
            return;
        };
        let mut layers = config.theme_layers;
        let had = layers.len();
        layers.retain(|layer| layer != LOOK_LAYER);
        if on {
            layers.push(LOOK_LAYER.to_owned());
        }
        if on || layers.len() != had {
            self.set_theme_layers(&layers);
        }
    }

    fn clear_wallpaper(&mut self) {
        let wallpaper = self.document.get_mut("wallpaper");
        if let Some(wallpaper) = wallpaper.and_then(Item::as_table_like_mut) {
            for key in SHOWN {
                wallpaper.remove(key);
            }
            if wallpaper.is_empty() {
                self.document.remove("wallpaper");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_user_had_comes_back_after_a_look() {
        let text = "theme = \"macos\"\ntheme_layers = [\"round\"]\n\n[wallpaper]\n\
                    images = [\"C:/mine.jpg\"]\nblur = 4\ninterval = 60\n\n\
                    [[wallpaper.display]]\nnumber = 2\nimages = [\"C:/second.jpg\"]\n";
        let mut file = ConfigFile::parse(text).unwrap();
        let (own, before) = (file.wallpaper(), file.config().unwrap());
        assert!(file.show_look(Path::new("C:/looks/aurora.jpg"), true));
        let shown = file.config().unwrap();
        assert_eq!(shown.theme_layers, ["round", LOOK_LAYER]);
        assert_eq!(
            shown.wallpaper.only_picture(),
            Some(Path::new("C:/looks/aurora.jpg"))
        );
        assert!(file.show_look(Path::new("C:/looks/forest.jpg"), true));
        assert_eq!(file.config().unwrap().theme_layers.len(), 2);
        assert!(file.show_own(&own));
        assert!(file.config().unwrap() == before);
    }

    #[test]
    fn a_wallpaper_of_windows_comes_back_as_well() {
        let mut file = ConfigFile::parse("theme = \"macos\"\n").unwrap();
        let own = file.wallpaper();
        assert!(file.show_look(Path::new("C:/looks/aurora.jpg"), true));
        // Another theme is shown in its own colors.
        file.set_theme(Some("ocean"));
        assert!(file.config().unwrap().theme_layers.is_empty());
        assert!(file.show_own(&own));
        assert!(file.table().unwrap().get("wallpaper").is_none());
    }
}
