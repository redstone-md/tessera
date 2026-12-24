// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Dragging a button of the dock to another place, where the dock is
//! sorted by pins. The buttons it passes make way at once. A pinned
//! application moves among the pinned ones, and the configuration file
//! keeps their order; the others move among themselves, for as long as
//! their buttons last.

use std::time::Instant;

use gpui::{
    AsyncApp, Bounds, Context, IntoElement, MouseButton, MouseMoveEvent, ParentElement, Pixels,
    Point, Render, Size, Styled, WeakEntity, Window, div, img, px,
};

use super::options::{Layout, Sorting};
use super::{DockItem, Docks, WindowList};
use crate::config::edit::ConfigFile;
use crate::icons::Icon;
use crate::menu::Menus;
use crate::preview::Previews;
use crate::shell::Shell;

/// How much of a button shows in its place while it is dragged.
pub(super) const DRAGGED_OPACITY: f32 = 0.35;

/// What GPUI carries while a button is dragged; the list it came from
/// knows which one.
pub(super) struct DockDrag;

/// The button a list has let the pointer take.
pub(super) struct Dragged {
    pub(super) key: usize,
    /// Its place among its peers when it was taken.
    from: usize,
    /// Whether the pointer has left the button since. Until then it is a
    /// click with an unsteady hand.
    strayed: bool,
}

/// The icon that follows the pointer, where it was on its button.
pub(super) struct Ghost {
    pub(super) icon: Icon,
    pub(super) icon_size: Pixels,
    pub(super) button: Size<Pixels>,
    /// How far the icon is from the left of the button; in its middle
    /// without one.
    pub(super) inset: Option<Pixels>,
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let button = div()
            .w(self.button.width)
            .h(self.button.height)
            .flex()
            .items_center();
        let button = match self.inset {
            Some(inset) => button.pl(inset),
            None => button.justify_center(),
        };
        button.children(self.icon.clone().map(|icon| img(icon).size(self.icon_size)))
    }
}

/// `pins` with those `order` names in that order, whatever their case.
/// A pin `order` does not name, as one of an application that is not
/// installed, keeps its place.
pub(super) fn arranged(pins: &[String], order: &[String]) -> Vec<String> {
    let same = |one: &String, other: &String| one.eq_ignore_ascii_case(other);
    let mut placed = { order.iter() }
        .filter_map(|name| pins.iter().find(|pin| same(pin, name)))
        .cloned();
    { pins.iter() }
        .map(|pin| match order.iter().any(|name| same(pin, name)) {
            true => placed.next().unwrap_or_else(|| pin.clone()),
            false => pin.clone(),
        })
        .collect()
}

/// How far along a dock laid out as `layout` the point is.
fn along(layout: Layout, point: Point<Pixels>) -> Pixels {
    match layout {
        Layout::Row => point.x,
        Layout::Column { .. } => point.y,
    }
}

impl WindowList {
    /// Whether the buttons can be dragged: sorted by name or by when they
    /// opened, they have their places already.
    pub(super) fn can_arrange(&self) -> bool {
        self.options.sort == Sorting::Pinned
    }

    /// The buttons the button `key` can change places with, itself among
    /// them, as indices in the order they are shown.
    fn peers(&self, key: usize) -> Vec<usize> {
        let Some(pinned) = self.item(key).map(|item| item.pin.is_some()) else {
            return Vec::new();
        };
        { self.items.iter().enumerate() }
            .filter(|(_, item)| !item.leaving && item.pin.is_some() == pinned)
            .map(|(index, _)| index)
            .collect()
    }

    /// The pointer takes the button `key`.
    pub(super) fn lift(&mut self, key: usize, cx: &mut Context<Self>) {
        Previews::close(cx);
        Menus::close(cx);
        let peers = self.peers(key);
        let from = peers.iter().position(|&index| self.items[index].key == key);
        self.dragged = from.map(|from| Dragged {
            key,
            from,
            strayed: false,
        });
        cx.notify();
    }

    /// The pointer moved with the button it took: the button goes after
    /// those whose middle the pointer has passed.
    pub(super) fn drag_to(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.dragged.as_ref().map(|dragged| dragged.key) else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // Let go where the window did not hear of it, as while the
            // session was locked.
            cx.stop_active_drag(window);
            return self.end_lost_drag(cx);
        }
        let point = event.position;
        let on_button = { self.item(key) }
            .and_then(|item| item.bounds.get())
            .is_some_and(|bounds| bounds.contains(&point));
        if let Some(dragged) = self.dragged.as_mut().filter(|_| !on_button) {
            dragged.strayed = true;
        }
        let layout = self.layout;
        let passed = |bounds: Bounds<Pixels>| along(layout, bounds.center()) < along(layout, point);
        let to = { self.peers(key).into_iter() }
            .map(|index| &self.items[index])
            .filter(|item| item.key != key && item.bounds.get().is_some_and(passed))
            .count();
        self.rearrange(key, to, cx);
    }

    /// The pointer lets go of the button it took, which stays where it
    /// is. One that never left its place was clicked.
    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(dragged) = self.dragged.take() else {
            return;
        };
        cx.notify();
        if !dragged.strayed {
            return self.clicked(dragged.key, cx);
        }
        let peers = self.peers(dragged.key);
        let at = { peers.iter() }.position(|&index| self.items[index].key == dragged.key);
        if at.is_none_or(|at| at == dragged.from) {
            return;
        }
        let order: Vec<String> = { peers.iter() }
            .filter_map(|&index| self.items[index].pin.as_ref())
            .map(|pin| pin.shortcut.name.clone())
            .collect();
        if order.is_empty() {
            return;
        }
        Self::save(order, dragged, cx);
    }

    /// Writes `order` as the order of the pinned applications, on a thread
    /// of the background. The other docks and the configuration in use
    /// take it over before the file is read again, so that no dock is made
    /// anew for what it shows already. Where it cannot be written,
    /// `dragged` goes back.
    fn save(order: Vec<String>, dragged: Dragged, cx: &mut Context<Self>) {
        let written = cx.background_executor().spawn({
            let order = order.clone();
            async move {
                ConfigFile::change(|file| {
                    file.arrange_pinned(|pins| arranged(pins, &order));
                    Ok(())
                })
            }
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Err(error) = written.await {
                report!("{error}");
                this.update(cx, |this, cx| this.rearrange(dragged.key, dragged.from, cx))
                    .ok();
                return;
            }
            cx.update(|cx| {
                let lists = cx.default_global::<Docks>().lists.clone();
                let others = lists.iter().filter(|list| **list != this);
                for list in others.filter_map(WeakEntity::upgrade) {
                    list.update(cx, |list, cx| list.take_order(&order, cx));
                }
                Shell::pins_arranged(|pins| arranged(pins, &order), cx);
                Shell::config_changed(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Puts the button back where it was if its drag ended without the
    /// pointer letting go of it.
    pub(super) fn end_lost_drag(&mut self, cx: &mut Context<Self>) {
        if cx.has_active_drag() {
            return;
        }
        if let Some(dragged) = self.dragged.take() {
            self.rearrange(dragged.key, dragged.from, cx);
        }
    }

    /// Makes the button `key` the one at `to` among its peers. Those in
    /// between slide over by one place.
    fn rearrange(&mut self, key: usize, to: usize, cx: &mut Context<Self>) {
        let peers = self.peers(key);
        let Some(from) = peers.iter().position(|&index| self.items[index].key == key) else {
            return;
        };
        let to = to.min(peers.len() - 1);
        if from == to {
            return;
        }
        let mut order = peers.clone();
        let moved = order.remove(from);
        order.insert(to, moved);
        // What the buttons are sorted by stays with the places.
        let ranks: Vec<_> = { peers.iter() }
            .map(|&index| (self.items[index].pinned, self.items[index].opened))
            .collect();
        for (&index, (pinned, opened)) in order.iter().zip(ranks) {
            let item = &mut self.items[index];
            match item.pin {
                Some(_) => item.pinned = pinned,
                None => item.opened = opened,
            }
        }
        let (passed, back) = match from < to {
            true => (&peers[from + 1..=to], 1.),
            false => (&peers[to..from], -1.),
        };
        for &index in passed {
            let slide = &mut self.items[index].slide;
            let now = slide.value_at(Instant::now());
            slide.jump_to(now + back);
            slide.animate_to(0.);
        }
        self.sort();
        cx.notify();
    }

    /// Takes over `order` for the pinned applications, as another dock
    /// was given it.
    fn take_order(&mut self, order: &[String], cx: &mut Context<Self>) {
        let name = |item: &DockItem| Some(item.pin.as_ref()?.shortcut.name.clone());
        let names: Vec<String> = self.items.iter().filter_map(name).collect();
        let names = arranged(&names, order);
        for item in &mut self.items {
            if let Some(own) = name(item) {
                item.pinned = names.iter().position(|name| *name == own);
            }
        }
        if self.can_arrange() && self.sort() {
            cx.notify();
        }
    }
}

/// How far a button that slides is from its place in a dock laid out as
/// `layout`, `slid` places of `slot` away.
pub(super) fn offset(layout: Layout, slid: f32, slot: Pixels) -> Point<Pixels> {
    match layout {
        Layout::Row => Point::new(slot * slid, px(0.)),
        Layout::Column { .. } => Point::new(px(0.), slot * slid),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point};

    use super::super::{DockOptions, Pin};
    use super::*;
    use crate::config::Config;
    use crate::icons::AppIcons;
    use crate::platform::Shortcut;
    use crate::theme::Theme;
    use crate::tip::Tips;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn pins_take_the_order_and_unknown_ones_keep_their_place() {
        let pins = names(&["Mail", "Gone", "Paint", "Notes"]);
        let order = names(&["notes", "Mail", "Paint", "Unpinned since"]);
        assert_eq!(
            arranged(&pins, &order),
            names(&["Notes", "Gone", "Mail", "Paint"])
        );
        assert_eq!(arranged(&pins, &[]), pins);
    }

    fn dock(cx: &mut TestAppContext) -> (Entity<WindowList>, &mut VisualTestContext) {
        cx.update(|cx| {
            cx.set_global(Theme::default());
            cx.set_global(Previews::default());
            cx.set_global(Menus::default());
            cx.set_global(Tips::default());
            let config: Config = toml::from_str("").unwrap();
            cx.set_global(AppIcons::from_config(&config));
        });
        let pins = ["One", "Two", "Three"].map(|name| Pin {
            shortcut: Shortcut {
                name: name.to_owned(),
                path: PathBuf::from(format!("C:/none/{name}.exe")),
            },
            program: None,
            app: None,
        });
        let (list, cx) = cx.add_window_view(|_, cx| {
            WindowList::new(None, DockOptions::default(), pins.into(), None, cx)
        });
        list.update(cx, |list, cx| {
            for item in &mut list.items {
                item.presence.jump_to(1.);
            }
            cx.notify();
        });
        cx.run_until_parked();
        (list, cx)
    }

    fn middle(
        list: &Entity<WindowList>,
        index: usize,
        cx: &mut VisualTestContext,
    ) -> Point<Pixels> {
        let bounds = list.read_with(cx, |list, _| list.items[index].bounds.get());
        bounds.expect("the button was drawn").center()
    }

    fn shown(list: &Entity<WindowList>, cx: &mut VisualTestContext) -> Vec<String> {
        list.read_with(cx, |list, _| {
            let pins = list.items.iter().filter_map(|item| item.pin.as_ref());
            pins.map(|pin| pin.shortcut.name.clone()).collect()
        })
    }

    #[gpui::test]
    fn a_dragged_button_passes_the_others_and_goes_back_when_the_drag_is_lost(
        cx: &mut TestAppContext,
    ) {
        let (list, cx) = dock(cx);
        let (first, last) = (middle(&list, 0, cx), middle(&list, 2, cx));
        let none = Modifiers::default();
        cx.simulate_mouse_down(first, MouseButton::Left, none);
        cx.simulate_mouse_move(first + point(px(4.), px(0.)), MouseButton::Left, none);
        // Let go here, it would be a click.
        let strayed = |list: &WindowList| list.dragged.as_ref().map(|dragged| dragged.strayed);
        assert_eq!(list.read_with(cx, |list, _| strayed(list)), Some(false));
        cx.simulate_mouse_move(last - point(px(4.), px(0.)), MouseButton::Left, none);
        assert_eq!(list.read_with(cx, |list, _| strayed(list)), Some(true));
        assert_eq!(shown(&list, cx), ["Two", "One", "Three"]);
        // Read again, as the windows are all the time, the order stays.
        list.update(cx, WindowList::refresh);
        assert_eq!(shown(&list, cx), ["Two", "One", "Three"]);
        cx.simulate_mouse_move(last + point(px(4.), px(0.)), MouseButton::Left, none);
        assert_eq!(shown(&list, cx), ["Two", "Three", "One"]);
        // The button came up unheard, as the next move tells.
        cx.simulate_mouse_move(last, None, none);
        assert_eq!(shown(&list, cx), ["One", "Two", "Three"]);
    }

    #[gpui::test]
    fn an_application_that_is_not_pinned_stays_after_the_pins(cx: &mut TestAppContext) {
        let (list, cx) = dock(cx);
        list.update(cx, |list, cx| {
            for _ in 0..2 {
                list.add(None, None, None, Vec::new(), cx);
                let opened = Some(list.next_opened);
                list.next_opened += 1;
                list.items.last_mut().unwrap().opened = opened;
            }
            let last = list.items.last().unwrap().key;
            list.rearrange(last, 0, cx);
            assert_eq!(list.items[3].key, last);
        });
        assert_eq!(shown(&list, cx), ["One", "Two", "Three"]);
    }

    #[gpui::test]
    fn another_dock_takes_the_order_over(cx: &mut TestAppContext) {
        let (list, cx) = dock(cx);
        let order = names(&["Three", "One", "Two"]);
        list.update(cx, |list, cx| list.take_order(&order, cx));
        assert_eq!(shown(&list, cx), order);
    }
}
