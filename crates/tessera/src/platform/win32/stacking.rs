// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The order of the windows of the shell that are above all others, which
//! Windows leaves to whoever was raised last.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDPREV, GetWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};

use super::NativeSurface;

/// How many windows are looked through at most: the order may change
/// meanwhile, which could have the search go round.
const MOST_WINDOWS: usize = 2000;

impl NativeSurface {
    /// Puts the window right over the topmost of `others` that lies over
    /// it; what lies over all of them, as a menu, stays over this one.
    pub fn raise_over(self, others: &[Self]) {
        let above = |window: HWND| {
            // SAFETY: the call only reads the order of windows, and fails
            // for one that is gone or the first.
            unsafe { GetWindow(window, GW_HWNDPREV) }.ok()
        };
        let over = std::iter::successors(above(self.hwnd), |window| above(*window));
        let Some(highest) = { over }
            .take(MOST_WINDOWS)
            .filter(|window| others.iter().any(|other| other.hwnd == *window))
            .last()
        else {
            return;
        };
        let after = above(highest).unwrap_or(HWND_TOPMOST);
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: `hwnd` belongs to a live window owned by this thread, and
        // the call only changes its place in the order of windows.
        let raised = unsafe { SetWindowPos(self.hwnd, Some(after), 0, 0, 0, 0, flags) };
        if let Err(error) = raised {
            report!("a window of the shell stays under a bar: {error}");
        }
    }
}
