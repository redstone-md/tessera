// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The plates of macOS: an icon that does not fill its square stands on a
//! rounded one, so that all in a dock have one shape.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Global, ImageId, IntoElement, ParentElement, Pixels, RenderImage, Styled, div,
    img, rgb,
};

use crate::theme::{Controls, Theme};

/// How much of its square an icon covers that needs no plate; a circle
/// covers less, a square with round corners more.
const WHOLE: f32 = 0.86;

/// How large the icon is on its plate, and how round the plate.
const ON_PLATE: f32 = 0.72;
const ROUND: f32 = 0.225;

/// How light an icon is, from 0 to 1, that is lost on a light plate.
const LIGHT: f32 = 0.72;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plate {
    None,
    Light,
    Dark,
}

impl Plate {
    /// The plate for the picture `bgra` holds, in a square of `side` pixels.
    fn under(bgra: &[u8], side: usize) -> Self {
        let (mut covered, mut light) = (0., 0.);
        for pixel in bgra.as_chunks::<4>().0 {
            let seen = f32::from(pixel[3]) / 255.;
            let [blue, green, red] = [pixel[0], pixel[1], pixel[2]].map(f32::from);
            covered += seen;
            light += seen * (red * 0.299 + green * 0.587 + blue * 0.114) / 255.;
        }
        match covered {
            _ if covered >= (side * side) as f32 * WHOLE => Self::None,
            _ if light > covered * LIGHT => Self::Dark,
            _ => Self::Light,
        }
    }
}

/// The plates of the icons that were drawn, as finding one looks at every
/// pixel.
#[derive(Default)]
struct Plates(RefCell<HashMap<ImageId, Plate>>);

impl Global for Plates {}

pub fn start(cx: &mut App) {
    cx.set_global(Plates::default());
}

/// The icon of a program, `size` wide and high, on a plate where the
/// controls are those of macOS and it needs one.
pub fn program_icon(icon: Arc<RenderImage>, size: Pixels, theme: &Theme, cx: &App) -> AnyElement {
    let plates = { cx.try_global::<Plates>() }.filter(|_| theme.controls == Controls::MacOs);
    let plate = plates.map_or(Plate::None, |plates| {
        let mut plates = plates.0.borrow_mut();
        *plates.entry(icon.id).or_insert_with(|| {
            let size = icon.size(0);
            let side = i32::from(size.width.max(size.height)) as usize;
            Plate::under(icon.as_bytes(0).unwrap_or_default(), side)
        })
    });
    let ground = match plate {
        Plate::None => return img(icon).size(size).flex_none().into_any_element(),
        Plate::Light => rgb(0xf2f2f4),
        Plate::Dark => rgb(0x2c2c2e),
    };
    div()
        .size(size)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(size * ROUND)
        .bg(ground)
        .child(img(icon).size(size * ON_PLATE).flex_none())
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_that_leaves_its_square_empty_stands_on_a_plate() {
        let picture = |color: [u8; 3], covered: usize| {
            let [blue, green, red] = color;
            let mut bgra = [blue, green, red, 255].repeat(covered);
            bgra.resize(400, 0);
            Plate::under(&bgra, 10)
        };
        assert_eq!(picture([200, 90, 20], 95), Plate::None);
        assert_eq!(picture([200, 90, 20], 50), Plate::Light);
        assert_eq!(picture([255, 255, 255], 50), Plate::Dark);
    }
}
