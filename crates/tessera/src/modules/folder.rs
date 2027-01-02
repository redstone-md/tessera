// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `folder`, for a card of the desktop: applications, games and
//! files together, with a tab for each kind there is.

mod item;
mod options;

use gpui::{
    AnyElement, AppContext, AsyncApp, Context, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, StyledImage,
    WeakEntity, Window, div, img, px,
};

use crate::actions::Actions;
use crate::files::Files;
use crate::i18n::Language;
use crate::icons::{AppIcons, Icon, IconBudget, prepared};
use crate::module::{Module, WidgetRegistry};
use crate::pictures::Pictures;
use crate::platform::{ShellThread, Shortcut};
use crate::popup::Popups;
use crate::theme::Theme;
use crate::ui::{InstantStates, STRONG, chip, icon, one_line, tooltip};
use item::{Item, Kind};
use options::Options;

/// How much wider than its icon an item is.
const AROUND: f32 = 28.;

/// The most pixels the picture of a game has on a side.
const COVER: u32 = 256;

/// How many icons are looked for while one frame is drawn.
const ICONS_PER_FRAME: usize = 2;

const ICON_LINK: &str = "\u{e71b}";

pub struct FolderModule;

impl Module for FolderModule {
    fn name(&self) -> &'static str {
        "folder"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("folder", |context, cx| {
            let options = Options::of(context);
            cx.new(|cx| Folder::new(options, cx)).into()
        })
    }
}

struct Folder {
    options: Options,
    /// `None` until it was read.
    items: Option<Vec<Item>>,
    /// The kind whose tab is chosen, or all.
    shown: Option<Kind>,
    covers: Pictures,
    budget: IconBudget,
}

fn covers_of(this: &mut Folder) -> &mut Pictures {
    &mut this.covers
}

impl Folder {
    fn new(options: Options, cx: &mut Context<Self>) -> Self {
        let asked = options.clone();
        let read = ShellThread::call(move || asked.read());
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let items = read.recv().await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.items = Some(items);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            options,
            items: None,
            shown: None,
            covers: Pictures::new(|_, image| prepared(image, COVER)),
            budget: IconBudget::new(ICONS_PER_FRAME),
        }
    }

    fn open(item: &Item, cx: &mut Context<Self>) {
        if item.is_address() {
            Actions::run("open", Some(&item.target.to_string_lossy()), cx);
        } else if !Files::open_folder(&item.target, cx) {
            let shortcut = Shortcut {
                name: item.name.clone(),
                path: item.target.clone(),
            };
            Files::launch(&shortcut, cx);
        }
        cx.defer(Popups::close);
    }

    /// The picture of `item`, if it has one and it was found yet.
    fn picture(&mut self, item: &Item, cx: &mut Context<Self>) -> Icon {
        if let Some(cover) = item.cover.as_deref() {
            return self.covers.picture(cover, covers_of, cx);
        }
        if item.is_address() {
            return None;
        }
        let icons = cx.global::<AppIcons>();
        let of_app = item.kind == Kind::App;
        let known = match of_app {
            true => icons.has(&item.target),
            false => icons.has_of_file(&item.target),
        };
        if !self.budget.allows(known) {
            return None;
        }
        match of_app {
            true => icons.of_shortcut(&Shortcut {
                name: item.name.clone(),
                path: item.target.clone(),
            }),
            false => icons.of_file(&item.target),
        }
    }

    fn tile(&mut self, index: usize, item: Item, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let side = px(self.options.side);
        let picture = match self.picture(&item, cx) {
            Some(picture) => img(picture)
                .size(side)
                .rounded(theme.shape.medium)
                .object_fit(match item.cover {
                    Some(_) => ObjectFit::Cover,
                    None => ObjectFit::Contain,
                })
                .into_any_element(),
            None => {
                let glyph = if item.is_address() { ICON_LINK } else { "" };
                div()
                    .size(side)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme.shape.medium)
                    .bg(theme.colors.surface_container_highest)
                    .child(icon(&theme, glyph).text_size(side * 0.5))
                    .into_any_element()
            }
        };
        let name = SharedString::from(item.name.clone());
        let label = self.options.names.then(|| {
            div()
                .max_w_full()
                .text_size(theme.typography.label_size)
                .child(one_line(name.clone()))
        });
        div()
            .id(("folder-item", index))
            .w(side + px(AROUND))
            .p(theme.spacing.small)
            .flex()
            .flex_col()
            .items_center()
            .gap(theme.spacing.tiny)
            .rounded(theme.shape.medium)
            .instant_states(gpui::transparent_black(), theme.colors.on_surface)
            .tooltip(tooltip(name))
            .on_click(cx.listener(move |_, _, _, cx| Self::open(&item, cx)))
            .child(picture)
            .children(label)
            .into_any_element()
    }

    /// The title, and the tabs where there is more than one kind.
    fn head(&self, items: &[Item], cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let title = { self.options.title.clone() }
            .unwrap_or_else(|| language.say("Everything at hand").into());
        let there = |kind: &Kind| items.iter().any(|item| item.kind == *kind);
        let kinds: Vec<Kind> = Kind::ALL.into_iter().filter(there).collect();
        let tabs = (self.options.tabs && kinds.len() > 1).then(|| {
            let all = std::iter::once(None).chain(kinds.into_iter().map(Some));
            all.enumerate()
                .map(|(index, kind)| {
                    let text = language.say(kind.map_or("All", Kind::title));
                    chip(("folder-tab", index), &theme, text, self.shown == kind).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.shown = kind;
                            cx.notify();
                        }),
                    )
                })
                .collect::<Vec<_>>()
        });
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(theme.spacing.small)
            .child(div().font_weight(STRONG).child(title))
            .children(tabs.map(|tabs| div().flex().gap(theme.spacing.tiny).children(tabs)))
            .into_any_element()
    }
}

impl Render for Folder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        self.budget.renew();
        let items = self.items.clone().unwrap_or_default();
        let head = self.head(&items, cx);
        let empty = (self.items.is_some() && items.is_empty()).then(|| {
            div()
                .text_color(theme.colors.on_surface_variant)
                .child(Language::of(cx).say("There is nothing in it yet"))
        });
        let shown = self.shown;
        let tiles: Vec<AnyElement> = { items.into_iter().enumerate() }
            .filter(|(_, item)| shown.is_none_or(|kind| item.kind == kind))
            .map(|(index, item)| self.tile(index, item, cx))
            .collect();
        if self.budget.owed() {
            window.request_animation_frame();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .child(head)
            .children(empty)
            .child(
                div()
                    .id("folder-items")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_wrap()
                    .content_start()
                    .children(tiles),
            )
    }
}
