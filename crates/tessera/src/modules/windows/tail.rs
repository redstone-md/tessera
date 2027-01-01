// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What stands behind the applications of a dock, past a line: folders,
//! whose newest files a click lists, and the Recycle Bin.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gpui::{
    AnyElement, App, AsyncApp, Bounds, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, StatefulInteractiveElement, Styled, WeakEntity, Window, canvas, div,
    img, prelude::FluentBuilder, px,
};

use super::WindowList;
use crate::files::Files;
use crate::i18n::Language;
use crate::icons::{AppIcons, Icon};
use crate::menu::{MenuEntry, Menus};
use crate::modules::trash;
use crate::motion::Interaction;
use crate::platform::{Launch, RecycleBin, known_folder_path};
use crate::popup::PopupAnchor;
use crate::preview::Previews;
use crate::theme::Theme;
use crate::ui::{icon, state_layer};

/// The name among the folders of `folders` that stands for the bin.
const BIN: &str = "trash";

/// How often the bin is looked into.
const COUNT: Duration = Duration::from_secs(5);

/// How many files of a folder are listed.
const LISTED: usize = 12;

const ICON_FOLDER: &str = "\u{e8b7}";
const ICON_BIN: &str = "\u{e74d}";
const ICON_OPEN: &str = "\u{e838}";

enum Place {
    Folder(PathBuf),
    Bin {
        /// Whether it holds something.
        full: bool,
    },
}

/// A button past the line.
pub(super) struct TailItem {
    place: Place,
    interaction: Interaction,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl TailItem {
    /// The buttons for `names`: the known folders of Windows by their
    /// names, such as `Downloads`, folders by their paths, and `trash`.
    pub(super) fn of(names: &[String], theme: &Theme) -> Vec<Self> {
        let place = |name: &String| match name.eq_ignore_ascii_case(BIN) {
            true => Some(Place::Bin { full: false }),
            false => {
                let path = PathBuf::from(name);
                let path =
                    { path.is_absolute().then_some(path) }.or_else(|| known_folder_path(name));
                if path.is_none() {
                    report!("the dock knows no folder `{name}`");
                }
                path.map(Place::Folder)
            }
        };
        { names.iter().filter_map(place) }
            .map(|place| Self {
                place,
                interaction: Interaction::new(&theme.motion),
                bounds: Rc::default(),
            })
            .collect()
    }
}

/// The newest files in `folder`, the newest first.
fn newest(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(SystemTime, PathBuf)> = { entries.flatten() }
        .filter(|entry| !entry.file_name().eq_ignore_ascii_case("desktop.ini"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    found.sort_by(|(one, _), (other, _)| other.cmp(one));
    { found.into_iter().take(LISTED) }
        .map(|(_, path)| path)
        .collect()
}

/// Opens `path` as the configuration says folders open, and else by the
/// Shell.
fn open(path: &Path, cx: &mut App) {
    if !Files::open_folder(path, cx) {
        Launch::new(path).start();
    }
}

/// Lists the newest files of `folder` at `anchor`.
fn list(folder: PathBuf, anchor: PopupAnchor, cx: &mut Context<WindowList>) {
    let language = Language::of(cx);
    let reading = cx.background_executor().spawn({
        let folder = folder.clone();
        async move { newest(&folder) }
    });
    cx.spawn(async move |_: WeakEntity<WindowList>, cx: &mut AsyncApp| {
        let files = reading.await;
        cx.update(|cx| {
            let icons = cx.global::<AppIcons>();
            let mut entries: Vec<MenuEntry> = { files.into_iter() }
                .map(|path| {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let picture = icons.of_file(&path);
                    MenuEntry::new(ICON_OPEN, name.into_owned(), move |cx| open(&path, cx))
                        .with_picture(picture)
                })
                .collect();
            entries.push(MenuEntry::new(
                ICON_FOLDER,
                language.say("Open the folder"),
                move |cx| open(&folder, cx),
            ));
            Menus::open(entries, anchor, cx);
        })
        .ok();
    })
    .detach();
}

impl WindowList {
    /// Puts `tail` past the line, and follows whether the Recycle Bin in it
    /// holds something.
    pub(super) fn take_tail(&mut self, tail: Vec<TailItem>, cx: &mut Context<Self>) {
        let has_bin = tail
            .iter()
            .any(|item| matches!(item.place, Place::Bin { .. }));
        self.tail = tail;
        if !has_bin {
            return;
        }
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let usage = { cx.background_executor() }.spawn(async { RecycleBin::usage() });
                let holds = usage.await.is_some_and(|usage| usage.items > 0);
                if this
                    .update(cx, |this, cx| this.fill_bin(holds, cx))
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(COUNT).await;
            }
        })
        .detach();
    }

    fn fill_bin(&mut self, holds: bool, cx: &mut Context<Self>) {
        for item in &mut self.tail {
            if let Place::Bin { full } = &mut item.place
                && *full != holds
            {
                *full = holds;
                cx.notify();
            }
        }
    }

    /// The line and the buttons past it.
    pub(super) fn render_tail(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.tail.is_empty() {
            return Vec::new();
        }
        let line = div()
            .flex_none()
            .w(px(1.))
            .h(theme.dock.item_size * 0.8)
            .mx(theme.spacing.small)
            .mb(theme.dock.item_size * 0.1)
            .bg(theme.colors.outline.opacity(super::START_LINE));
        let mut drawn = vec![line.into_any_element()];
        for index in 0..self.tail.len() {
            drawn.push(self.render_tail_item(index, theme, window, cx));
        }
        drawn
    }

    fn render_tail_item(
        &mut self,
        index: usize,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = &mut self.tail[index];
        let state = item.interaction.state(window);
        let (size, bounds) = (theme.dock.item_size, item.bounds.clone());
        let scale = self.magnifier.scale(bounds.get(), size, window);
        let icons = cx.global::<AppIcons>();
        let (picture, glyph): (Icon, _) = match &item.place {
            Place::Folder(path) => (icons.of_file(path), ICON_FOLDER),
            Place::Bin { full } => (icons.of_recycle_bin(*full), ICON_BIN),
        };
        let side = theme.dock.icon_size * scale;
        let shown = match picture {
            Some(picture) => img(picture).size(side).flex_none().into_any_element(),
            None => icon(theme, glyph)
                .text_size(side * 0.62)
                .text_color(theme.colors.on_surface)
                .into_any_element(),
        };
        let seen = bounds.clone();
        let button = div()
            .id(("dock-tail", index))
            .relative()
            .size(size * scale)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.shape.medium)
            .when(!self.magnifier.is_on(), |button| {
                button.bg(state_layer(theme, theme.colors.surface_container, state))
            })
            .child(shown)
            .child(
                canvas(move |at, _, _| seen.set(Some(at)), |_, (), _, _| {})
                    .absolute()
                    .size_full(),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                Previews::close(cx);
                let (Some(item), Some(at)) = (this.tail.get(index), bounds.get()) else {
                    return;
                };
                match (&item.place, this.anchor_at(at, window, cx)) {
                    (Place::Folder(path), Some(anchor)) => list(path.clone(), anchor, cx),
                    (Place::Folder(path), None) => open(&path.clone(), cx),
                    (Place::Bin { .. }, _) => Files::open_recycle_bin(cx),
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    let item = this.tail.get(index);
                    let at = item.and_then(|item| item.bounds.get());
                    let anchor = at.and_then(|at| this.anchor_at(at, window, cx));
                    let (Some(item), Some(anchor)) = (this.tail.get(index), anchor) else {
                        return;
                    };
                    match &item.place {
                        Place::Folder(path) => list(path.clone(), anchor, cx),
                        Place::Bin { .. } => {
                            Menus::open(trash::entries(Language::of(cx)), anchor, cx)
                        }
                    }
                }),
            );
        Interaction::track(button, cx, move |this: &mut Self| {
            Some(&mut this.tail.get_mut(index)?.interaction)
        })
        .into_any_element()
    }
}
