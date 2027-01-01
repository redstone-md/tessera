// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The form the pill has now and how it goes from one to the next: small,
//! with news for a moment, or grown into its card.

use gpui::{App, Entity, Window};

use super::card::Card;
use super::news::News;
use crate::motion::Spring;
use crate::theme::Motion;

/// How much larger than its two sizes the window is while the pill goes
/// from one to the other: its springs go a little over.
const ROOM: f32 = 14.;

/// The roundest the corners get.
const MOST_RADIUS: f32 = 30.;

/// What the pill is now.
pub(super) enum Form {
    Small,
    News(News),
    Card(Entity<Card>),
}

impl Form {
    /// Whether both look alike, so that going from one to the other fades
    /// nothing.
    fn is_like(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Small, Self::Small) | (Self::Card(_), Self::Card(_)) => true,
            (Self::News(one), Self::News(other)) => {
                std::mem::discriminant(one) == std::mem::discriminant(other)
            }
            _ => false,
        }
    }

    /// How large the pill is in this form; `small` is its size at rest.
    pub(super) fn size(&self, small: (f32, f32), cx: &App) -> (f32, f32) {
        match self {
            Self::Small => small,
            Self::News(news) => news.size(),
            Self::Card(card) => card.read(cx).size(cx),
        }
    }
}

/// The springs of the pill, and the room its window has.
pub(super) struct Morph {
    width: Spring,
    height: Spring,
    /// How far the pill is from the edge of the display.
    gap: Spring,
    /// How round its upper corners are, as a share of the lower ones.
    top: Spring,
    /// How much of what is in the pill is seen.
    seen: Spring,
    /// The width and the height of the window, in logical pixels.
    placed: (f32, f32),
}

/// The pill as it is drawn in one frame.
pub(super) struct Drawn {
    pub width: f32,
    pub height: f32,
    pub gap: f32,
    /// The radius of the upper corners and of the lower ones.
    pub radii: (f32, f32),
    pub seen: f32,
}

impl Morph {
    pub(super) fn new(motion: &Motion, (width, height): (f32, f32), gap: f32) -> Self {
        Self {
            width: Spring::new(motion.spatial, width),
            height: Spring::new(motion.spatial, height),
            gap: Spring::new(motion.spatial, gap),
            top: Spring::new(motion.spatial, if gap > 0. { 1. } else { 0. }),
            seen: Spring::new(motion.effects, 1.),
            placed: (width, height + gap),
        }
    }

    pub(super) fn width(&self) -> f32 {
        self.width.target()
    }

    pub(super) fn placed(&self) -> (f32, f32) {
        self.placed
    }

    /// Goes from one form to the next, what is in it fading in where the
    /// two differ.
    pub(super) fn change(&mut self, from: &Form, to: &Form) {
        if !from.is_like(to) {
            self.seen.jump_to(0.);
            self.seen.animate_to(1.);
        }
    }

    /// Goes on toward the size `(width, height)`, `gap` from the edge.
    pub(super) fn draw(&mut self, (width, height): (f32, f32), gap: f32, window: &Window) -> Drawn {
        self.width.animate_to(width);
        self.height.animate_to(height);
        self.gap.animate_to(gap);
        self.top.animate_to(if gap > 0. { 1. } else { 0. });
        let height = self.height.value(window).max(1.);
        let radius = (height / 2.).min(MOST_RADIUS);
        Drawn {
            width: self.width.value(window).max(1.),
            height,
            gap: self.gap.value(window).max(0.),
            radii: (radius * self.top.value(window).clamp(0., 1.), radius),
            seen: self.seen.value(window).clamp(0., 1.),
        }
    }

    /// The room the window needs now, where it has another: enough for the
    /// larger of both sizes on the way, and what the pill takes at rest.
    pub(super) fn fit(&mut self) -> Option<(f32, f32)> {
        let target = (
            self.width.target(),
            self.height.target() + self.gap.target(),
        );
        let settled = self.width.is_settled() && self.height.is_settled() && self.gap.is_settled();
        let needed = match settled {
            true => target,
            false => (
                self.placed.0.max(target.0 + ROOM),
                self.placed.1.max(target.1 + ROOM),
            ),
        };
        if needed == self.placed {
            return None;
        }
        self.placed = needed;
        Some(needed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    #[test]
    fn the_window_has_room_on_the_way_and_no_more_at_rest() {
        let mut morph = Morph::new(&Theme::default().motion, (120., 32.), 8.);
        assert_eq!(morph.fit(), None);
        morph.width.animate_to(372.);
        assert_eq!(morph.fit(), Some((372. + ROOM, 40. + ROOM)));
        assert_eq!(morph.fit(), None);
        morph.width.jump_to(372.);
        assert_eq!(morph.fit(), Some((372., 40.)));
    }
}
