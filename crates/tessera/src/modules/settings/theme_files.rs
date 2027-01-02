// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The themes there are to choose, what each calls itself, and how it
//! looks.

use std::collections::HashMap;
use std::fs;
use std::time::SystemTime;

use gpui::SharedString;

use crate::config::{LOOK_LAYER, config_dir, theme_file};
use crate::i18n::Language;
use crate::theme::{ACCENT_THEME, BUILTIN_THEME, Look, WALLPAPER_THEME, look};

/// The directory of the configuration directory that holds theme files.
const THEMES_DIRECTORY: &str = "themes";

/// The themes Tessera makes itself, of the colors of Windows and of the
/// wallpaper; they are a choice like a file.
const MADE: [&str; 2] = [ACCENT_THEME, WALLPAPER_THEME];

/// The themes there are to choose, by the names of their files.
#[derive(Default)]
pub(super) struct ThemeFiles {
    /// The names of the files, in order, the themes of [`MADE`] first.
    pub ids: Vec<String>,
    /// How each looks, with when its file had been written when it was
    /// read.
    looks: HashMap<String, (Option<SystemTime>, Option<Look>)>,
    builtin: Option<Look>,
}

impl ThemeFiles {
    /// Lists the themes of the themes directory again, and reads each file
    /// that is new or was written since it was last read.
    pub fn refresh(&mut self) {
        self.ids = ids();
        let written = |id: &str| {
            let file = config_dir()?.join(theme_file(id));
            fs::metadata(file).and_then(|file| file.modified()).ok()
        };
        let mut looks = HashMap::new();
        for id in &self.ids {
            // Those Tessera makes follow Windows, which no file tells of.
            let made = MADE.contains(&id.as_str());
            let at = written(id);
            let looking = match self.looks.remove(id) {
                Some((read_at, look)) if read_at == at && !made => look,
                _ => look(id),
            };
            looks.insert(id.clone(), (at, looking));
        }
        self.looks = looks;
        self.builtin = look(BUILTIN_THEME);
    }

    /// How the theme `id` looks, where it can be read.
    pub fn look(&self, id: &str) -> Option<&Look> {
        match id {
            BUILTIN_THEME => self.builtin.as_ref(),
            _ => self.looks.get(id)?.1.as_ref(),
        }
    }

    /// Whether the theme `id` is made to lie over others: it leaves their
    /// colors as they are.
    pub fn is_layer(&self, id: &str) -> bool {
        self.look(id).is_some_and(|look| look.colorless)
    }

    /// What the theme `id` is called: the themes Tessera makes in
    /// `language`, any other by the name its file gives, else by the name
    /// of its file.
    pub fn title(&self, id: &str, language: Language) -> SharedString {
        match id {
            BUILTIN_THEME => language.say("Built-in").into(),
            ACCENT_THEME => language.say("Windows accent").into(),
            WALLPAPER_THEME => language.say("Wallpaper colors").into(),
            _ => { self.look(id) }
                .and_then(|look| look.name.clone())
                .map_or_else(|| SharedString::new(id), SharedString::from),
        }
    }
}

/// The names of the theme files, in order.
fn ids() -> Vec<String> {
    let entries = config_dir()
        .and_then(|directory| fs::read_dir(directory.join(THEMES_DIRECTORY)).ok())
        .into_iter()
        .flatten();
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "toml"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        // The colors of a look are chosen with its picture.
        .filter(|name| !MADE.contains(&name.as_str()) && name != LOOK_LAYER)
        .collect();
    names.sort();
    MADE.map(str::to_owned).into_iter().chain(names).collect()
}
