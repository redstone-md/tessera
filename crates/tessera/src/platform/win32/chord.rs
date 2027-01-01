// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Keys pressed for the window in front, by which programs without a menu
//! bar of the classic kind do what their menus would.
#![allow(unsafe_code)]

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LCONTROL, VK_LMENU,
    VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
};

use super::hotkeys::Hotkey;
use super::windows_key::MADE_HERE;

/// The keys that are held while others are pressed, each on both sides of
/// the keyboard.
const HELD: [[VIRTUAL_KEY; 2]; 4] = [
    [VK_LCONTROL, VK_RCONTROL],
    [VK_LSHIFT, VK_RSHIFT],
    [VK_LMENU, VK_RMENU],
    [VK_LWIN, VK_RWIN],
];

/// No key of a keyboard, pressed so that Alt or the Windows key was not
/// alone: one that goes up by itself opens a menu. Ctrl does not do, as
/// with it the window is not told that Alt is held.
const MASK: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// A key pressed while others are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chord {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    pub windows: bool,
    /// The virtual key: for a letter, its capital.
    pub key: u16,
}

impl Chord {
    /// The keys `text` names, as a `[[key]]` names those it is pressed by.
    pub fn parse(text: &str) -> Option<Self> {
        let Hotkey { modifiers, key, .. } = Hotkey::parse(0, text)?;
        Some(Self {
            control: modifiers.control,
            shift: modifiers.shift,
            alt: modifiers.alt,
            windows: modifiers.windows,
            key: key.into(),
        })
    }

    /// Has the window in front take the keys.
    pub fn press(self) {
        let down: Vec<VIRTUAL_KEY> = { HELD.as_flattened().iter().copied() }
            // SAFETY: the call takes a key and only reads its state.
            .filter(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0)
            .collect();
        let events = { self.strokes(&down).into_iter() }.map(|(key, down)| event(key, down));
        let events: Vec<INPUT> = events.collect();
        // SAFETY: the events outlive the call, which copies them.
        let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
        if sent as usize != events.len() {
            report!("Windows did not take the keys pressed for a program");
        }
    }

    /// The keys that go down, with `true`, and up, while the user holds
    /// those of `down`. Those the chord does without are let go of for it
    /// and held again after it.
    fn strokes(self, down: &[VIRTUAL_KEY]) -> Vec<(VIRTUAL_KEY, bool)> {
        let wanted = [self.control, self.shift, self.alt, self.windows];
        let (mut pressed, mut lifted) = (Vec::new(), Vec::new());
        for (sides, wanted) in HELD.into_iter().zip(wanted) {
            let held = sides.into_iter().filter(|key| down.contains(key));
            match wanted {
                true if held.clone().next().is_none() => pressed.push(sides[0]),
                true => {}
                false => lifted.extend(held),
            }
        }
        let key = VIRTUAL_KEY(self.key);
        let mask: &[_] = match lifted.is_empty() {
            true => &[],
            false => &[(MASK, true), (MASK, false)],
        };
        let mut strokes = mask.to_vec();
        strokes.extend(pressed.iter().map(|key| (*key, true)));
        strokes.extend(lifted.iter().map(|key| (*key, false)));
        strokes.extend([(key, true), (key, false)]);
        strokes.extend(pressed.iter().rev().map(|key| (*key, false)));
        strokes.extend(lifted.iter().map(|key| (*key, true)));
        // And again before the user lets go of it.
        strokes.extend(mask);
        strokes
    }
}

fn event(key: VIRTUAL_KEY, down: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    // Only this tells the two sides of these keys apart.
    if [VK_RCONTROL, VK_RMENU, VK_LWIN, VK_RWIN].contains(&key) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                dwExtraInfo: MADE_HERE,
                ..Default::default()
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_the_chord_does_without_is_let_go_of_meanwhile() {
        let copy = Chord::parse("ctrl+c").unwrap();
        let c = VIRTUAL_KEY(b'C'.into());
        let plain = [
            (VK_LCONTROL, true),
            (c, true),
            (c, false),
            (VK_LCONTROL, false),
        ];
        assert_eq!(copy.strokes(&[]), plain);
        assert_eq!(
            copy.strokes(&[VK_LMENU]),
            [
                (MASK, true),
                (MASK, false),
                (VK_LCONTROL, true),
                (VK_LMENU, false),
                (c, true),
                (c, false),
                (VK_LCONTROL, false),
                (VK_LMENU, true),
                (MASK, true),
                (MASK, false),
            ]
        );
        // One the chord needs stays down.
        assert_eq!(copy.strokes(&[VK_RCONTROL]), [(c, true), (c, false)]);
    }
}
