// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `now-playing`: a large picture of what plays beside its
//! controls. With `lyrics = true` a button has the words of the song shown
//! under them.

use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, ObjectFit, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, StyledImage, Subscription, Window, div, img, px,
};

use super::lyrics::Lyrics;
use super::{Controls, ICON_NOTE, Player};
use crate::i18n::Language;
use crate::theme::Theme;
use crate::ui::{chip, icon};

/// The side of the picture.
const COVER: Pixels = px(120.);

pub(super) struct NowPlayingCard {
    player: Entity<Player>,
    controls: Entity<Controls>,
    /// Whether the words of a song can be asked for.
    offers_lyrics: bool,
    lyrics: Option<Entity<Lyrics>>,
    _changes: Subscription,
}

impl NowPlayingCard {
    pub(super) fn new(offers_lyrics: bool, cx: &mut Context<Self>) -> Self {
        let player = Player::shared(cx);
        Self {
            controls: cx.new(|cx| Controls::new(player.clone(), false, cx)),
            _changes: cx.observe(&player, |this: &mut Self, player, cx| {
                let now = player.read(cx).now.clone();
                if let Some(lyrics) = &this.lyrics {
                    lyrics.update(cx, |lyrics, cx| lyrics.follow(now.as_ref(), cx));
                }
                cx.notify();
            }),
            player,
            offers_lyrics,
            lyrics: None,
        }
    }

    fn toggle_lyrics(&mut self, cx: &mut Context<Self>) {
        self.lyrics = match self.lyrics.take() {
            Some(_) => None,
            None => {
                let now = self.player.read(cx).now.clone();
                Some(cx.new(|cx| Lyrics::of(now.as_ref(), cx)))
            }
        };
        cx.notify();
    }

    fn picture(&self, theme: &Theme, cx: &Context<Self>) -> AnyElement {
        let frame = div()
            .size(COVER)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.in_card_radius())
            .bg(theme.colors.surface_container_highest)
            .text_color(theme.colors.on_surface_variant);
        match self.player.read(cx).cover.clone() {
            Some(cover) => frame.child(
                img(cover)
                    .size_full()
                    .rounded(theme.in_card_radius())
                    .object_fit(ObjectFit::Cover),
            ),
            None => frame.child(icon(theme, ICON_NOTE)),
        }
        .into_any_element()
    }
}

impl Render for NowPlayingCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let plays = self.player.read(cx).now.is_some();
        let button = (self.offers_lyrics && plays).then(|| {
            let text = Language::of(cx).say("Lyrics");
            chip("lyrics", &theme, text, self.lyrics.is_some())
                .on_click(cx.listener(|this, _, _, cx| this.toggle_lyrics(cx)))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .gap(theme.spacing.medium)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.medium)
                    .child(self.picture(&theme, cx))
                    .child(div().flex_1().min_w_0().child(self.controls.clone())),
            )
            .children(self.lyrics.clone())
            .children(button.map(|button| div().flex().justify_center().child(button)))
    }
}
