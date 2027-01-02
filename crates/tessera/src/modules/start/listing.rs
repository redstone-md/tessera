// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Which applications the lists of the Start menu show before anything
//! is typed. The programs Windows brings for its own upkeep, and the
//! uninstallers, manuals and the like that installers put beside their
//! programs, are left out of every list; the search finds all of them.
//! `[start]` of the configuration shows them again, leaves others out or
//! keeps single ones, as the menu of an application does by a click.

mod service;

use gpui::{App, Global};
use serde::Deserialize;
use toml_edit::{Array, Value};

use crate::config::edit::ConfigFile;
use crate::platform::Shortcut;
use crate::shell::Shell;

use service::is_service;
pub use service::menu_folders;

/// What `[start]` of the configuration says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StartConfig {
    /// Whether the lists show the service programs as well.
    pub system: bool,
    /// The names of applications the lists leave out.
    pub hidden: Vec<String>,
    /// The names of service programs the lists show all the same.
    pub shown: Vec<String>,
}

/// The choice in use, for every list of applications.
#[derive(Default)]
pub struct Listing(StartConfig);

impl Global for Listing {}

impl Listing {
    pub fn configure(config: &StartConfig, cx: &mut App) {
        cx.set_global(Self(config.clone()));
    }

    /// The choice in use, to ask about many applications.
    pub fn of(cx: &App) -> StartConfig {
        cx.try_global::<Self>()
            .map(|listing| listing.0.clone())
            .unwrap_or_default()
    }

    /// Has the lists show `shortcut` or leave it out from now on, and
    /// writes that to the configuration.
    pub fn show(shortcut: &Shortcut, show: bool, cx: &mut App) {
        let mut config = Self::of(cx);
        config.set(shortcut, show);
        let written = ConfigFile::change(|file| {
            for (key, names) in [("hidden", &config.hidden), ("shown", &config.shown)] {
                let names = (!names.is_empty())
                    .then(|| Value::from(names.iter().map(String::as_str).collect::<Array>()));
                if !file.set_in("start", key, names) {
                    return Err("`start` in the configuration is not a table".to_owned());
                }
            }
            Ok(())
        });
        match written {
            Ok(()) => cx.defer(Shell::config_changed),
            Err(error) => report!("{error}"),
        }
    }
}

impl StartConfig {
    /// Whether the lists show `shortcut`.
    pub fn lists(&self, shortcut: &Shortcut) -> bool {
        let named = |names: &[String]| {
            { names.iter() }.any(|name| name.to_lowercase() == shortcut.name.to_lowercase())
        };
        !named(&self.hidden) && (self.system || named(&self.shown) || !is_service(shortcut))
    }

    /// Has the lists show `shortcut` or not, naming it only where it would
    /// not be so by itself.
    fn set(&mut self, shortcut: &Shortcut, show: bool) {
        let name = shortcut.name.to_lowercase();
        self.hidden.retain(|hidden| hidden.to_lowercase() != name);
        self.shown.retain(|shown| shown.to_lowercase() != name);
        if self.lists(shortcut) != show {
            let names = match show {
                true => &mut self.shown,
                false => &mut self.hidden,
            };
            names.push(shortcut.name.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const MENU: &str = r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs";

    fn app(name: &str, folder: &str) -> Shortcut {
        Shortcut {
            name: name.to_owned(),
            path: PathBuf::from(format!(r"{MENU}\{folder}\{name}.lnk")),
        }
    }

    fn packaged(name: &str, id: &str) -> Shortcut {
        Shortcut {
            name: name.to_owned(),
            path: crate::platform::app_path(id),
        }
    }

    #[test]
    fn the_lists_leave_out_service_programs_only() {
        let config = StartConfig::default();
        for listed in [
            app("Firefox", ""),
            app("Helpdesk", ""),
            app("Blender", "Blender"),
            app("Notepad", "Accessories"),
            packaged("Photos", "Microsoft.Windows.Photos_8wekyb3d8bbwe!App"),
            packaged(
                "Settings",
                "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            ),
        ] {
            assert!(config.lists(&listed), "{}", listed.name);
        }
        for left_out in [
            app("Event Viewer", "Administrative Tools"),
            app("Character Map", r"Accessories\System Tools"),
            app("Control Panel", ""),
            app("Uninstall Blender", "Blender"),
            app("Удалить Игру", "Игра"),
            app("7-Zip Help", "7-Zip"),
            packaged("Get Help", "Microsoft.GetHelp_8wekyb3d8bbwe!App"),
            packaged(
                "Windows Backup",
                "MicrosoftWindows.Client.CBS_cw5n1h2txyewy!WindowsBackup",
            ),
        ] {
            assert!(!config.lists(&left_out), "{}", left_out.name);
        }
    }

    #[test]
    fn a_choice_by_name_is_written_only_where_it_changes_something() {
        let mut config = StartConfig::default();
        let (tool, game) = (app("Event Viewer", "Windows Tools"), app("Chess", ""));
        config.set(&tool, true);
        config.set(&game, false);
        assert!(config.lists(&tool) && !config.lists(&game));
        assert_eq!((config.shown.len(), config.hidden.len()), (1, 1));
        config.set(&tool, false);
        config.set(&game, true);
        assert_eq!(config, StartConfig::default());
    }
}
