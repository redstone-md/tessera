// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `mood-board`: pictures of a folder as a collage of columns,
//! the first picture the largest. A click lays out the next ones.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ObjectFit, ParentElement, Render,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img,
};

use super::album::{Album, empty};
use crate::icons::prepared;
use crate::pictures::Pictures;
use crate::theme::Theme;

/// The most pixels a picture of the board has on a side.
const PICTURE: u32 = 640;

pub(super) struct MoodBoard {
    album: Album,
    pictures: Pictures,
}

impl MoodBoard {
    pub(super) fn new(album: Album, cx: &mut Context<Self>) -> Self {
        album.read(|this: &mut Self| &mut this.album, cx);
        Self {
            album,
            pictures: Pictures::new(|_, image| prepared(image, PICTURE)),
        }
    }
}

impl Render for MoodBoard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let frame = div().id("mood-board").size_full();
        if self.album.is_empty() {
            return frame.child(empty(cx));
        }
        let shown = self.album.shown();
        self.pictures.keep(&shown, cx);
        let mut cells: Vec<AnyElement> = { shown.iter() }
            .map(|path| {
                let picture = self
                    .pictures
                    .picture(path, |this: &mut Self| &mut this.pictures, cx);
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .relative()
                    .rounded(theme.in_card_radius())
                    .bg(theme.colors.surface_container_highest)
                    .children(picture.map(|picture| {
                        // Out of the layout, or its size would be the cell's.
                        img(picture)
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .rounded(theme.in_card_radius())
                            .object_fit(ObjectFit::Cover)
                    }))
                    .into_any_element()
            })
            .collect();
        let rest = cells.split_off(cells.len().min(1));
        // The others stand in columns of two.
        let mut columns = vec![cells];
        let mut rest = rest.into_iter().peekable();
        while rest.peek().is_some() {
            columns.push(rest.by_ref().take(2).collect());
        }
        frame
            .flex()
            .gap(theme.spacing.small)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.album.next();
                cx.notify();
            }))
            .children(columns.into_iter().map(|cells| {
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.small)
                    .children(cells)
            }))
    }
}
