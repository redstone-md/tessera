// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Makes a picture an instant photograph: a white frame, wider at the
//! bottom, a little askew. GPUI turns no pictures, so the turned one is a
//! picture of its own.

use std::path::Path;

use image::imageops::{FilterType, overlay};
use image::{DynamicImage, Rgba, RgbaImage};

use crate::icons::{Icon, prepared};

/// The sides of the frame and of the photograph in it, in pixels, and how
/// far the photograph is from the edges beside and above it.
const FRAME: (u32, u32) = (264, 312);
const PHOTO: u32 = 232;
const INSET: i64 = 16;

/// The side of the picture that holds the frame however it is turned.
pub(super) const SIDE: u32 = 360;

/// The most a photograph is turned, in degrees.
const MOST_TILT: f32 = 7.;

const PAPER: Rgba<u8> = Rgba([250, 249, 245, 255]);

/// How far the photograph at `path` is turned, always the same for it.
fn tilt_of(path: &Path) -> f32 {
    let name = path.as_os_str().as_encoded_bytes();
    let sum = { name.iter() }.fold(7_u32, |sum, &byte| {
        sum.wrapping_mul(31).wrapping_add(byte.into())
    });
    (sum % 1000) as f32 / 999. * 2. * MOST_TILT - MOST_TILT
}

/// The color of `image` between its pixels at `x` and `y`, clear outside;
/// the channels are weighed by how solid they are, so that the edge does
/// not darken.
fn sampled(image: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let (left, top) = (x.floor(), y.floor());
    let (right, down) = (x - left, y - top);
    let mut sum = [0_f32; 4];
    for (dx, dy, share) in [
        (0., 0., (1. - right) * (1. - down)),
        (1., 0., right * (1. - down)),
        (0., 1., (1. - right) * down),
        (1., 1., right * down),
    ] {
        let (x, y) = (left + dx, top + dy);
        if x < 0. || y < 0. {
            continue;
        }
        if let Some(pixel) = image.get_pixel_checked(x as u32, y as u32) {
            let solid = share * f32::from(pixel[3]) / 255.;
            for channel in 0..3 {
                sum[channel] += solid * f32::from(pixel[channel]);
            }
            sum[3] += solid;
        }
    }
    let solid = sum[3].max(f32::EPSILON);
    Rgba([0, 1, 2, 3].map(|channel| match channel {
        3 => (sum[3] * 255.).round() as u8,
        _ => (sum[channel] / solid).round() as u8,
    }))
}

/// `image` turned by `degrees` round its middle, in the middle of a
/// square of `side` pixels.
fn turned(image: &RgbaImage, degrees: f32, side: u32) -> RgbaImage {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (width, height) = (image.width() as f32, image.height() as f32);
    let middle = (side as f32 - 1.) / 2.;
    RgbaImage::from_fn(side, side, |x, y| {
        let (x, y) = (x as f32 - middle, y as f32 - middle);
        sampled(
            image,
            x * cos + y * sin + (width - 1.) / 2.,
            y * cos - x * sin + (height - 1.) / 2.,
        )
    })
}

/// The photograph of the picture at `path`.
pub(super) fn polaroid(path: &Path, image: DynamicImage) -> Icon {
    let photo = image.resize_to_fill(PHOTO, PHOTO, FilterType::Triangle);
    let mut frame = RgbaImage::from_pixel(FRAME.0, FRAME.1, PAPER);
    overlay(&mut frame, &photo.into_rgba8(), INSET, INSET);
    let turned = turned(&frame, tilt_of(path), SIDE);
    prepared(DynamicImage::ImageRgba8(turned), SIDE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_frame_keeps_its_color_and_has_clear_corners() {
        let frame = RgbaImage::from_pixel(FRAME.0, FRAME.1, PAPER);
        for degrees in [-MOST_TILT, 0., MOST_TILT] {
            let turned = turned(&frame, degrees, SIDE);
            assert_eq!(turned.get_pixel(SIDE / 2, SIDE / 2), &PAPER);
            assert_eq!(turned.get_pixel(0, 0)[3], 0);
            // No part of the frame is cut off.
            let edge = (0..SIDE).flat_map(|at| [(at, 0), (0, at), (at, SIDE - 1), (SIDE - 1, at)]);
            assert!(
                edge.into_iter()
                    .all(|(x, y)| turned.get_pixel(x, y)[3] == 0)
            );
        }
    }
}
