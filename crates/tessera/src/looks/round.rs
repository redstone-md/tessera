// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How the looks go round: which one comes next, and when by itself.

use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

use gpui::{App, AsyncApp, Global, Task};
use serde::Deserialize;

use super::{LOOKS, show};

/// `[looks]` of the configuration.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LooksConfig {
    /// Whether a look changes the colors too, rather than the wallpaper
    /// alone.
    pub(super) colors: bool,
    /// The looks that go round, by their names; all without any.
    round: Vec<String>,
    /// Whether another one is drawn by lot rather than taken in order.
    random: bool,
    /// After how many minutes the next one comes by itself.
    every: Option<u32>,
}

impl Default for LooksConfig {
    fn default() -> Self {
        Self {
            colors: true,
            round: Vec::new(),
            random: false,
            every: None,
        }
    }
}

impl LooksConfig {
    /// The looks that go round, as they are counted in [`LOOKS`].
    fn round(&self) -> Vec<usize> {
        let named = |index: &usize| self.round.iter().any(|name| name == LOOKS[*index].id);
        let round: Vec<usize> = (0..LOOKS.len()).filter(named).collect();
        match round.is_empty() {
            true => (0..LOOKS.len()).collect(),
            false => round,
        }
    }

    pub fn every(&self) -> Option<Duration> {
        let minutes = self.every.filter(|minutes| *minutes > 0)?;
        Some(Duration::from_secs(u64::from(minutes) * 60))
    }
}

/// Which look is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Next,
    Previous,
    Random,
    /// What the user had before the first one.
    Own,
    /// Counts [`LOOKS`].
    This(usize),
}

impl Wanted {
    /// What the `arg` of the action `look` asks for.
    pub fn named(arg: Option<&str>) -> Option<Self> {
        Some(match arg.map(str::trim) {
            None | Some("next") => Self::Next,
            Some("previous") => Self::Previous,
            Some("random") => Self::Random,
            Some("own") => Self::Own,
            Some(id) => Self::This(LOOKS.iter().position(|look| look.id == id)?),
        })
    }

    /// The look after `now` of those that go round, `None` standing for the
    /// user's own.
    pub(super) fn after(self, now: Option<usize>, config: &LooksConfig) -> Option<usize> {
        let round = config.round();
        let place = now.and_then(|now| round.iter().position(|index| *index == now));
        let next = match (self, place) {
            (Self::Own, _) => None,
            (Self::This(index), _) => return Some(index),
            (Self::Random, _) => Some(by_lot(round.len(), place)),
            (Self::Next, _) if config.random => Some(by_lot(round.len(), place)),
            (Self::Next, None) => Some(0),
            (Self::Next, Some(place)) => Some(place + 1),
            (Self::Previous, None) => Some(round.len() - 1),
            (Self::Previous, Some(place)) => place.checked_sub(1),
        };
        round.get(next?).copied()
    }
}

/// One of `count`, other than `now` where there is another.
pub fn by_lot(count: usize, now: Option<usize>) -> usize {
    // A hasher of the standard library is seeded with what the system
    // gives at random.
    let drawn = RandomState::new().hash_one(count) as usize;
    match now.filter(|now| *now < count && count > 1) {
        Some(now) => (now + 1 + drawn % (count - 1)) % count,
        None => drawn % count.max(1),
    }
}

/// Has the next look come by itself, where the configuration says so.
#[derive(Default)]
pub struct LooksRound {
    every: Option<Duration>,
    /// Waits for the next one.
    _waiting: Option<Task<()>>,
}

impl Global for LooksRound {}

impl LooksRound {
    pub fn configure(config: &LooksConfig, cx: &mut App) {
        let every = config.every();
        // A look changes the configuration itself, which must not have the
        // wait begin anew.
        if cx.default_global::<Self>().every == every {
            return;
        }
        let waiting = every.map(|every| {
            cx.spawn(async move |cx: &mut AsyncApp| {
                loop {
                    cx.background_executor().timer(every).await;
                    if cx.update(|cx| show(Wanted::Next, cx)).is_err() {
                        break;
                    }
                }
            })
        });
        cx.set_global(Self {
            every,
            _waiting: waiting,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_looks_go_round_by_way_of_the_users_own() {
        let (mut now, all) = (None, LooksConfig::default());
        for index in 0..LOOKS.len() {
            now = Wanted::Next.after(now, &all);
            assert_eq!(now, Some(index));
        }
        assert_eq!(Wanted::Next.after(now, &all), None);
        assert_eq!(Wanted::Previous.after(None, &all), now);
        assert_eq!(Wanted::Previous.after(Some(0), &all), None);
        assert_eq!(Wanted::named(Some("forest")), Some(Wanted::This(1)));
        assert_eq!(Wanted::named(Some("nothing")), None);
        assert!({ 0..50 }.all(|_| Wanted::Random.after(Some(3), &all) != Some(3)));
        let few = LooksConfig {
            round: vec!["ocean".to_owned(), "coral".to_owned()],
            ..LooksConfig::default()
        };
        assert_eq!(Wanted::Next.after(None, &few), Some(2));
        assert_eq!(Wanted::Next.after(Some(2), &few), Some(LOOKS.len() - 1));
    }
}
