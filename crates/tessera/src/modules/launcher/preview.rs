// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The chosen entry of a launcher beside its list: a file as the preview
//! pane of the file manager shows it, with where it lies, how large it is
//! and when it was changed; an application by its icon.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Local};
use gpui::{
    AnyElement, AppContext, AsyncApp, Context, Entity, IntoElement, ParentElement, Pixels, Render,
    Styled, Task, WeakEntity, Window, div, img, px,
};

use crate::files::{PreviewPane, size_text};
use crate::i18n::Language;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::ui::{STRONG, one_line};

/// How wide the preview is.
pub const WIDTH: Pixels = px(300.);

/// The least width of a launcher with room for a preview.
pub const ROOM: Pixels = px(620.);

/// The side of a large icon.
const ICON: Pixels = px(96.);

/// What is previewed.
#[derive(Clone, Default, PartialEq)]
pub enum Shown {
    #[default]
    Nothing,
    File(PathBuf),
    /// An application or an answer: its name and what it says.
    Other {
        name: String,
        note: String,
    },
}

struct Facts {
    size: Option<u64>,
    modified: Option<SystemTime>,
}

pub struct Preview {
    shown: Shown,
    icon: Icon,
    pane: Entity<PreviewPane>,
    facts: Option<Facts>,
    reading: Option<Task<()>>,
}

impl Preview {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pane = cx.new(|cx| PreviewPane::new(true, window, cx).without_handlers());
        cx.observe(&pane, |_, _, cx| cx.notify()).detach();
        Self {
            shown: Shown::Nothing,
            icon: None,
            pane,
            facts: None,
            reading: None,
        }
    }

    pub fn show(&mut self, shown: Shown, icon: Icon, cx: &mut Context<Self>) {
        self.icon = icon;
        if self.shown == shown {
            return;
        }
        self.facts = None;
        self.reading = match &shown {
            Shown::File(path) => Some(Self::read(path.clone(), cx)),
            _ => None,
        };
        self.shown = shown;
        cx.notify();
    }

    /// Reads what the file system says of the file at `path`, aside.
    fn read(path: PathBuf, cx: &mut Context<Self>) -> Task<()> {
        let facts = cx.background_executor().spawn(async move {
            let read = fs::metadata(path).ok()?;
            Some(Facts {
                size: read.is_file().then_some(read.len()),
                modified: read.modified().ok(),
            })
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let facts = facts.await;
            this.update(cx, |this, cx| {
                this.facts = facts;
                cx.notify();
            })
            .ok();
        })
    }

    /// The facts about the file at `path`, each with what it is called.
    fn facts(&self, path: &Path, language: Language) -> Vec<(&'static str, String)> {
        let folder = path.parent().map(|folder| folder.display().to_string());
        let facts = self.facts.as_ref();
        let size = facts.and_then(|facts| facts.size).map(size_text);
        let changed = facts.and_then(|facts| facts.modified).map(|moment| {
            let moment = DateTime::<Local>::from(moment).naive_local();
            language.moment(moment, "%-d %B %Y, %H:%M")
        });
        [
            folder.map(|folder| ("Folder", folder)),
            size.map(|size| ("Size", size)),
            changed.map(|changed| ("Modified", changed)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The icon of what is shown, large, over its name and `note`.
    fn plain(&self, name: &str, note: &str, theme: &Theme) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme.spacing.small)
            .children(self.icon.clone().map(|icon| img(icon).size(ICON)))
            .child(
                div()
                    .max_w_full()
                    .text_size(theme.typography.title_medium())
                    .font_weight(STRONG)
                    .child(one_line(name.to_owned())),
            )
            .child(
                div()
                    .max_w_full()
                    .text_color(theme.colors.on_surface_variant)
                    .child(one_line(note.to_owned())),
            )
            .into_any_element()
    }

    fn file(
        &self,
        path: &Path,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let language = Language::of(cx);
        let name = path.file_name().map(|name| name.to_string_lossy());
        let name = name.unwrap_or_default();
        let file = self.facts.as_ref().and_then(|facts| {
            facts.size?;
            Some((path.to_owned(), facts.modified))
        });
        self.pane
            .update(cx, |pane, cx| pane.show_file(file, window, cx));
        let drawn = self.pane.read(cx).draws();
        let top = match drawn {
            true => div()
                .size_full()
                .child(self.pane.clone())
                .into_any_element(),
            false => self.plain(&name, "", theme),
        };
        let facts = self.facts(path, language).into_iter().map(|(what, fact)| {
            div()
                .flex()
                .justify_between()
                .gap(theme.spacing.medium)
                .child(
                    div()
                        .flex_none()
                        .text_color(theme.colors.on_surface_variant)
                        .child(language.say(what)),
                )
                .child(div().min_w_0().child(one_line(fact)))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .child(div().flex_1().min_h_0().child(top))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.tiny)
                    .text_size(theme.typography.label_medium())
                    .children(facts),
            )
            .into_any_element()
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let body = match self.shown.clone() {
            Shown::Nothing => None,
            Shown::File(path) => Some(self.file(&path, &theme, window, cx)),
            Shown::Other { name, note } => Some(self.plain(&name, &note, &theme)),
        };
        div()
            .size_full()
            .pl(theme.spacing.medium)
            .border_l_1()
            .border_color(theme.colors.outline_variant.opacity(0.5))
            .children(body)
    }
}
