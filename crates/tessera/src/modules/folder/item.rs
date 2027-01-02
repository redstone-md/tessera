// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What a folder of the desktop holds: applications, games and files, as
//! the layout names them, and those of a folder of the disk.

use std::path::{Path, PathBuf};

use crate::games::Game;
use crate::platform::{Place, Shortcut};

/// How the address of a game of Steam begins.
const STEAM: &str = "steam://";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    App,
    Game,
    File,
}

impl Kind {
    pub(super) const ALL: [Self; 3] = [Self::App, Self::Game, Self::File];

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::App => "Apps",
            Self::Game => "Games",
            Self::File => "Files",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Item {
    pub(super) kind: Kind,
    pub(super) name: String,
    /// What is opened: a file, the shortcut of an application or an
    /// address.
    pub(super) target: PathBuf,
    /// The picture of a game.
    pub(super) cover: Option<PathBuf>,
}

impl Item {
    fn new(kind: Kind, name: &str, target: impl Into<PathBuf>) -> Self {
        Self {
            kind,
            name: name.to_owned(),
            target: target.into(),
            cover: None,
        }
    }

    fn of_app(app: &Shortcut) -> Self {
        Self::new(Kind::App, &app.name, app.path.clone())
    }

    fn of_game(game: &Game) -> Self {
        Self {
            cover: game.cover.clone(),
            ..Self::new(Kind::Game, &game.name, game.address())
        }
    }

    /// The file at `path`, whose text `read` gives where it is a link to an
    /// address.
    fn of_path(path: &Path, read: impl Fn(&Path) -> Option<String>) -> Self {
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        let (kind, shown) = match ending.to_lowercase().as_str() {
            "exe" | "lnk" | "appref-ms" => (Kind::App, path.file_stem()),
            "url" => {
                let played = read(path).is_some_and(|text| text.contains(STEAM));
                let kind = if played { Kind::Game } else { Kind::File };
                (kind, path.file_stem())
            }
            _ => (Kind::File, path.file_name()),
        };
        let name = shown.unwrap_or(path.as_os_str()).to_string_lossy();
        Self::new(kind, &name, path)
    }

    /// Whether it is opened by an address rather than as a file.
    pub(super) fn is_address(&self) -> bool {
        is_address(&self.target.to_string_lossy())
    }
}

fn is_address(text: &str) -> bool {
    text.contains("://") || text.starts_with("ms-")
}

fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// What can be named in a layout.
pub(super) struct Known {
    pub(super) apps: Vec<Shortcut>,
    pub(super) games: Vec<Game>,
}

impl Known {
    /// What `text` of the layout stands for: an address or a path, before
    /// which a name and `=` may stand, or the name of an application or of
    /// a game.
    pub(super) fn item(&self, text: &str) -> Option<Item> {
        let (said, target) = match text.split_once('=') {
            // An address may hold a `=` of its own.
            Some((said, target)) if !is_address(said) => (Some(said.trim()), target.trim()),
            _ => (None, text.trim()),
        };
        let item = self.found(target)?;
        Some(match said.filter(|said| !said.is_empty()) {
            Some(said) => Item {
                name: said.to_owned(),
                ..item
            },
            None => item,
        })
    }

    fn found(&self, target: &str) -> Option<Item> {
        if target.starts_with(STEAM) {
            let named = self.games.iter().find(|game| game.address() == target);
            return Some(
                named.map_or_else(|| Item::new(Kind::Game, target, target), Item::of_game),
            );
        }
        if is_address(target) {
            let host = target.split("://").nth(1).unwrap_or(target);
            let host = host.split('/').next().unwrap_or(host);
            return Some(Item::new(Kind::File, host, target));
        }
        if target.contains(['/', '\\']) || target.starts_with('~') {
            return Some(Item::of_path(&folder_named(target), read_text));
        }
        let name = target.to_lowercase();
        let app = self.apps.iter().find(|app| app.name.to_lowercase() == name);
        let game = { self.games.iter() }.find(|game| game.name.to_lowercase() == name);
        app.map(Item::of_app).or_else(|| game.map(Item::of_game))
    }
}

/// The path `name` stands for: the name of a folder of the user, such as
/// `desktop`, or a path, in which `~` is the folder of the user.
pub(super) fn folder_named(name: &str) -> PathBuf {
    let code = name.to_lowercase();
    if let Some(place) = Place::ALL.iter().find(|place| place.code() == code) {
        return place.path().unwrap_or_default();
    }
    match name.strip_prefix('~').zip(Place::Home.path()) {
        Some((rest, home)) => home.join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(name),
    }
}

/// What lies in `folder`, by name, without what is hidden.
pub(super) fn held(folder: &Path) -> Vec<Item> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let hidden = |path: &Path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini")
    };
    let mut items: Vec<Item> = { entries.flatten() }
        .map(|entry| entry.path())
        .filter(|path| !hidden(path))
        .map(|path| Item::of_path(&path, read_text))
        .collect();
    items.sort_by_key(|item| item.name.to_lowercase());
    items
}

/// `items` without those called as one before them, which a shortcut of a
/// game on the desktop and the game itself are; at most `count`.
pub(super) fn once(items: impl IntoIterator<Item = Item>, count: usize) -> Vec<Item> {
    let mut seen = std::collections::HashSet::new();
    { items.into_iter() }
        .filter(|item| seen.insert(item.name.to_lowercase()))
        .take(count)
        .collect()
}

pub(super) fn of_games(games: &[Game]) -> impl Iterator<Item = Item> {
    games.iter().map(Item::of_game)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Known {
        Known {
            apps: vec![Shortcut {
                name: "Paint".to_owned(),
                path: PathBuf::from("paint.lnk"),
            }],
            games: Vec::new(),
        }
    }

    #[test]
    fn a_text_of_the_layout_names_an_application_a_file_or_an_address() {
        let known = known();
        let paint = known.item("paint").unwrap();
        assert_eq!((paint.kind, paint.name.as_str()), (Kind::App, "Paint"));
        let mail = known.item("Mail=https://example.com/?box=1").unwrap();
        assert_eq!((mail.kind, mail.name.as_str()), (Kind::File, "Mail"));
        assert_eq!(mail.target, PathBuf::from("https://example.com/?box=1"));
        let plain = known.item("https://example.com/?box=1").unwrap();
        assert_eq!(plain.name, "example.com");
        assert_eq!(known.item("unheard of"), None);
    }

    #[test]
    fn a_link_to_steam_is_a_game_and_another_one_is_none() {
        let game = |_: &Path| Some("URL=steam://rungameid/620".to_owned());
        let site = |_: &Path| Some("URL=https://example.com".to_owned());
        let path = Path::new("Portal 2.url");
        assert_eq!(Item::of_path(path, game).kind, Kind::Game);
        assert_eq!(Item::of_path(path, site).kind, Kind::File);
        assert_eq!(Item::of_path(path, game).name, "Portal 2");
    }

    #[test]
    fn what_is_called_the_same_is_shown_once() {
        let item = |name: &str| Item::new(Kind::Game, name, name);
        let shown = once([item("Portal"), item("portal"), item("Hades")], 9);
        assert_eq!(shown, [item("Portal"), item("Hades")]);
    }
}
