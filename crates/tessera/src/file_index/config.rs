// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What `[search]` of the configuration says, and which folders the
//! index looks into by it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::platform::fixed_drives;

/// What is not looked into unless the configuration says so: Windows, the
/// files of programs, what programs keep for themselves, and the folders
/// tools fill with thousands of files nobody opens by hand.
const EXCLUDED: [&str; 8] = [
    "%SystemRoot%",
    "%ProgramFiles%",
    "%ProgramFiles(x86)%",
    "%ProgramData%",
    "AppData",
    "node_modules",
    "__pycache__",
    "$RECYCLE.BIN",
];

/// Who looks for files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SearchEngine {
    /// The index of Tessera.
    #[default]
    Own,
    /// Windows Search.
    Windows,
}

/// What `[search]` of the configuration says.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SearchConfig {
    pub engine: SearchEngine,
    /// The folders and drives the index holds; every fixed drive where
    /// none is named.
    pub folders: Vec<String>,
    /// What it does not look into: folders by their paths, in which
    /// `%NAME%` stands for a variable of the environment, or by their
    /// names alone, wherever they lie.
    pub exclude: Vec<String>,
    /// Whether hidden files are found as well.
    pub hidden: bool,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            engine: SearchEngine::Own,
            folders: Vec::new(),
            exclude: EXCLUDED.map(str::to_owned).to_vec(),
            hidden: false,
        }
    }
}

impl SearchConfig {
    /// The folders the index begins at, none lying in another.
    pub fn roots(&self) -> Vec<PathBuf> {
        let named = { self.folders.iter() }.filter_map(|name| path_named(name));
        let mut roots: Vec<PathBuf> = named.collect();
        if self.folders.is_empty() {
            roots = fixed_drives();
        }
        roots.sort();
        roots.dedup();
        let all = roots.clone();
        roots.retain(|root| !{ all.iter() }.any(|other| other != root && root.starts_with(other)));
        roots
    }

    pub fn rules(&self) -> Rules {
        let (mut paths, mut names) = (HashSet::new(), HashSet::new());
        for name in &self.exclude {
            match path_named(name) {
                Some(path) => paths.insert(path.to_string_lossy().to_lowercase()),
                None if name.contains('%') => false,
                None => names.insert(name.trim().to_lowercase()),
            };
        }
        Rules {
            paths,
            names,
            hidden: self.hidden,
        }
    }
}

/// Which folders are not looked into.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// Whole paths and bare names, both in small letters.
    paths: HashSet<String>,
    names: HashSet<String>,
    /// Whether what is hidden is taken.
    pub hidden: bool,
}

impl Rules {
    /// Whether the folder at `path` is left closed. What begins with a dot
    /// belongs to a tool, as `.git` does, and is hidden in all but name.
    pub fn closes(&self, path: &Path) -> bool {
        let Some(name) = path.file_name() else {
            return false;
        };
        let name = name.to_string_lossy().to_lowercase();
        (name.starts_with('.') && !self.hidden)
            || self.names.contains(&name)
            || (!self.paths.is_empty()
                && self.paths.contains(&path.to_string_lossy().to_lowercase()))
    }

    /// Whether `path` lies in a folder that is left closed, or is one.
    pub fn closes_around(&self, path: &Path) -> bool {
        path.ancestors().any(|folder| self.closes(folder))
    }
}

/// The path `name` stands for, with `~` for the folder of the user and
/// `%NAME%` at its start for a variable of the environment; `None` for a
/// bare name and for a variable that is not set.
fn path_named(name: &str) -> Option<PathBuf> {
    let name = name.trim();
    let (variable, rest) = match name.strip_prefix('%').and_then(|name| name.split_once('%')) {
        Some(named) => named,
        None => match name.strip_prefix('~') {
            Some(rest) => ("USERPROFILE", rest),
            None => {
                let path = PathBuf::from(name.replace('/', "\\"));
                return path.is_absolute().then_some(path);
            }
        },
    };
    let folder = PathBuf::from(std::env::var_os(variable)?);
    let rest = rest.replace('/', "\\");
    Some(match rest.trim_start_matches('\\') {
        "" => folder,
        rest => folder.join(rest),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_closed_by_their_path_or_their_name() {
        let config = SearchConfig {
            exclude: vec!["D:/Games".to_owned(), "node_modules".to_owned()],
            ..SearchConfig::default()
        };
        let rules = config.rules();
        let closed = |path: &str| rules.closes_around(Path::new(path));
        assert!(closed(r"D:\games\chess\pawn.png"));
        assert!(closed(r"C:\work\site\Node_Modules"));
        assert!(closed(r"C:\work\.git\config"));
        assert!(!closed(r"C:\Games\chess"));
    }

    #[test]
    fn a_folder_within_another_begins_nothing_of_its_own() {
        let config = SearchConfig {
            folders: [r"D:\Work", "D:/", r"E:\Films"].map(str::to_owned).to_vec(),
            ..SearchConfig::default()
        };
        assert_eq!(
            config.roots(),
            [PathBuf::from(r"D:\"), PathBuf::from(r"E:\Films")]
        );
    }
}
