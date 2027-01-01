// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The menu bar of the program in front, at the start of a bar: the mark
//! of Tessera with the menu of the system, the name of the program in bold
//! with what can be done with it as a whole, and its menus. Widget:
//! `menu-bar`.
//!
//! A program with a menu bar of the classic kind has its own menus shown
//! there; for any other the menus hold what nearly all programs understand,
//! by the keys they understand it by.

mod common;
mod program;
mod system;
mod title;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, AppContext, AsyncApp, Bounds, Context, InteractiveElement, IntoElement,
    ParentElement, Pixels, Render, SharedString, StatefulInteractiveElement, Styled, WeakEntity,
    Window, canvas, div,
};

use self::common::Common;
use self::program::Front;
use self::title::Title;
use crate::i18n::Language;
use crate::menu::{MenuEntry, Menus};
use crate::module::{Module, WidgetRegistry};
use crate::motion::{Interaction, InteractionState};
use crate::platform::WindowEvents;
use crate::popup::{PopupAnchor, REOPEN_GUARD};
use crate::theme::Theme;
use crate::ui::state_layer;

/// How often it is asked whether something happened to a window, and after
/// how many quiet checks the window in front is looked at anyway.
const CHECK_INTERVAL: Duration = Duration::from_millis(150);
const PATIENCE: u32 = 14;

pub struct MenuBarModule;

impl Module for MenuBarModule {
    fn name(&self) -> &'static str {
        "menu-bar"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register("menu-bar", |context, cx| {
            let own = context.flag("program-menus").unwrap_or(true);
            cx.new(|cx| MenuBarView::new(own, cx)).into()
        })
    }
}

struct MenuBarView {
    /// Whether the menus a program has itself are shown.
    own: bool,
    front: Front,
    titles: Vec<Title>,
    interactions: HashMap<Title, Interaction>,
    bounds: HashMap<Title, Rc<Cell<Option<Bounds<Pixels>>>>>,
    /// The title whose menu opened last, and the number of that menu.
    opened: Option<(Title, u64)>,
}

impl MenuBarView {
    fn new(own: bool, cx: &mut Context<Self>) -> Self {
        let patience = if WindowEvents::watch() { PATIENCE } else { 1 };
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let (mut seen, mut quiet) = (WindowEvents::generation(), 0);
            loop {
                cx.background_executor().timer(CHECK_INTERVAL).await;
                let now = WindowEvents::generation();
                quiet += 1;
                if now == seen && quiet < patience {
                    if this.upgrade().is_none() {
                        break;
                    }
                    continue;
                }
                (seen, quiet) = (now, 0);
                if this.update(cx, Self::look).is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut this = Self {
            own,
            front: Front::desktop(),
            titles: Vec::new(),
            interactions: HashMap::new(),
            bounds: HashMap::new(),
            opened: None,
        };
        this.look(cx);
        this
    }

    /// Takes in the window in front. A popup or a menu of Tessera in front
    /// changes nothing: the program behind it is still the one worked with.
    fn look(&mut self, cx: &mut Context<Self>) {
        let front = match Front::now() {
            Some(front) => front,
            None if self.titles.is_empty() => Front::desktop(),
            None => return,
        };
        let own = { self.own.then(|| front.menus()) }.unwrap_or_default();
        let mut titles = vec![Title::System, Title::Program];
        match own.is_empty() {
            true => titles.extend(Common::of(&front).map(Title::Common)),
            false => {
                titles.extend(own.into_iter().map(|(at, text)| Title::Own(at, text)));
                titles.push(Title::Common(Common::Window));
            }
        }
        if front != self.front || titles != self.titles {
            self.interactions.retain(|title, _| titles.contains(title));
            self.bounds.retain(|title, _| titles.contains(title));
            (self.front, self.titles) = (front, titles);
            cx.notify();
        }
    }

    /// The title whose menu is open now.
    fn open_title(&self, cx: &gpui::App) -> Option<&Title> {
        let (title, number) = self.opened.as_ref()?;
        (Menus::is_open(cx) && Menus::opened(cx) == *number).then_some(title)
    }

    fn anchor(&self, title: &Title, window: &Window, cx: &gpui::App) -> Option<PopupAnchor> {
        let bounds = self.bounds.get(title)?.get()?;
        let at = PopupAnchor::at_point(window, bounds.origin, cx);
        match at {
            Ok(anchor) => Some(anchor.at_its_start()),
            Err(error) => {
                report!("a menu has nowhere to open: {error:#}");
                None
            }
        }
    }

    /// Opens the menu of `title` in place of any other.
    fn open(&mut self, title: &Title, window: &Window, cx: &mut Context<Self>) {
        let Some(anchor) = self.anchor(title, window, cx) else {
            return;
        };
        let front = self.front.clone();
        let language = Language::of(cx);
        let entries = match title {
            Title::System => system::entries(language),
            Title::Program => front.entries(language),
            Title::Common(common) => common.entries(&front, language),
            Title::Own(at, _) => {
                // The program makes its menu ready first.
                let reading = cx.background_executor().spawn(front.read_menu(*at));
                let title = title.clone();
                cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                    let entries = front.own_entries(reading.await);
                    this.update(cx, |this, cx| this.show(title, entries, anchor, cx))
                        .ok();
                })
                .detach();
                return;
            }
        };
        self.show(title.clone(), entries, anchor, cx);
    }

    fn show(
        &mut self,
        title: Title,
        entries: Vec<MenuEntry>,
        anchor: PopupAnchor,
        cx: &mut Context<Self>,
    ) {
        Menus::open(entries, anchor, cx);
        self.opened = Some((title, Menus::opened(cx)));
        cx.notify();
    }

    fn clicked(&mut self, title: &Title, window: &Window, cx: &mut Context<Self>) {
        // The click that closes the open menu takes the keyboard from it
        // first, which closes it already.
        let was = { self.opened.as_ref() }
            .is_some_and(|(opened, number)| opened == title && *number == Menus::opened(cx));
        if was && Menus::closed_within(REOPEN_GUARD, cx) {
            return;
        }
        match self.open_title(cx) == Some(title) {
            true => Menus::close(cx),
            false => self.open(title, window, cx),
        }
    }

    fn render_title(
        &mut self,
        title: &Title,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let motion = theme.motion;
        let interaction =
            { self.interactions.entry(title.clone()) }.or_insert_with(|| Interaction::new(&motion));
        let state = interaction.state(window);
        let state = match self.open_title(cx) == Some(title) {
            // As strong as a pressed button while the menu is open.
            true => InteractionState {
                hover: 1.,
                press: 1.,
            },
            false => state,
        };
        let face = title.face(&self.front.name, theme, Language::of(cx));
        let bounds = self.bounds.entry(title.clone()).or_default().clone();
        let (clicked, entered, tracked) = (title.clone(), title.clone(), title.clone());
        let button = div()
            .id(SharedString::from(format!("menu-title-{title:?}")))
            .relative()
            .h(theme.bar.pill_height)
            .px(theme.spacing.small * 1.25)
            .flex()
            .flex_none()
            .items_center()
            .rounded(theme.shape.small)
            .text_size(theme.typography.label_size)
            .text_color(theme.colors.on_surface)
            .bg(state_layer(
                theme,
                theme.on_bar(theme.colors.surface_container),
                state,
            ))
            .child(face)
            .child(
                canvas(move |at, _, _| bounds.set(Some(at)), |_, (), _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.clicked(&clicked, window, cx)));
        // While a menu is open, the pointer opens the one it comes to.
        let moving =
            move |this: &mut Self, hovered: bool, window: &mut Window, cx: &mut Context<Self>| {
                let other = this.open_title(cx).is_some_and(|open| *open != entered);
                if hovered && other {
                    this.open(&entered, window, cx);
                }
            };
        Interaction::track_hover(
            button,
            cx,
            move |this: &mut Self| this.interactions.get_mut(&tracked),
            moving,
        )
        .into_any_element()
    }
}

impl Render for MenuBarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        if self.open_title(cx).is_some() {
            // Until the menu has closed, which nothing tells of.
            window.request_animation_frame();
        }
        let titles = self.titles.clone();
        let titles: Vec<AnyElement> = { titles.iter() }
            .map(|title| self.render_title(title, &theme, window, cx))
            .collect();
        div().flex().items_center().children(titles)
    }
}
