// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Everything for speed at the press of a button: the action `turbo` puts
//! the power mode Best performance of Windows in use and stops what moves
//! in the shell, and gives back what was there before.

use gpui::{App, AsyncApp, Global, Subscription};

use crate::actions::{Action, Actions};
use crate::i18n::Language;
use crate::module::{Module, WidgetRegistry};
use crate::notch::{News, Notch};
use crate::performance::{Performance, PerformanceMode};
use crate::platform::{PowerMode, PowerModeState};

pub const ICON: &str = "\u{ec4a}";

/// What was in force before the turbo.
#[derive(Clone, Copy, Default)]
struct Before {
    /// `None` where Windows did not say, or has not yet.
    power: Option<PowerMode>,
    /// The mode of the shell, if it was chosen by hand.
    shell: Option<PerformanceMode>,
}

#[derive(Default)]
pub struct Turbo {
    /// `None` while it is off.
    before: Option<Before>,
    /// Gives the power mode back when Tessera quits, which Windows would
    /// keep otherwise.
    quitting: Option<Subscription>,
}

impl Global for Turbo {}

/// Whether it is to be on for `arg`, given whether it `is_on`.
fn wanted(arg: Option<&str>, is_on: bool) -> Option<bool> {
    match arg.map(str::trim) {
        None | Some("toggle") => Some(!is_on),
        Some("on") => Some(true),
        Some("off") => Some(false),
        Some(_) => None,
    }
}

impl Turbo {
    pub fn is_on(cx: &App) -> bool {
        cx.try_global::<Self>()
            .is_some_and(|turbo| turbo.before.is_some())
    }

    fn switch(on: bool, cx: &mut App) {
        if on == Self::is_on(cx) {
            return;
        }
        match cx.default_global::<Self>().before.take() {
            Some(before) => Self::give_back(before, cx),
            None => Self::speed_up(cx),
        }
        let text = Language::of(cx).say(if on { "Turbo is on" } else { "Turbo is off" });
        let news = News::Words {
            glyph: ICON,
            text: text.into(),
        };
        Notch::announce(&news, cx);
    }

    fn speed_up(cx: &mut App) {
        let by_hand = Performance::entity(cx).filter(|this| this.read(cx).by_hand());
        let before = Before {
            power: None,
            shell: by_hand.map(|this| this.read(cx).in_force()),
        };
        let quitting = cx.on_app_quit(|cx| {
            let before = cx.default_global::<Self>().before.take();
            if let Some(Err(error)) = before
                .and_then(|before| before.power)
                .map(PowerMode::activate)
            {
                report!("the power mode before the turbo did not come back: {error}");
            }
            std::future::ready(())
        });
        cx.set_global(Self {
            before: Some(before),
            quitting: Some(quitting),
        });
        Performance::choose(Some(PerformanceMode::Extreme), cx);
        let raised = cx.background_executor().spawn(async {
            let before = PowerModeState::read().and_then(|state| state.mode);
            (before, PowerMode::Performance.activate())
        });
        cx.spawn(async move |cx: &mut AsyncApp| {
            let (power, done) = raised.await;
            if let Err(error) = done {
                report!("the turbo leaves the power mode as it is: {error}");
                return;
            }
            cx.update(|cx| match &mut cx.default_global::<Self>().before {
                Some(before) => before.power = power,
                // It was switched off in the meantime.
                None => Self::restore(power, cx),
            })
            .ok();
        })
        .detach();
    }

    fn give_back(before: Before, cx: &mut App) {
        cx.default_global::<Self>().quitting = None;
        Performance::choose(before.shell, cx);
        Self::restore(before.power, cx);
    }

    fn restore(power: Option<PowerMode>, cx: &App) {
        let Some(mode) = power else {
            return;
        };
        cx.background_executor()
            .spawn(async move {
                if let Err(error) = mode.activate() {
                    report!("the power mode before the turbo did not come back: {error}");
                }
            })
            .detach();
    }
}

pub struct TurboModule;

impl Module for TurboModule {
    fn name(&self) -> &'static str {
        "turbo"
    }

    fn register(&self, _: &mut WidgetRegistry) -> anyhow::Result<()> {
        Ok(())
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        let turbo = Action::new(|arg, cx| {
            if let Some(on) = wanted(arg, Turbo::is_on(cx)) {
                Turbo::switch(on, cx);
            }
        })
        .checking(|arg| match wanted(arg, false) {
            Some(_) => Ok(()),
            None => Err("`turbo` takes `toggle`, `on`, `off` or no `arg`".to_owned()),
        });
        actions.register("turbo", turbo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn the_turbo_gives_back_the_mode_chosen_before(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            Performance::shared(cx);
            Performance::choose(Some(PerformanceMode::Minimal), cx);
            Turbo::switch(true, cx);
            assert!(Turbo::is_on(cx));
            assert!(Performance::extreme(cx));
            Turbo::switch(false, cx);
            assert!(!Turbo::is_on(cx));
            assert_eq!(Performance::mode(cx), PerformanceMode::Minimal);
        });
    }
}
