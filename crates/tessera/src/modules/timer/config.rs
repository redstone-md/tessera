// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! `[timer]` of the configuration.

use serde::Deserialize;

use super::MOST_MINUTES;

/// The shortest and the longest ruler, in minutes.
const RULER_RANGE: (u64, u64) = (30, 180);

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TimerConfig {
    /// The minutes there is a button for.
    lengths: Vec<u64>,
    /// The minutes of the whole ruler.
    ruler: u64,
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self {
            lengths: vec![1, 5, 10, 25, 45],
            ruler: 60,
        }
    }
}

impl TimerConfig {
    pub(super) fn lengths(&self) -> impl Iterator<Item = u64> {
        let usable = |minutes: &u64| (1..=MOST_MINUTES).contains(minutes);
        self.lengths.iter().copied().filter(usable)
    }

    pub(super) fn ruler(&self) -> u64 {
        self.ruler.clamp(RULER_RANGE.0, RULER_RANGE.1)
    }
}
