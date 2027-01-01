// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The icons the user chose for single applications: what an application
//! is called in the `icons` table, and the pictures kept for it beside the
//! configuration.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use super::{image_of_bytes, is_link};
use crate::config::config_dir;
use crate::config::edit::ConfigFile;
use crate::platform::{Shortcut, app_id_in};

/// The folder, beside the configuration, of the pictures chosen.
const FOLDER: &str = "icons";

/// An application whose icon can be chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Application {
    pub shortcut: Shortcut,
    /// What it is called in the `icons` table.
    pub key: String,
}

/// What the file, shortcut or packaged application at `path` is called in
/// the `icons` table: its identifier or its file name, in small letters.
pub fn key_of(path: &Path) -> Option<String> {
    let name = app_id_in(path).or_else(|| path.file_name()?.to_str())?;
    Some(name.to_lowercase())
}

impl Application {
    /// The applications of the Start menu and the programs of `running`
    /// that are none of them. It reads every shortcut, on a thread with COM.
    pub fn all(running: Vec<(PathBuf, String)>) -> Vec<Self> {
        let menu = Shortcut::start_menu().into_iter();
        let menu = menu.map(|shortcut| {
            let target = is_link(&shortcut.path).then(|| shortcut.link().target);
            (shortcut, target.flatten())
        });
        Self::named(menu.collect(), running)
    }

    /// An application goes by the program it starts, so that its windows
    /// have its icon too, unless other shortcuts start the same program.
    fn named(menu: Vec<(Shortcut, Option<PathBuf>)>, running: Vec<(PathBuf, String)>) -> Vec<Self> {
        let program = |target: &Option<PathBuf>| target.as_deref().and_then(key_of);
        let mut starts: HashMap<String, usize> = HashMap::new();
        for name in menu.iter().filter_map(|(_, target)| program(target)) {
            *starts.entry(name).or_default() += 1;
        }
        let mut all: Vec<Self> = { menu.iter() }
            .filter_map(|(shortcut, target)| {
                let alone = program(target).filter(|name| starts[name] == 1);
                Some(Self {
                    key: alone.or_else(|| key_of(&shortcut.path))?,
                    shortcut: shortcut.clone(),
                })
            })
            .collect();
        let mut known: HashSet<String> = all.iter().map(|one| one.key.clone()).collect();
        for (path, name) in running {
            if let Some(key) = key_of(&path).filter(|key| known.insert(key.clone())) {
                let shortcut = Shortcut { name, path };
                all.push(Self { shortcut, key });
            }
        }
        all.sort_by_cached_key(|one| one.shortcut.name.to_lowercase());
        all
    }
}

/// Has the picture at `picture` stand for the application `key`: a copy of
/// it is kept, so that the picture itself may go.
pub fn choose(key: &str, picture: &Path) -> Result<(), String> {
    let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", picture.display());
    let bytes = fs::read(picture).map_err(|error| failed(&error))?;
    image_of_bytes(&bytes, super::SOURCE_SIZE).map_err(|error| failed(&error))?;
    let folder = folder()?;
    fs::create_dir_all(&folder).map_err(|error| failed(&error))?;
    let name = file_name(key, &bytes, picture);
    fs::write(folder.join(&name), &bytes).map_err(|error| failed(&error))?;
    replace(key, Some(format!("{FOLDER}/{name}")))
}

/// Gives the application `key` its own icon back.
pub fn reset(key: &str) -> Result<(), String> {
    replace(key, None)
}

/// Writes `picture` for `key`, and removes the copy kept before.
fn replace(key: &str, picture: Option<String>) -> Result<(), String> {
    let before = ConfigFile::change(|file| {
        let config = file.config()?;
        let before = { config.icons.into_iter() }.filter(|(name, _)| name.to_lowercase() == key);
        let before: Vec<(String, PathBuf)> = before.collect();
        for (name, _) in &before {
            file.set_in("icons", name, None);
        }
        let written = picture.clone().map(Into::into);
        if written.is_some() && !file.set_in("icons", key, written) {
            return Err("`icons` of the configuration is no table".to_owned());
        }
        Ok(before)
    })?;
    let folder = folder()?;
    let ours = format!("{}-", stem(key));
    for (_, old) in before {
        // Only a copy made here is removed, never a picture of the user.
        let name = old.file_name().and_then(|name| name.to_str());
        let kept = name.is_some_and(|name| name.starts_with(&ours))
            && old.parent() == Some(Path::new(FOLDER))
            && picture.as_deref().map(Path::new) != Some(old.as_path());
        if let Some(name) = name.filter(|_| kept) {
            fs::remove_file(folder.join(name)).ok();
        }
    }
    Ok(())
}

fn folder() -> Result<PathBuf, String> {
    let directory = config_dir().ok_or("there is no place for a configuration")?;
    Ok(directory.join(FOLDER))
}

/// `key` without what no file name may have.
fn stem(key: &str) -> String {
    let held = |letter: char| match letter {
        '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
        letter => letter,
    };
    key.chars().map(held).collect()
}

/// What the copy of a picture is called: after `key` and what it holds, so
/// that another picture for the same application is another file, which has
/// the icons read again.
fn file_name(key: &str, bytes: &[u8], picture: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let kind = picture.extension().and_then(|kind| kind.to_str());
    let kind = kind.unwrap_or("png").to_lowercase();
    format!("{}-{:016x}.{kind}", stem(key), hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(name: &str) -> Shortcut {
        Shortcut {
            name: name.to_owned(),
            path: PathBuf::from(format!(r"C:\Menu\{name}.lnk")),
        }
    }

    #[test]
    fn an_application_goes_by_its_program_unless_others_start_it() {
        let menu = vec![
            (link("Editor"), Some(PathBuf::from(r"C:\Apps\Editor.exe"))),
            (link("Почта"), Some(PathBuf::from(r"C:\Web\proxy.exe"))),
            (link("Карты"), Some(PathBuf::from(r"C:\Web\Proxy.exe"))),
            (link("Broken"), None),
        ];
        let running = [r"C:\Apps\editor.exe", r"C:\Windows\explorer.exe"];
        let running = running.map(|path| (PathBuf::from(path), "Running".to_owned()));
        let all = Application::named(menu, running.to_vec());
        let keys: Vec<&str> = all.iter().map(|one| one.key.as_str()).collect();
        let wanted = [
            "broken.lnk",
            "editor.exe",
            "explorer.exe",
            "карты.lnk",
            "почта.lnk",
        ];
        assert_eq!(keys, wanted);
    }

    #[test]
    fn each_application_and_picture_has_a_file_of_its_own() {
        let name = |key, bytes: &[u8]| file_name(key, bytes, Path::new("a.PNG"));
        assert_ne!(name("карты.lnk", b"1"), name("почта.lnk", b"1"));
        assert_ne!(name("a.exe", b"1"), name("a.exe", b"2"));
        assert!(name("app!main", b"1").ends_with(".png"));
        assert!(!name("a:b/c", b"1").contains([':', '/']));
    }
}
