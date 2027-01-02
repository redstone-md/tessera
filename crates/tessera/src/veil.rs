// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Veils: windows that cover a whole display while something on it is
//! chosen with the pointer, as a window to end or a color to copy.

use gpui::{App, Bounds, Context, Render, WindowHandle, point, px, size};

use crate::platform::{Display, NativeSurface, ScreenRect};
use crate::popup::open_floating;
use crate::snap::anchor_at;

/// Opens a veil over all of `display`, which takes the keyboard where
/// `keyboard`; `build` makes its root view.
pub fn open_veil<V: Render>(
    display: Display,
    keyboard: bool,
    cx: &mut App,
    build: impl FnOnce(&mut Context<V>) -> V + 'static,
) -> anyhow::Result<WindowHandle<V>> {
    let frame = display.frame;
    let scale = display.scale.max(0.1);
    let rough = Bounds {
        origin: point(px(frame.left as f32 / scale), px(frame.top as f32 / scale)),
        size: size(
            px((frame.right - frame.left) as f32 / scale),
            px((frame.bottom - frame.top) as f32 / scale),
        ),
    };
    let display_id = anchor_at(&display, (frame.left, frame.top), cx).display_id;
    open_floating(rough, display_id, keyboard, cx, move |window, cx| {
        match NativeSurface::of(window) {
            // The window takes its place only while nothing of the user
            // interface is being worked on, as it is right after this.
            Ok(native) => cx
                .spawn(async move |_, _| {
                    if let Err(error) = settle(native, frame, keyboard) {
                        report!("a veil is not where it belongs: {error:#}");
                    }
                })
                .detach(),
            Err(error) => report!("a veil is not where it belongs: {error:#}"),
        }
        build(cx)
    })
}

/// Gives the veil `native` its styles, places it over `frame` and shows
/// it, taking the keyboard where `keyboard`. Every veil can take the
/// keyboard, as the one that is clicked may ask for it.
fn settle(native: NativeSurface, frame: ScreenRect, keyboard: bool) -> anyhow::Result<()> {
    native.adopt_as_popup()?;
    native.place(frame)?;
    native.reveal(false);
    if keyboard {
        native.take_keyboard();
    }
    Ok(())
}
