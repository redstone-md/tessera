// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `games`: the covers of the games played last. A click on one
//! starts it.

use gpui::{
    Context, InteractiveElement, IntoElement, ObjectFit, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img, px,
};

use super::{Library, UPRIGHT, play};
use crate::pictures::Pictures;
use crate::theme::Theme;
use crate::ui::{InstantStates, tooltip};

/// How wide a cover is.
const WIDE: f32 = 84.;

pub(super) struct Shelf {
    library: Library,
    count: usize,
}

fn library_of(this: &mut Shelf) -> &mut Library {
    &mut this.library
}

fn covers_of(this: &mut Shelf) -> &mut Pictures {
    &mut this.library.covers
}

impl Shelf {
    pub(super) fn new(count: usize, except: Vec<String>, cx: &mut Context<Self>) -> Self {
        Self {
            library: Library::read(except, library_of, cx),
            count,
        }
    }
}

impl Render for Shelf {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let games = self.library.games.clone().unwrap_or_default();
        let covers: Vec<_> = { games.into_iter().take(self.count).enumerate() }
            .map(|(index, game)| {
                let cover = self.library.cover(&game, covers_of, cx);
                let ground = theme.colors.surface_container_highest;
                let name = SharedString::from(game.name.clone());
                // A game without a picture is told by its name.
                let named = cover.is_none().then(|| {
                    div()
                        .p(theme.spacing.small)
                        .text_size(theme.typography.label_medium())
                        .child(name.clone())
                });
                div()
                    .id(("game", index))
                    .w(px(WIDE))
                    .h(px(WIDE * UPRIGHT))
                    .flex_none()
                    .overflow_hidden()
                    .rounded(theme.shape.medium)
                    .bg(ground)
                    .instant_states(ground, theme.colors.on_surface)
                    .tooltip(tooltip(name))
                    .on_click(move |_, _, cx| play(&game, cx))
                    .children(cover.map(|cover| {
                        let cover = img(cover).size_full().object_fit(ObjectFit::Cover);
                        cover.rounded(theme.shape.medium)
                    }))
                    .children(named)
            })
            .collect();
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(theme.spacing.medium)
            .children(covers)
            .children(self.library.nothing(&theme, cx))
    }
}
