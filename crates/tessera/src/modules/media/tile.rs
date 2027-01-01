// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `media-tile`: what plays in a square of the control center,
//! with its picture, its names and three buttons.

use gpui::{
    AnyElement, Context, Entity, IntoElement, ObjectFit, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, StyledImage, Subscription, Window, div, img, px,
};

use super::{ICON_NEXT, ICON_NOTE, ICON_PAUSE, ICON_PLAY, ICON_PREVIOUS, Player};
use crate::i18n::Language;
use crate::platform::MediaCommand;
use crate::theme::Theme;
use crate::ui::{STRONG, icon, one_line, round_button};

/// The side of the picture.
const COVER: Pixels = px(42.);

pub(super) struct MediaTile {
    player: Entity<Player>,
    _changes: Subscription,
}

impl MediaTile {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let player = Player::shared(cx);
        Self {
            _changes: cx.observe(&player, |_, _, cx| cx.notify()),
            player,
        }
    }

    fn picture(&self, theme: &Theme, cx: &Context<Self>) -> AnyElement {
        let radius = theme.shape.small;
        let frame = div()
            .size(COVER)
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius)
            .bg(theme.colors.on_surface.opacity(0.08));
        match self.player.read(cx).cover.clone() {
            Some(cover) => frame.child(
                img(cover)
                    .size_full()
                    .rounded(radius)
                    .object_fit(ObjectFit::Cover),
            ),
            None => frame.child(icon(theme, ICON_NOTE)),
        }
        .into_any_element()
    }
}

impl Render for MediaTile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let now = self.player.read(cx).now.clone();
        let (title, artist) = match &now {
            Some(now) if now.title.is_empty() => (language.say("Unnamed").to_owned(), ""),
            Some(now) => (now.title.clone(), now.artist.as_str()),
            None => (language.say("Nothing is playing").to_owned(), ""),
        };
        let plays = now.as_ref().is_some_and(|now| now.playing);
        let can = |able: fn(&crate::platform::NowPlaying) -> bool| now.as_ref().is_some_and(able);
        let buttons = [
            (
                ICON_PREVIOUS,
                MediaCommand::Previous,
                can(|now| now.can_previous),
            ),
            (
                if plays { ICON_PAUSE } else { ICON_PLAY },
                MediaCommand::Toggle,
                can(|now| now.can_toggle),
            ),
            (ICON_NEXT, MediaCommand::Next, can(|now| now.can_next)),
        ];
        let buttons = { buttons.into_iter().enumerate() }.map(|(index, (glyph, command, can))| {
            let color = match can {
                true => theme.colors.on_surface,
                false => theme.colors.on_surface.opacity(crate::ui::DISABLED_OPACITY),
            };
            let button = round_button(("media-tile", index), &theme, glyph, color);
            match can {
                true => button.on_click(cx.listener(move |this, _, _, cx| {
                    this.player
                        .update(cx, |player, cx| player.send(command, cx));
                })),
                false => button,
            }
        });
        div()
            .size_full()
            .py(theme.spacing.small)
            .flex()
            .flex_col()
            .gap(theme.spacing.tiny)
            .child(self.picture(&theme, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(STRONG).child(one_line(title)))
                    .child(
                        div()
                            .text_size(theme.typography.label_medium())
                            .text_color(theme.colors.on_surface_variant)
                            .child(one_line(artist.to_owned())),
                    ),
            )
            .child(div().flex().justify_between().children(buttons))
    }
}
