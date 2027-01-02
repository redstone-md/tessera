// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The entries of the configuration file there can be several of, as
//! `[[rule]]` or `[[snap.zone]]`, each changed, added and taken away by its
//! place.

use toml_edit::{ArrayOfTables, Item, Table, TableLike, Value};

use super::ConfigFile;

/// The entries `path` names below `outer`, made where there are none yet
/// and `make` is set. Entries written as a list of inline tables become
/// tables of their own, which can be counted alike.
fn entries_at<'a>(
    outer: &'a mut dyn TableLike,
    path: &str,
    make: bool,
) -> Option<&'a mut ArrayOfTables> {
    if let Some((name, rest)) = path.split_once('.') {
        if make && outer.get(name).is_none() {
            let mut table = Table::new();
            // Only its entries are written, not the table itself.
            table.set_implicit(true);
            outer.insert(name, Item::Table(table));
        }
        return entries_at(outer.get_mut(name)?.as_table_like_mut()?, rest, make);
    }
    if make && outer.get(path).is_none() {
        outer.insert(path, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    let item = outer.get_mut(path)?;
    if item.is_array() {
        let list = std::mem::take(item);
        *item = match list.into_array_of_tables() {
            Ok(tables) => Item::ArrayOfTables(tables),
            Err(list) => list,
        };
    }
    item.as_array_of_tables_mut()
}

impl ConfigFile {
    /// Sets `key` of the entry at `index` of those at `path`; `None` takes
    /// it away. Whether there is such an entry is returned.
    pub fn set_entry(&mut self, path: &str, index: usize, key: &str, to: Option<Value>) -> bool {
        let entries = entries_at(self.document.as_table_mut(), path, false);
        let Some(entry) = entries.and_then(|entries| entries.get_mut(index)) else {
            return false;
        };
        match to {
            Some(to) => entry[key] = Item::Value(to),
            None => {
                entry.remove(key);
            }
        }
        true
    }

    /// Adds an entry that holds `new` to the end of those at `path`.
    pub fn add_entry(&mut self, path: &str, new: &[(String, Value)]) -> bool {
        let Some(entries) = entries_at(self.document.as_table_mut(), path, true) else {
            return false;
        };
        let mut entry = Table::new();
        for (key, value) in new {
            entry.insert(key, Item::Value(value.clone()));
        }
        entries.push(entry);
        true
    }

    /// Takes away the entry at `index` of those at `path`.
    pub fn remove_entry(&mut self, path: &str, index: usize) -> bool {
        let Some(entries) = entries_at(self.document.as_table_mut(), path, false) else {
            return false;
        };
        if index >= entries.len() {
            return false;
        }
        entries.remove(index);
        if entries.is_empty() {
            match path.rsplit_once('.') {
                Some((table, key)) => return self.set_in(table, key, None),
                None => self.set_key(path, None),
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_made_changed_and_taken_away_by_their_place() {
        let mut file = ConfigFile::parse("").unwrap();
        let zone = [("display".to_owned(), Value::from(1))];
        assert!(file.add_entry("snap.zone", &zone) && file.add_entry("snap.zone", &zone));
        assert!(file.set_entry("snap.zone", 1, "display", Some(2.into())));
        let held = |file: &ConfigFile| file.table().unwrap();
        let zones = held(&file)["snap"]["zone"].as_array().unwrap().clone();
        assert_eq!(zones[1]["display"].as_integer(), Some(2));
        assert!(file.remove_entry("snap.zone", 0) && file.remove_entry("snap.zone", 0));
        assert!(held(&file).is_empty());
        assert!(!file.remove_entry("snap.zone", 0));
    }

    #[test]
    fn entries_in_a_list_are_counted_as_well() {
        let mut file = ConfigFile::parse("corner = [{ at = \"top\" }]\n").unwrap();
        assert!(file.set_entry("corner", 0, "at", Some("left".into())));
        assert_eq!(
            file.table().unwrap()["corner"][0]["at"].as_str(),
            Some("left")
        );
    }
}
