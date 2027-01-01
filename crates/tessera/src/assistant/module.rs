// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the assistant adds to Tessera: the widget `assistant`, a popup of
//! that name around it, and the action `assistant`.

use gpui::{App, AppContext};

use super::{Assistant, view};
use crate::actions::{Action, Actions};
use crate::config::{PopupConfig, PopupPlace, WidgetSpec};
use crate::module::{Module, WidgetRegistry};

const NAME: &str = "assistant";

/// What the `arg` of the action asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask<'a> {
    Listen,
    Stop,
    Forget,
    Question(&'a str),
}

impl<'a> Ask<'a> {
    fn named(arg: Option<&'a str>) -> Option<Self> {
        match arg.map(str::trim) {
            None | Some("listen") => Some(Self::Listen),
            Some("stop") => Some(Self::Stop),
            Some("new") => Some(Self::Forget),
            Some(arg) => { arg.strip_prefix("ask ") }
                .map(str::trim)
                .filter(|question| !question.is_empty())
                .map(Self::Question),
        }
    }
}

pub struct AssistantModule;

impl Module for AssistantModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel(NAME, |_, cx| cx.new(view::Conversation::new).into())?;
        widgets.fill(NAME);
        widgets.register_popup(PopupConfig {
            name: NAME.to_owned(),
            place: PopupPlace::Center,
            width: 480.,
            height: 420.,
            side: Vec::new(),
            content: vec![WidgetSpec {
                widget: NAME.to_owned(),
                popup: None,
                options: toml::Table::new(),
            }],
        })
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        let assistant = Action::new(|arg, cx: &mut App| {
            let Some(ask) = Ask::named(arg) else {
                return;
            };
            Assistant::shared(cx).update(cx, |assistant, cx| match ask {
                Ask::Listen => assistant.listen(cx),
                Ask::Stop => assistant.stop(cx),
                Ask::Forget => assistant.forget(cx),
                Ask::Question(text) => assistant.ask(text.to_owned(), false, cx),
            });
        })
        .checking(|arg| match Ask::named(arg) {
            Some(_) => Ok(()),
            None => {
                Err("`assistant` takes `listen`, `stop`, `new` or `ask` and a question".to_owned())
            }
        });
        actions.register(NAME, assistant)
    }
}
