// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Whose a declared setting is, and so where the configuration file keeps
//! its value: an extension, a theme, a table, an entry of a list, or a
//! widget.

use super::Settings;
use crate::config::WidgetSpec;
use crate::config::edit::{ConfigFile, Stand};
use crate::notch::Button;
use crate::options::text_of;

/// The key of a widget that names the popup a click on it opens, which is
/// none of its options.
const POPUP: &str = "popup";
/// The key of a table that may be written as a switch alone, as
/// `border = true` of `[tiling]`.
const ENABLED: &str = "enabled";
/// The keys of `[notch]` that hold buttons, which may be tables.
const BUTTONS: [&str; 2] = ["buttons", "tiles"];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Owner {
    /// Under `[extension.<id>]`.
    Extension(String),
    /// Under `[theme_options.<name>]`.
    Theme(String),
    /// Under the table of this name, which may be in another, as
    /// `notch.timer`; at the top of the file without a name.
    Table(&'static str),
    /// In the entry at this place of a list of tables, as `[[rule]]`.
    Entry(&'static str, usize),
    /// On the widget of this name that stands there.
    Placed(Stand, String),
    /// On every widget of this name.
    Every(&'static str),
}

/// What `spec` has set, the popup it opens included.
fn set_on(spec: &WidgetSpec) -> toml::Table {
    let mut values = spec.options.clone();
    if let Some(popup) = &spec.popup {
        values.insert(POPUP.to_owned(), popup.clone().into());
    }
    values
}

/// `[notch]` with its buttons as texts, which a list can show; any other
/// table as it is.
fn plain_buttons(mut table: toml::Table) -> toml::Table {
    for key in BUTTONS {
        let held = table.get_mut(key).and_then(toml::Value::as_array_mut);
        for button in held.into_iter().flatten().filter(|one| one.is_table()) {
            if let Ok(read) = button.clone().try_into::<Button>() {
                *button = read.written().into();
            }
        }
    }
    table
}

/// What `path` names in `table`.
pub(super) fn value_at<'a>(table: &'a toml::Table, path: &str) -> Option<&'a toml::Value> {
    let mut names = path.split('.');
    let outer = table.get(names.next()?)?;
    names.try_fold(outer, |outer, name| outer.get(name))
}

impl Settings {
    /// What the file holds for `owner`; `None` where it has nothing.
    pub(super) fn values_of(&self, owner: &Owner) -> Option<toml::Table> {
        let config = self.config.as_ref()?;
        match owner {
            Owner::Extension(id) => config.extensions.get(id).cloned(),
            Owner::Theme(name) => config.theme_options.get(name).cloned(),
            Owner::Table("") => self.table.clone(),
            Owner::Table(path) => match value_at(self.table.as_ref()?, path)? {
                toml::Value::Table(table) => Some(plain_buttons(table.clone())),
                on @ toml::Value::Boolean(_) => {
                    Some(toml::Table::from_iter([(ENABLED.to_owned(), on.clone())]))
                }
                _ => None,
            },
            Owner::Entry(path, index) => self.entries(path).get(*index).cloned(),
            Owner::Placed(stand, name) => { config.standing(*stand) }
                .filter(|spec| spec.widget == *name)
                .map(|spec| set_on(&spec)),
            Owner::Every(name) => config.widget(name).map(set_on),
        }
    }

    /// The entries of the list of tables `path` names.
    pub(super) fn entries(&self, path: &str) -> Vec<toml::Table> {
        let list = { self.table.as_ref() }.and_then(|table| value_at(table, path));
        let list = list.and_then(toml::Value::as_array).into_iter().flatten();
        list.filter_map(|entry| entry.as_table().cloned()).collect()
    }
}

impl Owner {
    /// The name its card is asked for by, as [`Settings::open_at`] takes
    /// it.
    pub(super) fn item(&self) -> &str {
        match self {
            Self::Extension(name) | Self::Theme(name) | Self::Placed(_, name) => name,
            Self::Table(name) | Self::Entry(name, _) | Self::Every(name) => name,
        }
    }

    /// Writes `value` at `key`, as the file holds the values of this
    /// owner: a list of an extension as the text its kit reads.
    pub(super) fn write(
        &self,
        file: &mut ConfigFile,
        key: &str,
        value: Option<&toml::Value>,
    ) -> bool {
        let edited = value.map(edit_value);
        match self {
            Self::Extension(id) => {
                let value = value.map(|value| match value {
                    toml::Value::Array(_) => toml_edit::Value::from(text_of(value)),
                    other => edit_value(other),
                });
                file.set_extension_setting(id, key, value)
            }
            Self::Theme(name) => file.set_theme_option(name, key, edited),
            Self::Table("") => {
                file.set_key(key, edited);
                true
            }
            Self::Table(path) => file.open_table(path) && file.set_in(path, key, edited),
            Self::Entry(path, index) => file.set_entry(path, *index, key, edited),
            Self::Placed(stand, name) => file.set_standing(*stand, name, key, edited.as_ref()),
            Self::Every(name) => file.set_option(name, key, edited),
        }
    }
}

/// A value of the file as the writer of the file takes it.
pub(super) fn edit_value(value: &toml::Value) -> toml_edit::Value {
    match value {
        toml::Value::String(text) => text.as_str().into(),
        toml::Value::Integer(number) => (*number).into(),
        toml::Value::Float(number) => (*number).into(),
        toml::Value::Boolean(flag) => (*flag).into(),
        toml::Value::Array(items) => {
            let items: toml_edit::Array = items.iter().map(edit_value).collect();
            toml_edit::Value::Array(items)
        }
        toml::Value::Table(table) => {
            let held = table.iter().map(|(key, value)| (key, edit_value(value)));
            toml_edit::Value::InlineTable(held.collect())
        }
        other => { other.to_string().parse() }.unwrap_or_else(|_| other.to_string().into()),
    }
}
