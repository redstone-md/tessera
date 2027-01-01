// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The menu bar of a window of another program, where it has one of the
//! classic kind.
#![allow(unsafe_code)]

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED,
    MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, PostMessageW,
    SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COMMAND, WM_INITMENU, WM_INITMENUPOPUP,
};
use windows::core::PWSTR;

use super::AppWindowId;

/// How long a program has to make a menu ready, in milliseconds.
const READY_WITHIN: u32 = 200;

/// The longest text of an entry, and how deep menus may hold menus.
const LONGEST: usize = 256;
const DEEPEST: usize = 4;

/// An entry of a menu of another program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramEntry {
    /// Without the mark of the letter that takes it.
    pub text: String,
    /// The keys that do the same, as the program writes them.
    pub keys: Option<String>,
    pub enabled: bool,
    pub checked: bool,
    pub kind: ProgramEntryKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramEntryKind {
    Separator,
    /// The number the window does it by.
    Command(u32),
    Menu(Vec<ProgramEntry>),
}

/// `text` of a menu: what it says, without the mark of its letter, and
/// the keys written after it.
fn parted(text: &str) -> (String, Option<String>) {
    let (name, keys) = match text.split_once(['\t', '\u{8}']) {
        Some((name, keys)) => (name, Some(keys.trim().to_owned())),
        None => (text, None),
    };
    // Two marks stand for one that is shown.
    let name = name.replace("&&", "\0").replace('&', "").replace('\0', "&");
    (name.trim().to_owned(), keys.filter(|keys| !keys.is_empty()))
}

/// What is read of the entry at `index` of `menu`, and the menu it opens.
fn read_entry(menu: HMENU, index: u32) -> Option<(ProgramEntry, HMENU)> {
    let mut text = [0_u16; LONGEST];
    let mut info = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_STRING | MIIM_SUBMENU,
        dwTypeData: PWSTR(text.as_mut_ptr()),
        cch: LONGEST as u32,
        ..Default::default()
    };
    // SAFETY: `info` is correctly sized and names a buffer of the length
    // it gives, which outlives the call; a menu that is gone makes it fail.
    unsafe { GetMenuItemInfoW(menu, index, true, &raw mut info) }.ok()?;
    let length = (info.cch as usize).min(LONGEST);
    let (text, keys) = parted(&String::from_utf16_lossy(&text[..length]));
    let kind = match info.fType.contains(MFT_SEPARATOR) {
        true => ProgramEntryKind::Separator,
        false => ProgramEntryKind::Command(info.wID),
    };
    let entry = ProgramEntry {
        text,
        keys,
        // Two bits, for greyed and for disabled, and either stands alone.
        enabled: info.fState.0 & MFS_DISABLED.0 == 0,
        checked: info.fState.contains(MFS_CHECKED),
        kind,
    };
    Some((entry, info.hSubMenu))
}

fn count(menu: HMENU) -> u32 {
    // SAFETY: a menu that is gone makes the call fail.
    u32::try_from(unsafe { GetMenuItemCount(Some(menu)) }).unwrap_or(0)
}

fn bar_of(window: AppWindowId) -> Option<HMENU> {
    // SAFETY: a window that is gone has no menu.
    let menu = unsafe { GetMenu(window.hwnd()) };
    (!menu.is_invalid()).then_some(menu)
}

/// Tells `hwnd` something about its menus and waits for it a moment.
fn tell(hwnd: HWND, message: u32, menu: HMENU, more: isize) {
    // SAFETY: the message carries no pointers, and one that hangs is not
    // waited for.
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            message,
            WPARAM(menu.0 as usize),
            LPARAM(more),
            SMTO_ABORTIFHUNG,
            READY_WITHIN,
            None,
        );
    }
}

/// The entries of `menu`, the one at `index` of its parent, once its
/// window made it ready as it does before it shows it.
fn entries_of(hwnd: HWND, menu: HMENU, index: u32, depth: usize) -> Vec<ProgramEntry> {
    tell(hwnd, WM_INITMENUPOPUP, menu, index as isize);
    (0..count(menu))
        .filter_map(|index| {
            let (mut entry, further) = read_entry(menu, index)?;
            if !further.is_invalid() {
                let deeper = depth + 1 < DEEPEST;
                entry.kind = ProgramEntryKind::Menu(match deeper {
                    true => entries_of(hwnd, further, index, depth + 1),
                    false => Vec::new(),
                });
            }
            let named = !entry.text.is_empty() || entry.kind == ProgramEntryKind::Separator;
            named.then_some(entry)
        })
        .collect()
}

/// A menu bar of the classic kind.
pub struct MenuBar;

impl MenuBar {
    /// The names of the menus in the bar of `window`, each with its place;
    /// none where the window has no bar Windows knows of.
    pub fn names(window: AppWindowId) -> Vec<(u32, String)> {
        let Some(bar) = bar_of(window) else {
            return Vec::new();
        };
        (0..count(bar))
            .filter_map(|index| {
                let (entry, further) = read_entry(bar, index)?;
                (!entry.text.is_empty() && !further.is_invalid()).then_some((index, entry.text))
            })
            .collect()
    }

    /// The entries of the menu at `index` in the bar of `window`. It waits
    /// for the program, so it is not for the thread that draws.
    pub fn open(window: AppWindowId, index: u32) -> Vec<ProgramEntry> {
        let Some(bar) = bar_of(window) else {
            return Vec::new();
        };
        let hwnd = window.hwnd();
        tell(hwnd, WM_INITMENU, bar, 0);
        // SAFETY: a menu that is gone gives none.
        let menu =
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetSubMenu(bar, index as i32) };
        match menu.is_invalid() {
            true => Vec::new(),
            false => entries_of(hwnd, menu, index, 0),
        }
    }

    /// Has `window` do the command `id` of its menus.
    pub fn run(window: AppWindowId, id: u32) {
        // SAFETY: the message carries a number only; a window that is gone
        // makes the call fail.
        let sent = unsafe {
            PostMessageW(
                Some(window.hwnd()),
                WM_COMMAND,
                WPARAM(id as usize),
                LPARAM(0),
            )
        };
        if let Err(error) = sent {
            report!("the program was not told of its menu entry: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateMenu, CreatePopupMenu, CreateWindowExW, DestroyWindow, MF_CHECKED,
        MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{PCWSTR, w};

    use super::*;

    #[test]
    fn the_menus_of_a_window_are_read_as_it_has_them() {
        // SAFETY: the menus and the window are made here and live until
        // the window is destroyed, which takes its menus with it.
        unsafe {
            let (bar, file) = (CreateMenu().unwrap(), CreatePopupMenu().unwrap());
            AppendMenuW(file, MF_STRING, 7, w!("&Save\tCtrl+S")).unwrap();
            AppendMenuW(file, MF_SEPARATOR, 0, PCWSTR::null()).unwrap();
            AppendMenuW(file, MF_STRING | MF_GRAYED | MF_CHECKED, 8, w!("Wrap")).unwrap();
            AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("&File")).unwrap();
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("menus"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                200,
                100,
                None,
                Some(bar),
                None,
                None,
            )
            .unwrap();
            let id = AppWindowId::from_raw(window.0 as isize);
            assert_eq!(MenuBar::names(id), [(0, "File".to_owned())]);
            let [save, line, wrap] = &MenuBar::open(id, 0)[..] else {
                panic!("the menu has three entries");
            };
            assert_eq!(save.kind, ProgramEntryKind::Command(7));
            assert_eq!(
                (save.text.as_str(), save.keys.as_deref()),
                ("Save", Some("Ctrl+S"))
            );
            assert!(save.enabled && !save.checked);
            assert_eq!(line.kind, ProgramEntryKind::Separator);
            assert!(!wrap.enabled && wrap.checked);
            DestroyWindow(window).unwrap();
        }
    }

    #[test]
    fn the_text_of_an_entry_is_taken_apart() {
        let keys = |keys: &str| Some(keys.to_owned());
        assert_eq!(
            parted("&Open...\tCtrl+O"),
            ("Open...".into(), keys("Ctrl+O"))
        );
        assert_eq!(parted("Save && quit"), ("Save & quit".into(), None));
        assert_eq!(parted("E&xit\t"), ("Exit".into(), None));
    }
}
