// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The menus of a program that has no menu bar Tessera can read: what
//! nearly all programs understand, done by the keys they understand it by,
//! and what Tessera does with their windows itself.

use super::program::Front;
use crate::files::Files;
use crate::i18n::Language;
use crate::menu::MenuEntry;
use crate::platform::{AppWindowId, Chord, Launch, known_folder_path};
use crate::snap::Snapper;

const DOCUMENTATION: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "#readme");

/// The virtual keys that are no letters or digits.
const F1: u16 = 0x70;
const F11: u16 = 0x7a;
const PLUS: u16 = 0xbb;
const MINUS: u16 = 0xbd;

/// The places the file manager can go to, by the names Windows knows the
/// folders by.
const FOLDERS: [(&str, &str, &str); 6] = [
    ("\u{e8fc}", "Desktop", "Desktop"),
    ("\u{e8a5}", "Documents", "Personal"),
    ("\u{e896}", "Downloads", "Downloads"),
    ("\u{eb9f}", "Pictures", "My Pictures"),
    ("\u{e8d6}", "Music", "My Music"),
    ("\u{e714}", "Videos", "My Video"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Common {
    File,
    Edit,
    View,
    Go,
    Window,
    Help,
}

const fn control(key: u8) -> Chord {
    Chord {
        control: true,
        shift: false,
        alt: false,
        windows: false,
        key: key as u16,
    }
}

const fn alone(key: u16) -> Chord {
    Chord {
        control: false,
        shift: false,
        alt: false,
        windows: false,
        key,
    }
}

impl Common {
    /// The menus `front` is shown with.
    pub(super) fn of(front: &Front) -> impl Iterator<Item = Self> + use<> {
        let (files, window) = (front.files, front.window.is_some());
        let all = [
            Self::File,
            Self::Edit,
            Self::View,
            Self::Go,
            Self::Window,
            Self::Help,
        ];
        all.into_iter().filter(move |menu| match menu {
            Self::Go => files,
            // The desktop has no window to do these to.
            Self::Edit | Self::View | Self::Window => window,
            Self::File | Self::Help => true,
        })
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Go => "Go",
            Self::Window => "Window",
            Self::Help => "Help",
        }
    }

    pub(super) fn entries(self, front: &Front, language: Language) -> Vec<MenuEntry> {
        let keys = |glyph, label, keys: &'static str, chord: Chord| {
            let front = front.clone();
            MenuEntry::new(glyph, language.say(label), move |cx| front.press(chord, cx))
                .with_keys(Some(keys))
        };
        match self {
            Self::File if front.window.is_none() => vec![new_files_window(language)],
            Self::File => {
                let close = front.window.map(|window| {
                    MenuEntry::new("\u{e8bb}", language.say("Close the window"), move |_| {
                        window.close();
                    })
                });
                let save_as = Chord {
                    shift: true,
                    ..control(b'S')
                };
                let mut entries = match front.files {
                    true => vec![new_files_window(language)],
                    false => vec![
                        keys("\u{e78b}", "New", "Ctrl+N", control(b'N')),
                        keys("\u{e838}", "Open…", "Ctrl+O", control(b'O')),
                        MenuEntry::line(),
                        keys("\u{e74e}", "Save", "Ctrl+S", control(b'S')),
                        keys("\u{e792}", "Save as…", "Ctrl+Shift+S", save_as),
                        MenuEntry::line(),
                        keys("\u{e749}", "Print…", "Ctrl+P", control(b'P')),
                    ],
                };
                entries.push(MenuEntry::line());
                entries.extend(close);
                entries
            }
            Self::Edit => vec![
                keys("\u{e7a7}", "Undo", "Ctrl+Z", control(b'Z')),
                keys("\u{e7a6}", "Redo", "Ctrl+Y", control(b'Y')),
                MenuEntry::line(),
                keys("\u{e8c6}", "Cut", "Ctrl+X", control(b'X')),
                keys("\u{e8c8}", "Copy", "Ctrl+C", control(b'C')),
                keys("\u{e77f}", "Paste", "Ctrl+V", control(b'V')),
                keys("\u{e8b3}", "Select all", "Ctrl+A", control(b'A')),
                MenuEntry::line(),
                keys("\u{e721}", "Find…", "Ctrl+F", control(b'F')),
            ],
            Self::View => {
                let zoom = |key| Chord {
                    control: true,
                    ..alone(key)
                };
                vec![
                    keys("\u{e8a3}", "Zoom in", "Ctrl++", zoom(PLUS)),
                    keys("\u{e71f}", "Zoom out", "Ctrl+−", zoom(MINUS)),
                    keys("\u{e71e}", "Actual size", "Ctrl+0", control(b'0')),
                    MenuEntry::line(),
                    keys("\u{e740}", "Full screen", "F11", alone(F11)),
                ]
            }
            Self::Go => places(language),
            Self::Window => { front.window }
                .map(|window| window_entries(window, front, language))
                .unwrap_or_default(),
            Self::Help => {
                let help = front.window.filter(|_| !front.files);
                let help = help.map(|_| keys("\u{e897}", "Help of the program", "F1", alone(F1)));
                let own = MenuEntry::new("\u{e736}", language.say("Tessera on GitHub"), |_| {
                    Launch::new(DOCUMENTATION).start();
                });
                help.into_iter().chain([own]).collect()
            }
        }
    }
}

fn new_files_window(language: Language) -> MenuEntry {
    MenuEntry::new("\u{e78b}", language.say("New window"), |cx| {
        Files::open(Files::home(), cx);
    })
}

/// Where the file manager can go.
fn places(language: Language) -> Vec<MenuEntry> {
    let named = |glyph, label, name: &'static str| {
        MenuEntry::new(glyph, language.say(label), move |cx| {
            Files::open_named(name, cx);
        })
    };
    let mut entries = vec![
        named("\u{e80f}", "Home", "home"),
        named("\u{e7f4}", "This PC", "computer"),
        MenuEntry::line(),
    ];
    entries.extend(FOLDERS.map(|(glyph, label, folder)| {
        MenuEntry::new(
            glyph,
            language.say(label),
            move |cx| match known_folder_path(folder) {
                Some(path) => Files::open_named(&path.to_string_lossy(), cx),
                None => report!("Windows knows no folder `{folder}`"),
            },
        )
    }));
    entries.extend([
        MenuEntry::line(),
        MenuEntry::new("\u{e74d}", language.say("Recycle Bin"), |cx| {
            Files::open_recycle_bin(cx);
        }),
    ]);
    entries
}

/// What can be done with `window`, and the windows of its program.
fn window_entries(window: AppWindowId, front: &Front, language: Language) -> Vec<MenuEntry> {
    let snap = |glyph, label, place: &'static str| {
        MenuEntry::new(glyph, language.say(label), move |cx| {
            Snapper::snap_window(window, place, cx);
        })
    };
    let zoom = match window.is_maximized() {
        true => snap("\u{e923}", "Restore the size of the window", "restore"),
        false => snap("\u{e922}", "Maximize the window", "maximize"),
    };
    let mut entries = vec![
        MenuEntry::new("\u{e921}", language.say("Minimize the window"), move |_| {
            window.minimize();
        }),
        zoom,
        MenuEntry::line(),
        snap("\u{e90c}", "Snap to the left half", "left-half"),
        snap("\u{e90d}", "Snap to the right half", "right-half"),
        MenuEntry::line(),
    ];
    entries.extend({ front.windows().into_iter() }.map(|other| {
        MenuEntry::new("\u{e737}", other.title(), move |_| other.activate())
            .checked(other == window)
    }));
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_offers_places_and_nothing_that_needs_a_window() {
        let menus: Vec<Common> = Common::of(&Front::desktop()).collect();
        assert_eq!(menus, [Common::File, Common::Go, Common::Help]);
    }
}
