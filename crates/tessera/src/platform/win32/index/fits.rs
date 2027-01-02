// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Tells by the properties of a file itself whether it is what a search
//! asks for, where Windows Search is not asked.

use std::cmp::Ordering;
use std::fs::Metadata;

use chrono::{DateTime, Local, NaiveDate};

use super::{Comparison, FileSearch, day_written};

impl Comparison {
    /// Whether something that stands to the value as `order` says passes.
    fn passes(self, order: Ordering) -> bool {
        match self {
            Self::Above => order.is_gt(),
            Self::AtLeast => order.is_ge(),
            Self::Below => order.is_lt(),
            Self::AtMost => order.is_le(),
            Self::Equal => order.is_eq(),
        }
    }
}

impl FileSearch {
    /// Whether the search asks for what a file says of itself rather than
    /// for its name or what it holds.
    pub fn asks_properties(&self) -> bool {
        self.modified.is_some() || self.size.is_some()
    }

    /// Whether the size and the day of the last change `metadata` tells
    /// are those asked for.
    pub fn fits(&self, metadata: &Metadata) -> bool {
        let sized = self.size.is_none_or(|(comparison, bytes)| {
            metadata.is_file() && comparison.passes(metadata.len().cmp(&bytes))
        });
        let changed = || {
            let time = DateTime::<Local>::from(metadata.modified().ok()?);
            Some(self.is_of_day(time.date_naive(), Local::now().date_naive()))
        };
        sized && (self.modified.is_none() || changed().unwrap_or(false))
    }

    /// Whether what changed on the day `changed` is asked for, on the day
    /// `today`.
    fn is_of_day(&self, changed: NaiveDate, today: NaiveDate) -> bool {
        let Some((comparison, written)) = &self.modified else {
            return true;
        };
        match day_written(written, today) {
            // A span back from today is since its first day, and `<` or
            // `<=` it is older than that day.
            Some((day, true)) => match comparison {
                Comparison::Below | Comparison::AtMost => changed < day,
                _ => changed >= day,
            },
            Some((day, false)) => comparison.passes(changed.cmp(&day)),
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_compared_as_windows_search_does() {
        let day = |day| NaiveDate::from_ymd_opt(2026, 3, day).unwrap();
        let fits = |text: &str, changed| {
            FileSearch::parse(&format!("modified:{text}")).is_of_day(day(changed), day(15))
        };
        assert!(fits("week", 8) && !fits("week", 7) && fits("<week", 7));
        assert!(fits("2026-03-09", 9) && !fits(">2026-03-09", 9) && fits("<=2026-03-09", 9));
    }
}
