// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The color the notch takes from the picture of what plays.

use std::sync::Arc;

use gpui::RenderImage;

use crate::icons::Icon;

/// The color of the picture looked at last, which is asked for with every
/// frame.
#[derive(Default)]
pub(super) struct Tint {
    of: Option<Arc<RenderImage>>,
    color: Option<[u8; 3]>,
}

impl Tint {
    /// The color `picture` is known by; none for a gray one.
    pub(super) fn of(&mut self, picture: &Icon) -> Option<[u8; 3]> {
        let picture = picture.as_ref()?;
        if !{ self.of.as_ref() }.is_some_and(|known| Arc::ptr_eq(known, picture)) {
            self.color = picture.as_bytes(0).and_then(mean_color);
            self.of = Some(picture.clone());
        }
        self.color
    }
}

/// The mean of `pixels`, of four bytes each with the blue one first.
fn mean_color(pixels: &[u8]) -> Option<[u8; 3]> {
    /// Every how manyth pixel is looked at.
    const STEP: usize = 7;
    /// The least weight of all pixels that makes a color, as a share.
    const LEAST: f32 = 0.04;

    let (mut sum, mut weights, mut count) = ([0_f32; 3], 0_f32, 0_f32);
    for pixel in pixels.as_chunks::<4>().0.iter().step_by(STEP) {
        let channels = [pixel[2], pixel[1], pixel[0]];
        let most = channels.into_iter().max().unwrap_or_default();
        let least = channels.into_iter().min().unwrap_or_default();
        let weight = f32::from(most - least) / 255.;
        for (sum, channel) in sum.iter_mut().zip(channels) {
            *sum += f32::from(channel) * weight;
        }
        weights += weight;
        count += 1.;
    }
    (weights > count * LEAST).then(|| sum.map(|sum| (sum / weights).round() as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_known_by_its_color_and_a_gray_one_by_none() {
        // Mostly gray pixels and a few that are red.
        let mut pixels = [90, 90, 90, 255].repeat(700);
        pixels.extend([10, 20, 200, 255].repeat(300));
        let [red, green, blue] = mean_color(&pixels).unwrap();
        assert!(red > 190 && green < 30 && blue < 30);
        assert_eq!(mean_color(&[90, 90, 90, 255].repeat(700)), None);
    }
}
