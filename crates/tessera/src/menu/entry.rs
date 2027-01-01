// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What a menu offers.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, RenderImage, SharedString};

/// What an entry does when it is chosen.
#[derive(Clone)]
pub(super) enum Deed {
    Act(Rc<dyn Fn(&mut App)>),
    /// Shows these entries beside the entry.
    Open(Rc<Vec<MenuEntry>>),
    /// Nothing: the entry names what follows.
    Name,
    /// Nothing: it parts the entries before it from those after it.
    Line,
}

/// What the button at the end of an entry does.
pub(super) type Aside = Rc<dyn Fn(&mut App)>;

/// Something a menu offers.
#[derive(Clone)]
pub struct MenuEntry {
    /// A character of the theme's icon font.
    pub(super) glyph: &'static str,
    pub(super) label: SharedString,
    pub(super) deed: Deed,
    /// Whether it is marked as what is chosen now.
    pub(super) checked: bool,
    /// A picture shown instead of the glyph, such as the icon of a file.
    pub(super) picture: Option<Arc<RenderImage>>,
    /// A small button at the end of the entry, seen while the pointer is
    /// on it: its glyph and what it does.
    pub(super) aside: Option<(&'static str, Aside)>,
    /// The keys that do the same, shown at its end.
    pub(super) keys: Option<SharedString>,
    /// Whether it cannot be chosen now.
    pub(super) disabled: bool,
}

impl MenuEntry {
    pub fn new(
        glyph: &'static str,
        label: impl Into<SharedString>,
        action: impl Fn(&mut App) + 'static,
    ) -> Self {
        Self {
            glyph,
            label: label.into(),
            deed: Deed::Act(Rc::new(action)),
            checked: false,
            picture: None,
            aside: None,
            keys: None,
            disabled: false,
        }
    }

    /// An entry that shows `entries` in a menu of their own beside it.
    /// One without entries is not offered.
    pub fn submenu(
        glyph: &'static str,
        label: impl Into<SharedString>,
        entries: Vec<MenuEntry>,
    ) -> Self {
        Self {
            deed: Deed::Open(Rc::new(entries)),
            ..Self::new(glyph, label, |_| {})
        }
    }

    /// A line that names what the entries after it are about, and does
    /// nothing.
    pub fn heading(label: impl Into<SharedString>) -> Self {
        Self {
            deed: Deed::Name,
            ..Self::new("", label, |_| {})
        }
    }

    /// A line between entries.
    pub fn line() -> Self {
        Self {
            deed: Deed::Line,
            ..Self::new("", "", |_| {})
        }
    }

    /// The entry, with the `keys` that do the same at its end.
    pub fn with_keys(mut self, keys: Option<impl Into<SharedString>>) -> Self {
        self.keys = keys.map(Into::into);
        self
    }

    /// The entry, which cannot be chosen where `disabled` says so.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The entry, marked as what is chosen now where `checked` says so.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Whether it holds a further list.
    pub(super) fn holds_more(&self) -> bool {
        matches!(self.deed, Deed::Open(_))
    }

    fn is_line(&self) -> bool {
        matches!(self.deed, Deed::Line)
    }

    /// Whether it can be chosen, or opens something.
    pub(super) fn usable(&self) -> bool {
        !self.disabled && matches!(self.deed, Deed::Act(_) | Deed::Open(_))
    }

    /// Whether the entry is worth a line: a further list without entries
    /// is not.
    pub(super) fn offered(&self) -> bool {
        match &self.deed {
            Deed::Open(entries) => !entries.is_empty(),
            Deed::Act(_) | Deed::Name | Deed::Line => true,
        }
    }

    /// The entry, showing `picture` instead of its glyph where there is
    /// one.
    pub fn with_picture(mut self, picture: Option<Arc<RenderImage>>) -> Self {
        self.picture = picture;
        self
    }

    /// The entry, with a small button at its end that shows `glyph` while
    /// the pointer is on the entry and does `action` instead of the entry.
    pub fn with_aside(mut self, glyph: &'static str, action: impl Fn(&mut App) + 'static) -> Self {
        self.aside = Some((glyph, Rc::new(action)));
        self
    }
}

/// The entries of `entries` that are worth a line, without the dividing
/// lines that divide nothing: at either end, or after another.
pub(super) fn shown(entries: impl IntoIterator<Item = MenuEntry>) -> Vec<MenuEntry> {
    let mut all: Vec<MenuEntry> = Vec::new();
    for entry in entries.into_iter().filter(MenuEntry::offered) {
        if !entry.is_line() || all.last().is_some_and(|last| !last.is_line()) {
            all.push(entry);
        }
    }
    if all.last().is_some_and(MenuEntry::is_line) {
        all.pop();
    }
    all
}

/// The entries of `groups` with a line between two groups; those without
/// entries are left out.
pub fn grouped(groups: impl IntoIterator<Item = Vec<MenuEntry>>) -> Vec<MenuEntry> {
    shown(groups.into_iter().flat_map(|mut group| {
        group.push(MenuEntry::line());
        group
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(label: &'static str) -> MenuEntry {
        MenuEntry::new("", label, |_| {})
    }

    #[test]
    fn an_empty_further_list_is_not_offered() {
        assert!(!MenuEntry::submenu("", "Nothing", Vec::new()).offered());
        assert!(MenuEntry::submenu("", "Something", vec![entry("One")]).offered());
        assert!(MenuEntry::heading("About").offered());
    }

    #[test]
    fn lines_stand_only_between_groups_that_have_entries() {
        let nothing = vec![MenuEntry::submenu("", "Nothing", Vec::new())];
        let all = grouped([nothing, vec![entry("One")], Vec::new(), vec![entry("Two")]]);
        let labels: Vec<&str> = all.iter().map(|entry| entry.label.as_ref()).collect();
        assert_eq!(labels, ["One", "", "Two"]);
    }
}
