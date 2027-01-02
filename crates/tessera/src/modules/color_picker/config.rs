// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! `[picker]` of the configuration.

use gpui::{Hsla, rgb};
use serde::Deserialize;

/// How large a pixel is in the glass unless `zoom` says otherwise, and the
/// least and most it may be.
const ZOOM: f32 = 12.;
const ZOOM_RANGE: (f32, f32) = (6., 24.);

/// How a color is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Hex,
    Rgb,
    Hsl,
}

impl Format {
    /// `color` as `0xrrggbb`, written so.
    pub fn write(self, color: u32) -> String {
        let [_, red, green, blue] = color.to_be_bytes();
        match self {
            Self::Hex => format!("#{color:06x}"),
            Self::Rgb => format!("rgb({red}, {green}, {blue})"),
            Self::Hsl => {
                let Hsla { h, s, l, .. } = rgb(color).into();
                let share = |share: f32| (share * 100.).round();
                let hue = (h * 360.).round() % 360.;
                format!("hsl({hue}, {}%, {}%)", share(s), share(l))
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PickerConfig {
    pub format: Format,
    zoom: Option<f32>,
}

impl PickerConfig {
    pub fn zoom(&self) -> f32 {
        self.zoom.unwrap_or(ZOOM).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_written_as_asked() {
        assert_eq!(Format::Hex.write(0x3d7bd9), "#3d7bd9");
        assert_eq!(Format::Rgb.write(0x3d7bd9), "rgb(61, 123, 217)");
        assert_eq!(Format::Hsl.write(0x3d7bd9), "hsl(216, 67%, 55%)");
    }
}
