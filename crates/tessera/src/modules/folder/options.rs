// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the layout says about a folder, and reading what it holds.

use gpui::SharedString;

use super::item::{Item, Known, folder_named, held, of_games, once};
use crate::games::Game;
use crate::module::WidgetContext;
use crate::platform::Shortcut;

/// The side of an icon, and how many items there are, unless the layout
/// says.
const SIDE: f64 = 44.;
const SIDE_RANGE: (f64, f64) = (24., 96.);
const COUNT: f64 = 24.;

#[derive(Clone)]
pub(super) struct Options {
    pub(super) title: Option<SharedString>,
    items: Vec<String>,
    /// The folder whose files are shown after them; none where it is empty.
    path: String,
    /// Whether the games of Steam are shown.
    games: bool,
    /// Whether the name of an item stands under it.
    pub(super) names: bool,
    /// Whether there are tabs.
    pub(super) tabs: bool,
    pub(super) side: f32,
    count: usize,
}

impl Options {
    pub(super) fn of(context: &WidgetContext) -> Self {
        let items = context.texts("items").unwrap_or_default();
        // A folder that is told nothing shows what the desktop does.
        let path = match context.text("path") {
            Some(path) => path.trim().to_owned(),
            None if items.is_empty() => "desktop".to_owned(),
            None => String::new(),
        };
        let size = context.number("size").unwrap_or(SIDE);
        Self {
            title: { context.text("title") }.map(|title| title.to_owned().into()),
            games: context.flag("games").unwrap_or(items.is_empty()),
            items,
            path,
            names: context.flag("names").unwrap_or(true),
            tabs: context.flag("tabs").unwrap_or(true),
            side: size.clamp(SIDE_RANGE.0, SIDE_RANGE.1) as f32,
            count: context.number("count").unwrap_or(COUNT).clamp(1., 96.) as usize,
        }
    }

    /// Everything it holds. Asks the Shell, which wants a thread of its own.
    pub(super) fn read(&self) -> Vec<Item> {
        let known = Known {
            apps: match self.items.is_empty() {
                true => Vec::new(),
                false => Shortcut::start_menu(),
            },
            games: match self.games || !self.items.is_empty() {
                true => Game::all(),
                false => Vec::new(),
            },
        };
        let named = self.items.iter().filter_map(|text| known.item(text));
        let games = self.games.then(|| of_games(&known.games));
        let on_disk = { Some(&self.path) }.filter(|path| !path.is_empty());
        let on_disk = on_disk.map(|path| held(&folder_named(path)));
        let all = named
            .chain(games.into_iter().flatten())
            .chain(on_disk.into_iter().flatten());
        once(all, self.count)
    }
}
