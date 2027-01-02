// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The games Steam has on this computer, read from the files it keeps of
//! them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use steamlocate::SteamDir;

/// What Steam installs beside the games: what they share, and what runs
/// them on other systems.
const NO_GAMES: [&str; 3] = [
    "Steamworks Common Redistributables",
    "Proton",
    "Steam Linux Runtime",
];

/// The file names of the upright picture of a game, and how deep below the
/// directory of the game it may lie.
const COVER: &str = "library_600x900.jpg";
const DEEP: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    id: u32,
    pub name: String,
    /// When it was played last, in seconds since 1970; 0 for never.
    played: u64,
    pub cover: Option<PathBuf>,
}

impl Game {
    /// The games of every library of Steam, those played last first; none
    /// where there is no Steam. It reads files: not for the thread of GPUI.
    pub fn all() -> Vec<Self> {
        let Ok(steam) = SteamDir::locate() else {
            return Vec::new();
        };
        let covers = steam.path().join("appcache").join("librarycache");
        let libraries = match steam.libraries() {
            Ok(libraries) => libraries,
            Err(error) => {
                report!("the libraries of Steam were not read: {error}");
                return Vec::new();
            }
        };
        let mut games: Vec<Self> = Vec::new();
        for library in libraries.filter_map(Result::ok) {
            let directory = library.path().join("steamapps");
            for app in library.apps().filter_map(Result::ok) {
                let name = app.name.unwrap_or_default();
                if name.is_empty() || NO_GAMES.iter().any(|no| name.starts_with(no)) {
                    continue;
                }
                let manifest = directory.join(format!("appmanifest_{}.acf", app.app_id));
                let manifest = fs::read_to_string(manifest).unwrap_or_default();
                games.push(Self {
                    id: app.app_id,
                    name,
                    played: last_played(&manifest),
                    cover: cover_of(&covers, app.app_id),
                });
            }
        }
        games.sort_by(|one, other| {
            { other.played.cmp(&one.played) }.then_with(|| one.name.cmp(&other.name))
        });
        games.dedup_by_key(|game| game.id);
        games
    }

    /// What has Steam start it.
    pub fn address(&self) -> String {
        format!("steam://rungameid/{}", self.id)
    }

    /// The days since it was played last, at `now` in seconds since 1970.
    pub fn days_ago(&self, now: u64) -> Option<u64> {
        (self.played > 0).then(|| now.saturating_sub(self.played) / 86_400)
    }
}

/// When the game of `manifest` was played last, which the crate that reads
/// the rest of it does not tell.
fn last_played(manifest: &str) -> u64 {
    static LINE: OnceLock<Regex> = OnceLock::new();
    let line = LINE.get_or_init(|| {
        Regex::new(r#"(?i)"LastPlayed"\s+"(\d+)""#).expect("the expression is sound")
    });
    { line.captures(manifest) }
        .and_then(|found| found[1].parse().ok())
        .unwrap_or(0)
}

/// The upright picture Steam keeps of the game `id`: in a directory of the
/// game, newer versions one deeper, or beside those of the other games.
fn cover_of(covers: &Path, id: u32) -> Option<PathBuf> {
    let beside = covers.join(format!("{id}_{COVER}"));
    if beside.is_file() {
        return Some(beside);
    }
    within(&covers.join(id.to_string()), DEEP)
}

fn within(directory: &Path, deep: usize) -> Option<PathBuf> {
    let here = directory.join(COVER);
    if here.is_file() {
        return Some(here);
    }
    if deep == 0 {
        return None;
    }
    { fs::read_dir(directory).ok()?.filter_map(Result::ok) }
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .find_map(|path| within(&path, deep - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_tells_when_its_game_was_played() {
        let manifest =
            "\"AppState\"\n{\n\t\"appid\"\t\t\"440\"\n\t\"LastPlayed\"\t\t\"1700000000\"\n}";
        assert_eq!(last_played(manifest), 1_700_000_000);
        assert_eq!(last_played("\"AppState\" {}"), 0);
        let game = Game {
            id: 440,
            name: String::new(),
            played: 1_700_000_000,
            cover: None,
        };
        assert_eq!(game.days_ago(1_700_000_000 + 2 * 86_400 + 5), Some(2));
    }
}
