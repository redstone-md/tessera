// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A timer: widget `timer`, with what is left in dots, lengths to choose
//! and buttons to pause and stop it, and the action `timer`, which starts
//! one of as many minutes as its `arg` says, or does `pause` or `stop`.
//! When the time is up a notice tells, also while banners are held back.

mod config;
mod ruler;
mod view;

pub use config::TimerConfig;

use std::time::{Duration, Instant};

use gpui::{App, AppContext, AsyncApp, Context, Entity, Global, Task, WeakEntity};

use crate::actions::{Action, Actions};
use crate::banners::{Banners, Notice};
use crate::i18n::Language;
use crate::module::{Module, WidgetRegistry};
use crate::notch::{News, Notch};

const ICON_TIMER: &str = "\u{e916}";

/// The most minutes a timer runs.
pub(super) const MOST_MINUTES: u64 = 24 * 60;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Off,
    Running {
        until: Instant,
        whole: Duration,
    },
    Paused {
        left: Duration,
        whole: Duration,
    },
}

/// The one timer there is.
#[derive(Default)]
pub struct Timer {
    state: State,
    /// Draws the widgets every second, and ends the timer.
    ticking: Option<Task<()>>,
}

struct SharedTimer(Entity<Timer>);

impl Global for SharedTimer {}

/// What the `arg` of the action asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Start(Duration),
    Pause,
    Stop,
}

impl Ask {
    fn named(arg: Option<&str>) -> Option<Self> {
        match arg?.trim() {
            "pause" => Some(Self::Pause),
            "stop" => Some(Self::Stop),
            minutes => { minutes.parse().ok() }
                .filter(|minutes| (1..=MOST_MINUTES).contains(minutes))
                .map(|minutes: u64| Self::Start(Duration::from_secs(minutes * 60))),
        }
    }
}

impl Timer {
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<SharedTimer>() {
            return shared.0.clone();
        }
        let timer = cx.new(|_| Self::default());
        cx.set_global(SharedTimer(timer.clone()));
        timer
    }

    /// What is left and how long it is in all; nothing while it is off.
    pub fn left(&self) -> Option<(Duration, Duration)> {
        match self.state {
            State::Off => None,
            State::Running { until, whole } => {
                Some((until.saturating_duration_since(Instant::now()), whole))
            }
            State::Paused { left, whole } => Some((left, whole)),
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    fn run(&mut self, left: Duration, whole: Duration, cx: &mut Context<Self>) {
        let until = Instant::now() + left;
        self.state = State::Running { until, whole };
        self.ticking = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                loop {
                    // To the next whole second that is left, so that none is
                    // skipped or shown twice.
                    let left = until.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    let part = Duration::from_nanos(left.subsec_nanos().into());
                    let wait = part.max(Duration::from_millis(5)).min(left);
                    cx.background_executor().timer(wait).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
                this.update(cx, |this, cx| {
                    this.state = State::Off;
                    cx.notify();
                    tell(whole, cx);
                })
                .ok();
            }),
        );
        cx.notify();
    }

    fn start(&mut self, whole: Duration, cx: &mut Context<Self>) {
        self.run(whole, whole, cx);
    }

    /// Pauses the timer, or has a paused one go on.
    fn pause(&mut self, cx: &mut Context<Self>) {
        match (self.state, self.left()) {
            (State::Running { .. }, Some((left, whole))) => {
                self.ticking = None;
                self.state = State::Paused { left, whole };
            }
            (State::Paused { .. }, Some((left, whole))) => self.run(left, whole, cx),
            _ => {}
        }
        cx.notify();
    }

    /// Gives a timer that is on `more` time.
    fn extend(&mut self, more: Duration, cx: &mut Context<Self>) {
        match self.state {
            State::Off => {}
            State::Running { .. } => {
                if let Some((left, whole)) = self.left() {
                    self.run(left + more, whole + more, cx);
                }
            }
            State::Paused { left, whole } => {
                let (left, whole) = (left + more, whole + more);
                self.state = State::Paused { left, whole };
                cx.notify();
            }
        }
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.ticking = None;
        self.state = State::Off;
        cx.notify();
    }
}

/// Tells that a timer of `whole` is over.
fn tell(whole: Duration, cx: &mut App) {
    let language = Language::of(cx);
    let news = News::Words {
        glyph: ICON_TIMER,
        text: language.say("Time is up").into(),
    };
    Notch::announce(&news, cx);
    let notice = Notice {
        app: language.say("Timer").to_owned(),
        title: language.say("Time is up").to_owned(),
        body: written(whole),
        glyph: Some(ICON_TIMER),
        urgent: true,
        ..Notice::default()
    };
    Banners::post(notice, cx);
}

/// `time` as `5:00` or `1:05:00`, a begun second counted as a whole one.
pub fn written(time: Duration) -> String {
    let seconds = time.as_secs() + u64::from(time.subsec_nanos() > 0);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match hours {
        0 => format!("{minutes}:{seconds:02}"),
        _ => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}

pub struct TimerModule;

impl Module for TimerModule {
    fn name(&self) -> &'static str {
        "timer"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("timer", |_, cx| cx.new(view::TimerView::new).into())
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        let timer = Action::new(|arg, cx| {
            let Some(ask) = Ask::named(arg) else {
                return;
            };
            Timer::shared(cx).update(cx, |timer, cx| match ask {
                Ask::Start(whole) => timer.start(whole, cx),
                Ask::Pause => timer.pause(cx),
                Ask::Stop => timer.stop(cx),
            });
        })
        .checking(|arg| match Ask::named(arg) {
            Some(_) => Ok(()),
            None => Err("`timer` takes a number of minutes, `pause` or `stop`".to_owned()),
        });
        actions.register("timer", timer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arg_names_what_the_timer_does() {
        let minutes = |minutes: u64| Some(Ask::Start(Duration::from_secs(minutes * 60)));
        assert_eq!(Ask::named(Some("25")), minutes(25));
        assert_eq!(Ask::named(Some("stop")), Some(Ask::Stop));
        assert_eq!(Ask::named(Some("0")), None);
        assert_eq!(Ask::named(Some("soon")), None);
    }

    #[test]
    fn a_begun_second_is_still_shown() {
        assert_eq!(written(Duration::from_millis(299_400)), "5:00");
        assert_eq!(written(Duration::from_secs(3_905)), "1:05:05");
    }

    #[gpui::test]
    fn a_paused_timer_keeps_what_is_left(cx: &mut gpui::TestAppContext) {
        let timer = cx.new(|_| Timer::default());
        timer.update(cx, |timer, cx| {
            timer.start(Duration::from_secs(60), cx);
            timer.pause(cx);
            timer.extend(Duration::from_secs(60), cx);
            let (left, whole) = timer.left().unwrap();
            assert_eq!(whole, Duration::from_secs(120));
            assert!(left > Duration::from_secs(118) && !timer.is_running());
        });
    }
}
