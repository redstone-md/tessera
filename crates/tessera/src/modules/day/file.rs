// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the user keeps in Tessera about the days: tasks, habits, cups of
//! water, a day that is waited for, notes and the book being read. It is
//! the file `day.toml` of the configuration directory and goes nowhere
//! else.

use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};

/// How many cups a day has unless the user says, and the most.
const CUPS: u32 = 8;
pub const MOST_CUPS: u32 = 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub text: String,
    pub day: NaiveDate,
    #[serde(default)]
    pub done: bool,
    /// A picture shown on its card in the planner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Habit {
    pub name: String,
    /// The days it was kept on.
    #[serde(default)]
    pub kept: BTreeSet<NaiveDate>,
}

/// The cups drunk on one day; another day starts at none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    pub goal: u32,
    pub day: NaiveDate,
    pub cups: u32,
}

/// A day that is waited for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Awaited {
    pub title: String,
    pub day: NaiveDate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub title: String,
    pub page: u32,
    pub pages: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct DayFile {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub water: Option<Water>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awaited: Option<Awaited>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book: Option<Book>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<Task>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub habits: Vec<Habit>,
}

/// The Monday of the week `day` is in.
pub fn monday_of(day: NaiveDate) -> NaiveDate {
    day - Days::new(day.weekday().num_days_from_monday().into())
}

/// The seven days from `monday` on.
pub fn week_from(monday: NaiveDate) -> [NaiveDate; 7] {
    std::array::from_fn(|index| monday + Days::new(index as u64))
}

impl DayFile {
    /// The tasks of `day`, each with its place among all of them.
    pub fn tasks_of(&self, day: NaiveDate) -> impl Iterator<Item = (usize, &Task)> {
        let all = self.tasks.iter().enumerate();
        all.filter(move |(_, task)| task.day == day)
    }

    /// Adds a task for `day`; one without a text is none.
    pub fn add_task(&mut self, text: &str, day: NaiveDate) {
        if let Some(text) = written(text) {
            self.tasks.push(Task {
                text,
                day,
                done: false,
                picture: None,
            });
        }
    }

    /// Adds a habit, unless there is one of that name.
    pub fn add_habit(&mut self, name: &str) {
        let known = |name: &str| self.habits.iter().any(|habit| habit.name == name);
        if let Some(name) = written(name).filter(|name| !known(name)) {
            self.habits.push(Habit {
                name,
                kept: BTreeSet::new(),
            });
        }
    }

    /// Marks the habit at `index` as kept on `day`, or takes that back.
    pub fn flip_habit(&mut self, index: usize, day: NaiveDate) {
        if let Some(habit) = self.habits.get_mut(index)
            && !habit.kept.remove(&day)
        {
            habit.kept.insert(day);
        }
    }

    /// The cups drunk on `day` and how many they are to be.
    pub fn cups(&self, day: NaiveDate) -> (u32, u32) {
        let Some(water) = &self.water else {
            return (0, CUPS);
        };
        let cups = if water.day == day { water.cups } else { 0 };
        (cups, water.goal.clamp(1, MOST_CUPS))
    }

    /// Has `cups` be drunk on `day`, of `goal`.
    pub fn set_cups(&mut self, day: NaiveDate, cups: u32, goal: u32) {
        self.water = Some(Water {
            goal: goal.clamp(1, MOST_CUPS),
            day,
            cups: cups.min(MOST_CUPS),
        });
    }

    pub fn add_note(&mut self, text: &str) {
        self.notes.extend(written(text));
    }
}

/// `text` without the spaces around it, where there is any.
pub fn written(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(number: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, number).unwrap()
    }

    #[test]
    fn everything_kept_is_read_back_from_its_file() {
        let mut file = DayFile::default();
        file.add_task("  Water the plants ", day(3));
        file.add_habit("Stretch");
        file.flip_habit(0, day(2));
        file.set_cups(day(3), 5, 8);
        file.add_note("Milk");
        file.awaited = Some(Awaited {
            title: "Sea".to_owned(),
            day: day(24),
        });
        let text = toml::to_string(&file).unwrap();
        assert_eq!(toml::from_str::<DayFile>(&text).unwrap(), file);
        assert_eq!(file.tasks[0].text, "Water the plants");
    }

    #[test]
    fn the_cups_of_yesterday_do_not_count_today() {
        let mut file = DayFile::default();
        file.set_cups(day(3), 5, 6);
        assert_eq!(file.cups(day(3)), (5, 6));
        assert_eq!(file.cups(day(4)), (0, 6));
    }

    #[test]
    fn a_week_begins_on_its_monday() {
        // 2026-12-03 is a Thursday.
        assert_eq!(
            monday_of(day(3)),
            NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
        );
        assert_eq!(week_from(monday_of(day(3)))[3], day(3));
    }
}
