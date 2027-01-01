// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Waiting for what Windows tells instead of looking again and again.
//!
//! What only looks where something happened sleeps until then, so that a
//! desktop nothing happens on leaves the processor alone. Whatever Windows
//! may leave untold is found by a look now and then.

use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::Poll;
use std::time::Duration;

use event_listener::Event;
use gpui::{AsyncApp, BackgroundExecutor, Context, WeakEntity};

use crate::platform::WindowEvents;

/// Waits until `first` or `second` is done.
pub async fn either(first: impl Future, second: impl Future) {
    let (mut first, mut second) = (pin!(first), pin!(second));
    std::future::poll_fn(|context| {
        let done =
            first.as_mut().poll(context).is_ready() || second.as_mut().poll(context).is_ready();
        if done { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
}

/// A number that grows with everything that happens, and wakes those who
/// wait for it to.
pub struct Signal {
    count: AtomicU64,
    event: Event,
}

impl Signal {
    pub const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            event: Event::new(),
        }
    }

    /// Says that something happened, from any thread. The number it has
    /// from then on is returned.
    pub fn tell(&self) -> u64 {
        let count = self.count.fetch_add(1, Ordering::SeqCst) + 1;
        self.event.notify(usize::MAX);
        count
    }

    pub fn count(&self) -> u64 {
        self.count.load(Ordering::SeqCst)
    }

    /// Waits until the number is another than `seen`, which it may be
    /// already.
    pub async fn past(&self, seen: u64) {
        loop {
            // Listened to before the number is read, so that what happens
            // in between is heard.
            let told = self.event.listen();
            if self.count() != seen {
                return;
            }
            told.await;
        }
    }
}

/// How what follows the windows looks at them.
#[derive(Clone, Copy)]
pub struct Pace {
    /// How far apart two looks are at least, as programs that start or
    /// close do many things to their windows at once.
    pub apart: Duration,
    /// After how long it looks though nothing was told.
    pub patience: Duration,
}

impl Pace {
    /// Waits until something happened to a window since `seen`, or the
    /// patience is over; where Windows tells nothing, only for the time
    /// two looks are apart.
    pub async fn rest(self, seen: u64, executor: &BackgroundExecutor) {
        executor.timer(self.apart).await;
        if WindowEvents::watched() {
            let patience = executor.timer(self.patience.saturating_sub(self.apart));
            either(WindowEvents::past(seen), patience).await;
        }
    }

    /// Has the view `cx` makes look with `look` whenever something happened
    /// to a window, for as long as there is the view.
    pub fn follow<T: 'static>(self, cx: &mut Context<T>, look: fn(&mut T, &mut Context<T>)) {
        if !WindowEvents::watch() {
            report!("Windows does not report window changes, so they are polled");
        }
        cx.spawn(async move |this: WeakEntity<T>, cx: &mut AsyncApp| {
            let mut seen = WindowEvents::generation();
            loop {
                self.rest(seen, cx.background_executor()).await;
                seen = WindowEvents::generation();
                if this.update(cx, look).is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    async fn a_signal_wakes_who_waits_and_not_before(cx: &mut TestAppContext) {
        static SIGNAL: Signal = Signal::new();
        static WOKEN: AtomicU64 = AtomicU64::new(0);
        let seen = SIGNAL.count();
        let waiting = cx.executor().spawn(async move {
            SIGNAL.past(seen).await;
            WOKEN.store(1, Ordering::SeqCst);
        });
        cx.run_until_parked();
        assert_eq!(WOKEN.load(Ordering::SeqCst), 0);
        SIGNAL.tell();
        waiting.await;
        // What happened before the waiting is not waited for.
        SIGNAL.past(seen).await;
    }
}
