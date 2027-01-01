// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The pictures a card takes from a folder: the option `folder`, or the
//! user's Pictures.

use std::path::PathBuf;

use gpui::{App, AsyncApp, Context, Div, ParentElement, Styled, WeakEntity, div};

use crate::i18n::Language;
use crate::module::WidgetContext;
use crate::pictures::pictures_of;
use crate::platform::{Place, expand_variables};
use crate::theme::Theme;

pub(super) struct Album {
    folder: Option<PathBuf>,
    pub(super) count: usize,
    /// Nothing until the folder was read.
    files: Option<Vec<PathBuf>>,
    /// How many pictures were passed by.
    passed: usize,
}

impl Album {
    pub(super) fn of(context: &WidgetContext) -> Self {
        let folder = context.text("folder").filter(|folder| !folder.is_empty());
        Self {
            folder: folder
                .map(|folder| PathBuf::from(expand_variables(folder)))
                .or_else(|| Place::Pictures.path()),
            count: context.number("count").unwrap_or(3.).clamp(1., 6.) as usize,
            files: None,
            passed: 0,
        }
    }

    /// Reads the folder aside; `of` finds the album in the view.
    pub(super) fn read<V: 'static>(&self, of: fn(&mut V) -> &mut Self, cx: &mut Context<V>) {
        let folder = self.folder.clone().unwrap_or_default();
        let reading = cx
            .background_executor()
            .spawn(async move { pictures_of(&folder) });
        cx.spawn(async move |view: WeakEntity<V>, cx: &mut AsyncApp| {
            let files = reading.await;
            view.update(cx, |view, cx| {
                of(view).files = Some(files);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Whether the folder was read and has no picture.
    pub(super) fn is_empty(&self) -> bool {
        self.files.as_ref().is_some_and(Vec::is_empty)
    }

    /// The pictures shown now.
    pub(super) fn shown(&self) -> Vec<PathBuf> {
        let files = self.files.as_deref().unwrap_or_default();
        let count = self.count.min(files.len());
        (0..count)
            .map(|index| files[(self.passed + index) % files.len()].clone())
            .collect()
    }

    pub(super) fn next(&mut self) {
        let files = self.files.as_deref().unwrap_or_default();
        self.passed = (self.passed + self.count) % files.len().max(1);
    }
}

/// What a card says whose folder has no picture.
pub(super) fn empty(cx: &App) -> Div {
    div()
        .text_color(cx.global::<Theme>().colors.on_surface_variant)
        .child(Language::of(cx).say("There are no pictures in the folder of this card"))
}
