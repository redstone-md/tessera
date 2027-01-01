// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The program in front: its name, what can be done with it as a whole,
//! and the menus it has itself.

use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use gpui::{App, AsyncApp};

use crate::i18n::Language;
use crate::menu::MenuEntry;
use crate::modules::windows::is_files;
use crate::platform::{
    AppWindow, AppWindowId, Chord, FILES_NAME, MenuBar, ProgramEntry, ProgramEntryKind,
    ShowDesktop, program_name,
};

const ICON_HIDE: &str = "\u{e921}";
const ICON_SHOW: &str = "\u{e7c4}";
const ICON_QUIT: &str = "\u{e7e8}";

/// How long a window has to come back in front before the keys of a menu
/// entry are given up, and how often that is looked at.
const BACK_WITHIN: u32 = 20;
const LOOK: Duration = Duration::from_millis(25);

/// The program in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Front {
    pub name: String,
    /// Its window in front; none for the desktop.
    pub window: Option<AppWindowId>,
    /// The program file, which its windows are told by.
    program: Option<PathBuf>,
    /// Whether it is the file manager of Tessera, which the desktop
    /// belongs to as well.
    pub files: bool,
}

impl Front {
    /// What is in front while no window is.
    pub(super) fn desktop() -> Self {
        Self {
            name: FILES_NAME.to_owned(),
            window: None,
            program: None,
            files: true,
        }
    }

    /// The program in front now; none while it is a popup of Tessera.
    pub(super) fn now() -> Option<Self> {
        let front = AppWindowId::foreground()?;
        let windows = AppWindow::enumerate();
        let Some(window) = windows.iter().find(|window| window.id == front) else {
            let own = front.process() == std::process::id();
            return (!own || windows.iter().all(|window| window.id.is_minimized()))
                .then(Self::desktop);
        };
        let files = is_files(window);
        let program = window.program();
        let name = match (&window.executable, files) {
            (Some(path), false) => program_name(path),
            (None, false) => front.title(),
            (_, true) => FILES_NAME.to_owned(),
        };
        Some(Self {
            name: capitalized(&name),
            window: Some(front),
            program,
            files,
        })
    }

    /// The windows of the program.
    pub(super) fn windows(&self) -> Vec<AppWindowId> {
        { AppWindow::enumerate().into_iter() }
            .filter(|window| self.window.is_some() && window.program() == self.program)
            .map(|window| window.id)
            .collect()
    }

    /// The names of the menus the program has in a bar of its own.
    pub(super) fn menus(&self) -> Vec<(u32, String)> {
        self.window.map(MenuBar::names).unwrap_or_default()
    }

    /// What the menu at `index` of that bar holds.
    pub(super) fn read_menu(
        &self,
        index: u32,
    ) -> impl Future<Output = Vec<ProgramEntry>> + Send + 'static {
        let window = self.window;
        async move { window.map_or_else(Vec::new, |window| MenuBar::open(window, index)) }
    }

    /// The entries of a menu of the program itself.
    pub(super) fn own_entries(&self, read: Vec<ProgramEntry>) -> Vec<MenuEntry> {
        let Some(window) = self.window else {
            return Vec::new();
        };
        { read.into_iter() }
            .map(|entry| own_entry(window, entry))
            .collect()
    }

    /// What the menu under the name of the program holds.
    pub(super) fn entries(&self, language: Language) -> Vec<MenuEntry> {
        let named = |deed| format!("{} {}", language.say(deed), self.name);
        let (Some(window), windows) = (self.window, self.windows()) else {
            return vec![MenuEntry::new(
                ICON_SHOW,
                language.say("Show all windows"),
                |_| ShowDesktop::restore_all(),
            )];
        };
        let hidden = windows.clone();
        vec![
            MenuEntry::new(ICON_HIDE, named("Hide"), move |_| {
                for window in &hidden {
                    window.minimize();
                }
            }),
            MenuEntry::new(ICON_HIDE, language.say("Hide the others"), move |_| {
                ShowDesktop::minimize_others(window);
            }),
            MenuEntry::new(ICON_SHOW, language.say("Show all windows"), |_| {
                ShowDesktop::restore_all();
            }),
            MenuEntry::line(),
            MenuEntry::new(ICON_QUIT, named("Quit"), move |_| {
                for window in &windows {
                    window.close();
                }
            })
            .with_keys(Some("Alt+F4")),
        ]
    }

    /// Has the program take `chord` once its window is in front again,
    /// which the menu it was chosen in still keeps it from.
    pub(super) fn press(&self, chord: Chord, cx: &mut App) {
        let Some(window) = self.window else {
            return;
        };
        cx.spawn(async move |cx: &mut AsyncApp| {
            window.activate();
            for _ in 0..BACK_WITHIN {
                cx.background_executor().timer(LOOK).await;
                if AppWindowId::foreground() == Some(window) {
                    chord.press();
                    return;
                }
            }
            report!("the keys of a menu entry were not pressed: its window did not come back");
        })
        .detach();
    }
}

/// `name` as programs are spoken of, with a capital at its start.
fn capitalized(name: &str) -> String {
    let mut letters = name.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

fn own_entry(window: AppWindowId, entry: ProgramEntry) -> MenuEntry {
    let made = match entry.kind {
        ProgramEntryKind::Separator => return MenuEntry::line(),
        ProgramEntryKind::Command(id) => MenuEntry::new("", entry.text, move |_| {
            window.activate();
            MenuBar::run(window, id);
        }),
        ProgramEntryKind::Menu(entries) => {
            let entries = entries.into_iter().map(|entry| own_entry(window, entry));
            MenuEntry::submenu("", entry.text, entries.collect())
        }
    };
    made.with_keys(entry.keys)
        .checked(entry.checked)
        .disabled(!entry.enabled)
}
