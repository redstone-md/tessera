// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the user keeps about the days: widgets `tasks` (those of today),
//! `planner` (a week of them), `habits`, `water`, `countdown`, `notes`,
//! `book` and `day-editor`, in which all but the tasks are written down.
//! The popup `planner` holds the week, the popup `my-day` the editor and the
//! popup `today` the whole day with what plays and the notifications.

mod book;
mod countdown;
mod editor;
mod file;
mod habits;
mod notes;
mod parts;
mod planner;
mod store;
mod tasks;
mod water;

use gpui::{App, AppContext};

use crate::config::{PopupConfig, PopupPlace, WidgetSpec};
use crate::module::{Module, WidgetRegistry};

pub use parts::{field, focus_once, take};

/// Writes `text` down as a task for today.
pub fn add_task(text: &str, cx: &mut App) {
    store::Day::change(cx, |file| file.add_task(text, parts::today()));
}

/// The name of the popup of the day.
const TODAY: &str = "today";

pub struct DayModule;

/// A widget with the options `options`, a table of TOML.
fn spec(widget: &str, options: &str) -> WidgetSpec {
    WidgetSpec {
        widget: widget.to_owned(),
        popup: None,
        options: toml::from_str(options).expect("the options are valid"),
    }
}

/// The popup with all of the day in it: what plays, a timer, the tasks,
/// the month and what the applications told.
fn today() -> PopupConfig {
    PopupConfig {
        content: vec![
            spec("greeting", ""),
            spec("now-playing", ""),
            spec("timer", ""),
            spec("tasks", "write = true\nrows = 4"),
        ],
        side: vec![spec("calendar", ""), spec("notifications", "")],
        ..centered(TODAY, "greeting", 800., 700.)
    }
}

/// A popup in the middle of the display that holds `widget`.
fn centered(name: &str, widget: &str, width: f32, height: f32) -> PopupConfig {
    PopupConfig {
        name: name.to_owned(),
        place: PopupPlace::Center,
        width,
        height,
        side: Vec::new(),
        content: vec![spec(widget, "")],
    }
}

impl Module for DayModule {
    fn name(&self) -> &'static str {
        "day"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("tasks", |context, cx| {
            let writes = context.flag("write").unwrap_or(false);
            let rows = context.number("rows").unwrap_or(0.).clamp(0., 20.) as usize;
            cx.new(|cx| tasks::Tasks::new(writes, rows, cx)).into()
        })?;
        widgets.register_panel("habits", |_, cx| cx.new(habits::Habits::new).into())?;
        widgets.register_panel("water", |_, cx| cx.new(water::WaterHeart::new).into())?;
        widgets.register_panel("countdown", |_, cx| {
            cx.new(countdown::Countdown::new).into()
        })?;
        widgets.register_panel("notes", |_, cx| cx.new(notes::Notes::new).into())?;
        widgets.register_panel("book", |_, cx| cx.new(book::Reading::new).into())?;
        widgets.register_panel("planner", |_, cx| cx.new(planner::Planner::new).into())?;
        widgets.register_panel("day-editor", |_, cx| cx.new(editor::Editor::new).into())?;
        widgets.fill("planner");
        widgets.fill("day-editor");
        widgets.register_popup(centered("planner", "planner", 1080., 560.))?;
        widgets.register_popup(today())?;
        widgets.register_popup(centered(parts::EDITOR, "day-editor", 520., 640.))
    }
}
