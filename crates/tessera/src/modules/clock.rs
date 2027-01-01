// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A wall clock that repaints once per minute. Widgets: `clock`,
//! and `large-clock` and `analog-clock` for a card of the desktop.
//!
//! With `zones = ["Europe/Berlin", "Tokyo"]` the tip of the clock, while
//! the pointer rests on it, gives the date and the time in each of those
//! zones with its offset, and the calendar shows them under the month
//! ([`ClockZones`]). A zone is named as [`crate::time_zones::find`] takes
//! it: an IANA identifier, a zone of Windows or a city. The line of each
//! zone is written once a minute on the background executor, since
//! Windows may read the rules of daylight saving time of a year from the
//! registry to convert a time, and the tip and the calendar show what was
//! written.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use chrono::format::{Item, StrftimeItems};
use chrono::{Local, NaiveDateTime, TimeDelta, Timelike};
use gpui::{
    App, AppContext, AsyncApp, Bounds, Context, Div, FontWeight, Global, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, StatefulInteractiveElement, Styled, WeakEntity,
    Window, canvas, div, px,
};

use crate::i18n::Language;
use crate::module::{Module, WidgetContext, WidgetRegistry};
use crate::popup::PopupAnchor;
use crate::theme::Theme;
use crate::time_zones::{self, Zone};
use crate::tip::Tips;
use crate::ui::pill;

/// What tells the tip of a clock from other tips.
const TIP_KIND: &str = "clock";

/// How the date is written at the head of the tip.
const TIP_DATE: &str = "%A %-d %B %Y";

/// How a time in another zone is written.
const ZONE_TIME: &str = "%H:%M";

/// Between two zones in the tip.
const SEPARATOR: &str = "  ·  ";

mod desk;

pub use desk::capital;

pub struct ClockModule;

impl Module for ClockModule {
    fn name(&self) -> &'static str {
        "clock"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register("clock", |context, cx| {
            let format = format_of(context, "format", DEFAULT_FORMAT);
            let zones = context.texts("zones").unwrap_or_default();
            cx.new(|cx| Clock::new(format, zones, cx)).into()
        })?;
        widgets.register_panel("large-clock", |context, cx| {
            let look = desk::Look {
                time: format_of(context, "time", desk::TIME),
                date: format_of(context, "date", desk::DATE),
                digits: px(context
                    .number("size")
                    .map_or(desk::DIGITS, |size| (size as f32).clamp(16., 400.))),
                on_wallpaper: context.flag("on_wallpaper") == Some(true),
            };
            cx.new(|cx| desk::LargeClock::new(look, cx)).into()
        })?;
        widgets.register_panel("analog-clock", |_, cx| {
            cx.new(desk::AnalogClock::new).into()
        })
    }
}

/// How often what a clock shows changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pace {
    Minute,
    Second,
}

impl Pace {
    /// The pace of a clock written in `formats`: two moments of one minute
    /// are written alike unless one of them shows the seconds.
    fn of(formats: &[&str]) -> Self {
        let first = NaiveDateTime::default();
        let next = first + TimeDelta::seconds(1);
        let changes =
            |format: &&str| first.format(format).to_string() != next.format(format).to_string();
        match formats.iter().any(changes) {
            true => Self::Second,
            false => Self::Minute,
        }
    }

    /// Time left at `now` until what is shown changes.
    fn left(self, now: NaiveDateTime) -> Duration {
        // A leap second is told as more than 999 milliseconds.
        let millis = u64::from(now.nanosecond() / 1_000_000);
        let (length, elapsed): (u64, u64) = match self {
            Self::Minute => (60_000, u64::from(now.second()) * 1_000 + millis),
            Self::Second => (1_000, millis),
        };
        Duration::from_millis(length.saturating_sub(elapsed).max(50))
    }

    /// Waits until what is shown changes.
    async fn wait(self, cx: &AsyncApp) {
        let left = self.left(Local::now().naive_local());
        cx.background_executor().timer(left).await;
    }

    /// Has the view `cx` makes drawn again at this pace, until it is gone.
    fn follow<V: 'static>(self, cx: &mut Context<V>) {
        cx.spawn(async move |view: WeakEntity<V>, cx: &mut AsyncApp| {
            while view.update(cx, |_, cx| cx.notify()).is_ok() {
                self.wait(cx).await;
            }
        })
        .detach();
    }
}

/// Has the view `cx` makes drawn again whenever the minute changes, until
/// it is gone.
pub fn follow_minutes<V: 'static>(cx: &mut Context<V>) {
    Pace::Minute.follow(cx);
}

/// Has the view `cx` makes drawn again whenever what it writes in `formats`
/// changes: every second where one shows the seconds, every minute else.
pub fn follow_formats<V: 'static>(formats: &[&str], cx: &mut Context<V>) {
    Pace::of(formats).follow(cx);
}

/// The height of a line of a clock of several, in parts of its letters.
const LINE: f32 = 1.34;

const DEFAULT_FORMAT: &str = "%a %-d %b  %H:%M";

/// Whether `format` is a `strftime` pattern that can be displayed.
fn is_valid_format(format: &str) -> bool {
    !StrftimeItems::new(format).any(|item| item == Item::Error)
}

/// The `strftime` pattern the option `key` gives, or `default` where it
/// gives none that can be displayed: writing one that is none panics.
pub fn format_of(context: &WidgetContext, key: &str, default: &str) -> String {
    match context.text(key) {
        Some(format) if is_valid_format(format) => format.to_owned(),
        Some(format) => {
            report!("`{format}` is not a clock format, the default is used");
            default.to_owned()
        }
        None => default.to_owned(),
    }
}

/// What a clock shows: `text` in one line, or its lines one over the other
/// in smaller letters, as the clock of the taskbar of Windows.
fn face(theme: &Theme, text: &str) -> Div {
    if !text.contains('\n') {
        return div().font_weight(FontWeight::MEDIUM).child(text.to_owned());
    }
    let size = theme.typography.label_medium();
    div()
        .flex()
        .flex_col()
        .items_end()
        .text_size(size)
        .line_height(size * LINE)
        .children(text.lines().map(str::to_owned))
}

/// The clocks that are shown and name zones, for the calendar. A clock
/// that is gone, as after the configuration was read again, names none.
#[derive(Default)]
pub struct ClockZones(Vec<WeakEntity<Clock>>);

impl Global for ClockZones {}

impl ClockZones {
    /// The lines of the zones the clocks name, as [`zone_line`] writes
    /// them, in the order they are named; each zone once.
    pub fn lines(cx: &App) -> Vec<String> {
        let Some(this) = cx.try_global::<Self>() else {
            return Vec::new();
        };
        let mut named: Vec<&Zone> = Vec::new();
        let mut lines = Vec::new();
        let shown: Vec<_> = this.0.iter().filter_map(WeakEntity::upgrade).collect();
        for clock in &shown {
            for (zone, line) in &clock.read(cx).lines {
                if !named.contains(&zone) {
                    named.push(zone);
                    lines.push(line.clone());
                }
            }
        }
        lines
    }

    /// Has `clock` name its zones from now on, while it is shown.
    fn add(clock: WeakEntity<Clock>, cx: &mut App) {
        let this = &mut cx.default_global::<Self>().0;
        this.retain(|clock| clock.upgrade().is_some());
        this.push(clock);
    }
}

/// Finds the zones `names` names, on a thread that may wait: Windows is
/// asked for its zones the first time. A name that names no zone is
/// reported and left out.
pub async fn resolve(names: Vec<String>, cx: &mut AsyncApp) -> Vec<Zone> {
    if names.is_empty() {
        return Vec::new();
    }
    let found = cx.background_executor().spawn(async move {
        { names.into_iter() }
            .filter_map(|name| {
                let zone = time_zones::find(&name);
                if zone.is_none() {
                    report!("`{name}` names no time zone Tessera knows");
                }
                zone
            })
            .collect::<Vec<Zone>>()
    });
    found.await
}

/// A zone as the tip and the calendar give it: its city, the time there
/// and how far it is from universal time, as "Tokyo 22:05 UTC+09:00".
/// Windows is asked for the time, which may read the registry: this runs
/// off the thread that draws.
fn zone_line(zone: &Zone, language: Language) -> Option<String> {
    let now = zone.now()?;
    let offset = zone.offset_now().unwrap_or_default();
    Some(format!(
        "{} {} {offset}",
        zone.label(),
        language.moment(now, ZONE_TIME)
    ))
}

/// What the tip of a clock says at `now`: the date, then each zone.
fn tip_text(now: NaiveDateTime, zones: &[String], language: Language) -> String {
    let date = language.moment(now, TIP_DATE);
    std::iter::once(date)
        .chain(zones.iter().cloned())
        .collect::<Vec<String>>()
        .join(SEPARATOR)
}

/// Displays the local date and time in the `strftime` pattern the `format`
/// option gives.
pub struct Clock {
    format: String,
    /// The zones its tip gives, once they were found, each with its line
    /// as it was last written.
    lines: Vec<(Zone, String)>,
    /// Where it was last drawn, for its tip.
    drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Clock {
    fn new(format: String, names: Vec<String>, cx: &mut Context<Self>) -> Self {
        let pace = Pace::of(&[&format]);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let zones = resolve(names, cx).await;
            if !zones.is_empty() {
                let added = this.update(cx, |_, cx| ClockZones::add(cx.weak_entity(), cx));
                if added.is_err() {
                    return;
                }
            }
            let mut written = None;
            loop {
                // The zones show no seconds, and Windows is asked for them.
                let minute = Local::now().timestamp().div_euclid(60);
                if !zones.is_empty() && written != Some(minute) {
                    written = Some(minute);
                    let Ok(language) = this.read_with(cx, |_, cx| Language::of(cx)) else {
                        break;
                    };
                    let lines = Self::write_lines(zones.clone(), language, cx).await;
                    if this.update(cx, |this, _| this.lines = lines).is_err() {
                        break;
                    }
                }
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
                pace.wait(cx).await;
            }
        })
        .detach();
        Self {
            format,
            lines: Vec::new(),
            drawn: Rc::default(),
        }
    }

    /// The line of each of `zones` now, written on the background
    /// executor; a zone Windows tells no time for is left out.
    async fn write_lines(
        zones: Vec<Zone>,
        language: Language,
        cx: &AsyncApp,
    ) -> Vec<(Zone, String)> {
        let written = cx.background_executor().spawn(async move {
            { zones.into_iter() }
                .filter_map(|zone| {
                    let line = zone_line(&zone, language)?;
                    Some((zone, line))
                })
                .collect()
        });
        written.await
    }

    /// The pointer came onto the clock, or left it: the tip with the date
    /// and the zones comes out of the bar under it, or goes.
    fn tip(&self, hovered: bool, window: &Window, cx: &mut Context<Self>) {
        let key = (TIP_KIND, cx.entity_id().as_u64());
        let Some(drawn) = self.drawn.get().filter(|_| hovered) else {
            Tips::leave(key, cx);
            return;
        };
        let language = Language::of(cx);
        let zones: Vec<String> = { self.lines.iter() }
            .map(|(_, line)| line.clone())
            .collect();
        let text = tip_text(Local::now().naive_local(), &zones, language);
        let middle = drawn.origin.x + drawn.size.width / 2.;
        match PopupAnchor::at(window, middle, cx) {
            Ok(anchor) => Tips::request(key, text.into(), anchor, cx),
            Err(error) => report!("a tip has nowhere to open: {error:#}"),
        }
    }
}

impl Render for Clock {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let drawn = self.drawn.clone();
        let measure = move |bounds: Bounds<Pixels>, _: &mut Window, _: &mut App| {
            drawn.set(Some(bounds));
        };
        let theme = cx.global::<Theme>();
        let text = Language::of(cx).moment(Local::now().naive_local(), &self.format);
        pill(theme)
            .id("clock")
            .relative()
            .child(canvas(measure, |_, (), _, _| {}).absolute().size_full())
            .child(face(theme, &text))
            .on_hover(cx.listener(|this, hovered: &bool, window, cx| {
                this.tip(*hovered, window, cx);
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_with_unknown_specifiers_are_rejected() {
        assert!(is_valid_format(DEFAULT_FORMAT));
        assert!(is_valid_format("%H:%M:%S"));
        assert!(!is_valid_format("%Q"));
        assert!(is_valid_format(TIP_DATE) && is_valid_format(ZONE_TIME));
    }

    #[test]
    fn a_clock_is_drawn_every_second_only_where_it_shows_seconds() {
        assert_eq!(Pace::of(&[DEFAULT_FORMAT, TIP_DATE]), Pace::Minute);
        for format in ["%H:%M:%S", "%T", "%-S"] {
            assert_eq!(Pace::of(&[TIP_DATE, format]), Pace::Second, "{format}");
        }
        let now = NaiveDateTime::default() + TimeDelta::milliseconds(20_250);
        assert_eq!(Pace::Minute.left(now), Duration::from_millis(39_750));
        assert_eq!(Pace::Second.left(now), Duration::from_millis(750));
    }

    #[test]
    fn the_tip_gives_the_date_then_each_zone() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 11, 27)
            .unwrap()
            .and_hms_opt(14, 5, 0)
            .unwrap();
        let zones = ["Tokyo 22:05 UTC+09:00".to_owned()];
        assert_eq!(
            tip_text(now, &zones, Language::English),
            "Friday 27 November 2026  ·  Tokyo 22:05 UTC+09:00"
        );
        assert_eq!(
            tip_text(now, &[], Language::English),
            "Friday 27 November 2026"
        );
    }
}
