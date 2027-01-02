// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The names of files as the index holds them: all in one text, each with
//! the folder it lies in, which takes eight bytes and the name itself for
//! a file. A file that goes is only marked; the next walk leaves it out.

mod places;

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::Path;

/// What ends every name in the text; no name of Windows holds it.
const END: char = '\n';

/// What [`Node::up`] holds beside the place of the folder.
const FOLDER: u32 = 1 << 31;
const CLOSED: u32 = 1 << 30;
const GONE: u32 = 1 << 29;
const PLACE: u32 = GONE - 1;

/// The folder of a root, which lies in none.
const NOWHERE: u32 = PLACE;

/// How many names are held at most, and how long all of them are, which
/// keeps the index within some hundred megabytes on any machine.
const MOST_NAMES: usize = 4_000_000;
const MOST_TEXT: usize = 256 * 1024 * 1024;

/// A file or folder: where its name begins, and the folder it lies in
/// with what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub name: u32,
    pub up: u32,
}

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    File,
    Folder,
    /// A folder the index does not look into.
    Closed,
}

/// The names of files and folders, each folder before what lies in it.
#[derive(Debug, Default)]
pub struct Names {
    text: String,
    nodes: Vec<Node>,
    /// The places of the folders, by what [`key`] makes of them.
    folders: HashMap<u64, u32>,
    gone: usize,
}

/// What a folder is found by: where it lies and its name in any case.
fn key(up: u32, name: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    up.hash(&mut hasher);
    for letter in name.chars().flat_map(char::to_lowercase) {
        letter.hash(&mut hasher);
    }
    hasher.finish()
}

/// Whether two names are one to Windows.
fn same(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other) || one.to_lowercase() == other.to_lowercase()
}

impl Names {
    /// The names `text` and `nodes` hold, as [`Self::parts`] gave them;
    /// `None` where they do not fit together.
    pub fn of_parts(text: String, nodes: Vec<Node>) -> Option<Self> {
        let whole = nodes.len() <= MOST_NAMES
            && text.len() <= MOST_TEXT
            && (text.is_empty() || text.ends_with(END))
            && nodes.first().is_none_or(|node| node.name == 0)
            && nodes.windows(2).all(|pair| pair[0].name < pair[1].name)
            && { nodes.iter() }.all(|node| text.is_char_boundary(node.name as usize))
            && { nodes.last() }.is_none_or(|node| (node.name as usize) < text.len())
            // A folder stands before what lies in it, so no way up is a
            // circle.
            && { nodes.iter().enumerate() }.all(|(at, node)| {
                let up = node.up & PLACE;
                up == NOWHERE || (up as usize) < at
            });
        if !whole {
            return None;
        }
        let mut names = Self {
            gone: nodes.iter().filter(|node| node.up & GONE != 0).count(),
            text,
            nodes,
            folders: HashMap::new(),
        };
        for at in 0..names.nodes.len() {
            let node = names.nodes[at];
            if node.up & FOLDER != 0 && node.up & GONE == 0 {
                let key = key(node.up & PLACE, names.name(at));
                names.folders.insert(key, at as u32);
            }
        }
        Some(names)
    }

    /// The text of all names and what it holds, to be written down.
    pub fn parts(&self) -> (&str, &[Node]) {
        (&self.text, &self.nodes)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether so much went that the names are worth a new walk.
    pub fn is_worn(&self) -> bool {
        self.gone > 20_000 && self.gone > self.nodes.len() / 4
    }

    /// Gives back the memory kept for names that did not come.
    pub fn settle(&mut self) {
        self.text.shrink_to_fit();
        self.nodes.shrink_to_fit();
        self.folders.shrink_to_fit();
    }

    /// Adds the folder at `path` as one the index begins at.
    pub fn add_root(&mut self, path: &Path) -> Option<u32> {
        self.push(NOWHERE, &path.to_string_lossy(), What::Folder)
    }

    /// Adds `name`, which lies in the folder `up`, unless it is there, and
    /// gives its place; `None` where the index is full.
    pub fn add(&mut self, up: u32, name: &str, what: What) -> Option<u32> {
        match self.child(up, name) {
            Some(known) if self.what(known as usize) == what => Some(known),
            known => {
                if let Some(known) = known {
                    self.remove(known);
                }
                self.push(up, name, what)
            }
        }
    }

    /// Adds `name` without looking whether it is there.
    pub fn push(&mut self, up: u32, name: &str, what: What) -> Option<u32> {
        if self.nodes.len() >= MOST_NAMES
            || self.text.len() + name.len() >= MOST_TEXT
            || name.contains(END)
        {
            return None;
        }
        let at = self.nodes.len() as u32;
        let mark = match what {
            What::File => 0,
            What::Folder => FOLDER,
            What::Closed => FOLDER | CLOSED,
        };
        self.nodes.push(Node {
            name: self.text.len() as u32,
            up: up | mark,
        });
        self.text.push_str(name);
        self.text.push(END);
        if mark != 0 {
            self.folders.insert(key(up, name), at);
        }
        Some(at)
    }

    /// Adds all that lies below the one root of `other` to the folder
    /// `place`.
    pub fn graft(&mut self, place: u32, other: &Self) {
        let mut places = vec![Some(place)];
        for at in 1..other.len() {
            let up = other.folder(at).and_then(|up| places[up]);
            places.push(up.and_then(|up| self.push(up, other.name(at), other.what(at))));
        }
    }

    /// Takes the entry at `at` out, and with a folder what lies in it.
    pub fn remove(&mut self, at: u32) {
        let node = self.nodes[at as usize];
        if node.up & FOLDER != 0 {
            let key = key(node.up & PLACE, self.name(at as usize));
            self.folders.remove(&key);
        }
        self.nodes[at as usize].up |= GONE;
        self.gone += 1;
    }

    /// Has the folder at `at` not be looked into.
    pub fn close(&mut self, at: u32) {
        self.nodes[at as usize].up |= CLOSED;
    }

    /// Where the name of `at` lies in the text.
    pub fn range(&self, at: usize) -> Range<usize> {
        let end = match self.nodes.get(at + 1) {
            Some(next) => next.name as usize,
            None => self.text.len(),
        };
        self.nodes[at].name as usize..end - END.len_utf8()
    }

    pub fn name(&self, at: usize) -> &str {
        &self.text[self.range(at)]
    }

    /// The entry whose name lies at the place `offset` of the text.
    pub fn at_offset(&self, offset: usize) -> usize {
        self.nodes
            .partition_point(|node| node.name as usize <= offset)
            .saturating_sub(1)
    }

    pub fn what(&self, at: usize) -> What {
        match self.nodes[at].up {
            up if up & CLOSED != 0 => What::Closed,
            up if up & FOLDER != 0 => What::Folder,
            _ => What::File,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn held() -> Names {
        let mut names = Names::default();
        let root = names.add_root(Path::new(r"D:\")).unwrap();
        let work = names.add(root, "Work", What::Folder).unwrap();
        names.add(work, "Отчёт.docx", What::File);
        names.add(root, "notes.txt", What::File);
        names
    }

    #[test]
    fn an_entry_is_found_by_its_path_in_any_case_until_it_goes() {
        let mut names = held();
        let report = Path::new(r"d:\work\отчёт.DOCX");
        let at = names.place(report).unwrap() as usize;
        assert_eq!(names.path(at), PathBuf::from(r"D:\Work\Отчёт.docx"));
        assert_eq!(names.depth(at), Some(2));
        // With its folder goes what lies in it.
        let work = names.place(Path::new(r"D:\Work")).unwrap();
        names.remove(work);
        assert_eq!(names.place(report), None);
        assert_eq!(names.depth(at), None);
        assert!(names.place(Path::new(r"D:\notes.txt")).is_some());
    }

    #[test]
    fn names_are_whole_after_their_parts_and_broken_parts_are_refused() {
        let names = held();
        let (text, nodes) = names.parts();
        let again = Names::of_parts(text.to_owned(), nodes.to_vec()).unwrap();
        assert!(again.place(Path::new(r"D:\Work\Отчёт.docx")).is_some());
        let mut circle = nodes.to_vec();
        circle[1].up = FOLDER | 3;
        assert!(Names::of_parts(text.to_owned(), circle).is_none());
        assert!(Names::of_parts("cut".to_owned(), nodes.to_vec()).is_none());
    }
}
