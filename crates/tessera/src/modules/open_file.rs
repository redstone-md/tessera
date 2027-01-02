// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The action `open-file`: a file is chosen in the dialog of Windows and
//! opened with the program Windows has for it.

use gpui::{App, SharedString};

use crate::actions::{Action, Actions};
use crate::i18n::Language;
use crate::module::{Module, WidgetRegistry};
use crate::popup::Popups;

pub struct OpenFileModule;

impl Module for OpenFileModule {
    fn name(&self) -> &'static str {
        "open-file"
    }

    fn register(&self, _: &mut WidgetRegistry) -> anyhow::Result<()> {
        Ok(())
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        actions.register("open-file", Action::new(|_, cx| choose(cx)))
    }
}

fn choose(cx: &mut App) {
    let prompt = SharedString::from(Language::of(cx).say("Open"));
    Popups::choose_path(false, prompt, cx, |path, cx| {
        if let Some(path) = path {
            Actions::run("open", Some(&path.to_string_lossy()), cx);
        }
    });
}
