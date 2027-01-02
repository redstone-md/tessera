// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Where the names lie: the ways from an entry up to its root and from
//! a path down to its entry.

use std::path::{Path, PathBuf};

use super::{GONE, NOWHERE, Names, PLACE, key, same};

impl Names {
    /// The folder `at` lies in; `None` for a root.
    pub fn folder(&self, at: usize) -> Option<usize> {
        let up = self.nodes[at].up & PLACE;
        (up != NOWHERE).then_some(up as usize)
    }

    /// How many folders `at` lies in; `None` where it or one of them went.
    pub fn depth(&self, mut at: usize) -> Option<usize> {
        let mut depth = 0;
        loop {
            if self.nodes[at].up & GONE != 0 {
                return None;
            }
            match self.folder(at) {
                Some(folder) => at = folder,
                None => return Some(depth),
            }
            depth += 1;
        }
    }

    /// Whether `at` lies in `folder`, at any depth.
    pub fn is_below(&self, mut at: usize, folder: usize) -> bool {
        // A folder stands before what lies in it.
        while at > folder {
            match self.folder(at) {
                Some(up) if up == folder => return true,
                Some(up) => at = up,
                None => return false,
            }
        }
        false
    }

    pub fn path(&self, at: usize) -> PathBuf {
        let mut names = vec![at];
        while let Some(folder) = self.folder(names[names.len() - 1]) {
            names.push(folder);
        }
        names.into_iter().rev().map(|at| self.name(at)).collect()
    }

    /// The entry at `path`, whatever its case.
    pub fn place(&self, path: &Path) -> Option<u32> {
        let root = { path.ancestors() }.find_map(|above| {
            let name = above.to_string_lossy();
            let at = *self.folders.get(&key(NOWHERE, &name))?;
            same(self.name(at as usize), &name).then_some((at, above))
        });
        let (mut at, above) = root?;
        for name in path.strip_prefix(above).ok()? {
            at = self.child(at, &name.to_string_lossy())?;
        }
        Some(at)
    }

    /// The entry called `name` in the folder `up`.
    pub(super) fn child(&self, up: u32, name: &str) -> Option<u32> {
        if let Some(&at) = self.folders.get(&key(up, name))
            && same(self.name(at as usize), name)
        {
            return Some(at);
        }
        // A file is looked for among all, those that came last first;
        // that is a pass over numbers and takes well under a millisecond.
        let first = (up as usize).saturating_add(1).min(self.nodes.len());
        (first..self.nodes.len())
            .rev()
            .find(|&at| self.nodes[at].up == up && same(self.name(at), name))
            .map(|at| at as u32)
    }
}
