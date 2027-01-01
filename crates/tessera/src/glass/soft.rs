// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The wallpaper of a display made soft: a small picture whose points are
//! blended smoothly when a part of it is made large.

use std::path::Path;

use gpui::RenderImage;
use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};

use crate::platform::ScreenRect;

/// How many points the longer side of the small picture has: the fewer,
/// the softer the glass.
const POINTS: u32 = 56;

/// How many logical pixels one point of what lies right behind a window
/// stands for: enough for no text to be read, and for the shapes to stay.
const NEAR: f32 = 18.;

/// How many physical pixels one point of a part stands for.
const STEP: f32 = 6.;

/// How much stronger the colors are than those of the wallpaper: a blur
/// takes strength from them.
const VIVID: f32 = 1.35;

/// The small picture, in the order of colors GPUI takes: blue first.
pub(super) struct Soft(RgbaImage);

impl Soft {
    /// Of a picture of a whole display.
    pub(super) fn of(still: &RenderImage) -> Option<Self> {
        let size = still.size(0);
        let (width, height) = (size.width.0 as u32, size.height.0 as u32);
        let pixels = RgbaImage::from_raw(width, height, still.as_bytes(0)?.to_vec())?;
        Some(Self::small(&pixels, POINTS))
    }

    /// Of what the screen shows at `frame`, in the pixels of a display
    /// with the scale factor `scale`.
    pub(super) fn near(pixels: Vec<u8>, frame: ScreenRect, scale: f32) -> Option<Self> {
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        let pixels = RgbaImage::from_raw(width as u32, height as u32, pixels)?;
        let points = width.max(height) as f32 / (NEAR * scale);
        Some(Self::small(&pixels, points.ceil() as u32))
    }

    /// Of the file at `path`, which covers the display at `frame`.
    pub(super) fn read(path: &Path, frame: ScreenRect) -> Option<Self> {
        let picture = image::ImageReader::open(path).ok()?;
        let picture = picture.with_guessed_format().ok()?.decode().ok()?;
        let wide = (frame.right - frame.left).max(1) as f32;
        let high = (frame.bottom - frame.top).max(1) as f32;
        let scale = (picture.width() as f32 / wide).min(picture.height() as f32 / high);
        let (width, height) = ((wide * scale) as u32, (high * scale) as u32);
        let (x, y) = (
            (picture.width() - width) / 2,
            (picture.height() - height) / 2,
        );
        let mut pixels = picture.crop_imm(x, y, width, height).into_rgba8();
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Some(Self::small(&pixels, POINTS))
    }

    /// `pixels` with `points` along the longer side.
    fn small(pixels: &RgbaImage, points: u32) -> Self {
        let (width, height) = pixels.dimensions();
        let scale = points as f32 / width.max(height).max(1) as f32;
        let side = |length: u32| ((length as f32 * scale).round() as u32).max(4);
        let small = imageops::resize(pixels, side(width), side(height), FilterType::Triangle);
        Self(small)
    }

    /// The part at `part` of the display at `frame`, both in physical
    /// pixels of the desktop.
    pub(super) fn part(&self, frame: ScreenRect, part: ScreenRect) -> RenderImage {
        let side = |from: i32, to: i32| ((to - from).max(1) as f32 / STEP).ceil() as u32 + 1;
        let (width, height) = (side(part.left, part.right), side(part.top, part.bottom));
        let across = self.0.width() as f32 / (frame.right - frame.left).max(1) as f32;
        let down = self.0.height() as f32 / (frame.bottom - frame.top).max(1) as f32;
        let wide = (part.right - part.left) as f32 / width as f32;
        let high = (part.bottom - part.top) as f32 / height as f32;
        let pixels = RgbaImage::from_fn(width, height, |x, y| {
            let x = (part.left - frame.left) as f32 + (x as f32 + 0.5) * wide;
            let y = (part.top - frame.top) as f32 + (y as f32 + 0.5) * high;
            self.at(x * across - 0.5, y * down - 0.5)
        });
        RenderImage::new(vec![image::Frame::new(pixels)])
    }

    /// How light the part at `part` of the display at `frame` is, from 0
    /// to 1.
    pub(super) fn light(&self, frame: ScreenRect, part: ScreenRect) -> f32 {
        let made = self.part(frame, part);
        let pixels = made.as_bytes(0).unwrap_or_default().as_chunks::<4>().0;
        let gray = |[blue, green, red, _]: &[u8; 4]| {
            f32::from(*blue) * 0.114 + f32::from(*green) * 0.587 + f32::from(*red) * 0.299
        };
        pixels.iter().map(gray).sum::<f32>() / (pixels.len().max(1) as f32 * 255.)
    }

    /// The color at a place between the points, blended of the sixteen
    /// around it by a cubic B-spline, which has no edges.
    fn at(&self, x: f32, y: f32) -> Rgba<u8> {
        let (weights_x, weights_y) = (weights(x - x.floor()), weights(y - y.floor()));
        let (left, top) = (x.floor() as i32 - 1, y.floor() as i32 - 1);
        let (most_x, most_y) = (self.0.width() as i32 - 1, self.0.height() as i32 - 1);
        let mut sum = [0_f32; 3];
        for (row, weight_y) in (top..).zip(weights_y) {
            for (column, weight_x) in (left..).zip(weights_x) {
                let (column, row) = (column.clamp(0, most_x), row.clamp(0, most_y));
                let point = self.0.get_pixel(column as u32, row as u32).0;
                for (sum, channel) in sum.iter_mut().zip(point) {
                    *sum += f32::from(channel) * weight_x * weight_y;
                }
            }
        }
        let gray = sum[0] * 0.114 + sum[1] * 0.587 + sum[2] * 0.299;
        let [blue, green, red] =
            sum.map(|channel| (gray + (channel - gray) * VIVID).round().clamp(0., 255.) as u8);
        Rgba([blue, green, red, 255])
    }
}

/// How much each of the four points around counts `past` the second.
fn weights(past: f32) -> [f32; 4] {
    let (one, two) = (past, past * past);
    let three = two * past;
    [
        (1. - one).powi(3) / 6.,
        (3. * three - 6. * two + 4.) / 6.,
        (-3. * three + 3. * two + 3. * one + 1.) / 6.,
        three / 6.,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_has_the_colors_of_its_place() {
        // Gray on the left, a lighter gray on the right.
        let picture = RgbaImage::from_fn(80, 40, |x, _| {
            let gray = if x < 40 { 40 } else { 200 };
            Rgba([gray, gray, gray, 255])
        });
        let soft = Soft::small(&picture, POINTS);
        let rect = |left, right| ScreenRect {
            left,
            top: 0,
            right,
            bottom: 1000,
        };
        let middle = |part: ScreenRect| {
            let made = soft.part(rect(0, 2000), part);
            let bytes = made.as_bytes(0).unwrap();
            bytes[bytes.len() / 2]
        };
        assert!((39..=41).contains(&middle(rect(0, 300))));
        assert!((199..=201).contains(&middle(rect(1700, 2000))));
    }
}
