// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the menu of a button of the dock offers: the documents and tasks
//! of its application, its windows, another window, starting it as an
//! administrator, its file, the window menu, pinning, and closing or
//! ending it.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use gpui::App;

use super::{DockItem, pin_name, repin, with, without};
use crate::actions::Actions;
use crate::i18n::Language;
use crate::menu::{MenuEntry, grouped};
use crate::platform::{
    AppWindow, AppWindowId, EXPLORER_APP_ID, FILES_APP, FILES_NAME, Launch, RunningProcess,
    Shortcut, app_id_of_program, reveal, shell_mode,
};
use crate::theme::{Controls, Theme};

/// How long End task waits for a window to close before it ends its
/// process: as long as Windows waits before it calls a window not
/// responding.
const HUNG_WAIT: Duration = Duration::from_secs(5);

const ICON_CLOSE: &str = "\u{e8bb}";
const ICON_NEW_WINDOW: &str = "\u{e78b}";
const ICON_PIN: &str = "\u{e718}";
const ICON_UNPIN: &str = "\u{e77a}";
const ICON_WINDOW: &str = "\u{e7c4}";
const ICON_ADMIN: &str = "\u{e7ef}";
const ICON_FOLDER: &str = "\u{e838}";
const ICON_WINDOW_MENU: &str = "\u{e700}";
const ICON_END: &str = "\u{e711}";
const ICON_KILL: &str = "\u{e7ba}";
const ICON_OPTIONS: &str = "\u{e713}";
const ICON_ALL: &str = "\u{e7c4}";
const ICON_HIDE: &str = "\u{ed1a}";

/// The identifier of the application of `item` that Windows keeps its
/// jump list by, and the program a document of the list opens with: the
/// packaged application, else the identifier its window states, else the
/// one Windows makes of its program file. The file manager of Tessera,
/// which takes Explorer's place, shows Explorer's list: Quick access and
/// the folders used lately. `None` where nothing is known.
pub(super) fn jump_app(item: &DockItem) -> Option<(String, Option<PathBuf>)> {
    if item.is_files() {
        return Some((EXPLORER_APP_ID.to_owned(), None));
    }
    let window = item.front();
    let pin = item.pin.as_ref();
    let packaged = window
        .and_then(|window| window.app_id.clone())
        .or_else(|| pin.and_then(|pin| pin.app.clone()));
    // A packaged application has no program file to hand a document to.
    let program = match packaged {
        Some(_) => None,
        None => window
            .and_then(|window| window.executable.clone())
            .or_else(|| pin.and_then(|pin| pin.program.clone())),
    };
    let app = packaged
        .or_else(|| window.and_then(|window| window.id.stated_app_id()))
        .or_else(|| program.as_deref().map(app_id_of_program))?;
    Some((app, program))
}

/// The jump list of the application of `item`: its pinned, frequent,
/// recent and own categories and its tasks, each under its title, as it
/// was read last (it is read again meanwhile).
fn jump_entries(item: &DockItem, cx: &mut App) -> Vec<MenuEntry> {
    match jump_app(item) {
        Some((app, program)) => crate::jump_menu::entries(&app, program.as_deref(), cx),
        None => Vec::new(),
    }
}

/// What starts another window of the application of `item`: the pinned
/// shortcut, or the program of its window in front. `None` for the file
/// manager, which is Tessera, and for a window nothing is known of.
pub(super) fn another(item: &DockItem) -> Option<Shortcut> {
    if let Some(pin) = &item.pin {
        return Some(pin.shortcut.clone());
    }
    let front = item.front().filter(|window| !window.is_own())?;
    let executable = front.program()?;
    Some(Shortcut {
        name: pin_name(&executable),
        path: executable,
    })
}

/// The file the application of `item` is started from, as Open file
/// location shows it: the pinned shortcut, or else the program file.
/// `None` for a packaged application and the file manager.
fn file_of(item: &DockItem) -> Option<PathBuf> {
    if item.is_files() {
        return None;
    }
    if let Some(pin) = &item.pin {
        return pin.app.is_none().then(|| pin.shortcut.path.clone());
    }
    let front = item.front()?;
    match front.app_id {
        Some(_) => None,
        None => front.executable.clone(),
    }
}

/// The program beside which Tessera runs when it is not the shell: ending
/// it ends the taskbar and the desktop of the user.
const EXPLORER: &str = "explorer.exe";

/// The process that ending the task of `window` ends: the process that
/// runs what it shows, which for a packaged application is not that of
/// its frame. `None` for a window of Tessera, for Explorer when it is the
/// shell, and for a frame that holds no application at the moment.
fn process_of(window: &AppWindow) -> Option<u32> {
    let explorer = { window.executable.as_deref() }
        .and_then(|executable| executable.file_name())
        .is_some_and(|name| name.eq_ignore_ascii_case(EXPLORER));
    if explorer && !shell_mode() {
        return None;
    }
    { window.id.content_process() }.filter(|&process| process != std::process::id())
}

/// The processes the windows `windows` would be ended with.
fn processes(windows: &[AppWindow]) -> Vec<u32> {
    let set: BTreeSet<u32> = windows.iter().filter_map(process_of).collect();
    set.into_iter().collect()
}

/// Ends the processes `processes`, on the thread it is called on.
fn end_now(processes: impl IntoIterator<Item = u32>) {
    for process in processes {
        if let Err(error) = RunningProcess::kill(process) {
            report!("{error:#}");
        }
    }
}

/// Ends the processes `processes` at once.
fn kill(processes: Vec<u32>, cx: &mut App) {
    cx.background_executor()
        .spawn(async move { end_now(processes) })
        .detach();
}

/// Asks `windows` to close, and ends the processes of those that are
/// still there and do not respond after [`HUNG_WAIT`], as End task of
/// Windows does. A window that answers, as one asking whether to save
/// does, is left to the user.
fn end_task(windows: Vec<AppWindowId>, cx: &mut App) {
    for id in &windows {
        id.close();
    }
    let executor = cx.background_executor().clone();
    executor
        .spawn({
            let executor = executor.clone();
            async move {
                executor.timer(HUNG_WAIT).await;
                let own = std::process::id();
                let hung: BTreeSet<u32> = { windows.iter() }
                    .filter(|id| id.exists())
                    .filter_map(|id| id.content())
                    .filter(|content| content.is_hung())
                    .map(|content| content.process())
                    .filter(|&process| process != 0 && process != own)
                    .collect();
                end_now(hung);
            }
        })
        .detach();
}

/// What the menu of a button offers, by what it is about.
struct DockEntries {
    windows: Vec<MenuEntry>,
    /// The documents and tasks of the application.
    jump: Vec<MenuEntry>,
    start: Vec<MenuEntry>,
    pin: Vec<MenuEntry>,
    /// Its file and its window.
    file: Vec<MenuEntry>,
    close: Vec<MenuEntry>,
    /// What ends it without asking it.
    end: Vec<MenuEntry>,
}

impl DockEntries {
    /// The menu as the taskbar of Windows has it: what the application
    /// offers, and closing it at the end.
    fn for_windows(self) -> Vec<MenuEntry> {
        let mut file = self.file;
        file.extend(self.pin);
        grouped([
            self.jump,
            self.windows,
            self.start,
            file,
            self.close,
            self.end,
        ])
    }

    /// The menu as the Dock of macOS has it: the windows, then what the
    /// application offers, with what is seldom asked for under Options,
    /// and `all`, what is done to all its windows.
    fn for_a_mac(self, all: Vec<MenuEntry>, language: Language) -> Vec<MenuEntry> {
        let options = grouped([self.pin, self.file, self.end]);
        let options = MenuEntry::submenu(ICON_OPTIONS, language.say("Options"), options);
        grouped([
            self.windows,
            self.jump,
            self.start,
            vec![options],
            all,
            self.close,
        ])
    }
}

/// What the menu of `item` offers.
pub(super) fn entries(item: &DockItem, cx: &mut App) -> Vec<MenuEntry> {
    let language = Language::of(cx);
    let mac = cx.global::<Theme>().controls == Controls::MacOs;
    let parts = DockEntries {
        windows: window_entries(item),
        jump: jump_entries(item, cx),
        start: start_entries(item, language),
        pin: pin_entries(item, mac, language),
        file: file_entries(item, language),
        close: close_entries(item, mac, language),
        end: end_entries(item, language),
    };
    match mac {
        true => parts.for_a_mac(all_entries(item, language), language),
        false => parts.for_windows(),
    }
}

/// The windows of `item`, where there are several.
fn window_entries(item: &DockItem) -> Vec<MenuEntry> {
    if item.windows.len() < 2 {
        return Vec::new();
    }
    { item.windows.iter().map(|window| window.id) }
        .map(|id| MenuEntry::new(ICON_WINDOW, id.title(), move |_| id.activate()))
        .collect()
}

/// Another window, or the first one.
fn start_entries(item: &DockItem, language: Language) -> Vec<MenuEntry> {
    if !item.is_files() && another(item).is_none() {
        return Vec::new();
    }
    let label = match item.front() {
        Some(_) => "New window",
        None => "Open",
    };
    let starts = StartAnother::of(item);
    let start = move |cx: &mut App| starts.start(cx);
    vec![MenuEntry::new(ICON_NEW_WINDOW, language.say(label), start)]
}

/// Starting it as an administrator, its file and the window menu.
fn file_entries(item: &DockItem, language: Language) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    if let Some(file) = file_of(item) {
        let elevated = file.clone();
        entries.push(MenuEntry::new(
            ICON_ADMIN,
            language.say("Run as administrator"),
            move |_| {
                Launch::new(&elevated)
                    .verb("runas")
                    .named(format!("`{}`", elevated.display()))
                    .start();
            },
        ));
        entries.push(MenuEntry::new(
            ICON_FOLDER,
            language.say("Open file location"),
            move |cx| show_file(file.clone(), cx),
        ));
    }
    if let Some(front) = item.front().map(|window| window.id) {
        entries.push(MenuEntry::new(
            ICON_WINDOW_MENU,
            language.say("Window menu"),
            move |cx| {
                // The menu of the dock closes first.
                cx.defer(move |cx| crate::window_menu::open(front, cx));
            },
        ));
    }
    entries
}

/// Shows `file` in its folder.
fn show_file(file: PathBuf, cx: &mut App) {
    cx.background_executor()
        .spawn(async move {
            if let Err(error) = reveal(&file) {
                report!(
                    "`{}` was not shown in its folder: {error:#}",
                    file.display()
                );
            }
        })
        .detach();
}

/// Pinning it or no longer; on a `mac` one entry with a mark says both.
fn pin_entries(item: &DockItem, mac: bool, language: Language) -> Vec<MenuEntry> {
    const KEEP: &str = "Keep in the Dock";
    if let Some(pin) = &item.pin {
        let name = pin.shortcut.name.clone();
        let label = if mac { KEEP } else { "Unpin" };
        let unpin = move |cx: &mut App| repin(cx, |pins| without(pins, &name));
        return vec![MenuEntry::new(ICON_UNPIN, language.say(label), unpin).checked(mac)];
    }
    let executable = { item.front() }
        .filter(|window| !window.is_own())
        .and_then(AppWindow::program);
    let name = match executable {
        Some(file) => pin_name(&file),
        None if item.is_files() => FILES_NAME.to_owned(),
        None => return Vec::new(),
    };
    let label = if mac { KEEP } else { "Pin to the dock" };
    let pin = move |cx: &mut App| repin(cx, |pins| with(pins, &name));
    vec![MenuEntry::new(ICON_PIN, language.say(label), pin)]
}

/// Showing all the windows of `item` side by side, and putting them away.
fn all_entries(item: &DockItem, language: Language) -> Vec<MenuEntry> {
    let Some(front) = item.front().map(|window| window.id) else {
        return Vec::new();
    };
    let ids: Vec<AppWindowId> = item.windows.iter().map(|window| window.id).collect();
    vec![
        MenuEntry::new(ICON_ALL, language.say("Show all windows"), move |cx| {
            // Task View shows the windows of the application in front.
            cx.defer(move |cx| {
                front.activate();
                Actions::run("present-windows", Some("app"), cx);
            });
        }),
        MenuEntry::new(ICON_HIDE, language.say("Hide"), move |_| {
            for id in &ids {
                id.minimize();
            }
        }),
    ]
}

/// Closing the windows of `item`, which on a `mac` is quitting it.
fn close_entries(item: &DockItem, mac: bool, language: Language) -> Vec<MenuEntry> {
    let ids: Vec<AppWindowId> = item.windows.iter().map(|window| window.id).collect();
    let label = match ids.len() {
        0 => return Vec::new(),
        _ if mac => "Quit",
        1 => "Close window",
        _ => "Close all windows",
    };
    let close = move |_: &mut App| {
        for id in &ids {
            id.close();
        }
    };
    vec![MenuEntry::new(ICON_CLOSE, language.say(label), close)]
}

/// Ending the task or the process of `item`.
fn end_entries(item: &DockItem, language: Language) -> Vec<MenuEntry> {
    let processes = processes(&item.windows);
    if processes.is_empty() {
        return Vec::new();
    }
    // Only the windows whose task may be ended are closed by End task.
    let windows: Vec<AppWindowId> = { item.windows.iter() }
        .filter(|window| process_of(window).is_some())
        .map(|window| window.id)
        .collect();
    vec![
        MenuEntry::new(ICON_END, language.say("End task"), move |cx| {
            end_task(windows.clone(), cx);
        }),
        MenuEntry::new(ICON_KILL, language.say("Kill process"), move |cx| {
            kill(processes.clone(), cx);
        }),
    ]
}

/// What starts another window of an application, kept for a menu entry
/// or a key after the button it was read from changed.
pub(super) enum StartAnother {
    Files,
    Shortcut(Shortcut),
    Nothing,
}

impl StartAnother {
    pub(super) fn of(item: &DockItem) -> Self {
        if item.is_files() {
            return Self::Files;
        }
        match another(item) {
            Some(shortcut) => Self::Shortcut(shortcut),
            None => Self::Nothing,
        }
    }

    pub(super) fn start(&self, cx: &mut App) {
        match self {
            Self::Files => Actions::run("files", None, cx),
            Self::Shortcut(shortcut) => shortcut.launch(),
            Self::Nothing => {}
        }
    }
}

/// Whether `window` is one of the file manager of Tessera.
pub fn is_files(window: &AppWindow) -> bool {
    window.is_own() && window.app_id.as_deref() == Some(FILES_APP)
}
