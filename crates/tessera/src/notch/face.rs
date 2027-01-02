// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the small pill shows, and how wide that is: the readings at its
//! sides, what plays and what goes on between them.

use gpui::{
    AnyElement, Entity, IntoElement, ObjectFit, ParentElement, Pixels, SharedString, Styled,
    StyledImage, Window, div, img, px,
};

use super::IDLE_WIDTH;
use super::eyes::{self, Eyes};
use super::loudness::Loudness;
use super::readings::Shown;
use crate::icons::Icon;
use crate::modules::media::ICON_NOTE;
use crate::theme::Theme;
use crate::ui::{icon, one_line, text_width};

const ICON_MICROPHONE: &str = "\u{e720}";

/// The room at the ends of the pill, and between two things in it.
pub(super) const PADDING: f32 = 12.;
const GAP: f32 = 8.;

/// The sides of the picture and of a glyph, and how wide the bars are.
const COVER: f32 = 20.;
const GLYPH: f32 = 16.;
const BARS: f32 = 23.;

/// The room of the title, and what stays black between the picture and the
/// bars without one.
const TITLE: f32 = 150.;
const BLACK: f32 = 70.;

/// How much wider the strong letters drawn are than the plain ones that
/// are measured.
const STRONGER: f32 = 1.08;
/// The steps the width goes by, so that a number that changes does not
/// have the pill waver.
const STEP: f32 = 6.;

/// What is to be shown.
pub(super) struct Face {
    pub left: Vec<Shown>,
    pub right: Vec<Shown>,
    /// The picture and the title of what plays.
    pub music: Option<(Icon, SharedString)>,
    /// Whether the title is shown.
    pub titled: bool,
    pub bars: Option<Entity<Loudness>>,
    /// What is left of a timer.
    pub timer: Option<SharedString>,
    /// Whether a program uses the microphone.
    pub call: bool,
    /// The eyes, for a pill with nothing else; they stand before the time.
    pub eyes: Option<Entity<Eyes>>,
    /// The time, for a pill with nothing else.
    pub time: SharedString,
}

impl Face {
    fn is_bare(&self) -> bool {
        self.left.is_empty() && self.right.is_empty() && self.music.is_none()
    }

    /// How wide the pill is to be to show all of it.
    pub(super) fn width(&self, theme: &Theme, window: &Window) -> f32 {
        let size = theme.typography.label_medium();
        let wide = |text: &SharedString| {
            f32::from(text_width(text, theme.typography.family, size, window)) * STRONGER
        };
        let reading =
            |shown: &Shown| shown.glyph.map_or(0., |_| GLYPH + GAP / 2.) + wide(&shown.text);
        let mut parts: Vec<f32> = { self.left.iter().chain(&self.right) }
            .map(reading)
            .collect();
        if self.music.is_some() {
            parts.extend([COVER, if self.titled { TITLE } else { BLACK }]);
            parts.extend(self.bars.as_ref().map(|_| BARS));
        } else if self.is_bare() {
            parts.push(wide(&self.time));
            parts.extend(self.eyes.as_ref().map(|_| eyes::WIDTH));
        } else {
            parts.push(BLACK / 2.);
        }
        parts.extend(self.timer.as_ref().map(wide));
        parts.extend(self.call.then_some(GLYPH));
        let gaps = GAP * parts.len().saturating_sub(1) as f32;
        let width = parts.iter().sum::<f32>() + gaps + PADDING * 2.;
        ((width / STEP).ceil() * STEP).max(IDLE_WIDTH)
    }

    pub(super) fn element(self, theme: &Theme) -> AnyElement {
        let colors = theme.colors;
        let bare = self.is_bare();
        let side = |shown: Vec<Shown>| {
            { shown.into_iter() }
                .map(|shown| {
                    let glyph = shown
                        .glyph
                        .map(|glyph| icon(theme, glyph).text_size(px(GLYPH)));
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(GAP / 2.))
                        .children(glyph)
                        .child(shown.text)
                })
                .collect::<Vec<_>>()
        };
        let call = { self.call }.then(|| icon(theme, ICON_MICROPHONE).text_color(colors.error));
        let plays = self.music.is_some();
        let titled = self.titled;
        let music = self.music.map(|(cover, title)| {
            let title = titled.then(|| one_line(title));
            let middle = div().flex_1().min_w_0().children(title);
            [
                picture(theme, cover, px(COVER), px(5.)),
                middle.into_any_element(),
            ]
        });
        // A bare pill has its time in the middle; one with sides is black
        // between them.
        let middle = (!plays).then(|| {
            let middle = div().flex_1().text_center();
            middle.children(bare.then_some(self.time))
        });
        let timer = { self.timer }.map(|left| {
            let timer = div().flex_none().text_color(colors.primary);
            timer.child(left)
        });
        div()
            .size_full()
            .px(px(PADDING))
            .flex()
            .items_center()
            .gap(px(GAP))
            .children(call)
            .children(side(self.left))
            .children(music.into_iter().flatten())
            .children(self.eyes.filter(|_| bare))
            .children(middle)
            .children(timer)
            .children(self.bars.filter(|_| plays))
            .children(side(self.right))
            .into_any_element()
    }
}

/// The picture of what plays, or a note where it has none.
pub(super) fn picture(theme: &Theme, cover: Icon, side: Pixels, radius: Pixels) -> AnyElement {
    match cover {
        Some(cover) => img(cover)
            .size(side)
            .flex_none()
            .rounded(radius)
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => div()
            .size(side)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius)
            .bg(theme.colors.surface_container_highest)
            .child(icon(theme, ICON_NOTE))
            .into_any_element(),
    }
}
