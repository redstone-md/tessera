// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the user keeps about the days: widgets `tasks` (those of today),
//! `planner` (a week of them), `habits`, `water`, `countdown`, `notes`,
//! `book` and `day-editor`, in which all but the tasks are written down.
//! The popup `planner` holds the week, the popup `my-day` the editor.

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

pub struct DayModule;

/// A popup in the middle of the display that holds `widget`.
fn centered(name: &str, widget: &str, width: f32, height: f32) -> PopupConfig {
    PopupConfig {
        name: name.to_owned(),
        place: PopupPlace::Center,
        width,
        height,
        side: Vec::new(),
        content: vec![WidgetSpec {
            widget: widget.to_owned(),
            popup: None,
            options: toml::Table::new(),
        }],
    }
}

impl Module for DayModule {
    fn name(&self) -> &'static str {
        "day"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("tasks", |context, cx| {
            let writes = context.flag("write").unwrap_or(false);
            cx.new(|cx| tasks::Tasks::new(writes, cx)).into()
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
        widgets.register_popup(centered(parts::EDITOR, "day-editor", 520., 640.))
    }
}
