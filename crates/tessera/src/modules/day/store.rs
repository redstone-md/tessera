// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The one copy of what the user keeps about the days, which every widget
//! of it shows and changes, and its file.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Mutex;

use gpui::{App, AppContext, Context, Entity, Global, Subscription};

use super::file::DayFile;
use crate::config::config_dir;

const FILE: &str = "day.toml";

pub struct Day {
    file: DayFile,
    /// Whether the file may be written: not over one that could not be
    /// read, which the user may still mend.
    writable: bool,
    /// Counts the writes asked for, as they may overtake each other.
    generation: u64,
}

struct SharedDay(Entity<Day>);

impl Global for SharedDay {}

fn path() -> Option<PathBuf> {
    Some(config_dir()?.join(FILE))
}

/// What the file holds, and whether it may be written.
fn read() -> (DayFile, bool) {
    let Some(path) = path() else {
        return (DayFile::default(), false);
    };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return (DayFile::default(), true),
        Err(error) => {
            report!("{}: {error}", path.display());
            return (DayFile::default(), false);
        }
    };
    match toml::from_str(&text) {
        Ok(file) => (file, true),
        Err(error) => {
            report!("{} is left as it is: {error}", path.display());
            (DayFile::default(), false)
        }
    }
}

/// Writes `file` unless one given later was written already.
fn write(file: &DayFile, generation: u64) -> Result<(), String> {
    static WRITTEN: Mutex<u64> = Mutex::new(0);
    let mut written = { WRITTEN.lock() }.unwrap_or_else(|poisoned| poisoned.into_inner());
    if generation <= *written {
        return Ok(());
    }
    let path = path().ok_or("there is no configuration directory")?;
    let text = toml::to_string(file).map_err(|error| error.to_string())?;
    // Written beside it first, so that a crash never leaves half a file.
    let fresh = path.with_extension("toml.new");
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&fresh, text))
        .and_then(|()| fs::rename(&fresh, &path))
        .map_err(|error| format!("{} was not written: {error}", path.display()))?;
    *written = generation;
    Ok(())
}

impl Day {
    /// The one copy, read when the first widget asks for it.
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<SharedDay>() {
            return shared.0.clone();
        }
        let (file, writable) = read();
        let day = cx.new(|_| Self {
            file,
            writable,
            generation: 0,
        });
        cx.set_global(SharedDay(day.clone()));
        day
    }

    /// Has the view `cx` makes drawn again after every change.
    pub fn follow<V: 'static>(cx: &mut Context<V>) -> Subscription {
        let day = Self::shared(cx);
        cx.observe(&day, |_, _, cx| cx.notify())
    }

    /// What is kept now.
    pub fn now(cx: &mut App) -> DayFile {
        Self::shared(cx).read(cx).file.clone()
    }

    /// Makes `change` and writes the file where it changed something.
    pub fn change(cx: &mut App, change: impl FnOnce(&mut DayFile)) {
        Self::shared(cx).update(cx, |day, cx| {
            let before = day.file.clone();
            change(&mut day.file);
            if day.file == before {
                return;
            }
            cx.notify();
            if !day.writable {
                report!("{FILE} could not be read, so the change is not written to it");
                return;
            }
            day.generation += 1;
            let (file, generation) = (day.file.clone(), day.generation);
            cx.background_executor()
                .spawn(async move {
                    if let Err(error) = write(&file, generation) {
                        report!("{error}");
                    }
                })
                .detach();
        });
    }
}
