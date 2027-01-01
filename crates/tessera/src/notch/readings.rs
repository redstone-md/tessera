// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the pill shows at rest at its left and right: the time, the
//! battery and how busy the machine is.

use chrono::Local;
use gpui::{App, Context, SharedString, Subscription};
use serde::Deserialize;

use crate::i18n::Language;
use crate::modules::system::{Watchable, Watched};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReadingKind {
    Clock,
    Date,
    Battery,
    #[serde(rename = "cpu")]
    Processor,
    Memory,
    Gpu,
    #[serde(rename = "network")]
    Network,
}

impl ReadingKind {
    fn watchable(self) -> Option<Watchable> {
        match self {
            Self::Clock | Self::Date => None,
            Self::Battery => Some(Watchable::Battery),
            Self::Processor => Some(Watchable::Processor),
            Self::Memory => Some(Watchable::Memory),
            Self::Gpu => Some(Watchable::Gpu),
            Self::Network => Some(Watchable::Network),
        }
    }
}

/// A reading that is followed.
struct Followed {
    kind: ReadingKind,
    watched: Option<Watched>,
}

/// The readings of one side of the pill.
#[derive(Default)]
pub(super) struct Readings {
    followed: Vec<Followed>,
    _changes: Vec<Subscription>,
}

/// A reading as it is shown: a glyph where it needs one, and its text.
pub(super) struct Shown {
    pub glyph: Option<&'static str>,
    pub text: SharedString,
}

impl Readings {
    /// Follows `kinds`; the view is drawn again as one changes.
    pub(super) fn new<V: 'static>(kinds: &[ReadingKind], cx: &mut Context<V>) -> Self {
        let followed: Vec<Followed> = { kinds.iter() }
            .map(|&kind| Followed {
                kind,
                watched: { kind.watchable() }.map(|what| Watched::new(what, cx)),
            })
            .collect();
        let changes = { followed.iter() }
            .filter_map(|followed| followed.watched.as_ref())
            .map(|watched| watched.follow(cx))
            .collect();
        Self {
            followed,
            _changes: changes,
        }
    }

    /// What there is to show now: a machine without a battery shows none.
    pub(super) fn shown(&self, cx: &App) -> Vec<Shown> {
        let moment = |format: &str| Shown {
            glyph: None,
            text: { Language::of(cx).moment(Local::now().naive_local(), format) }.into(),
        };
        { self.followed.iter() }
            .filter_map(|followed| match followed.kind {
                ReadingKind::Clock => Some(moment("%H:%M")),
                ReadingKind::Date => Some(moment("%a %-d %b")),
                _ => {
                    let (glyph, text) = followed.watched.as_ref()?.shown(cx)?;
                    Some(Shown {
                        glyph: Some(glyph),
                        text: text.into(),
                    })
                }
            })
            .collect()
    }
}
