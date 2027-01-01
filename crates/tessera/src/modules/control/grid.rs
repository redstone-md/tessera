// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Where the cells of the control center stand: each takes the first room
//! it fits in, row after row.

/// How many cells of the grid something is wide and high.
pub type Span = (usize, usize);

/// The places, as column and row, of cells of the sizes `spans` on a grid
/// `columns` wide, and how many rows they take.
pub fn places(spans: &[Span], columns: usize) -> (Vec<Span>, usize) {
    let mut taken: Vec<Vec<bool>> = Vec::new();
    let places = { spans.iter() }
        .map(|&(width, height)| {
            let width = width.clamp(1, columns);
            let mut at = (0, 0);
            while !fits(&taken, at, (width, height)) {
                at = match at.0 + width < columns {
                    true => (at.0 + 1, at.1),
                    false => (0, at.1 + 1),
                };
            }
            let end = at.1 + height;
            if taken.len() < end {
                taken.resize(end, vec![false; columns]);
            }
            for row in &mut taken[at.1..end] {
                row[at.0..at.0 + width].fill(true);
            }
            at
        })
        .collect();
    (places, taken.len())
}

/// Whether nothing stands at `at` where something of the size `span` would.
fn fits(taken: &[Vec<bool>], at: Span, span: Span) -> bool {
    { taken.iter() }
        .skip(at.1)
        .take(span.1)
        .all(|row| !row[at.0..at.0 + span.0].contains(&true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_fills_the_gap_beside_a_higher_one() {
        // A pill and two buttons under it, beside a cell two rows high.
        let (places, rows) = places(&[(2, 1), (2, 2), (1, 1), (1, 1), (9, 1)], 4);
        assert_eq!(places, [(0, 0), (2, 0), (0, 1), (1, 1), (0, 2)]);
        assert_eq!(rows, 3);
    }
}
