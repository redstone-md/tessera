// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The line that shows how far the piece is and lets it be set.

use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, StatefulInteractiveElement, Styled, canvas, div, px, relative,
};

use super::{Card, LINE_ROOM};
use crate::modules::media::clock_time;
use crate::platform::{MediaCommand, Position};
use crate::theme::Theme;

/// How thick the line is, and while it is held.
const LINE: f32 = 6.;
const HELD: f32 = 10.;

/// The share of a line at `line` that lies under `x`.
pub(super) fn share_at(x: Pixels, line: Bounds<Pixels>) -> f32 {
    if line.size.width <= px(0.) {
        return 0.;
    }
    ((x - line.origin.x) / line.size.width).clamp(0., 1.)
}

impl Card {
    /// Whether the line is held, so that the card must stay.
    pub(in crate::notch) fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// Lets go of the line: the piece goes on from where it was held.
    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(share) = self.held.take() else {
            return;
        };
        let position = self
            .player
            .read(cx)
            .now
            .as_ref()
            .and_then(|now| now.position);
        if let Some(position) = position {
            let to = (share * position.length as f32).round() as u32;
            self.send(MediaCommand::Seek(to), cx);
        }
        cx.notify();
    }

    /// The line, with the time that passed and the time that is left.
    pub(super) fn timeline(
        &self,
        position: Position,
        seeks: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let length = position.length.max(1);
        let share = { self.held }.unwrap_or(position.elapsed as f32 / length as f32);
        let share = share.clamp(0., 1.);
        let elapsed = (share * length as f32).round() as u32;
        let thick = if self.held.is_some() { HELD } else { LINE };
        let drawn = self.line.clone();
        let line = div()
            .w_full()
            .h(px(thick))
            .rounded(px(thick / 2.))
            .overflow_hidden()
            .bg(theme.colors.surface_container_highest)
            .child(
                div()
                    .h_full()
                    .w(relative(share))
                    .bg(theme.colors.on_surface),
            );
        let room = div()
            .id("notch-line")
            .relative()
            .h(px(18.))
            .flex()
            .items_center()
            .child(line)
            .child(
                canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            );
        let room = match seeks {
            true => room
                .cursor_pointer()
                // The press is for the line, not for the pill under it.
                .on_click(|_, _, cx| cx.stop_propagation())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.held = Some(share_at(event.position.x, this.line.get()));
                        cx.notify();
                    }),
                ),
            false => room,
        };
        let times = div()
            .flex()
            .justify_between()
            .text_size(theme.typography.label_small())
            .text_color(theme.colors.on_surface_variant)
            .child(clock_time(elapsed))
            .child(format!(
                "\u{2212}{}",
                clock_time(length - elapsed.min(length))
            ));
        div()
            .h(px(LINE_ROOM))
            .flex_none()
            .child(room)
            .child(times)
            .into_any_element()
    }
}
