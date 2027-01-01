// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the pill shows for a moment when something changes: another
//! piece, the volume, the power source.

use std::time::Duration;

use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, div, px, relative};

use crate::theme::Theme;
use crate::ui::{icon, one_line};

/// How long the pill shows a level that changed, and how long what takes
/// reading.
const GLANCE: Duration = Duration::from_millis(1600);
const READ: Duration = Duration::from_millis(3200);

/// How high the line of a level is.
const LINE: f32 = 6.;

/// Something that changed.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// The piece that plays; the pill knows which.
    Track,
    /// A level from 0 to 1, as of the volume.
    Level {
        glyph: &'static str,
        share: f32,
        /// Whether it is switched off, as a muted output.
        dimmed: bool,
    },
    /// A few words.
    Words {
        glyph: &'static str,
        text: SharedString,
    },
}

impl News {
    /// How large the pill is while it shows this.
    pub(super) fn size(&self) -> (f32, f32) {
        match self {
            Self::Track => (330., 60.),
            Self::Level { .. } => (260., 36.),
            Self::Words { .. } => (250., 36.),
        }
    }

    pub(super) fn stay(&self) -> Duration {
        match self {
            Self::Level { .. } => GLANCE,
            Self::Track | Self::Words { .. } => READ,
        }
    }

    /// Its look; none for a piece, which the pill draws with its picture.
    pub(super) fn element(&self, theme: &Theme) -> Option<AnyElement> {
        let colors = theme.colors;
        let row = div()
            .size_full()
            .flex()
            .items_center()
            .gap(theme.spacing.medium);
        let row = match self {
            Self::Track => return None,
            Self::Level {
                glyph,
                share,
                dimmed,
            } => {
                let share = share.clamp(0., 1.);
                let color = match dimmed {
                    true => colors.on_surface_variant,
                    false => colors.on_surface,
                };
                let line = div()
                    .flex_1()
                    .h(px(LINE))
                    .rounded(px(LINE / 2.))
                    .overflow_hidden()
                    .bg(colors.surface_container_highest)
                    .child(div().h_full().w(relative(share)).bg(color));
                row.text_color(color)
                    .child(icon(theme, *glyph))
                    .child(line)
                    .child(
                        div()
                            .w(px(28.))
                            .text_right()
                            .child(format!("{:.0}", share * 100.)),
                    )
            }
            Self::Words { glyph, text } => row
                .child(icon(theme, *glyph).text_color(colors.primary))
                .child(div().flex_1().min_w_0().child(one_line(text.clone()))),
        };
        Some(row.into_any_element())
    }
}
