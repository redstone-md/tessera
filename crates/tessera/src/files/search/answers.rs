// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Makes entries of the paths an index answered with, as the pane shows
//! them.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use super::super::model::{Entry, Shown};
use crate::platform::NameRules;

/// What stands at `paths`, which an index gave below `root`, of it what is
/// there and shown.
pub fn entries_of(
    paths: Vec<PathBuf>,
    root: &Path,
    shown: Shown,
    rules: &mut NameRules,
    stop: &AtomicBool,
) -> Vec<Entry> {
    let mut folders = ShownFolders::new(root, shown);
    { paths.into_iter() }
        .take_while(|_| !stop.load(Ordering::Relaxed))
        .filter_map(|path| {
            let metadata = fs::symlink_metadata(&path).ok()?;
            let entry = Entry::of(path, &metadata, rules);
            let inside = entry
                .path
                .parent()
                .is_none_or(|folder| folders.shows(folder, rules));
            (inside && shown.shows(&entry)).then_some(entry)
        })
        .collect()
}

/// Whether the folder at `path` itself is there and shown.
pub fn shows(path: &Path, shown: Shown, rules: &mut NameRules) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|metadata| shown.shows(&Entry::of(path.to_owned(), &metadata, rules)))
}

/// Which folders below a root the crawl would go into: those shown, in
/// folders shown. For the answers of the index, which hold what is in
/// hidden folders too.
struct ShownFolders<'a> {
    root: &'a Path,
    shown: Shown,
    /// Whether each folder asked about is shown, with those above it.
    known: HashMap<PathBuf, bool>,
}

impl<'a> ShownFolders<'a> {
    fn new(root: &'a Path, shown: Shown) -> Self {
        Self {
            root,
            shown,
            known: HashMap::new(),
        }
    }

    /// Whether `folder`, and every folder between it and the root, is
    /// shown; the root itself always is.
    fn shows(&mut self, folder: &Path, rules: &mut NameRules) -> bool {
        if folder == self.root || !folder.starts_with(self.root) {
            return true;
        }
        if let Some(&known) = self.known.get(folder) {
            return known;
        }
        let itself = fs::symlink_metadata(folder)
            .map(|metadata| {
                self.shown
                    .shows(&Entry::of(folder.to_owned(), &metadata, rules))
            })
            .unwrap_or(true);
        let above = folder
            .parent()
            .is_none_or(|parent| self.shows(parent, rules));
        let shows = itself && above;
        self.known.insert(folder.to_owned(), shows);
        shows
    }
}
