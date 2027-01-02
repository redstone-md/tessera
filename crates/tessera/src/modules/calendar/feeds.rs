// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The iCalendar files and feeds the calendars name, read in the
//! background and shared by all that name the same ones.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, AppContext, AsyncApp, Context, Entity, Global, WeakEntity};

use crate::calendar_events::{Event, parse};
use crate::config::Config;

/// How often the files and feeds of events are read again.
const REFRESH: Duration = Duration::from_secs(30 * 60);

/// The most of a file or feed of events that is read.
const FEED_LIMIT: u64 = 16 << 20;

/// The option that names them.
const OPTION: &str = "calendars";

/// What the first widget of a popup or a card of `config` with calendars
/// names.
pub(super) fn named(config: &Config) -> Vec<String> {
    let popups = config.popups.iter().flat_map(|popup| popup.widgets());
    let cards = config.cards.iter().flat_map(|card| &card.content);
    { popups.chain(cards) }
        .filter_map(|spec| spec.options.get(OPTION)?.as_array())
        .map(|sources| {
            { sources.iter() }
                .filter_map(|source| source.as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        })
        .find(|sources| !sources.is_empty())
        .unwrap_or_default()
}

/// The address `source` is read from: a feed of `webcal:` is read over
/// HTTPS, as the programs that offer such links mean.
fn address(source: &str) -> String {
    match source.strip_prefix("webcal://") {
        Some(rest) => format!("https://{rest}"),
        None => source.to_owned(),
    }
}

/// Reads the events of the file or feed `source`.
fn read_source(source: &str) -> Result<Vec<Event>, String> {
    let address = address(source);
    let bytes = if address.starts_with("https://") || address.starts_with("http://") {
        crate::extension::http::download(&address, FEED_LIMIT)?
    } else {
        std::fs::read(Path::new(&address)).map_err(|error| error.to_string())?
    };
    Ok(parse(&String::from_utf8_lossy(&bytes)))
}

/// The events of the files and feeds the calendars name, read again every
/// half hour, shared by every calendar that names the same ones.
pub(super) struct Feeds {
    sources: Vec<String>,
    /// The events of every source, `None` until they were first read.
    pub(super) events: Option<Arc<Vec<Event>>>,
    /// Counts the readings, so that a calendar knows when to look again.
    pub(super) generation: u64,
}

/// The feeds the calendars share. It holds them weakly: the calendars
/// keep them, and once the last calendar is gone they drop and their
/// reading stops.
#[derive(Default)]
struct SharedFeeds(Option<WeakEntity<Feeds>>);

impl Global for SharedFeeds {}

impl Feeds {
    /// The feeds of `sources`, which are read from now on, every half
    /// hour; the feeds of other sources are dropped.
    pub(super) fn shared(sources: Vec<String>, cx: &mut App) -> Entity<Self> {
        let known =
            { cx.default_global::<SharedFeeds>().0.clone() }.and_then(|weak| weak.upgrade());
        if let Some(feeds) = known.filter(|feeds| feeds.read(cx).sources == sources) {
            return feeds;
        }
        let feeds = cx.new(|cx: &mut Context<Self>| {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                loop {
                    let Ok(sources) = this.read_with(cx, |this, _| this.sources.clone()) else {
                        break;
                    };
                    let read = cx.background_executor().spawn(async move {
                        let mut events = Vec::new();
                        for source in &sources {
                            match read_source(source) {
                                Ok(read) => events.extend(read),
                                Err(error) => {
                                    report!("the events of `{source}` were not read: {error}")
                                }
                            }
                        }
                        events
                    });
                    let events = read.await;
                    let taken = this.update(cx, |this, cx| {
                        this.events = Some(Arc::new(events));
                        this.generation += 1;
                        cx.notify();
                    });
                    if taken.is_err() {
                        break;
                    }
                    cx.background_executor().timer(REFRESH).await;
                }
            })
            .detach();
            Self {
                sources,
                events: None,
                generation: 0,
            }
        });
        cx.global_mut::<SharedFeeds>().0 = Some(feeds.downgrade());
        feeds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_webcal_feed_is_read_over_https() {
        assert_eq!(
            address("webcal://example.org/holidays.ics"),
            "https://example.org/holidays.ics"
        );
        assert_eq!(address("C:/Users/me/cal.ics"), "C:/Users/me/cal.ics");
    }

    #[test]
    fn a_line_without_calendars_takes_those_of_the_layout() {
        let config: Config = toml::from_str(
            r#"
            [[popup]]
            name = "calendar"
            width = 300
            height = 400
            content = [{ widget = "calendar", calendars = ["C:/family.ics"] }]
            "#,
        )
        .unwrap();
        assert_eq!(named(&config), ["C:/family.ics"]);
        assert!(named(&toml::from_str("").unwrap()).is_empty());
    }
}
