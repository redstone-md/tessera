// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What a display showed as a color was asked for.

use crate::platform::{Display, copy_screen};

/// What a display showed: its pixels from the top, blue first.
pub(super) struct Picture {
    bgra: Vec<u8>,
    width: i32,
    height: i32,
}

impl Picture {
    pub(super) fn of(display: &Display) -> anyhow::Result<Self> {
        let frame = display.frame;
        Ok(Self {
            bgra: copy_screen(frame)?,
            width: frame.right - frame.left,
            height: frame.bottom - frame.top,
        })
    }

    /// The color at `(x, y)` as `0xrrggbb`, if that is in the picture.
    pub(super) fn color(&self, (x, y): (i32, i32)) -> Option<u32> {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return None;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        let [blue, green, red] = *self.bgra.get(at..at + 3)?.as_array()?;
        Some(u32::from(red) << 16 | u32::from(green) << 8 | u32::from(blue))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_read_where_the_pointer_is() {
        let picture = Picture {
            bgra: vec![1, 2, 3, 0, 0x10, 0x20, 0x30, 0],
            width: 2,
            height: 1,
        };
        assert_eq!(picture.color((0, 0)), Some(0x03_02_01));
        assert_eq!(picture.color((1, 0)), Some(0x30_20_10));
        assert_eq!(picture.color((2, 0)), None);
        assert_eq!(picture.color((0, -1)), None);
    }
}
