// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The words of the song that plays, from lrclib.net, a free collection
//! that anyone may ask. It is asked only while the user has the words
//! shown, and is told the title and the artist and nothing else.

use gpui::{
    AnyElement, AsyncApp, Context, IntoElement, ParentElement, Render, Styled, WeakEntity, Window,
    div,
};

use crate::extension::http::{HttpRequest, send};
use crate::i18n::Language;
use crate::platform::NowPlaying;
use crate::runners::json::Json;
use crate::runners::web::encode;
use crate::theme::Theme;
use crate::ui::{STRONG, one_line};

/// The lines shown before and after the one that is sung.
const AROUND: usize = 1;

/// A line and the second it is sung at.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    at: f32,
    text: String,
}

enum Words {
    Asked,
    Found(Vec<Line>),
    /// Why there are none.
    Missing(&'static str),
}

pub(super) struct Lyrics {
    /// The title and the artist the words are of.
    song: (String, String),
    words: Words,
    elapsed: f32,
}

/// The lines of `text` in the LRC format, where each begins with the time
/// it is sung at, as `[01:12.50]`.
fn lines_of(text: &str) -> Vec<Line> {
    let line = |line: &str| {
        let (time, text) = line.trim().strip_prefix('[')?.split_once(']')?;
        let (minutes, seconds) = time.split_once(':')?;
        let at = minutes.parse::<f32>().ok()? * 60. + seconds.parse::<f32>().ok()?;
        let text = text.trim().to_owned();
        Some(Line { at, text })
    };
    text.lines().filter_map(line).collect()
}

/// Asks for the words of the song `title` by `artist`; nothing where
/// there are none that tell when each line is sung.
fn ask(title: &str, artist: &str) -> Result<Option<Vec<Line>>, String> {
    let url = format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        encode(title),
        encode(artist)
    );
    let answer = send(&HttpRequest {
        method: "GET".to_owned(),
        url,
        headers: vec![("User-Agent".to_owned(), "Tessera".to_owned())],
        body: None,
    })?;
    if answer.status != 200 {
        return Err(format!("lrclib.net answered {}", answer.status));
    }
    let found = Json::parse(&answer.body).ok_or("the answer of lrclib.net cannot be read")?;
    let words = { found.items().iter() }
        .filter_map(|song| song.get("syncedLyrics").and_then(Json::as_str))
        .map(lines_of)
        .find(|lines| !lines.is_empty());
    Ok(words)
}

impl Lyrics {
    /// The words of `now`, which are asked for at once.
    pub(super) fn of(now: Option<&NowPlaying>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            song: Default::default(),
            words: Words::Missing("Nothing is playing"),
            elapsed: 0.,
        };
        this.follow(now, cx);
        this
    }

    /// Takes over what plays now and how far into it it is.
    pub(super) fn follow(&mut self, now: Option<&NowPlaying>, cx: &mut Context<Self>) {
        let Some(now) = now else {
            return;
        };
        self.elapsed = { now.position.as_ref() }.map_or(0., |position| position.elapsed as f32);
        cx.notify();
        let song = (now.title.clone(), now.artist.clone());
        if self.song == song {
            return;
        }
        self.song = song.clone();
        self.words = Words::Asked;
        let asked = song.clone();
        let asking = cx
            .background_executor()
            .spawn(async move { ask(&asked.0, &asked.1) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let answer = asking.await;
            this.update(cx, |this, cx| {
                if this.song != song {
                    return;
                }
                this.words = match answer {
                    Ok(Some(lines)) => Words::Found(lines),
                    Ok(None) => Words::Missing("No words were found for this song"),
                    Err(error) => {
                        report!("{error}");
                        Words::Missing("The words could not be loaded")
                    }
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// The place in `lines` of the one sung at `second`, before the first
/// the first.
fn sung(lines: &[Line], second: f32) -> usize {
    let begun = lines.partition_point(|line| line.at <= second);
    begun.saturating_sub(1)
}

impl Render for Lyrics {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let said = |text: &'static str| -> Vec<AnyElement> {
            let text = div()
                .text_color(colors.on_surface_variant)
                .child(language.say(text));
            vec![text.into_any_element()]
        };
        let lines = match &self.words {
            Words::Asked => said("Looking for the words"),
            Words::Missing(why) => said(why),
            Words::Found(lines) => {
                let now = sung(lines, self.elapsed);
                let first = now.saturating_sub(AROUND);
                let shown = lines.iter().enumerate().skip(first).take(AROUND * 2 + 1);
                shown
                    .map(|(index, line)| {
                        let text = match line.text.is_empty() {
                            true => "\u{266a}".to_owned(),
                            false => line.text.clone(),
                        };
                        let line = div().max_w_full().child(one_line(text));
                        match index == now {
                            true => line.font_weight(STRONG).text_color(colors.primary),
                            false => line.text_color(colors.on_surface_variant),
                        }
                        .into_any_element()
                    })
                    .collect()
            }
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(theme.spacing.tiny)
            .children(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_that_is_sung_is_found() {
        let lines = lines_of("[ar: Someone]\n[00:12.50] One\n\n[01:02.00]Two\n[01:10.00]");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].text, "Two");
        assert_eq!(sung(&lines, 0.), 0);
        assert_eq!(sung(&lines, 62.), 1);
        assert_eq!(sung(&lines, 300.), 2);
    }
}
