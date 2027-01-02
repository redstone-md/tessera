// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Walks folders and writes down the names of what they hold.

use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::config::Rules;
use super::names::{Names, What};

/// The attributes of a file or folder that is hidden or belongs to the
/// system.
const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;

/// The attribute of a folder, and of a link to one.
const DIRECTORY: u32 = 0x10;

/// The file that marks a folder as the cache of a program, which can be
/// made again and is of no interest to anybody (bford.info/cachedir).
const CACHE_MARK: &str = "CACHEDIR.TAG";

/// The names of everything below `roots` that `rules` let in; `None`
/// where `stopped` said so on the way.
pub fn walk(roots: &[PathBuf], rules: &Rules, stopped: &dyn Fn() -> bool) -> Option<Names> {
    let mut names = Names::default();
    for root in roots {
        let place = names.add_root(root)?;
        fill(&mut names, place, root, rules, stopped)?;
    }
    names.settle();
    Some(names)
}

/// Something that came, with all it holds, read before the index is held
/// up for it.
pub struct Arrival {
    path: PathBuf,
    what: What,
    /// What lies below, where it is a folder that is looked into.
    below: Option<Names>,
}

impl Arrival {
    /// What came to `path`; `None` where it is gone again or `rules` do
    /// not let it in.
    pub fn read(path: PathBuf, rules: &Rules, stopped: &dyn Fn() -> bool) -> Option<Self> {
        let metadata = fs::symlink_metadata(&path).ok()?;
        let attributes = metadata.file_attributes();
        if !rules.takes(attributes) {
            return None;
        }
        let what = match attributes & DIRECTORY != 0 {
            true if rules.closes(&path) => What::Closed,
            true => What::Folder,
            false => What::File,
        };
        let deep = what == What::Folder && !metadata.is_symlink();
        let below = deep.then(|| walk(std::slice::from_ref(&path), rules, stopped));
        Some(Self {
            path,
            what,
            below: below.flatten(),
        })
    }

    /// Adds it to `names`, where they hold the folder it lies in.
    pub fn join(&self, names: &mut Names) {
        let (Some(folder), Some(name)) = (self.path.parent(), self.path.file_name()) else {
            return;
        };
        let up = { names.place(folder) }.filter(|&up| names.what(up as usize) == What::Folder);
        let Some(up) = up else {
            return;
        };
        let Some(below) = &self.below else {
            names.add(up, &name.to_string_lossy(), self.what);
            return;
        };
        // What was known of a folder is told anew.
        if let Some(known) = names.place(&self.path) {
            names.remove(known);
        }
        let what = below.what(0);
        if let Some(place) = names.push(up, &name.to_string_lossy(), what) {
            names.graft(place, below);
        }
    }
}

impl Rules {
    /// Whether something with these attributes is taken.
    fn takes(&self, attributes: u32) -> bool {
        self.hidden || attributes & HIDDEN_OR_SYSTEM == 0
    }
}

/// Adds everything below `folder`, which is the entry `place`. Links to
/// other folders are not followed: what they lead to is found in its own
/// place. Folders that cannot be read are skipped.
fn fill(
    names: &mut Names,
    place: u32,
    folder: &Path,
    rules: &Rules,
    stopped: &dyn Fn() -> bool,
) -> Option<()> {
    let mut waiting = vec![(place, folder.to_owned())];
    while let Some((place, folder)) = waiting.pop() {
        if stopped() {
            return None;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        let mut found = Vec::new();
        let mut cache = false;
        for entry in entries.flatten() {
            let (Ok(metadata), Ok(kind)) = (entry.metadata(), entry.file_type()) else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            cache |= name == CACHE_MARK;
            let attributes = metadata.file_attributes();
            if rules.takes(attributes) {
                found.push((name, attributes & DIRECTORY != 0, kind.is_symlink()));
            }
        }
        if cache {
            names.close(place);
            continue;
        }
        for (name, is_folder, is_link) in found {
            let path = is_folder.then(|| folder.join(&name));
            let what = match &path {
                Some(path) if rules.closes(path) => What::Closed,
                Some(_) => What::Folder,
                None => What::File,
            };
            // A full index keeps what it has.
            let Some(added) = names.push(place, &name, what) else {
                continue;
            };
            if let Some(path) = path
                && what == What::Folder
                && !is_link
            {
                waiting.push((added, path));
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_finds_what_the_rules_let_in() {
        let root = std::env::temp_dir().join(format!("tessera-walk-{}", std::process::id()));
        for folder in ["a/b", "cache/deep", ".git"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in [
            "a/b/one.txt",
            "cache/CACHEDIR.TAG",
            "cache/deep/x",
            ".git/y",
        ] {
            fs::write(root.join(file), "").unwrap();
        }
        let rules = Rules::default();
        let mut names = walk(std::slice::from_ref(&root), &rules, &|| false).unwrap();
        let there = |names: &Names, path: &str| names.place(&root.join(path)).is_some();
        assert!(there(&names, r"a\b\one.txt") && there(&names, "cache"));
        assert!(!there(&names, r"cache\deep") && !there(&names, r".git\y"));

        fs::write(root.join("a/two.txt"), "").unwrap();
        fs::create_dir_all(root.join("new/deep")).unwrap();
        for path in [r"a\two.txt", r".git\y", "new"] {
            let came = Arrival::read(root.join(path), &rules, &|| false).unwrap();
            came.join(&mut names);
        }
        assert!(there(&names, r"a\two.txt") && there(&names, r"new\deep"));
        assert!(!there(&names, r".git\y"));
        assert!(walk(std::slice::from_ref(&root), &rules, &|| true).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
