// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How the panel of a menu is laid out, which is known before it is drawn:
//! a menu is placed before its window is.

use gpui::{App, FontWeight, Pixels, px};

use super::entry::{Deed, MenuEntry};
use super::place::Extent;
use crate::theme::{Controls, Shape, Theme};
use crate::ui::{STRONG, advance_width};

/// The most a menu is wide, in logical pixels; a longer label is cut off.
const MAX_WIDTH: f32 = 320.;

/// The height of a line between entries, with the room around it.
pub(super) const LINE_HEIGHT: f32 = 9.;

/// How high the panel of a menu is at the most; what does not fit is
/// scrolled to.
const MOST_HEIGHT: f32 = 640.;

/// What stands at the end of an entry that holds a further list.
pub(super) const ICON_MORE: &str = "\u{e76c}";

/// What marks the entry that is chosen now among others.
pub(super) const ICON_CHECKED: &str = "\u{e73e}";

/// How large the picture of an entry is, in parts of the size of its text.
const PICTURE_SIZE: f32 = 1.25;

/// The measures of one menu.
#[derive(Clone, Copy)]
pub(super) struct Sheet {
    /// The corners of the panel, and how far its entries are from its edge.
    pub radius: Pixels,
    pub padding: Pixels,
    /// How far what an entry shows is from its ends, and the space between
    /// two parts of it.
    pub inset: Pixels,
    pub gap: Pixels,
    /// The room before the labels, where any entry has something there, so
    /// that they all stand under one another.
    pub lead: Option<Pixels>,
    /// The least the panel is wide.
    least: f32,
    row: Pixels,
    between: Pixels,
    /// Whether the mark of what is chosen stands before its label.
    pub checks_lead: bool,
}

impl Sheet {
    pub fn of(theme: &Theme, entries: &[MenuEntry]) -> Self {
        let checks_lead = theme.controls == Controls::MacOs;
        let leads = entries.iter().any(|entry| {
            !entry.glyph.is_empty() || entry.picture.is_some() || (checks_lead && entry.checked)
        });
        let lead = leads.then(|| theme.typography.label_size * PICTURE_SIZE);
        let (small, medium) = (theme.spacing.small, theme.spacing.medium);
        let common = Self {
            radius: theme.shape.large,
            padding: small,
            inset: medium,
            gap: medium,
            lead,
            least: 208.,
            row: theme.menu.row_height,
            between: theme.menu.gap,
            checks_lead,
        };
        match theme.controls {
            // Menus are less round there than the other panels.
            Controls::MacOs => Self {
                radius: theme.shape.large * 0.65,
                padding: px(5.),
                inset: px(10.),
                gap: px(7.),
                least: 150.,
                ..common
            },
            Controls::Material | Controls::Fluent => common,
        }
    }

    /// The corners of an entry, concentric with the panel.
    pub fn row_radius(&self) -> Pixels {
        Shape::within(self.radius, self.padding)
    }

    pub fn height(&self, entry: &MenuEntry) -> Pixels {
        match entry.deed {
            Deed::Line => px(LINE_HEIGHT),
            _ => self.row,
        }
    }

    /// How far below the top of the panel the entry at `index` starts
    /// while the list is not scrolled.
    pub fn top_of(&self, entries: &[MenuEntry], index: usize) -> Pixels {
        { entries.iter().take(index) }.fold(self.padding, |top, entry| {
            top + self.height(entry) + self.between
        })
    }

    /// The logical size of the panel that shows `entries`. The labels are
    /// measured by the advances of their characters rather than shaped; one
    /// still cuts itself off where that falls short.
    pub fn extent(&self, entries: &[MenuEntry], cx: &App) -> Extent {
        let end = self.top_of(entries, entries.len());
        let height = (end - self.between + self.padding).min(px(MOST_HEIGHT));
        let widest = { entries.iter() }
            .map(|entry| self.width(entry, cx))
            .fold(px(0.), Pixels::max);
        let width = widest + (self.inset + self.padding) * 2.;
        let width = (width / px(1.)).ceil().clamp(self.least, MAX_WIDTH);
        (width, height / px(1.))
    }

    /// How wide what `entry` shows is.
    fn width(&self, entry: &MenuEntry, cx: &App) -> Pixels {
        let typography = cx.global::<Theme>().typography;
        let size = typography.label_size;
        let text = |text: &str, weight| advance_width(text, typography.family, weight, size, cx);
        if let Deed::Name = entry.deed {
            return text(&entry.label, STRONG);
        }
        let glyph = |glyph: &str| {
            let weight = FontWeight::NORMAL;
            self.gap + advance_width(glyph, typography.icon_family, weight, size, cx)
        };
        let lead = self.lead.map_or(px(0.), |lead| lead + self.gap);
        let keys = { entry.keys.as_ref() }
            .map(|keys| px(24.) + text(keys, FontWeight::NORMAL))
            .unwrap_or_default();
        let ends = self.trailing(entry).into_iter();
        let ends = ends.chain(entry.aside.as_ref().map(|(glyph, _)| *glyph));
        let ends = ends.map(glyph).fold(px(0.), |width, end| width + end);
        lead + text(&entry.label, FontWeight::NORMAL) + keys + ends
    }

    /// The mark at the end of `entry`.
    pub fn trailing(&self, entry: &MenuEntry) -> Option<&'static str> {
        if entry.holds_more() {
            return Some(ICON_MORE);
        }
        (entry.checked && !self.checks_lead).then_some(ICON_CHECKED)
    }

    /// The glyph before the label of `entry`.
    pub fn leading(&self, entry: &MenuEntry) -> &'static str {
        match entry.checked && self.checks_lead {
            true => ICON_CHECKED,
            false => entry.glyph,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_start_under_one_another() {
        let entry = || MenuEntry::new("", "One", |_| {});
        let entries = [entry(), MenuEntry::line(), entry()];
        let mut theme = Theme::default();
        theme.menu.row_height = px(36.);
        theme.menu.gap = px(4.);
        let sheet = Sheet::of(&theme, &entries);
        assert!(sheet.lead.is_none());
        let top = |index| sheet.top_of(&entries, index) - sheet.padding;
        assert_eq!([top(0), top(1), top(2)], [px(0.), px(40.), px(53.)]);
    }
}
