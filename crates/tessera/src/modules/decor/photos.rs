// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `photos`: pictures of a folder as instant photographs that
//! lie over each other. A click lays out the next ones.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement,
    Styled, Window, div, img, px, relative,
};

use super::album::{Album, empty};
use super::polaroid::polaroid;
use crate::pictures::Pictures;

/// How much of a photograph the next one covers.
const OVERLAP: f32 = 0.24;

pub(super) struct Photos {
    album: Album,
    pictures: Pictures,
}

impl Photos {
    pub(super) fn new(album: Album, cx: &mut Context<Self>) -> Self {
        album.read(|this: &mut Self| &mut this.album, cx);
        Self {
            album,
            pictures: Pictures::new(polaroid),
        }
    }
}

impl Render for Photos {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = div().id("photos").size_full();
        if self.album.is_empty() {
            return frame.child(empty(cx));
        }
        let shown = self.album.shown();
        self.pictures.keep(&shown, cx);
        // Each photograph takes this share of the width of the card.
        let share = 1. / (1. + (shown.len().max(1) - 1) as f32 * (1. - OVERLAP));
        let photos: Vec<_> = { shown.iter().enumerate() }
            .filter_map(|(index, path)| {
                let picture =
                    self.pictures
                        .picture(path, |this: &mut Self| &mut this.pictures, cx)?;
                let lower = if index % 2 == 1 { px(10.) } else { px(0.) };
                Some(
                    img(picture)
                        .absolute()
                        .top(lower)
                        .left(relative(index as f32 * share * (1. - OVERLAP)))
                        .w(relative(share))
                        .h_full(),
                )
            })
            .collect();
        frame
            .relative()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.album.next();
                cx.notify();
            }))
            .children(photos)
    }
}
