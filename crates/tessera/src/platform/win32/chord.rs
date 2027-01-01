// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Keys pressed for the window in front, by which programs without a menu
//! bar of the classic kind do what their menus would.
#![allow(unsafe_code)]

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
};

use super::windows_key::MADE_HERE;

/// A key pressed while others are held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    /// The virtual key: for a letter, its capital.
    pub key: u16,
}

impl Chord {
    /// Has the window in front take the keys.
    pub fn press(self) {
        let held = [
            (self.control, VK_CONTROL),
            (self.shift, VK_SHIFT),
            (self.alt, VK_MENU),
        ];
        let held: Vec<VIRTUAL_KEY> = { held.into_iter() }
            .filter_map(|(wanted, key)| wanted.then_some(key))
            .collect();
        let pressed = VIRTUAL_KEY(self.key);
        let mut events: Vec<INPUT> = held.iter().map(|key| event(*key, true)).collect();
        events.extend([event(pressed, true), event(pressed, false)]);
        events.extend(held.iter().rev().map(|key| event(*key, false)));
        // SAFETY: the events outlive the call, which copies them.
        let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
        if sent as usize != events.len() {
            report!("Windows did not take the keys of a menu entry");
        }
    }
}

fn event(key: VIRTUAL_KEY, down: bool) -> INPUT {
    let flags = match down {
        true => KEYBD_EVENT_FLAGS(0),
        false => KEYEVENTF_KEYUP,
    };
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
