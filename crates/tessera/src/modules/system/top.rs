// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `top-programs`: the programs that take the most of the
//! processor or, with `by = "memory"`, of the memory.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{
    AsyncApp, Context, IntoElement, ParentElement, Render, Styled, WeakEntity, Window, div, img, px,
};

use super::{gigabytes, percent};
use crate::i18n::Language;
use crate::icons::AppIcons;
use crate::module::WidgetContext;
use crate::platform::{ProcessUse, program_name};
use crate::theme::Theme;
use crate::ui::{one_line, panel_title};

/// The seconds between two looks at the processes unless the layout says.
const INTERVAL: f64 = 2.;

/// How many programs there are unless the layout says.
const COUNT: f64 = 6.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum By {
    Processor,
    Memory,
}

/// A program and what all its processes take together.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    program: PathBuf,
    name: String,
    /// Of all processors, from 0 to 1.
    busy: f32,
    memory: u64,
}

/// What the processes took when they were looked at.
struct Look {
    at: Instant,
    worked: HashMap<u32, Duration>,
}

/// The programs of `processes`, each with what they took since `before`.
fn rows(processes: Vec<ProcessUse>, before: Option<&Look>, spent: Duration) -> Vec<Row> {
    let mut rows: HashMap<PathBuf, Row> = HashMap::new();
    for process in processes {
        // One that has started since was not there to compare with.
        let worked = { before.and_then(|look| look.worked.get(&process.id)) }
            .map_or(Duration::ZERO, |then| process.worked.saturating_sub(*then));
        let row = rows.entry(process.program.clone()).or_insert_with(|| Row {
            program: process.program,
            name: String::new(),
            busy: 0.,
            memory: 0,
        });
        row.memory += process.memory;
        row.busy += worked.as_secs_f32() / spent.as_secs_f32().max(0.001);
    }
    rows.into_values().collect()
}

/// The `count` first of `rows`, the one that takes the most first.
fn first(mut rows: Vec<Row>, by: By, count: usize) -> Vec<Row> {
    rows.sort_by(|one, other| {
        let most = match by {
            By::Processor => other.busy.total_cmp(&one.busy),
            By::Memory => other.memory.cmp(&one.memory),
        };
        most.then_with(|| one.program.cmp(&other.program))
    });
    rows.truncate(count);
    rows
}

pub(super) struct TopPrograms {
    by: By,
    rows: Vec<Row>,
}

impl TopPrograms {
    pub(super) fn new(context: &WidgetContext, by: By, cx: &mut Context<Self>) -> Self {
        let count = context.number("count").unwrap_or(COUNT).clamp(1., 20.) as usize;
        let interval = context.number("interval").unwrap_or(INTERVAL);
        let interval = Duration::from_secs_f64(interval.clamp(1., 60.));
        let processors = std::thread::available_parallelism().map_or(1, usize::from);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut before: Option<Look> = None;
            loop {
                let looked = cx.background_executor().spawn(async move {
                    let (processes, at) = (ProcessUse::all(), Instant::now());
                    let worked = { processes.iter() }
                        .map(|process| (process.id, process.worked))
                        .collect();
                    let spent = before.as_ref().map_or(interval, |look| at - look.at);
                    let spent = spent * processors as u32;
                    let mut rows = first(rows(processes, before.as_ref(), spent), by, count);
                    for row in &mut rows {
                        row.name = program_name(&row.program);
                    }
                    // The first look has nothing to measure the processor by.
                    let measured = before.is_some() || by == By::Memory;
                    (rows, Look { at, worked }, measured)
                });
                let (rows, look, measured) = looked.await;
                before = Some(look);
                let shown = this.update(cx, |this, cx| {
                    if measured && this.rows != rows {
                        this.rows = rows;
                        cx.notify();
                    }
                });
                if shown.is_err() {
                    break;
                }
                let wait = if measured { interval } else { interval / 4 };
                cx.background_executor().timer(wait).await;
            }
        })
        .detach();
        Self {
            by,
            rows: Vec::new(),
        }
    }
}

impl Render for TopPrograms {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let icons = cx.global::<AppIcons>();
        let (title, by) = match self.by {
            By::Processor => ("Most of the processor", self.by),
            By::Memory => ("Most of the memory", self.by),
        };
        let rows = self.rows.iter().map(|row| {
            let picture = icons.of_executable(&row.program);
            let taken = match by {
                By::Processor => percent(row.busy),
                By::Memory => match row.memory >> 30 {
                    0 => format!("{} MB", row.memory >> 20),
                    _ => gigabytes(row.memory),
                },
            };
            div()
                .h(px(32.))
                .flex()
                .items_center()
                .gap(theme.spacing.medium)
                .child(
                    div()
                        .size(px(20.))
                        .flex_none()
                        .children(picture.map(|picture| img(picture).size_full())),
                )
                .child(div().flex_1().min_w_0().child(one_line(row.name.clone())))
                .child(
                    div()
                        .flex_none()
                        .text_color(theme.colors.on_surface_variant)
                        .child(taken),
                )
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(panel_title(&theme, language.say(title)))
            .children(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_takes_what_its_processes_take() {
        let process = |id, program: &str, memory, worked| ProcessUse {
            id,
            program: program.into(),
            memory,
            worked: Duration::from_millis(worked),
        };
        let before = Look {
            at: Instant::now(),
            worked: [(1, 1000), (2, 0), (3, 0)]
                .map(|(id, worked)| (id, Duration::from_millis(worked)))
                .into(),
        };
        let now = vec![
            process(1, "browser", 10, 1500),
            process(2, "browser", 20, 500),
            process(3, "game", 15, 1500),
            process(4, "new", 1, 9000),
        ];
        let rows = rows(now, Some(&before), Duration::from_secs(4));
        let busy = first(rows.clone(), By::Processor, 2);
        assert_eq!(busy[0].program, PathBuf::from("game"));
        assert_eq!((busy[1].busy, busy[1].memory), (0.25, 30));
        let held = first(rows, By::Memory, 1);
        assert_eq!(held[0].program, PathBuf::from("browser"));
    }
}
