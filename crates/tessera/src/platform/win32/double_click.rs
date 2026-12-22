// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How far apart the clicks of a double click may be.

#![allow(unsafe_code)]

use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

/// The longest time between the clicks of a double click, as the user set
/// it in Windows.
pub fn double_click_time() -> Duration {
    // SAFETY: the call takes no arguments.
    Duration::from_millis(unsafe { GetDoubleClickTime() }.into())
}
