// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `day-line`: the hours of today from top to bottom with the
//! events in their places and a line at the time it is.

use std::sync::Arc;

use chrono::{Local, NaiveDate, NaiveDateTime, Timelike};
use gpui::{
    AnyElement, AsyncApp, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, WeakEntity, Window, div, px, relative,
};

use super::feeds::Feeds;
use crate::calendar_events::{Occurrence, local_times, occurrences};
use crate::i18n::Language;
use crate::module::WidgetContext;
use crate::modules::clock::{capital, follow_minutes};
use crate::theme::Theme;
use crate::ui::{STRONG, one_line, panel_title};

/// How many hours are shown and how high one is, unless the layout says.
const HOURS: f64 = 10.;
const HOUR: f64 = 34.;
/// The room of the numbers of the hours.
const SIDE: f32 = 46.;
/// The least height of an event, for one that takes no time.
const LEAST: f32 = 20.;

/// An event in its place: from and to in hours of the day, and which of
/// how many columns it stands in.
#[derive(Clone, Debug, PartialEq)]
struct Placed {
    summary: String,
    from: f32,
    to: f32,
    column: usize,
    columns: usize,
}

/// The hour `moment` is at on `day`, which it may be before or after.
fn hour_of(moment: NaiveDateTime, day: NaiveDate) -> f32 {
    let since = moment - day.and_time(chrono::NaiveTime::MIN);
    (since.num_minutes() as f32 / 60.).clamp(0., 24.)
}

/// The events of `day` that have a time, side by side where they overlap;
/// an hour is `high`.
fn placed(events: &[Occurrence], day: NaiveDate, high: f32) -> Vec<Placed> {
    let mut events: Vec<_> = { events.iter() }
        .filter(|event| !event.all_day && event.on(day))
        .map(|event| {
            let from = hour_of(event.start, day);
            let to = hour_of(event.end, day).max(from + LEAST / high);
            (event.summary.clone(), from, to)
        })
        .collect();
    events.sort_by(|one, other| one.1.total_cmp(&other.1));
    let mut placed: Vec<Placed> = Vec::new();
    // Where those that overlap one another begin, and the ends of their
    // columns.
    let (mut first, mut ends) = (0, Vec::<f32>::new());
    for (summary, from, to) in events {
        if ends.iter().all(|end| *end <= from) {
            (first, ends) = (placed.len(), Vec::new());
        }
        let column = { ends.iter() }.position(|end| *end <= from);
        let column = column.unwrap_or_else(|| {
            ends.push(0.);
            ends.len() - 1
        });
        ends[column] = to;
        placed.push(Placed {
            summary,
            from,
            to,
            column,
            columns: 1,
        });
        for event in &mut placed[first..] {
            event.columns = ends.len();
        }
    }
    placed
}

pub(super) struct DayLine {
    /// How many hours are shown, and how high one is.
    shown: (u32, f32),
    feeds: Option<Entity<Feeds>>,
    /// The day and the reading of the feeds the events are of.
    key: Option<(NaiveDate, u64)>,
    events: Vec<Occurrence>,
    _changes: Option<Subscription>,
}

impl DayLine {
    pub(super) fn new(
        context: &WidgetContext,
        sources: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let hours = context.number("hours").unwrap_or(HOURS).clamp(2., 24.);
        let high = context.number("hour_height").unwrap_or(HOUR);
        follow_minutes(cx);
        let feeds = (!sources.is_empty()).then(|| Feeds::shared(sources, cx));
        let changes = { feeds.as_ref() }.map(|feeds| cx.observe(feeds, |_, _, cx| cx.notify()));
        Self {
            shown: (hours as u32, high.clamp(20., 120.) as f32),
            feeds,
            key: None,
            events: Vec::new(),
            _changes: changes,
        }
    }

    /// Has the events of `day` found aside, where they were not yet.
    fn find(&mut self, day: NaiveDate, cx: &mut Context<Self>) {
        let Some(feeds) = self.feeds.as_ref().map(|feeds| feeds.read(cx)) else {
            return;
        };
        let (Some(events), key) = (feeds.events.clone(), (day, feeds.generation)) else {
            return;
        };
        if self.key.replace(key) == Some(key) {
            return;
        }
        let found = cx.background_executor().spawn(async move {
            let events: Arc<Vec<_>> = events;
            occurrences(&events, day, day, &local_times())
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let found = found.await;
            this.update(cx, |this, cx| {
                if this.key == Some(key) {
                    this.events = found;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn hours(&self, now: NaiveDateTime, theme: &Theme) -> AnyElement {
        let colors = theme.colors;
        let (hours, high) = self.shown;
        let (day, hour) = (now.date(), hour_of(now, now.date()));
        let first = now.hour().saturating_sub(1).min(24 - hours);
        let down = |hour: f32| px((hour - first as f32) * high);
        let lines = (0..=hours).map(|line| {
            let hour = first + line;
            div()
                .absolute()
                .top(down(hour as f32))
                .left_0()
                .right_0()
                .flex()
                .child(
                    div()
                        .w(px(SIDE))
                        .mt(px(-8.))
                        .text_size(theme.typography.label_small())
                        .text_color(colors.on_surface_variant)
                        .child(format!("{:02}:00", hour % 24)),
                )
                .child(div().flex_1().h(px(1.)).bg(colors.outline.opacity(0.3)))
        });
        let shown = { placed(&self.events, day, high).into_iter() }
            .filter(|event| event.to > first as f32 && event.from < (first + hours) as f32);
        let events = shown.map(|event| {
            let from = event.from.max(first as f32);
            let to = event.to.min((first + hours) as f32);
            let wide = 1. / event.columns as f32;
            div()
                .absolute()
                .top(down(from))
                .h(px((to - from) * high - 2.))
                .left(relative(event.column as f32 * wide))
                .w(relative(wide))
                .pr(px(3.))
                .child(
                    div()
                        .size_full()
                        .overflow_hidden()
                        .px(theme.spacing.small)
                        .rounded(theme.shape.small)
                        .border_l_2()
                        .border_color(colors.primary)
                        .bg(colors.secondary_container)
                        .text_size(theme.typography.label_medium())
                        .text_color(colors.on_surface)
                        .child(one_line(event.summary)),
                )
        });
        let mark = div()
            .absolute()
            .top(down(hour))
            .left(px(SIDE - 4.))
            .right_0()
            .flex()
            .items_center()
            .child(div().size(px(8.)).rounded_full().bg(colors.error))
            .child(div().flex_1().h(px(2.)).bg(colors.error));
        let area = div().absolute().top_0().bottom_0().left(px(SIDE)).right_0();
        div()
            .relative()
            .flex_none()
            .mt(px(8.))
            .h(px(hours as f32 * high + 8.))
            .children(lines)
            .child(area.children(events))
            .child(mark)
            .into_any_element()
    }
}

impl Render for DayLine {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let now = Local::now().naive_local();
        self.find(now.date(), cx);
        let title = capital(&language.moment(now, "%A, %-d %B"));
        let whole = { self.events.iter() }
            .filter(|event| event.all_day && event.on(now.date()))
            .map(|event| {
                div()
                    .px(theme.spacing.small)
                    .rounded(theme.shape.small)
                    .bg(theme.colors.secondary_container)
                    .font_weight(STRONG)
                    .child(one_line(event.summary.clone()))
            });
        let none = self.feeds.is_none().then(|| {
            div()
                .text_color(theme.colors.on_surface_variant)
                .child(language.say("Name a calendar file or feed to see its events here"))
        });
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .child(panel_title(&theme, title))
            .children(none)
            .children(whole)
            .child(self.hours(now, &theme))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_that_overlap_stand_side_by_side() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
        let event = |summary: &str, from: u32, to: u32| Occurrence {
            summary: summary.to_owned(),
            location: String::new(),
            start: day.and_hms_opt(from, 0, 0).unwrap(),
            end: day.and_hms_opt(to, 0, 0).unwrap(),
            all_day: false,
        };
        let events = [event("b", 10, 12), event("a", 9, 11), event("c", 12, 13)];
        let placed = placed(&events, day, HOUR as f32);
        let places: Vec<_> = { placed.iter() }
            .map(|event| (event.summary.as_str(), event.column, event.columns))
            .collect();
        assert_eq!(places, [("a", 0, 2), ("b", 1, 2), ("c", 0, 1)]);
    }
}
