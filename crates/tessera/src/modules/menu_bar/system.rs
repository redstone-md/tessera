// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The menu behind the mark of Tessera: this computer, its settings, and
//! leaving it.

use crate::actions::Actions;
use crate::i18n::Language;
use crate::menu::MenuEntry;
use crate::platform::{Launch, PowerAction};
use crate::shell::Shell;

/// The settings of Tessera and the dialog that asks how to leave.
const SETTINGS: &str = "settings";
const POWER_DIALOG: &str = "power-dialog";

pub(super) fn entries(language: Language) -> Vec<MenuEntry> {
    let say = |text| language.say(text);
    let open = |glyph, label, target: &'static str| {
        MenuEntry::new(glyph, say(label), move |_| Launch::new(target).start())
    };
    let power = |glyph, label, action: PowerAction| {
        MenuEntry::new(glyph, say(label), move |_| action.perform())
    };
    vec![
        open("\u{e946}", "About this PC", "ms-settings:about"),
        MenuEntry::line(),
        MenuEntry::new("\u{e713}", say("Tessera settings"), |cx| {
            Shell::toggle_popup(SETTINGS, cx);
        }),
        open("\u{e770}", "Windows settings", "ms-settings:"),
        open("\u{e719}", "Microsoft Store", "ms-windows-store:"),
        MenuEntry::line(),
        open("\u{e9d9}", "Task Manager", "taskmgr.exe").with_keys(Some("Ctrl+Shift+Esc")),
        MenuEntry::line(),
        power("\u{e708}", "Sleep", PowerAction::Sleep),
        MenuEntry::new("\u{e7e8}", say("Restart or shut down…"), |cx| {
            Actions::run(POWER_DIALOG, None, cx);
        }),
        MenuEntry::line(),
        power("\u{e72e}", "Lock", PowerAction::Lock).with_keys(Some("Win+L")),
        power("\u{f3b1}", "Sign out", PowerAction::SignOut),
    ]
}
