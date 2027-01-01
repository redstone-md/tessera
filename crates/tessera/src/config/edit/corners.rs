// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The hot corners of the configuration file.

use toml_edit::{ArrayOfTables, Item, Table, value};

use super::ConfigFile;
use crate::corners::Spot;

impl ConfigFile {
    /// Has the corner `at` of every display do `deed`, the name
    /// of an action and what it is done with after a space, or nothing with
    /// `None`.
    pub fn set_corner(&mut self, at: Spot, deed: Option<&str>) -> bool {
        let none = || Item::ArrayOfTables(ArrayOfTables::new());
        let item = self.document.entry("corner").or_insert_with(none);
        let Some(corners) = item.as_array_of_tables_mut() else {
            return false;
        };
        let found = corners.iter().position(|corner| is_at(corner, at));
        let Some(deed) = deed else {
            if let Some(found) = found {
                corners.remove(found);
            }
            if corners.is_empty() {
                self.document.remove("corner");
            }
            return true;
        };
        if found.is_none() {
            let mut corner = Table::new();
            corner.insert("at", value(at.name()));
            corners.push(corner);
        }
        let Some(corner) = corners.get_mut(found.unwrap_or(corners.len() - 1)) else {
            return false;
        };
        for other in ["popup", "run", "arg"] {
            corner.remove(other);
        }
        let (action, arg) = match deed.split_once(' ') {
            Some((action, arg)) => (action, Some(arg)),
            None => (deed, None),
        };
        corner.insert("action", value(action));
        if let Some(arg) = arg {
            corner.insert("arg", value(arg));
        }
        true
    }
}

/// Whether `corner` is the corner `at` of every display.
fn is_at(corner: &Table, at: Spot) -> bool {
    corner.get("at").and_then(Item::as_str) == Some(at.name()) && !corner.contains_key("display")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corners::deed_at;

    #[test]
    fn a_corner_is_set_in_its_place_and_taken_away() {
        let text = "[[corner]]\nat = \"top-left\"\npopup = \"launcher\"\ndelay = 300\n";
        let mut file = ConfigFile::parse(text).unwrap();
        let deed = |file: &ConfigFile| deed_at(&file.config().unwrap().corners, Spot::TopLeft);
        assert_eq!(deed(&file).as_deref(), Some(""));
        assert!(file.set_corner(Spot::TopLeft, Some("present-windows app")));
        assert!(file.set_corner(Spot::BottomRight, Some("desktop")));
        assert_eq!(deed(&file).as_deref(), Some("present-windows app"));
        assert_eq!(file.config().unwrap().corners.len(), 2);
        assert!(file.set_corner(Spot::TopLeft, None) && file.set_corner(Spot::BottomRight, None));
        assert!(file.config().unwrap().corners.is_empty());
    }
}
