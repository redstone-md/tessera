// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The index on the disk, `files.index` beside the other things Tessera
//! learns, so that the search answers right after a start, before the
//! folders are walked anew. It is packed, and read only where it was made
//! of the same folders by the same rules.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

use anyhow::{Context as _, Result, ensure};

use super::SearchConfig;
use super::names::{Names, Node};
use crate::files::state_dir;

const FILE: &str = "files.index";

/// What the file begins with; the number goes up with its form.
const MAGIC: &[u8; 8] = b"TSRNAME1";

/// The most the unpacked names may take, which a file that says more is
/// refused for.
const MOST_BYTES: usize = 320 * 1024 * 1024;

/// What tells the indexes of different choices apart.
fn stamp(config: &SearchConfig) -> [u8; 8] {
    let mut hasher = DefaultHasher::new();
    (&config.roots(), &config.exclude, config.hidden).hash(&mut hasher);
    hasher.finish().to_le_bytes()
}

fn place() -> Option<PathBuf> {
    Some(state_dir()?.join(FILE))
}

/// The names kept for `config`, where there are any.
pub fn read(config: &SearchConfig) -> Option<Names> {
    let bytes = fs::read(place()?).ok()?;
    let rest = bytes.strip_prefix(MAGIC)?.strip_prefix(&stamp(config))?;
    unpack(rest)
}

/// Keeps `names` for the next start, through a file beside the old one so
/// that a crash leaves that whole.
pub fn write(names: &Names, config: &SearchConfig) -> Result<()> {
    let place = place().context("there is no folder to keep it in")?;
    let folder = place.parent().context("the place has no folder")?;
    fs::create_dir_all(folder)?;
    let mut bytes = MAGIC.to_vec();
    bytes.extend(stamp(config));
    bytes.extend(pack(names)?);
    let fresh = place.with_extension("fresh");
    fs::write(&fresh, bytes)?;
    fs::rename(&fresh, &place)?;
    Ok(())
}

/// Takes the kept names away.
pub fn forget() {
    if let Some(place) = place() {
        let _ = fs::remove_file(place);
    }
}

/// The number of names, each with its two numbers, and the text, packed.
fn pack(names: &Names) -> Result<Vec<u8>> {
    let (text, nodes) = names.parts();
    let mut whole = Vec::with_capacity(4 + nodes.len() * 8 + text.len());
    whole.extend(u32::try_from(nodes.len())?.to_le_bytes());
    for node in nodes {
        whole.extend(node.name.to_le_bytes());
        whole.extend(node.up.to_le_bytes());
    }
    whole.extend(text.as_bytes());
    ensure!(whole.len() <= MOST_BYTES, "there are too many names");
    Ok(lz4_flex::compress_prepend_size(&whole))
}

fn unpack(packed: &[u8]) -> Option<Names> {
    let size = u32::from_le_bytes(*packed.first_chunk::<4>()?) as usize;
    if size > MOST_BYTES {
        return None;
    }
    let whole = lz4_flex::decompress_size_prepended(packed).ok()?;
    let (count, rest) = whole.split_first_chunk::<4>()?;
    let count = u32::from_le_bytes(*count) as usize;
    let (nodes, text) = rest.split_at_checked(count.checked_mul(8)?)?;
    let (numbers, _) = nodes.as_chunks::<4>();
    let (pairs, _) = numbers.as_chunks::<2>();
    let nodes = { pairs.iter() }
        .map(|&[name, up]| Node {
            name: u32::from_le_bytes(name),
            up: u32::from_le_bytes(up),
        })
        .collect();
    Names::of_parts(std::str::from_utf8(text).ok()?.to_owned(), nodes)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::names::What;
    use super::*;

    #[test]
    fn names_are_kept_whole_and_a_cut_file_is_refused() {
        let mut names = Names::default();
        let root = names.add_root(Path::new(r"C:\")).unwrap();
        names.add(root, "Фото", What::Folder).unwrap();
        let packed = pack(&names).unwrap();
        let again = unpack(&packed).unwrap();
        assert!(again.place(Path::new(r"c:\фото")).is_some());
        assert!(unpack(&packed[..packed.len() - 3]).is_none());
        assert!(unpack(&u32::MAX.to_le_bytes()).is_none());
    }
}
