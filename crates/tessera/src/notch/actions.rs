// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What a click, a key and a command have the notch do: the action
//! `notch`, and the module that brings it with the panel.

use gpui::{App, AppContext};

use super::config::Shape;
use super::tiles::{self, Tiles};
use super::{Notch, NotchTab, POPUP, panel};
use crate::actions::{Action, Actions};
use crate::cat::Cat;
use crate::config::{PopupConfig, PopupPlace, WidgetSpec};
use crate::module::{Module, WidgetRegistry};
use crate::popup::Popups;

/// What the `arg` of the action `notch` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    /// The panel, at a tab where one is named.
    Open(Option<NotchTab>),
    Expand,
    /// A shape, or the other one.
    Shape(Option<Shape>),
}

impl Ask {
    fn named(arg: Option<&str>) -> Option<Self> {
        Some(match arg.map(str::trim) {
            None | Some("open") => Self::Open(None),
            Some("expand") => Self::Expand,
            Some("shape") => Self::Shape(None),
            Some("island") => Self::Shape(Some(Shape::Island)),
            Some("notch") => Self::Shape(Some(Shape::Notch)),
            Some(name) => Self::Open(Some(NotchTab::named(name)?)),
        })
    }

    fn run(self, cx: &mut App) {
        match self {
            Self::Open(tab) => {
                let shown = cx.default_global::<Notch>().shown;
                cx.default_global::<Notch>().asked = tab;
                // A panel that is open goes to another tab by itself.
                if tab.is_some() && tab != shown && Popups::is_showing(POPUP, cx) {
                    return;
                }
                Notch::with_pill(cx, |pill, window, cx| pill.open_panel(window, cx));
            }
            Self::Expand => Notch::with_pill(cx, |pill, _, cx| pill.expand(cx)),
            Self::Shape(shape) => {
                let now = Notch::config(cx).shape;
                Notch::reshape(shape.unwrap_or(now.other()), cx);
            }
        }
    }
}

pub struct NotchModule;

impl Module for NotchModule {
    fn name(&self) -> &'static str {
        "notch"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("notch-panel", |context, cx| {
            let display = context.display;
            cx.new(|cx| panel::NotchPanel::new(display, cx)).into()
        })?;
        widgets.fill("notch-panel");
        widgets.register_panel(tiles::WIDGET, |_, cx| cx.new(|_| Tiles).into())?;
        widgets.register_popup(PopupConfig {
            name: POPUP.to_owned(),
            place: PopupPlace::Edge,
            width: 640.,
            height: 388.,
            side: Vec::new(),
            content: vec![WidgetSpec {
                widget: "notch-panel".to_owned(),
                popup: None,
                options: toml::Table::new(),
            }],
        })
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        let notch = Action::new(|arg, cx| {
            if let Some(ask) = Ask::named(arg) {
                ask.run(cx);
            }
        })
        .checking(|arg| match Ask::named(arg) {
            Some(_) => Ok(()),
            None => Err(format!(
                "`notch` takes `open`, `expand`, `shape`, `island`, `notch` or a tab: `{}`",
                NotchTab::ALL.map(NotchTab::name).join("`, `")
            )),
        });
        actions.register("notch", notch)?;
        let cat = Action::new(|_, cx| Cat::feed(cx)).checking(|arg| match arg {
            Some("feed") => Ok(()),
            _ => Err("`cat` takes `feed`".to_owned()),
        });
        actions.register("cat", cat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::notch::buttons::Preset;
    use crate::notch::{Button, NotchConfig};

    #[test]
    fn the_arg_names_what_the_pill_does() {
        assert_eq!(Ask::named(None), Some(Ask::Open(None)));
        assert_eq!(
            Ask::named(Some("tasks")),
            Some(Ask::Open(Some(NotchTab::Tasks)))
        );
        assert_eq!(
            Ask::named(Some("island")),
            Some(Ask::Shape(Some(Shape::Island)))
        );
        assert_eq!(Ask::named(Some("bubble")), None);
    }

    /// What the gestures and the buttons do without the configuration
    /// saying so is there to be done.
    #[gpui::test]
    fn what_comes_with_the_pill_can_be_done(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            Actions::start(
                &crate::modules::builtin(&toml::from_str::<Config>("").unwrap()),
                cx,
            );
            let config = NotchConfig::default();
            let gestures = config.gestures.all().map(|(_, order)| order.clone());
            let buttons = Preset::ALL.map(|preset| Button::Preset(preset).order());
            for order in gestures.iter().chain(&buttons) {
                assert_eq!(order.problem(cx), None, "{order:?}");
            }
        });
    }
}
