// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The window of a menu, or of a further list beside one.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, FocusHandle, Hsla, InteractiveElement, IntoElement,
    ParentElement, Render, ScrollHandle, StatefulInteractiveElement, Styled, Subscription, Task,
    WeakEntity, Window, WindowHandle, div, img, point, prelude::FluentBuilder, px, size,
};

use super::entry::{Deed, MenuEntry, shown};
use super::sheet::{LINE_HEIGHT, Sheet};
use super::{Menus, place};
use crate::glass;
use crate::motion::{InteractionState, Spring};
use crate::platform::{NativeSurface, ScreenRect};
use crate::popup::{MARGIN, PopupAnchor, floating_panel, open_floating, retire_floating};
use crate::theme::{Controls, Theme};
use crate::ui::{STRONG, icon, one_line, release_hover, state_layer};

/// How strongly an entry is drawn that cannot be chosen.
const DISABLED: f32 = 0.4;

/// How long the pointer rests on an entry before its further list opens,
/// and before one that is open gives way to another: on its way into the
/// list the pointer crosses the entries beside it.
const OPEN_AFTER: Duration = Duration::from_millis(110);
const FOLD_AFTER: Duration = Duration::from_millis(260);

/// What a window of a menu is.
#[derive(Clone)]
pub(super) enum Stand {
    /// The menu itself, which has the keyboard.
    Root(PopupAnchor),
    /// A further list of the menu `of`, which was opened at the anchor.
    Further {
        of: WeakEntity<MenuView>,
        anchor: PopupAnchor,
    },
}

impl Stand {
    fn anchor(&self) -> &PopupAnchor {
        match self {
            Self::Root(anchor) | Self::Further { anchor, .. } => anchor,
        }
    }
}

/// The root view of the window of a menu.
pub struct MenuView {
    entries: Rc<Vec<MenuEntry>>,
    sheet: Sheet,
    stand: Stand,
    /// The entry under the pointer, or the one the keys went to.
    active: Option<usize>,
    /// The further list that is open, and the entry that holds it.
    further: Option<(usize, WindowHandle<MenuView>)>,
    /// What opens or folds a further list once the pointer has rested.
    waiting: Option<Task<()>>,
    scroll: ScrollHandle,
    focus: FocusHandle,
    /// 0 while hidden, 1 when fully open.
    visibility: Spring,
    closing: bool,
    /// Whether the window has had keyboard focus; before that, not having
    /// it does not mean the user turned away.
    was_active: bool,
    _activation: Subscription,
}

impl MenuView {
    /// Opens a window with `entries` at `frame`.
    pub(super) fn open(
        entries: Vec<MenuEntry>,
        frame: ScreenRect,
        stand: Stand,
        cx: &mut App,
    ) -> anyhow::Result<WindowHandle<Self>> {
        let anchor = *stand.anchor();
        let logical = |length: i32| px(length as f32 / anchor.scale);
        let rough = Bounds {
            origin: point(logical(frame.left), logical(frame.top)),
            size: size(
                logical(frame.right - frame.left),
                logical(frame.bottom - frame.top),
            ),
        };
        let root = matches!(stand, Stand::Root(_));
        open_floating(rough, anchor.display_id, root, cx, |window, cx| {
            let adopted = NativeSurface::of(window).and_then(|native| {
                // The keyboard stays with the menu itself.
                match root {
                    true => native.adopt_as_popup()?,
                    false => native.adopt_as_shell_surface()?,
                }
                native.place(frame)?;
                glass::look_behind(window, frame, cx);
                native.reveal(root);
                Ok(())
            });
            if let Err(error) = adopted {
                report!("a menu is not where it belongs: {error:#}");
            }
            Self::new(entries, stand, window, cx)
        })
    }

    fn new(
        entries: Vec<MenuEntry>,
        stand: Stand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let theme = *cx.global::<Theme>();
        let mut visibility = Spring::new(theme.motion.spatial, 0.);
        match theme.controls {
            // There a menu is there at once, and only fades as it goes.
            Controls::MacOs => visibility.jump_to(1.),
            Controls::Material | Controls::Fluent => visibility.animate_to(1.),
        }
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.was_active = true;
            } else if this.was_active {
                this.close(cx);
            }
        });
        let focus = cx.focus_handle();
        if let Stand::Root(_) = stand {
            window.focus(&focus);
        }
        Self {
            sheet: Sheet::of(&theme, &entries),
            entries: Rc::new(entries),
            stand,
            active: None,
            further: None,
            waiting: None,
            scroll: ScrollHandle::new(),
            focus,
            visibility,
            closing: false,
            was_active: false,
            _activation: activation,
        }
    }

    pub(super) fn entries(&self) -> Rc<Vec<MenuEntry>> {
        self.entries.clone()
    }

    pub(super) fn active(&self) -> Option<usize> {
        self.active
    }

    pub(super) fn further(&self) -> Option<(usize, WindowHandle<Self>)> {
        self.further
    }

    pub(super) fn is_root(&self) -> bool {
        matches!(self.stand, Stand::Root(_))
    }

    pub(super) fn is_closing(&self) -> bool {
        self.closing
    }

    /// Lights the entry at `index`, brought into sight.
    pub(super) fn light(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.active = index;
        self.waiting = None;
        if let Some(index) = index {
            self.scroll.scroll_to_item(index);
        }
        cx.notify();
    }

    /// The pointer came onto the entry at `index`, or left it.
    fn hover(&mut self, index: usize, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.further.map(|(index, _)| index);
        if !on {
            // On its way into the further list; that one stays.
            if self.active == Some(index) {
                self.active = open;
                self.waiting = None;
                cx.notify();
            }
            return;
        }
        if let Stand::Further { of, .. } = &self.stand {
            of.update(cx, |menu, cx| menu.keep(cx)).ok();
        }
        self.active = self.entries[index].usable().then_some(index);
        cx.notify();
        if open == Some(index) {
            self.waiting = None;
            return;
        }
        if open.is_none() && !self.entries[index].holds_more() {
            return;
        }
        let rest = if open.is_some() {
            FOLD_AFTER
        } else {
            OPEN_AFTER
        };
        self.waiting = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(rest).await;
            this.update_in(cx, |this, window, cx| {
                this.fold(cx);
                this.unfold(index, false, window, cx);
            })
            .ok();
        }));
    }

    /// Keeps the further list that is open, which the pointer is on.
    fn keep(&mut self, cx: &mut Context<Self>) {
        self.waiting = None;
        self.active = self.further.map(|(index, _)| index);
        if let Stand::Further { of, .. } = &self.stand {
            of.update(cx, |menu, cx| menu.keep(cx)).ok();
        }
        cx.notify();
    }

    /// Opens the further list of the entry at `index`, where it has one;
    /// with `keys` its first entry is lit.
    pub(super) fn unfold(
        &mut self,
        index: usize,
        keys: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Deed::Open(entries) = &self.entries[index].deed else {
            return;
        };
        if self.entries[index].disabled || self.further.is_some_and(|(open, _)| open == index) {
            return;
        }
        let entries = shown(entries.iter().cloned());
        let Ok(frame) = NativeSurface::of(window).and_then(NativeSurface::frame) else {
            return;
        };
        let anchor = *self.stand.anchor();
        let physical = |length: f32| (length * anchor.scale).round() as i32;
        let margin = physical(MARGIN);
        let panel = ScreenRect {
            left: frame.left + margin,
            top: frame.top + margin,
            right: frame.right - margin,
            bottom: frame.bottom - margin,
        };
        let row = self.sheet.top_of(&self.entries, index) + self.scroll.offset().y;
        let row = panel.top + physical(row / px(1.));
        let sheet = Sheet::of(cx.global::<Theme>(), &entries);
        let extent = sheet.extent(&entries, cx);
        let padding = sheet.padding / px(1.);
        let frame = place::beside(panel, row, padding, extent, anchor.screen, anchor.scale);
        let stand = Stand::Further {
            of: cx.weak_entity(),
            anchor,
        };
        self.fold(cx);
        self.active = Some(index);
        match Self::open(entries, frame, stand, cx) {
            Ok(list) => {
                if keys {
                    let first = list.update(cx, |list, _, cx| {
                        let first = list.entries.iter().position(MenuEntry::usable);
                        list.light(first, cx);
                    });
                    first.ok();
                }
                self.further = Some((index, list));
            }
            Err(error) => report!("a further list of a menu did not open: {error:#}"),
        }
        cx.notify();
    }

    /// Closes the further list that is open.
    pub(super) fn fold(&mut self, cx: &mut Context<Self>) {
        if let Some((_, list)) = self.further.take() {
            list.update(cx, |list, _, cx| list.close(cx)).ok();
            cx.notify();
        }
    }

    /// Starts closing; the window goes away once the motion has finished.
    pub(super) fn close(&mut self, cx: &mut Context<Self>) {
        if !self.closing && self.is_root() {
            cx.default_global::<Menus>().closed = Some(std::time::Instant::now());
        }
        self.waiting = None;
        self.fold(cx);
        self.closing = true;
        self.visibility.animate_to(0.);
        cx.notify();
    }

    /// The ground and the two inks of an entry, `lit` where the pointer is.
    fn colors(theme: &Theme, lit: bool) -> (Hsla, Hsla, Hsla) {
        let colors = theme.colors;
        if lit && theme.controls == Controls::MacOs {
            let (ground, ink) = theme.selection();
            return (ground, ink, ink);
        }
        let state = InteractionState {
            hover: if lit { 1. } else { 0. },
            press: 0.,
        };
        let ground = state_layer(theme, colors.surface_container, state);
        (ground, colors.on_surface, colors.on_surface_variant)
    }

    fn line(&self, index: usize, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let entry = &self.entries[index];
        let sheet = self.sheet;
        let row = div()
            .id(("menu-entry", index))
            .h(sheet.height(entry))
            .flex_none()
            .px(sheet.inset)
            .flex()
            .items_center()
            .gap(sheet.gap)
            .rounded(sheet.row_radius());
        let label = div()
            .flex_1()
            .min_w_0()
            .child(one_line(entry.label.clone()));
        match entry.deed {
            Deed::Name => {
                let row = row
                    .text_color(theme.colors.on_surface_variant)
                    .font_weight(STRONG);
                return row.child(label).into_any_element();
            }
            Deed::Line => {
                let line = div().w_full().h(px(1.)).bg(theme.colors.outline_variant);
                return row.h(px(LINE_HEIGHT)).child(line).into_any_element();
            }
            Deed::Act(_) | Deed::Open(_) => {}
        }
        let lit = self.active == Some(index);
        let (ground, ink, faint) = Self::colors(theme, lit);
        let sign = |glyph: &'static str, color: Hsla| {
            icon(theme, glyph)
                .flex_none()
                .text_size(theme.typography.label_size)
                .text_color(color)
        };
        let lead = sheet.lead.map(|room| {
            let lead = div().size(room).flex_none().flex();
            let lead = lead.items_center().justify_center();
            match &entry.picture {
                Some(picture) => lead.child(img(picture.clone()).size_full()),
                None => lead.child(sign(sheet.leading(entry), faint)),
            }
        });
        let keys = { entry.keys.clone() }.map(|keys| {
            let keys = div().flex_none().text_color(faint).child(keys);
            keys.pl(px(24.) - sheet.gap)
        });
        let trailing = { sheet.trailing(entry) }.map(|glyph| match entry.holds_more() {
            true => sign(glyph, faint).text_size(theme.typography.label_size * 0.75),
            false => sign(glyph, theme.colors.primary),
        });
        let aside = { entry.aside.clone() }.map(|(glyph, aside)| {
            div()
                .id(("menu-aside", index))
                .flex_none()
                .opacity(if lit { 1. } else { 0. })
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    aside(cx);
                    cx.defer(Menus::close);
                })
                .child(sign(glyph, faint))
        });
        let row = row
            .bg(ground)
            .text_color(ink)
            .children(lead)
            .child(label)
            .children(keys)
            .children(trailing)
            .children(aside)
            .when(entry.disabled, |row| row.opacity(DISABLED).cursor_default())
            .on_hover(cx.listener(move |this, on: &bool, window, cx| {
                this.hover(index, *on, window, cx);
            }));
        if entry.disabled {
            return row.into_any_element();
        }
        match &entry.deed {
            // What the entry does runs outside this view, which it may ask
            // to close.
            Deed::Act(action) => {
                let action = action.clone();
                row.on_click(move |_, _, cx| {
                    action(cx);
                    // This window cannot be told to close while it handles
                    // the click.
                    cx.defer(Menus::close);
                })
            }
            _ => row.on_click(cx.listener(move |this, _, window, cx| {
                this.waiting = None;
                this.unfold(index, false, window, cx);
            })),
        }
        .into_any_element()
    }
}

impl Render for MenuView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        release_hover(window);
        let mut outer = *cx.global::<Theme>();
        outer.shape.large = self.sheet.radius;
        let theme = outer.within_panel();
        let visibility = self.visibility.value(window);
        if self.closing && self.visibility.is_settled() {
            retire_floating(window, cx);
        }
        let rows: Vec<_> = (0..self.entries.len())
            .map(|index| self.line(index, &theme, cx))
            .collect();
        // What hangs from a point or stands beside a menu only fades.
        let anchor = self.stand.anchor();
        let moves = self.is_root() && !anchor.is_point() && outer.controls != Controls::MacOs;
        let travel = if moves { visibility } else { 1. };
        let panel = floating_panel(&outer, anchor.edge, travel, |panel| {
            panel.p(self.sheet.padding).child(
                div()
                    .id("menu-entries")
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(theme.menu.gap)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            )
        });
        panel
            .opacity(visibility.clamp(0., 1.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
    }
}
