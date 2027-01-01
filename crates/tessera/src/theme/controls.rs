// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The family the controls are drawn after: Material 3, macOS or Fluent.
//! A theme names the one that belongs to it, and the configuration may
//! name another for every theme.

use gpui::{Hsla, Pixels, px};
use serde::Deserialize;

use super::{MeterMetrics, SliderMetrics, Theme};

/// How switches, sliders, meters, segments and buttons look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Controls {
    /// Outlined switches, a bar for a handle, wavy meters, round buttons.
    #[default]
    Material,
    /// Switches and sliders with a white capsule, straight meters.
    MacOs,
    /// Thin outlined switches, a ringed round handle, small corners.
    Fluent,
}

impl Controls {
    /// How long the sliders of this family are and what of them is drawn.
    pub(super) const fn slider(self) -> SliderMetrics {
        let value_width = px(44.);
        match self {
            Self::Material => SliderMetrics {
                track_height: px(16.),
                handle_width: px(4.),
                handle_height: px(36.),
                handle_gap: px(6.),
                inner_radius: px(2.),
                value_width,
            },
            Self::MacOs => SliderMetrics {
                track_height: px(6.),
                handle_width: px(26.),
                handle_height: px(18.),
                handle_gap: px(0.),
                inner_radius: px(0.),
                value_width,
            },
            Self::Fluent => SliderMetrics {
                track_height: px(4.),
                handle_width: px(20.),
                handle_height: px(20.),
                handle_gap: px(0.),
                inner_radius: px(0.),
                value_width,
            },
        }
    }

    /// The line that shows a level. Without an amplitude it is straight.
    pub(super) const fn meter(self) -> MeterMetrics {
        let (stroke, amplitude, gap) = match self {
            Self::Material => (px(3.), px(2.5), px(4.)),
            Self::MacOs => (px(5.), px(0.), px(0.)),
            Self::Fluent => (px(3.), px(0.), px(0.)),
        };
        MeterMetrics {
            width: px(44.),
            stroke,
            amplitude,
            wavelength: px(14.),
            gap,
        }
    }
}

impl Theme {
    /// Draws the controls as `controls` has them, at its own measures.
    pub(super) fn control_with(&mut self, controls: Controls) {
        if self.controls == controls {
            return;
        }
        self.controls = controls;
        self.slider = controls.slider();
        self.meter = controls.meter();
    }

    /// The corners of a button, a chip or a field.
    pub fn control_radius(&self) -> Pixels {
        match self.controls {
            Controls::Material | Controls::MacOs => self.shape.full,
            Controls::Fluent => self.shape.small,
        }
    }

    /// The part of a slider or a meter that is not reached.
    pub fn groove(&self) -> Hsla {
        match self.controls {
            Controls::Material => self.colors.secondary_container,
            Controls::MacOs => self.colors.on_surface.opacity(0.16),
            Controls::Fluent => self.colors.on_surface_variant.opacity(0.6),
        }
    }

    /// The ground and the text of the entry of a menu of macOS that the
    /// pointer is on: the accent, dark enough for white to be read on it.
    pub fn selection(&self) -> (Hsla, Hsla) {
        let accent = self.colors.primary;
        let ground = Hsla {
            l: accent.l.min(0.41),
            ..accent
        };
        (ground, gpui::white())
    }

    /// The ground and the text of a chip or a line of a list that is
    /// chosen among others.
    pub fn chosen(&self) -> (Hsla, Hsla) {
        match self.controls {
            Controls::Material => (self.colors.secondary_container, self.colors.primary),
            Controls::MacOs => (self.colors.primary, self.colors.on_primary),
            Controls::Fluent => (
                self.colors.surface_container_highest,
                self.colors.on_surface,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_family_brings_its_measures_and_the_same_one_keeps_those_set() {
        let mut theme = Theme::default();
        theme.slider.track_height = px(9.);
        theme.control_with(Controls::Material);
        assert_eq!(theme.slider.track_height, px(9.));
        theme.control_with(Controls::MacOs);
        assert_eq!(theme.slider.track_height, px(6.));
        assert_eq!(theme.meter.amplitude, px(0.));
    }
}
