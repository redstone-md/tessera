// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The looks to choose by their pictures, and the user's own before them.

use gpui::{
    AnyElement, Context, IntoElement, ObjectFit, ParentElement, Styled, StyledImage, Window, img,
};

use super::gallery::grid;
use super::page::note;
use super::pictures::{LAYOUT_PICTURE, desktop};
use super::{Control, Face, Settings};
use crate::config::Config;
use crate::i18n::Language;
use crate::looks::{self, LOOKS, Wanted};
use crate::theme::Theme;

const COLUMNS: u16 = 4;

impl Settings {
    /// The looks Tessera comes with, the one in use marked.
    pub(super) fn looks(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let now = looks::current(config);
        let own = Face::Tile {
            picture: Box::new(desktop(&theme, LAYOUT_PICTURE)),
            text: language.say("Your own").into(),
            chosen: now.is_none(),
        };
        let mut tiles = vec![self.control(Control::Look(None), own, window, cx)];
        for (index, picture) in self.offered.looks.clone().into_iter().enumerate() {
            let picture = img(picture).size_full().object_fit(ObjectFit::Cover);
            let face = Face::Tile {
                picture: Box::new(desktop(&theme, LAYOUT_PICTURE).child(picture)),
                text: language.say(LOOKS[index].name).into(),
                chosen: now == Some(index),
            };
            tiles.push(self.control(Control::Look(Some(index)), face, window, cx));
        }
        let remark = "A wallpaper and the colors that go with it, over the theme in use; \
                      the bars, the shapes and the cards stay.";
        self.card(&theme, language, "Looks")
            .child(grid(&theme, COLUMNS).children(tiles))
            .child(note(&theme, language.say(remark)))
            .into_any_element()
    }

    /// Shows the look `index`, or what the user had before.
    pub(super) fn show_look(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let wanted = index.map_or(Wanted::Own, Wanted::This);
        self.change(cx, |file| match looks::change(wanted, file) {
            Ok(()) => true,
            Err(error) => {
                report!("the look was not changed: {error}");
                false
            }
        });
    }
}
