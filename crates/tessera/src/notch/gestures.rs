// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What is done by a click on the pill, by holding it and by the wheel: an
//! action of Tessera each, as a `[[key]]` names one.

use std::time::{Duration, Instant};

use gpui::{App, ScrollDelta, ScrollWheelEvent};
use serde::Deserialize;

use crate::actions::Actions;
use crate::modules::sound::Wheel;

/// How far two fingers go sideways on a touchpad for a swipe, and how long
/// after one the rest of the movement counts as part of it.
const SWIPE: f32 = 60.;
const SWIPE_REST: Duration = Duration::from_millis(500);

/// An action by its name and what it is given, written as `tessera do`
/// takes them: `volume up`. An empty one does nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub struct Order {
    action: String,
    arg: Option<String>,
}

impl From<String> for Order {
    fn from(text: String) -> Self {
        Self::of(&text)
    }
}

impl Order {
    pub fn of(text: &str) -> Self {
        let text = text.trim();
        let (action, arg) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let arg = arg.trim();
        Self {
            action: action.to_owned(),
            arg: (!arg.is_empty()).then(|| arg.to_owned()),
        }
    }

    /// As the configuration writes it.
    pub fn written(&self) -> String {
        match &self.arg {
            Some(arg) => format!("{} {arg}", self.action),
            None => self.action.clone(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.action.is_empty()
    }

    /// Why it cannot be done, where it cannot.
    pub fn problem(&self, cx: &App) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let actions = cx.try_global::<Actions>()?;
        actions.check(&self.action, self.arg.as_deref()).err()
    }

    /// Whether it does one of `actions`.
    pub(super) fn is_one_of(&self, actions: &[&str]) -> bool {
        actions.contains(&self.action.as_str())
    }

    /// Does it once what goes on now is over: it may ask for the window it
    /// was given in.
    pub fn run(&self, cx: &mut App) {
        if self.is_empty() {
            return;
        }
        let order = self.clone();
        cx.defer(move |cx| Actions::run(&order.action, order.arg.as_deref(), cx));
    }
}

/// What each gesture does.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default, rename_all = "kebab-case")]
pub struct Gestures {
    pub click: Order,
    pub double_click: Order,
    pub middle_click: Order,
    pub right_click: Order,
    /// The button held down for a moment.
    pub hold: Order,
    pub wheel_up: Order,
    pub wheel_down: Order,
    /// Two fingers moved sideways on a touchpad.
    pub swipe_left: Order,
    pub swipe_right: Order,
}

impl Default for Gestures {
    fn default() -> Self {
        Self {
            click: Order::of("notch open"),
            double_click: Order::default(),
            middle_click: Order::of("media toggle"),
            right_click: Order::of("popup settings"),
            hold: Order::of("notch expand"),
            wheel_up: Order::of("volume up"),
            wheel_down: Order::of("volume down"),
            swipe_left: Order::of("media next"),
            swipe_right: Order::of("media previous"),
        }
    }
}

impl Gestures {
    pub fn all(&self) -> [(&'static str, &Order); 9] {
        [
            ("click", &self.click),
            ("double-click", &self.double_click),
            ("middle-click", &self.middle_click),
            ("right-click", &self.right_click),
            ("hold", &self.hold),
            ("wheel-up", &self.wheel_up),
            ("wheel-down", &self.wheel_down),
            ("swipe-left", &self.swipe_left),
            ("swipe-right", &self.swipe_right),
        ]
    }
}

/// The wheel and the two fingers over the pill.
#[derive(Default)]
pub(super) struct Turning {
    wheel: Wheel,
    /// How far the fingers went sideways since the last swipe.
    aside: f32,
    swiped: Option<Instant>,
}

impl Turning {
    /// What `event` has done, and how many times.
    pub(super) fn orders<'a>(
        &mut self,
        event: &ScrollWheelEvent,
        gestures: &'a Gestures,
    ) -> (&'a Order, u32) {
        if let ScrollDelta::Pixels(by) = event.delta
            && f32::from(by.x).abs() > f32::from(by.y).abs()
        {
            let swiped = self.swipe(f32::from(by.x), Instant::now());
            return match swiped {
                Some(true) => (&gestures.swipe_right, 1),
                Some(false) => (&gestures.swipe_left, 1),
                None => (&gestures.swipe_left, 0),
            };
        }
        let notches = self.wheel.notches(event);
        let order = match notches > 0 {
            true => &gestures.wheel_up,
            false => &gestures.wheel_down,
        };
        (order, notches.unsigned_abs())
    }

    /// Whether the fingers, `by` further, made a swipe to the right, or
    /// with `false` to the left.
    fn swipe(&mut self, by: f32, now: Instant) -> Option<bool> {
        if { self.swiped }.is_some_and(|last| now.duration_since(last) < SWIPE_REST) {
            return None;
        }
        self.aside += by;
        if self.aside.abs() < SWIPE {
            return None;
        }
        self.swiped = Some(now);
        Some(std::mem::take(&mut self.aside) > 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_is_an_action_and_what_it_takes() {
        let order = Order::of(" open  C:\\Program Files ");
        assert_eq!(order.action, "open");
        assert_eq!(order.arg.as_deref(), Some("C:\\Program Files"));
        assert_eq!(Order::of("screenshot").arg, None);
        assert!(Order::of(" ").is_empty());
    }

    #[test]
    fn one_movement_of_the_fingers_is_one_swipe() {
        let (mut turning, start) = (Turning::default(), Instant::now());
        assert_eq!(turning.swipe(40., start), None);
        assert_eq!(turning.swipe(40., start), Some(true));
        assert_eq!(turning.swipe(90., start), None);
        let later = start + SWIPE_REST;
        assert_eq!(turning.swipe(-90., later), Some(false));
    }
}
