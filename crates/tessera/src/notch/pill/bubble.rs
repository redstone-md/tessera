// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The circle beside the pill: the picture of what plays, while the pill
//! itself shows what is left of a timer.

use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::Pill;
use crate::notch::HEIGHT;
use crate::notch::config::Beside;
use crate::notch::face::picture;
use crate::notch::form::Form;
use crate::notch::gestures::Order;
use crate::theme::Theme;

/// How far it stands from the pill, and the room its springs go over by.
const GAP: f32 = 6.;
const OVER: f32 = 8.;
const COVER: f32 = 22.;

impl Pill {
    /// Whether what plays is in the circle rather than in the pill.
    pub(super) fn is_split(&self, cx: &App) -> bool {
        self.config.bubble
            && self.playing
            && matches!(self.form, Form::Small)
            && self.timer.read(cx).left().is_some()
    }

    /// The room the window needs for the circle, on both sides, as the
    /// pill stays in the middle.
    pub(super) fn bubble_room(&self) -> f32 {
        let gone = self.bubble.is_settled() && self.bubble.target() == 0.;
        if gone { 0. } else { (HEIGHT + GAP + OVER) * 2. }
    }

    /// The circle beside a pill that is `width` wide and `gap` from the
    /// edge: it comes out from behind it.
    pub(super) fn bubble(
        &mut self,
        (width, gap): (f32, f32),
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let split = self.is_split(cx);
        self.bubble.animate_to(if split { 1. } else { 0. });
        let out = self.bubble.value(window);
        if out <= 0.01 && !split {
            return None;
        }
        let middle = f32::from(window.viewport_size().width) / 2.;
        let way = (HEIGHT + GAP) * out;
        let left = match self.config.bubble_side {
            Beside::Right => middle + width / 2. - HEIGHT + way,
            Beside::Left => middle - width / 2. - way,
        };
        let cover = self.player.read(cx).cover.clone();
        let circle = div()
            .id("notch-bubble")
            .absolute()
            .top(px(gap))
            .left(px(left))
            .size(px(HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme.colors.surface_container)
            .opacity(out.clamp(0., 1.))
            .cursor_pointer()
            .on_click(|_, _, cx| Order::of("notch music").run(cx))
            .child(picture(theme, cover, px(COVER), px(COVER / 2.)));
        Some(circle.into_any_element())
    }
}
