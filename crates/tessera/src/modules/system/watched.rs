// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Readings of the machine for what is no meter of a bar, as the pill of
//! the notch: what a meter would say, without its look.

use gpui::{App, Context, Entity, Subscription};

use super::{
    BatteryGauge, Feed, Gauge, GpuGauge, MemoryGauge, Meters, NetworkGauge, ProcessorGauge, every,
};

/// What can be watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watchable {
    Battery,
    Processor,
    Memory,
    Gpu,
    Network,
}

/// A reading shared with the meters that show the same. It is read as long
/// as this lives.
pub struct Watched {
    gauge: Box<dyn Gauge>,
    feed: Entity<Feed>,
}

impl Watched {
    pub fn new(what: Watchable, cx: &mut App) -> Self {
        let gauge: Box<dyn Gauge> = match what {
            Watchable::Battery => Box::new(BatteryGauge),
            Watchable::Processor => Box::new(ProcessorGauge),
            Watchable::Memory => Box::new(MemoryGauge { amount: false }),
            Watchable::Gpu => Box::new(GpuGauge { amount: false }),
            // Only the level, which is not shown, needs the full speed.
            Watchable::Network => Box::new(NetworkGauge { full: 1. }),
        };
        let probe = gauge.probe();
        let interval = every(&probe, None, Meters::interval(cx));
        Self {
            feed: Feed::of(probe, interval, cx),
            gauge,
        }
    }

    /// Has the view drawn again at each new reading.
    pub fn follow<V: 'static>(&self, cx: &mut Context<V>) -> Subscription {
        cx.observe(&self.feed, |_, _, cx| cx.notify())
    }

    /// The glyph and the text of it; `None` before the first reading and
    /// where there is nothing to read.
    pub fn shown(&self, cx: &App) -> Option<(&'static str, String)> {
        let sample = self.feed.read(cx).sample.as_ref()?;
        { self.gauge.show(sample) }.map(|reading| (reading.glyph, reading.text))
    }
}
