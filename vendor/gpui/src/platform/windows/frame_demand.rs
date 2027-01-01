use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use windows::Win32::Foundation::HWND;

/// Which windows wait for a frame. The thread that asks the windows for
/// frames sleeps while there are none, rather than waking itself and every
/// window at each refresh of the display.
pub(crate) struct FrameDemand {
    windows: Mutex<Vec<isize>>,
    wanted: Condvar,
}

pub(crate) static FRAME_DEMAND: FrameDemand = FrameDemand {
    windows: Mutex::new(Vec::new()),
    wanted: Condvar::new(),
};

impl FrameDemand {
    /// Has `window` asked for a frame at the next refresh.
    pub(crate) fn want(&self, window: HWND) {
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        let window = window.0 as isize;
        if !windows.contains(&window) {
            windows.push(window);
            self.wanted.notify_one();
        }
    }

    /// Waits until a window wants a frame, or for `longest`.
    pub(crate) fn wait(&self, longest: Duration) {
        let windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        let waited = self
            .wanted
            .wait_timeout_while(windows, longest, |windows| windows.is_empty());
        drop(waited);
    }

    /// The windows that want a frame, each of which says so again if it
    /// still does once it had it.
    pub(crate) fn take(&self) -> Vec<isize> {
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *windows)
    }
}
