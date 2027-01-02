// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Tessera's own index of files: the names of all files and folders of
//! the drives, kept in memory, so that a search answers within
//! milliseconds and needs no service of Windows.
//!
//! It works as Everything and Listary do, on names alone, with changes
//! followed as Windows tells of them. Those read the table of files of an
//! NTFS drive, which only an administrator may; Tessera runs without such
//! rights, so it walks the folders once at a low priority
//! (file_index/walk.rs) and keeps what it found on the disk for the next
//! start (file_index/store.rs). Between changes nothing runs.

mod config;
mod find;
mod keeper;
mod kinds;
mod names;
mod store;
mod walk;

use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

pub use config::SearchConfig;
pub use kinds::endings_of;

use crate::platform::FileSearch;
use find::Plan;
use names::Names;

/// The names, once they are read or walked.
static INDEX: RwLock<Option<Names>> = RwLock::new(None);

/// What lies below a folder, as the index tells it.
pub struct Below {
    /// What is named as was asked.
    pub found: Vec<PathBuf>,
    /// The folders the index does not look into, which are left to read.
    pub unread: Vec<PathBuf>,
}

/// The index of files.
pub struct FileIndex;

impl FileIndex {
    /// Has the index be as `config` says: starts it, starts it anew where
    /// other folders are searched, or gives it up.
    pub fn configure(config: &SearchConfig) {
        keeper::configure(config);
    }

    /// Whether there are names to search.
    pub fn is_there() -> bool {
        Self::read(|_| ()).is_some()
    }

    /// The files `search` asks for, the best first, at most `limit`;
    /// `None` where the index is not there (yet) or cannot tell, as of
    /// what files hold.
    pub fn find(search: &FileSearch, limit: usize) -> Option<Vec<PathBuf>> {
        let plan = Plan::of(search)?;
        Self::read(|names| plan.best(names, limit))?
    }

    /// What lies below `root` and has all `words`, in small letters,
    /// anywhere in its name, at most `limit`; `None` where the index does
    /// not hold `root`.
    pub fn below(root: &Path, words: &[String], limit: usize) -> Option<Below> {
        Self::read(|names| find::below(names, root, words, limit))?
    }

    fn read<T>(ask: impl FnOnce(&Names) -> T) -> Option<T> {
        let index = INDEX.read().unwrap_or_else(PoisonError::into_inner);
        index.as_ref().map(ask)
    }
}
