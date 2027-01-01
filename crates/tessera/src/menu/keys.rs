// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The keys of a menu. Its first window has the keyboard and hands each key
//! to the further list that was opened last.

use gpui::{Context, KeyDownEvent, Window};

use super::Menus;
use super::entry::{Deed, MenuEntry};
use super::view::MenuView;

/// What a key does in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Key {
    Next,
    Previous,
    First,
    Last,
    /// Into the further list of the entry.
    Into,
    /// Back to the menu the list belongs to.
    Back,
    Choose,
    Leave,
    /// To the next entry that starts with the letter.
    Letter(char),
}

impl Key {
    fn of(event: &KeyDownEvent) -> Option<Self> {
        let stroke = &event.keystroke;
        Some(match stroke.key.as_str() {
            "down" => Self::Next,
            "tab" if !stroke.modifiers.shift => Self::Next,
            "up" | "tab" => Self::Previous,
            "home" => Self::First,
            "end" => Self::Last,
            "right" => Self::Into,
            "left" | "backspace" => Self::Back,
            "enter" | "space" => Self::Choose,
            "escape" => Self::Leave,
            _ => {
                let typed = stroke.key_char.as_deref().unwrap_or(&stroke.key);
                let mut letters = typed.chars();
                match (letters.next(), letters.next()) {
                    (Some(letter), None) => Self::Letter(letter),
                    _ => return None,
                }
            }
        })
    }
}

/// The entry `key` goes to from the one at `from`, past those that cannot
/// be chosen and round the ends of the list.
fn reached(entries: &[MenuEntry], from: Option<usize>, key: Key) -> Option<usize> {
    let count = entries.len();
    let after = |from: Option<usize>| {
        let first = from.map_or(0, |from| from + 1);
        (0..count).map(move |step| (first + step) % count)
    };
    let usable = |at: &usize| entries[*at].usable();
    match key {
        Key::Next => after(from).find(usable),
        Key::First => after(None).find(usable),
        Key::Last => (0..count).rev().find(usable),
        Key::Previous => {
            let end = from.unwrap_or(0);
            (1..=count)
                .map(|step| (end + count * 2 - step) % count)
                .find(usable)
        }
        Key::Letter(letter) => {
            let starts = |at: &usize| {
                let first = entries[*at].label.chars().next();
                first.is_some_and(|first| first.to_lowercase().eq(letter.to_lowercase()))
            };
            after(from).filter(usable).find(starts)
        }
        Key::Into | Key::Back | Key::Choose | Key::Leave => None,
    }
}

impl MenuView {
    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = Key::of(event) else {
            return;
        };
        cx.stop_propagation();
        match key {
            Key::Leave => cx.defer(Menus::close),
            _ => {
                self.press(key, window, cx);
            }
        }
    }

    /// Does `key` here or in the further list that is open. `false` asks
    /// the menu this list belongs to to close it.
    fn press(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some((_, list)) = self.further() {
            let stays = list.update(cx, |list, window, cx| list.press(key, window, cx));
            if !stays.unwrap_or(false) {
                self.fold(cx);
            }
            return true;
        }
        let entries = self.entries();
        let active = self.active();
        match key {
            Key::Back => return self.is_root(),
            Key::Into | Key::Choose => {
                let Some(index) = active else {
                    return true;
                };
                match &entries[index].deed {
                    Deed::Open(_) => self.unfold(index, true, window, cx),
                    Deed::Act(action) if key == Key::Choose => {
                        let action = action.clone();
                        cx.defer(move |cx| {
                            action(cx);
                            Menus::close(cx);
                        });
                    }
                    _ => {}
                }
            }
            _ => {
                if let Some(index) = reached(&entries, active, key) {
                    self.light(Some(index), cx);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_pass_what_cannot_be_chosen() {
        let entry = |label: &'static str| MenuEntry::new("", label, |_| {});
        let entries = [
            MenuEntry::heading("File"),
            entry("Open"),
            MenuEntry::line(),
            entry("Close").disabled(true),
            entry("Copy"),
        ];
        let reached = |from, key| reached(&entries, from, key);
        assert_eq!(reached(None, Key::Next), Some(1));
        assert_eq!(reached(Some(1), Key::Next), Some(4));
        assert_eq!(reached(Some(4), Key::Next), Some(1));
        assert_eq!(reached(None, Key::Previous), Some(4));
        assert_eq!(reached(Some(1), Key::Previous), Some(4));
        assert_eq!(reached(Some(1), Key::Letter('c')), Some(4));
        assert_eq!(reached(None, Key::Last), Some(4));
    }
}
