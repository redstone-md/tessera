// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Finds names in the index: a pass over the text of all names, which
//! the regex engine makes at several hundred megabytes a second whatever
//! the case of the letters, and then an order of what was found.

use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use regex::{Regex, RegexBuilder};

use super::kinds::endings_of;
use super::names::{Names, What};
use super::{Below, names};
use crate::platform::FileSearch;

/// How long files are asked for their sizes and dates, which the index
/// does not hold, before the search makes do with those found so far.
const PATIENCE: Duration = Duration::from_millis(700);

/// What is looked for.
pub struct Plan<'a> {
    search: &'a FileSearch,
    /// The words, the longest first: it is in the fewest names.
    words: Vec<Regex>,
    /// The endings of the kind asked for.
    kind: Option<&'static [&'static str]>,
}

/// An expression for `word` in any case.
fn expression(word: &str) -> Option<Regex> {
    RegexBuilder::new(&regex::escape(word))
        .case_insensitive(true)
        .build()
        .ok()
}

/// The words as expressions, the longest first.
fn expressions<'a>(words: impl Iterator<Item = &'a str>) -> Option<Vec<Regex>> {
    let mut words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.sort_by_key(|word| Reverse(word.len()));
    words.into_iter().map(expression).collect()
}

/// Calls `take` with each entry whose name has all `words`, and with
/// where the first of them begins in it; with no word, with every entry.
fn each_named(names: &Names, words: &[Regex], mut take: impl FnMut(usize, usize)) {
    let Some((first, others)) = words.split_first() else {
        (0..names.len()).for_each(|at| take(at, 0));
        return;
    };
    let text = names.text();
    let mut from = 0;
    while let Some(hit) = first.find_at(text, from) {
        let at = names.at_offset(hit.start());
        let range = names.range(at);
        // Past the end of the name lies what parts it from the next.
        from = range.end + 1;
        if others
            .iter()
            .all(|word| word.is_match(&text[range.clone()]))
        {
            take(at, hit.start() - range.start);
        }
        if from >= text.len() {
            break;
        }
    }
}

/// How well `name`, `depth` folders down, answers where the word of
/// `length` bytes begins at `start`; lower is better. A name that is the
/// word comes first, then one that begins with it, then one with a word
/// that does; among equals what lies nearest to the root, and then the
/// shortest.
fn worth(name: &str, start: usize, length: usize, depth: usize) -> u32 {
    let stem = name.rfind('.').filter(|&dot| dot > 0).unwrap_or(name.len());
    let class = match name[..start].chars().next_back() {
        None if stem == length || name.len() == length => 0,
        None => 1,
        Some(before) if !before.is_alphanumeric() => 2,
        Some(_) => 3,
    };
    (class << 16) | ((depth.min(31) as u32) * 8 + name.len().min(255) as u32)
}

impl<'a> Plan<'a> {
    /// `None` where names do not tell what `search` asks for.
    pub fn of(search: &'a FileSearch) -> Option<Self> {
        if search.content {
            return None;
        }
        Some(Self {
            search,
            words: expressions(search.words.iter().map(|word| word.trim()))?,
            kind: match search.kind {
                Some(kind) => Some(endings_of(kind)?),
                None => None,
            },
        })
    }

    /// The files that answer best, the best first, at most `limit`;
    /// `None` where they lie in a folder the index does not hold.
    pub fn best(&self, names: &Names, limit: usize) -> Option<Vec<PathBuf>> {
        let folder = match &self.search.folder {
            Some(folder) => Some(held(names, folder)?),
            None => None,
        };
        let nothing_asked = self.words.is_empty() && !self.search.has_filters();
        if nothing_asked {
            return Some(Vec::new());
        }
        let mut found: Vec<(u32, u32)> = Vec::new();
        each_named(names, &self.words, |at, start| {
            let name = names.name(at);
            if names.what(at) == What::Closed
                || names.folder(at).is_none()
                || !self.is_of_kind(name, names.what(at))
                || folder.is_some_and(|folder| !names.is_below(at, folder))
            {
                return;
            }
            if let Some(depth) = names.depth(at) {
                let length = self.search.words.iter().map(String::len).max();
                let worth = worth(name, start, length.unwrap_or(0), depth);
                found.push((worth, at as u32));
            }
        });
        // Some of them may be gone without Windows having told yet.
        let spare = limit * 2;
        let asks = self.search.asks_properties();
        if !asks && found.len() > spare {
            found.select_nth_unstable(spare);
            found.truncate(spare);
        }
        found.sort_unstable();
        let begun = Instant::now();
        let paths = { found.into_iter() }
            .take_while(|_| !asks || begun.elapsed() < PATIENCE)
            .map(|(_, at)| names.path(at as usize))
            .filter(|path| {
                fs::symlink_metadata(path)
                    .is_ok_and(|metadata| !asks || self.search.fits(&metadata))
            });
        Some(paths.take(limit).collect())
    }

    /// Whether `name` has an ending that is asked for.
    fn is_of_kind(&self, name: &str, what: What) -> bool {
        let is_folder = what != What::File;
        let ending = match (is_folder, name.rsplit_once('.')) {
            (false, Some((_, ending))) => ending,
            _ => "",
        };
        let kind = match self.kind {
            None => true,
            Some([]) => is_folder,
            Some(endings) => { endings.iter() }.any(|one| ending.eq_ignore_ascii_case(one)),
        };
        let asked = &self.search.extensions;
        kind && (asked.is_empty() || { asked.iter() }.any(|one| ending.to_lowercase() == *one))
    }
}

/// The place of `folder`, where the index looks into it.
fn held(names: &names::Names, folder: &Path) -> Option<usize> {
    let at = names.place(folder)? as usize;
    (names.what(at) == What::Folder).then_some(at)
}

/// What lies below `root` with all `words` in its name, at most `limit`,
/// and the folders there the index does not look into.
pub fn below(names: &Names, root: &Path, words: &[String], limit: usize) -> Option<Below> {
    let root = held(names, root)?;
    let words = expressions(words.iter().map(String::as_str))?;
    let mut found = Vec::new();
    each_named(names, &words, |at, _| {
        if found.len() < limit && names.is_below(at, root) && names.depth(at).is_some() {
            found.push(at);
        }
    });
    let unread = { root + 1..names.len() }
        .filter(|&at| names.what(at) == What::Closed)
        .filter(|&at| names.is_below(at, root) && names.depth(at).is_some());
    Some(Below {
        unread: unread.map(|at| names.path(at)).collect(),
        found: found.into_iter().map(|at| names.path(at)).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::super::config::Rules;
    use super::super::walk::walk;
    use super::*;

    #[test]
    fn what_begins_with_the_word_comes_before_what_holds_it() {
        let root = std::env::temp_dir().join(format!("tessera-find-{}", std::process::id()));
        fs::create_dir_all(root.join("Отчёты/.old")).unwrap();
        for file in [
            "my отчёт.docx",
            "Отчёт.docx",
            "ОТЧЁТ 2026.pdf",
            "неотчётливо.txt",
            "Отчёты/.old/отчёт.txt",
        ] {
            fs::write(root.join(file), "12345").unwrap();
        }
        let names = walk(std::slice::from_ref(&root), &Rules::default(), &|| false).unwrap();
        let best = |text: &str| -> Vec<String> {
            let search = FileSearch::parse(text);
            let found = Plan::of(&search).unwrap().best(&names, 9).unwrap();
            { found.iter() }
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(
            best("отчёт"),
            [
                "Отчёт.docx",
                "Отчёты",
                "ОТЧЁТ 2026.pdf",
                "my отчёт.docx",
                "неотчётливо.txt"
            ]
        );
        assert_eq!(best("отчёт 2026"), ["ОТЧЁТ 2026.pdf"]);
        assert_eq!(best("отчёт kind:folder"), ["Отчёты"]);
        assert_eq!(best("ext:docx my size:<1KB"), ["my отчёт.docx"]);
        assert!(best("отчёт size:>1KB kind:docs").is_empty());

        let below = below(&names, &root, &["отчёт".to_owned()], 99).unwrap();
        assert_eq!(below.found.len(), 5);
        assert_eq!(below.unread, [root.join("Отчёты").join(".old")]);
        fs::remove_dir_all(&root).unwrap();
    }
}
