// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The lists of widgets of the configuration file wherever they are: in a
//! slot of a bar, a column of a popup, a card of the desktop, or an option
//! of a widget that holds others, as the tiles of the Control Center.

use toml_edit::{Array, InlineTable, Item, Value};

use super::{ConfigFile, Slot};
use crate::config::{Config, WidgetSpec};

/// What a shelf is a part of, each counted in the order of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Base {
    Slot(usize, Slot),
    /// A popup, its second column where that is asked for.
    Popup(usize, bool),
    Card(usize),
}

/// A list of widgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shelf {
    pub base: Base,
    /// The widget at this place of the base, and the option of it that
    /// lists others; without it the base itself is the list.
    pub inner: Option<(usize, &'static str)>,
}

impl From<Base> for Shelf {
    fn from(base: Base) -> Self {
        Self { base, inner: None }
    }
}

/// Where one widget stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stand {
    pub shelf: Shelf,
    pub index: usize,
}

/// The widgets `value` lists, each its name or a table.
fn listed(value: &toml::Value) -> Vec<WidgetSpec> {
    let listed = value.as_array().into_iter().flatten();
    let specs = listed.filter_map(|one| one.clone().try_into().ok());
    specs.collect()
}

impl Config {
    /// The widgets on `shelf`.
    pub fn shelf(&self, shelf: Shelf) -> Vec<WidgetSpec> {
        let held = match shelf.base {
            Base::Slot(surface, slot) => { self.surfaces.get(surface) }.map(|surface| match slot {
                Slot::Start => &surface.start,
                Slot::Center => &surface.center,
                Slot::End => &surface.end,
            }),
            Base::Popup(popup, side) => { self.popups.get(popup) }.map(|popup| match side {
                true => &popup.side,
                false => &popup.content,
            }),
            Base::Card(card) => self.cards.get(card).map(|card| &card.content),
        };
        let Some((index, key)) = shelf.inner else {
            return held.cloned().unwrap_or_default();
        };
        let holder = held.and_then(|held| held.get(index));
        let list = holder.and_then(|spec| spec.options.get(key));
        list.map(listed).unwrap_or_default()
    }

    /// The widget at `stand`.
    pub fn standing(&self, stand: Stand) -> Option<WidgetSpec> {
        self.shelf(stand.shelf).into_iter().nth(stand.index)
    }
}

/// `widget` as a table that takes options.
fn opened(widget: &mut Value) -> Option<&mut InlineTable> {
    if let Some(name) = widget.as_str() {
        let mut table = InlineTable::new();
        table.insert("widget", name.into());
        *widget = Value::InlineTable(table);
    }
    widget.as_inline_table_mut()
}

impl ConfigFile {
    /// The list `shelf` is, made where the file has none.
    fn shelf(&mut self, shelf: Shelf) -> Option<&mut Array> {
        let empty = || Item::Value(Value::Array(Array::new()));
        let list = match shelf.base {
            Base::Slot(surface, slot) => self.slot(surface, slot),
            Base::Card(card) => self.card_content(card),
            Base::Popup(popup, side) => {
                let popups = self.document.get_mut("popup")?.as_array_of_tables_mut()?;
                let column = if side { "side" } else { "content" };
                let popup = popups.get_mut(popup)?;
                popup.entry(column).or_insert_with(empty).as_array_mut()
            }
        }?;
        let Some((index, key)) = shelf.inner else {
            return Some(list);
        };
        let holder = opened(list.get_mut(index)?)?;
        if !holder.contains_key(key) {
            holder.insert(key, Value::Array(Array::new()));
            holder.fmt();
        }
        holder.get_mut(key)?.as_array_mut()
    }

    /// Sets the option `key` of the widget `name` at `stand`; `None` takes
    /// it away. Whether that widget stands there is returned.
    pub fn set_standing(
        &mut self,
        stand: Stand,
        name: &str,
        key: &str,
        value: Option<&Value>,
    ) -> bool {
        let Some(list) = self.shelf(stand.shelf) else {
            return false;
        };
        let widget = list.get_mut(stand.index);
        let set = widget.is_some_and(|widget| Self::option(widget, name, key, value));
        list.fmt();
        set
    }

    /// Puts the widget `name` at the end of `shelf`.
    pub fn add_standing(&mut self, shelf: Shelf, name: &str) -> bool {
        let Some(list) = self.shelf(shelf) else {
            return false;
        };
        list.push(name);
        list.fmt();
        true
    }

    /// Takes away the widget at `stand`.
    pub fn take_standing(&mut self, stand: Stand) -> bool {
        let list = self.shelf(stand.shelf);
        let Some(list) = list.filter(|list| stand.index < list.len()) else {
            return false;
        };
        list.remove(stand.index);
        list.fmt();
        true
    }

    /// Moves the widget at `stand` past the next one, or past the one
    /// before it.
    pub fn shift_standing(&mut self, stand: Stand, forward: bool) -> bool {
        let Some(list) = self.shelf(stand.shelf) else {
            return false;
        };
        let to = match forward {
            true => stand.index + 1,
            false => stand.index.wrapping_sub(1),
        };
        if stand.index >= list.len() || to >= list.len() {
            return false;
        }
        let widget = list.remove(stand.index);
        list.insert(to, widget);
        list.fmt();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_widget_of_a_kind_is_changed_and_the_others_stay() {
        let text = r#"
            [[popup]]
            name = "quick"
            width = 300
            height = 300
            content = ["label", { widget = "tiles", tiles = ["airplane", "hotspot"] }, "label"]
        "#;
        let mut file = ConfigFile::parse(text).unwrap();
        let popup = Shelf::from(Base::Popup(0, false));
        let at = |shelf, index| Stand { shelf, index };
        assert!(file.set_standing(at(popup, 2), "label", "text", Some(&"Hi".into())));
        assert!(!file.set_standing(at(popup, 1), "label", "text", Some(&"Hi".into())));
        let tiles = Shelf {
            inner: Some((1, "tiles")),
            ..popup
        };
        assert!(file.add_standing(tiles, "call"));
        assert!(file.shift_standing(at(tiles, 0), true));
        assert!(file.take_standing(at(tiles, 2)));
        let config = file.config().unwrap();
        let names = |shelf| -> Vec<String> {
            { config.shelf(shelf).into_iter() }
                .map(|spec| spec.widget)
                .collect()
        };
        assert_eq!(names(tiles), ["hotspot", "airplane"]);
        assert!(config.standing(at(popup, 0)).unwrap().options.is_empty());
        let last = config.standing(at(popup, 2)).unwrap();
        assert_eq!(last.options["text"].as_str(), Some("Hi"));
    }
}
