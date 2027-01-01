// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Clear glass: what stands on the desktop by itself, as the tiles of the
//! control center of macOS do. It lets through more of what is behind than
//! a panel, and takes the ink that is read there.

use gpui::{
    AnyElement, App, Div, Element, Hsla, IntoElement, ParentElement, Pixels, Styled, Window, black,
    white,
};

use super::{LIGHT, layer, light_behind, on_glass, rim_ring};
use crate::theme::Theme;
use crate::theme_scope::ThemeScope;
use crate::ui::outline_ring;

/// How strong a veil is over what is black and over what is white: that
/// of a dark theme, and that of a light one under white ink.
const DARK: [f32; 2] = [0.3, 0.72];
const SHADE: [f32; 2] = [0.08, 0.3];
/// How strong the white veil under black ink is at least.
const MILK: f32 = 0.42;
/// How light the ground of white ink is at most, and that of black ink at
/// least, for the ink to be read on it.
const WHITE_INK_ON: f32 = 0.44;
const BLACK_INK_ON: f32 = 0.5;

/// What lies between glass and what is behind it.
#[derive(Clone, Copy)]
pub(super) enum Veil {
    /// The same everywhere.
    Flat(Hsla),
    /// As strong as the ink on it needs over what is there.
    Ink { white: bool, dark_theme: bool },
}

impl Veil {
    /// The veil over something as light as `light`, from 0 to 1.
    pub(super) fn over(self, light: f32) -> Hsla {
        let light = light.clamp(0., 1.);
        let between = |[dark, bright]: [f32; 2]| dark + (bright - dark) * light;
        match self {
            Self::Flat(color) => color,
            Self::Ink { white: false, .. } => {
                let needed = (BLACK_INK_ON - light) / (1. - light).max(0.01);
                white().opacity(needed.max(MILK))
            }
            Self::Ink { dark_theme, .. } => {
                let needed = 1. - WHITE_INK_ON / light.max(0.01);
                let usual = between(if dark_theme { DARK } else { SHADE });
                black().opacity(needed.max(usual))
            }
        }
    }
}

/// The look of clear glass over what is behind a window.
pub struct Clear {
    /// The theme of what lies on the glass.
    pub theme: Theme,
    outer: Theme,
    veil: Veil,
}

impl Clear {
    /// For the glass of `theme` in the whole of `window`, so that all of it
    /// has the same ink.
    pub fn of(theme: &Theme, window: &Window, cx: &mut App) -> Self {
        let plain = Self {
            theme: theme.within_panel(),
            outer: *theme,
            veil: Veil::Flat(theme.colors.surface_container.opacity(theme.glass.opacity)),
        };
        let light = match theme.is_glass() {
            true => light_behind(window, cx),
            false => None,
        };
        let Some(light) = light else {
            return plain;
        };
        let dark_theme = theme.colors.surface_container.l <= 0.5;
        let white = dark_theme || light < LIGHT;
        let mut inner = theme.inked(white);
        // What is on keeps the color of the theme.
        inner.colors.primary = theme.colors.primary;
        Self {
            theme: inner,
            veil: Veil::Ink { white, dark_theme },
            ..plain
        }
    }

    /// `panel` on this glass, with corners of `radius`.
    pub fn on<P: ParentElement + Styled>(&self, panel: P, radius: Pixels) -> P {
        match self.outer.is_glass() {
            true => panel.child(layer(self.veil, radius)),
            false => on_glass(panel, &self.outer, radius),
        }
    }

    /// `child` drawn with the ink of this glass.
    pub fn scope(&self, child: impl Element) -> AnyElement {
        ThemeScope {
            theme: self.theme,
            child: child.into_any_element(),
        }
        .into_any_element()
    }

    /// The edge of a panel on this glass, to be its last child.
    pub fn edge(&self, radius: Pixels) -> Div {
        match self.outer.is_glass() {
            true => rim_ring(radius),
            false => outline_ring(&self.outer, radius),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ink_is_read_on_any_ground() {
        for (white, dark_theme) in [(true, true), (true, false), (false, false)] {
            for step in 0..=20 {
                let light = step as f32 / 20.;
                let veil = Veil::Ink { white, dark_theme }.over(light);
                let ground = (light * (1. - veil.a) + veil.l * veil.a).powf(2.2);
                let ink = if white { 1_f32 } else { 0. };
                let contrast = (ink.max(ground) + 0.05) / (ink.min(ground) + 0.05);
                assert!(contrast >= 4.5, "{contrast} over {light}");
            }
        }
    }
}
