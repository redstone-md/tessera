// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widgets that are offered for the desktop by themselves, each as a
//! card of a size that suits it, and where a card that is added goes.

use crate::desk::CardConfig;
use crate::platform::ScreenRect;
use crate::popup::MARGIN;

/// A widget to lay on the desktop.
pub struct DeskWidget {
    /// What it is called, to be said in the language of the shell.
    pub title: &'static str,
    width: u16,
    height: u16,
    /// Whether it stands on a panel.
    panel: bool,
    /// The widget, as a layout writes it.
    pub content: &'static str,
}

const fn panel(
    title: &'static str,
    (width, height): (u16, u16),
    content: &'static str,
) -> DeskWidget {
    DeskWidget {
        title,
        width,
        height,
        panel: true,
        content,
    }
}

const fn bare(title: &'static str, size: (u16, u16), content: &'static str) -> DeskWidget {
    DeskWidget {
        panel: false,
        ..panel(title, size, content)
    }
}

pub const DESK_WIDGETS: &[DeskWidget] = &[
    bare(
        "Large clock",
        (340, 150),
        r#"{ widget = "large-clock", size = 84, on_wallpaper = true }"#,
    ),
    bare(
        "Clock of dots",
        (340, 120),
        r#"{ widget = "dot-clock", on_wallpaper = true }"#,
    ),
    panel("Clock with hands", (164, 164), r#""analog-clock""#),
    panel("Calendar", (340, 344), r#""calendar""#),
    panel("Greeting", (340, 92), r#""greeting""#),
    panel(
        "Now playing",
        (360, 190),
        r#"{ widget = "now-playing", lyrics = true }"#,
    ),
    panel("Tasks", (280, 220), r#"{ widget = "tasks", write = true }"#),
    panel("Habits", (340, 220), r#""habits""#),
    panel("Water", (280, 140), r#""water""#),
    panel("Countdown", (280, 150), r#""countdown""#),
    panel("Notes", (280, 170), r#""notes""#),
    panel("Book", (280, 150), r#""book""#),
    panel("Timer", (280, 250), r#""timer""#),
    panel("Moon", (280, 140), r#""moon""#),
    panel("Line of the day", (340, 110), r#""line-of-the-day""#),
    bare("Photos", (440, 210), r#""photos""#),
    panel(
        "Mood board",
        (440, 240),
        r#"{ widget = "mood-board", count = 5 }"#,
    ),
    bare("Clock of glowing tubes", (400, 150), r#""nixie-clock""#),
    panel("Record that plays", (400, 168), r#""vinyl""#),
    panel("Folder of apps and games", (420, 300), r#""folder""#),
    panel("Games of Steam", (420, 170), r#""games""#),
    panel("What to play tonight", (380, 250), r#""play-tonight""#),
    panel(
        "Programs that take the most",
        (320, 260),
        r#""top-programs""#,
    ),
    panel("The day by the hour", (340, 440), r#""day-line""#),
    panel("Meters as rings", (352, 150), r#""rings""#),
];

/// The space kept around a card, the margins of two windows, and how far the places tried for it lie
/// apart, in logical pixels.
const GAP: i32 = MARGIN as i32 * 2;
const STEP: usize = 8;

/// What the bars leave of a small display, in which places are looked for.
const ROOM: ScreenRect = ScreenRect {
    left: 0,
    top: 0,
    right: 1366,
    bottom: 660,
};

impl DeskWidget {
    /// The name of the widget.
    pub fn widget(&self) -> &'static str {
        let named = self.content.split_once("widget = ");
        let quoted = named.map_or(self.content, |(_, name)| name);
        quoted.split('"').nth(1).unwrap_or_default()
    }

    /// The place of the first of `cards` that shows the widget alone.
    pub fn place_in(&self, cards: &[CardConfig]) -> Option<usize> {
        cards
            .iter()
            .position(|card| matches!(&card.content[..], [only] if only.widget == self.widget()))
    }

    /// The card, as the configuration writes it, where `cards` leave room
    /// for it: in columns from the right edge, each from the top.
    pub fn card(&self, cards: &[CardConfig]) -> String {
        let (x, y) = self.free_place(cards);
        let Self {
            width,
            height,
            content,
            ..
        } = self;
        let panel = if self.panel { "" } else { "panel = false\n" };
        format!(
            "[[card]]\ncorner = \"top-right\"\nx = {x}\ny = {y}\nwidth = {width}\n\
             height = {height}\n{panel}content = [{content}]\n"
        )
    }

    /// How far from the top right corner nothing of `cards` is in the way;
    /// the corner itself where there is no such place.
    fn free_place(&self, cards: &[CardConfig]) -> (i32, i32) {
        let (width, height) = (i32::from(self.width), i32::from(self.height));
        let taken: Vec<_> = cards.iter().map(|card| card.frame(ROOM, 1.)).collect();
        let free = |x: i32, y: i32| {
            let (right, left) = (ROOM.right - x, ROOM.right - x - width);
            taken.iter().all(|frame| {
                // The frame of a window reaches a margin beyond its panel.
                let margin = MARGIN as i32;
                right + margin <= frame.left
                    || left - margin >= frame.right
                    || y + height + margin <= frame.top
                    || y - margin >= frame.bottom
            })
        };
        let columns = (GAP..=ROOM.right - width - GAP).step_by(STEP);
        let rows = || (GAP..=ROOM.bottom - height - GAP).step_by(STEP);
        { columns }
            .flat_map(|x| rows().map(move |y| (x, y)))
            .find(|&(x, y)| free(x, y))
            .unwrap_or((GAP, GAP))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Config;
    use super::*;
    use crate::desk::Corner;

    #[test]
    fn widgets_laid_out_one_after_another_do_not_cover_each_other() {
        let mut text = String::new();
        let mut cards: Vec<CardConfig> = Vec::new();
        for widget in DESK_WIDGETS.iter().take(8) {
            assert_eq!(widget.place_in(&cards), None);
            text += &widget.card(&cards);
            cards = toml::from_str::<Config>(&text).unwrap().cards;
            assert_eq!(widget.place_in(&cards), Some(cards.len() - 1));
            assert_eq!(cards.last().unwrap().corner, Corner::TopRight);
        }
        let frames: Vec<_> = cards.iter().map(|card| card.frame(ROOM, 1.)).collect();
        for (index, one) in frames.iter().enumerate() {
            for other in &frames[..index] {
                let apart = one.right <= other.left
                    || other.right <= one.left
                    || one.bottom <= other.top
                    || other.bottom <= one.top;
                assert!(apart, "{one:?} {other:?}");
            }
        }
    }
}
