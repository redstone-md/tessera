// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A cat of dots that lives on the dock: it sits, blinks, sleeps, strolls
//! along the dock, and is glad of a click. It sits over what the bars leave
//! of the primary display, in a small window of its own that takes no
//! keys, and goes below an application that fills the display.

mod frames;
mod life;
mod view;

use gpui::{App, Global, WindowHandle};
use serde::Deserialize;

use view::CatView;

use crate::config::edit::ConfigFile;
use crate::shell::Shell;

/// How large a dot of the cat is, in logical pixels, and what it may be.
const SIZE: u32 = 3;
const SIZES: std::ops::RangeInclusive<u32> = 2..=6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fur {
    #[default]
    Ginger,
    Gray,
    Black,
    White,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CatConfig {
    pub enabled: bool,
    fur: Fur,
    /// The side of one of its dots, in logical pixels.
    size: Option<u32>,
    /// Whether it stays where it is.
    still: bool,
}

impl CatConfig {
    fn size(&self) -> f32 {
        self.size
            .unwrap_or(SIZE)
            .clamp(*SIZES.start(), *SIZES.end()) as f32
    }
}

/// The cat that is there, and what the configuration says of it.
#[derive(Default)]
pub struct Cat {
    config: CatConfig,
    open: Option<WindowHandle<CatView>>,
    /// Whether it was called to eat and is not there yet.
    hungry: bool,
}

impl Global for Cat {}

impl Cat {
    /// Takes over what the configuration says; a cat that is to be as it
    /// was goes on with what it does.
    pub fn configure(config: &CatConfig, cx: &mut App) {
        let this = cx.default_global::<Self>();
        if this.config != *config {
            this.config = *config;
            Self::arrange(cx);
        }
    }

    /// Gives the cat something to eat; one that is switched off is switched
    /// on, and comes for it.
    pub fn feed(cx: &mut App) {
        let this = cx.default_global::<Self>();
        if let Some(open) = this.open {
            open.update(cx, |cat, _, cx| cat.feed(cx)).ok();
            return;
        }
        this.hungry = true;
        let change = |file: &mut ConfigFile| match file.set_in("cat", "enabled", Some(true.into()))
        {
            true => Ok(()),
            false => Err("the configuration has no place for it".to_owned()),
        };
        match ConfigFile::change(change) {
            Ok(()) => cx.defer(Shell::config_changed),
            Err(error) => report!("the cat was not called: {error}"),
        }
    }

    /// Has the cat come anew where there is to be one.
    pub fn arrange(cx: &mut App) {
        let this = cx.default_global::<Self>();
        let (config, old) = (this.config, this.open.take());
        if config.enabled {
            match CatView::open(config, cx) {
                Ok(open) => {
                    let this = cx.global_mut::<Self>();
                    this.open = Some(open);
                    if std::mem::take(&mut this.hungry) {
                        Self::feed(cx);
                    }
                }
                Err(error) => report!("the cat did not come: {error:#}"),
            }
        }
        if let Some(old) = old {
            old.update(cx, |_, window, _| window.remove_window()).ok();
        }
    }
}
