// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The action `record`: the recorder of the Snipping Tool of Windows, which
//! has the user draw what of the screen is to be recorded.

use gpui::App;

use crate::actions::{Action, Actions};
use crate::module::{Module, WidgetRegistry};
use crate::platform::{Chord, explorer_running};

/// The keys Windows 11 has for it, which Explorer answers.
const KEYS: &str = "win+shift+r";

/// What asks the Snipping Tool itself, for where Explorer does not run.
const ADDRESS: &str = "ms-screenclip://capture/video?user-agent=Tessera";

pub struct RecordModule;

impl Module for RecordModule {
    fn name(&self) -> &'static str {
        "record"
    }

    fn register(&self, _: &mut WidgetRegistry) -> anyhow::Result<()> {
        Ok(())
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        actions.register("record", Action::new(|_, cx| record(cx)))
    }
}

fn record(cx: &mut App) {
    match Chord::parse(KEYS).filter(|_| explorer_running()) {
        Some(keys) => keys.press(),
        None => Actions::run("open", Some(ADDRESS), cx),
    }
}
