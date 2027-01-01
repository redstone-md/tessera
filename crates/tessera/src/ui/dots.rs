// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Text in the dots of a display: digits and the signs between them, each
//! of a grid five dots wide and seven high.

use gpui::{Bounds, Canvas, Hsla, Pixels, Styled, canvas, fill, point, px, size};

/// The rows of each sign from the top down; the bit of 16 is the dot at
/// the left.
const SIGNS: [(char, [u8; 7]); 12] = [
    ('0', [14, 17, 19, 21, 25, 17, 14]),
    ('1', [4, 12, 4, 4, 4, 4, 14]),
    ('2', [14, 17, 1, 2, 4, 8, 31]),
    ('3', [31, 2, 4, 2, 1, 17, 14]),
    ('4', [2, 6, 10, 18, 31, 2, 2]),
    ('5', [31, 16, 30, 1, 1, 17, 14]),
    ('6', [6, 8, 16, 30, 17, 17, 14]),
    ('7', [31, 1, 2, 4, 8, 8, 8]),
    ('8', [14, 17, 17, 14, 17, 17, 14]),
    ('9', [14, 17, 17, 15, 1, 2, 12]),
    (':', [0, 1, 0, 0, 0, 1, 0]),
    ('-', [0, 0, 0, 31, 0, 0, 0]),
];

const ROWS: usize = 7;

/// How much of the distance between two dots a dot is across.
const DOT: f32 = 0.82;

/// How wide `sign` is, in dots: a colon is one.
fn columns(sign: char) -> usize {
    if sign == ':' { 1 } else { 5 }
}

/// The dots of `text` by column and row, and how many columns it has. A
/// sign there are no dots for is left out.
fn dots(text: &str) -> (Vec<(usize, usize)>, usize) {
    let (mut lit, mut left) = (Vec::new(), 0);
    for sign in text.chars() {
        let Some((_, rows)) = SIGNS.iter().find(|(known, _)| *known == sign) else {
            continue;
        };
        let width = columns(sign);
        for (row, bits) in rows.iter().enumerate() {
            let on = (0..width).filter(|column| bits >> (width - 1 - column) & 1 == 1);
            lit.extend(on.map(|column| (left + column, row)));
        }
        // An empty column parts a sign from the next.
        left += width + 1;
    }
    (lit, left.saturating_sub(1))
}

/// `text` in dots of `color`, `height` high and as wide as it is.
pub fn dot_text(text: &str, height: Pixels, color: Hsla) -> Canvas<()> {
    let (lit, across) = dots(text);
    let step = height / ROWS as f32;
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let dot = step * DOT;
            for (column, row) in lit {
                let at = point(
                    bounds.origin.x + step * column as f32,
                    bounds.origin.y + step * row as f32,
                );
                let square = Bounds::new(at, size(dot, dot));
                window.paint_quad(fill(square, color).corner_radii(dot / 2.));
            }
        },
    )
    .flex_none()
    .h(height)
    .w((step * across as f32).max(px(0.)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_stand_one_empty_column_apart() {
        let (lit, across) = dots("1:1");
        assert_eq!(across, 5 + 1 + 1 + 1 + 5);
        assert!(lit.contains(&(6, 1)) && lit.contains(&(6, 5)));
        assert!(lit.iter().all(|&(column, _)| column != 5 && column != 7));
    }
}
