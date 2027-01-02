// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Looks: a wallpaper with the colors that go with it. One lies over the
//! theme in use as a layer that sets nothing but colors, so that the
//! shapes, the bars and the cards stay as they are. The action `look` goes
//! from one to the next, and after the last back to what the user had.

use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, Image, ImageFormat};

use crate::config::edit::ConfigFile;
use crate::config::{Config, LOOK_LAYER, config_dir, theme_file};
use crate::shell::Shell;

/// The directory of the configuration directory that holds the pictures,
/// and the file in it that holds the wallpaper the user had before.
const DIRECTORY: &str = "looks";
const OWN: &str = "own.toml";

pub struct Look {
    pub id: &'static str,
    pub name: &'static str,
    /// The theme its colors are taken from.
    theme: &'static str,
    picture: &'static [u8],
    /// The same picture, small.
    small: &'static [u8],
}

macro_rules! look {
    ($id:literal, $name:literal) => {
        Look {
            id: $id,
            name: $name,
            theme: include_str!(concat!("../../../themes/", $id, ".toml")),
            picture: include_bytes!(concat!("../../../registry/wallpapers/", $id, ".jpg")),
            small: include_bytes!(concat!("looks/pictures/", $id, ".jpg")),
        }
    };
}

pub const LOOKS: [Look; 18] = [
    look!("aurora", "Aurora"),
    look!("forest", "Forest"),
    look!("ocean", "Ocean"),
    look!("sunset", "Sunset"),
    look!("glacier", "Glacier"),
    look!("rosewood", "Rosewood"),
    look!("lilac", "Lilac"),
    look!("ember", "Ember"),
    look!("graphite", "Graphite"),
    look!("matcha", "Matcha"),
    look!("midnight", "Midnight"),
    look!("mocha", "Mocha"),
    look!("nebula", "Nebula"),
    look!("sakura", "Sakura"),
    look!("synthwave", "Synthwave"),
    look!("dusk", "Dusk"),
    look!("fjord", "Fjord"),
    look!("coral", "Coral"),
];

impl Look {
    /// What the file of the layer holds: the colors of its theme alone.
    fn layer(&self) -> Result<String, String> {
        let theme: toml::Table = { toml::from_str(self.theme) }
            .map_err(|error| format!("the theme `{}`: {error}", self.id))?;
        let mut layer = toml::Table::from_iter([("name".to_owned(), "Look".into())]);
        let kept = ["seed", "scheme", "colors"];
        layer.extend(
            theme
                .into_iter()
                .filter(|(key, _)| kept.contains(&key.as_str())),
        );
        Ok(layer.to_string())
    }

    fn file(&self, directory: &Path) -> PathBuf {
        directory.join(self.id).with_extension("jpg")
    }
}

/// Which look is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Next,
    Previous,
    Random,
    /// What the user had before the first one.
    Own,
    /// Counts [`LOOKS`].
    This(usize),
}

impl Wanted {
    /// What the `arg` of the action `look` asks for.
    pub fn named(arg: Option<&str>) -> Option<Self> {
        Some(match arg.map(str::trim) {
            None | Some("next") => Self::Next,
            Some("previous") => Self::Previous,
            Some("random") => Self::Random,
            Some("own") => Self::Own,
            Some(id) => Self::This(LOOKS.iter().position(|look| look.id == id)?),
        })
    }

    /// The look after `now`, `None` standing for the user's own.
    fn after(self, now: Option<usize>) -> Option<usize> {
        match (self, now) {
            (Self::Own, _) => None,
            (Self::This(index), _) => Some(index),
            (Self::Random, now) => Some(by_lot(LOOKS.len(), now)),
            (Self::Next, None) => Some(0),
            (Self::Next, Some(now)) => Some(now + 1).filter(|next| *next < LOOKS.len()),
            (Self::Previous, None) => Some(LOOKS.len() - 1),
            (Self::Previous, Some(now)) => now.checked_sub(1),
        }
    }
}

/// One of `count`, other than `now` where there is another.
pub fn by_lot(count: usize, now: Option<usize>) -> usize {
    // A hasher of the standard library is seeded with what the system
    // gives at random.
    let drawn = RandomState::new().hash_one(count) as usize;
    match now.filter(|now| *now < count && count > 1) {
        Some(now) => (now + 1 + drawn % (count - 1)) % count,
        None => drawn % count.max(1),
    }
}

/// The small pictures of the looks, in their order.
pub fn small_pictures() -> Vec<Arc<Image>> {
    { LOOKS.iter() }
        .map(|look| Image::from_bytes(ImageFormat::Jpeg, look.small.to_vec()))
        .map(Arc::new)
        .collect()
}

fn directory() -> Option<PathBuf> {
    Some(config_dir()?.join(DIRECTORY))
}

/// The look whose picture `config` shows.
pub fn current(config: &Config) -> Option<usize> {
    let directory = directory()?;
    let shown = config.wallpaper.only_picture()?;
    { LOOKS.iter() }.position(|look| look.file(&directory) == shown)
}

/// Shows the look that is `wanted`; one that cannot be is reported.
pub fn show(wanted: Wanted, cx: &mut App) {
    match ConfigFile::change(|file| change(wanted, file)) {
        Ok(()) => cx.defer(Shell::config_changed),
        Err(error) => report!("the look was not changed: {error}"),
    }
}

/// Writes the files of the look that is `wanted`, and has `file` name them.
pub fn change(wanted: Wanted, file: &mut ConfigFile) -> Result<(), String> {
    let directory = directory().ok_or("there is no configuration directory")?;
    let now = current(&file.config()?);
    let own = directory.join(OWN);
    let write = |path: &Path, held: &[u8]| {
        { path.parent().map_or(Ok(()), fs::create_dir_all) }
            .and_then(|()| fs::write(path, held))
            .map_err(|error| format!("{}: {error}", path.display()))
    };
    let done = match wanted.after(now).and_then(|index| LOOKS.get(index)) {
        Some(look) => {
            if now.is_none() {
                write(&own, file.wallpaper().as_bytes())?;
            }
            let picture = look.file(&directory);
            if !picture.exists() {
                write(&picture, look.picture)?;
            }
            let layer = theme_file(LOOK_LAYER);
            let layer = config_dir().map(|config| config.join(layer));
            write(&layer.unwrap_or_default(), look.layer()?.as_bytes())?;
            file.show_look(&picture)
        }
        // It is there already.
        None if now.is_none() => true,
        None => {
            let held =
                fs::read_to_string(&own).map_err(|error| format!("{}: {error}", own.display()))?;
            file.show_own(&held)
        }
    };
    match done {
        true => Ok(()),
        false => Err("the configuration has no place for it".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::look_of_text;

    #[test]
    fn the_looks_go_round_by_way_of_the_users_own() {
        let mut now = None;
        for index in 0..LOOKS.len() {
            now = Wanted::Next.after(now);
            assert_eq!(now, Some(index));
        }
        assert_eq!(Wanted::Next.after(now), None);
        assert_eq!(Wanted::Previous.after(None), now);
        assert_eq!(Wanted::Previous.after(Some(0)), None);
        assert_eq!(Wanted::named(Some("forest")), Some(Wanted::This(1)));
        assert_eq!(Wanted::named(Some("nothing")), None);
        assert!({ 0..50 }.all(|_| Wanted::Random.after(Some(3)) != Some(3)));
    }

    #[test]
    fn a_look_changes_colors_and_no_shapes() {
        let plain = look_of_text("plain", "").unwrap().theme;
        for look in &LOOKS {
            let layer = look_of_text(look.id, &look.layer().unwrap()).unwrap().theme;
            assert_ne!(layer.colors.primary, plain.colors.primary, "{}", look.id);
            assert_eq!(layer.shape.large, plain.shape.large, "{}", look.id);
            assert_eq!(layer.dock.item_size, plain.dock.item_size, "{}", look.id);
        }
    }
}
