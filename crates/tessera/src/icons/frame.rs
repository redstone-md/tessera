// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Icons without the empty room some of them come with, so that those that
//! stand in a row are equally large.

use image::{GenericImage, GenericImageView, RgbaImage};

/// How much of its square an icon may leave empty: a little is how icons
/// are drawn, more makes one small beside the others.
const FILLED: f32 = 0.86;

/// How opaque a pixel is that can be seen; shadows are fainter.
const SEEN: u8 = 48;

/// `image` cut to the square what is drawn on it needs, or as it is where
/// that fills it.
pub fn without_margins(image: RgbaImage) -> RgbaImage {
    let (width, height) = image.dimensions();
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel.0[3] >= SEEN {
            (left, right) = (left.min(x), right.max(x + 1));
            (top, bottom) = (top.min(y), bottom.max(y + 1));
        }
    }
    if left >= right {
        return image;
    }
    let (wide, high) = (right - left, bottom - top);
    let side = wide.max(high);
    if side as f32 >= width.max(height) as f32 * FILLED {
        return image;
    }
    let mut cut = RgbaImage::new(side, side);
    let drawn = image.view(left, top, wide, high).to_image();
    match cut.copy_from(&drawn, (side - wide) / 2, (side - high) / 2) {
        Ok(()) => cut,
        Err(_) => image,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_in_an_empty_square_fills_it() {
        let drawn = |left: u32, top: u32, wide: u32, high: u32| {
            let mut image = RgbaImage::new(96, 96);
            for (x, y) in (0..wide).flat_map(|x| (0..high).map(move |y| (x, y))) {
                image.put_pixel(left + x, top + y, image::Rgba([1, 2, 3, 255]));
            }
            without_margins(image)
        };
        let folder = drawn(20, 30, 40, 30);
        assert_eq!(folder.dimensions(), (40, 40));
        assert_eq!((folder[(0, 4)].0[3], folder[(0, 5)].0[3]), (0, 255));
        assert_eq!(drawn(4, 4, 88, 60).dimensions(), (96, 96));
        assert_eq!(drawn(0, 0, 0, 0).dimensions(), (96, 96));
    }
}
