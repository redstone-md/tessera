// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Menus: a short list of things to do with what was clicked, which opens
//! at the pointer or next to a surface and closes once one is chosen or the
//! user turns away. An entry can hold a further list, which opens beside it
//! once the pointer rests on it. The arrow keys, Enter, Escape and the
//! first letters of an entry work as in the menus of Windows and macOS.

mod entry;
mod keys;
mod place;
mod sheet;
mod view;

use std::time::{Duration, Instant};

use gpui::{App, Global, WindowHandle};

use crate::popup::PopupAnchor;
use crate::theme::Theme;
pub use entry::{MenuEntry, grouped};
use sheet::Sheet;
use view::{MenuView, Stand};

/// The open menu.
#[derive(Default)]
pub struct Menus {
    open: Option<WindowHandle<MenuView>>,
    /// Counts the menus opened, so that what reacts to a click can tell
    /// that something else opened one for it.
    opened: u64,
    /// When the last one closed.
    closed: Option<Instant>,
}

impl Global for Menus {}

impl Menus {
    /// Opens a menu of `entries` at `anchor`; any other menu closes. A menu
    /// without entries does not open.
    pub fn open(entries: Vec<MenuEntry>, anchor: PopupAnchor, cx: &mut App) {
        Self::close(cx);
        let entries = entry::shown(entries);
        if entries.is_empty() {
            return;
        }
        cx.global_mut::<Self>().opened += 1;
        let sheet = Sheet::of(cx.global::<Theme>(), &entries);
        let frame = place::at_anchor(&anchor, sheet.extent(&entries, cx));
        let opened = MenuView::open(entries, frame, Stand::Root(anchor), cx);
        match opened {
            Ok(window) => cx.global_mut::<Self>().open = Some(window),
            Err(error) => report!("a menu did not open: {error:#}"),
        }
    }

    /// Closes the open menu, if there is one.
    pub fn close(cx: &mut App) {
        if let Some(window) = cx.global_mut::<Self>().open.take() {
            // A menu that has closed by itself is gone, which is fine.
            window.update(cx, |view, _, cx| view.close(cx)).ok();
        }
    }

    /// Whether a menu is open and not on its way out.
    pub fn is_open(cx: &App) -> bool {
        let open = cx.try_global::<Self>().and_then(|menus| menus.open);
        open.is_some_and(|window| window.read(cx).is_ok_and(|view| !view.is_closing()))
    }

    /// Whether the last menu closed less than `time` ago.
    pub fn closed_within(time: Duration, cx: &App) -> bool {
        let closed = cx.try_global::<Self>().and_then(|menus| menus.closed);
        closed.is_some_and(|closed| closed.elapsed() < time)
    }

    /// A number that grows each time a menu opens.
    pub fn opened(cx: &App) -> u64 {
        cx.try_global::<Self>().map_or(0, |menus| menus.opened)
    }
}
