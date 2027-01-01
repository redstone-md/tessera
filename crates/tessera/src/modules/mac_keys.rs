// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The keys of a Mac (`mac_keys = true`): Alt, which is where Command is
//! on a keyboard of Apple, does with a letter what Command does there. Most
//! programs of Windows do the same with Ctrl, so the keys are pressed for
//! the window in front that way; the others are actions of Tessera.
//!
//! The module brings two actions a `[[key]]` can name as well:
//! `press-keys` presses the keys its `arg` names for the window in front,
//! and `program` hides or quits the program in front.

use crate::actions::{Action, Actions};
use crate::config::KeyConfig;
use crate::module::{Module, WidgetRegistry};
use crate::platform::{AppWindow, AppWindowId, Chord};

const PRESS: &str = "press-keys";
const PROGRAM: &str = "program";

/// The keys with Alt for which the window in front gets others.
const PRESSED: [(&str, &str); 28] = [
    ("alt+a", "ctrl+a"),
    ("alt+b", "ctrl+b"),
    ("alt+c", "ctrl+c"),
    ("alt+f", "ctrl+f"),
    ("alt+i", "ctrl+i"),
    ("alt+k", "ctrl+k"),
    ("alt+l", "ctrl+l"),
    ("alt+n", "ctrl+n"),
    ("alt+o", "ctrl+o"),
    ("alt+p", "ctrl+p"),
    ("alt+r", "ctrl+r"),
    ("alt+s", "ctrl+s"),
    ("alt+t", "ctrl+t"),
    ("alt+u", "ctrl+u"),
    ("alt+v", "ctrl+v"),
    ("alt+w", "ctrl+w"),
    ("alt+x", "ctrl+x"),
    ("alt+z", "ctrl+z"),
    ("alt+0", "ctrl+0"),
    ("alt+plus", "ctrl+plus"),
    ("alt+minus", "ctrl+minus"),
    ("alt+comma", "ctrl+comma"),
    ("alt+shift+z", "ctrl+y"),
    ("alt+shift+n", "ctrl+shift+n"),
    ("alt+shift+s", "ctrl+shift+s"),
    ("alt+shift+t", "ctrl+shift+t"),
    ("alt+shift+v", "ctrl+shift+v"),
    // The panel of emoji, which a Mac opens with Control, Command and
    // Space.
    ("ctrl+alt+space", "win+period"),
];

/// The keys that do an action, with what it is done with.
const DONE: [(&str, &str, Option<&str>); 14] = [
    ("alt+space", "search", Some("search")),
    ("alt+tab", "switcher", Some("next")),
    ("alt+shift+tab", "switcher", Some("previous")),
    ("alt+backquote", "switcher", Some("app-next")),
    ("alt+shift+backquote", "switcher", Some("app-previous")),
    ("alt+h", PROGRAM, Some("hide")),
    ("alt+q", PROGRAM, Some("quit")),
    ("alt+m", "snap", Some("minimize")),
    ("ctrl+up", "taskview", None),
    ("ctrl+down", "present-windows", Some("app")),
    ("alt+shift+3", "screenshot", None),
    ("alt+shift+4", "open", Some("ms-screenclip:")),
    ("alt+shift+5", "open", Some("ms-screenclip:")),
    ("win+alt+escape", "open", Some("taskmgr.exe")),
];

/// The keys of a Mac as entries of the configuration.
pub fn keys() -> impl Iterator<Item = KeyConfig> {
    let pressed = PRESSED.map(|(press, keys)| (press, PRESS, Some(keys)));
    { pressed.into_iter().chain(DONE) }.map(|(press, action, arg)| KeyConfig {
        press: press.to_owned(),
        action: Some(action.to_owned()),
        arg: arg.map(str::to_owned),
        ..KeyConfig::default()
    })
}

pub struct MacKeysModule;

impl Module for MacKeysModule {
    fn name(&self) -> &'static str {
        "mac-keys"
    }

    fn register(&self, _: &mut WidgetRegistry) -> anyhow::Result<()> {
        Ok(())
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        let chord = |arg: Option<&str>| arg.and_then(Chord::parse);
        let press = Action::new(move |arg, _| {
            if let Some(chord) = chord(arg) {
                chord.press();
            }
        });
        let press = press.checking(move |arg| {
            chord(arg).map(|_| ()).ok_or_else(|| {
                "`press-keys` takes keys to hold and a key joined by +, as `ctrl+c`".to_owned()
            })
        });
        actions.register(PRESS, press)?;
        let program = Action::new(|arg, _| of_program(arg)).checking(|arg| match arg {
            Some("hide" | "quit") => Ok(()),
            _ => Err("`program` takes `hide` or `quit`".to_owned()),
        });
        actions.register(PROGRAM, program)
    }
}

/// Minimizes the windows of the program in front with `hide`, and asks
/// them to close with `quit`.
fn of_program(arg: Option<&str>) {
    let Some(front) = AppWindowId::foreground() else {
        return;
    };
    let windows = AppWindow::enumerate();
    // The desktop and the bars are in front at times and are no program.
    let Some(program) = { windows.iter() }.find(|window| window.id == front) else {
        return;
    };
    let program = program.program();
    for window in windows.iter().filter(|window| window.program() == program) {
        match arg {
            Some("hide") => {
                window.id.minimize();
            }
            _ => window.id.close(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Press;

    #[test]
    fn every_key_of_a_mac_can_be_held_and_is_there_once() {
        let mut seen = std::collections::BTreeSet::new();
        for key in keys() {
            let press = Press::parse(&key.press).and_then(|press| press.written());
            assert!(press.is_some(), "{}", key.press);
            assert!(seen.insert(press), "{} is there twice", key.press);
            if key.action.as_deref() == Some(PRESS) {
                assert!(key.arg.as_deref().and_then(Chord::parse).is_some());
            }
        }
    }
}
