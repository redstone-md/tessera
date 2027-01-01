// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Draws a part of a window with another theme than the one in use.

use std::panic::Location;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

use crate::theme::Theme;

/// Draws its child with another theme than the one in use: the theme is
/// put in place while the child is laid out and painted, and the one in
/// use is put back after each. What a widget reads of the theme as it is
/// drawn follows; what it read before, in a handler of the pointer, does
/// not.
///
/// GPUI tells the observers of a global of every change to it, and has no
/// way to change one without telling them, so the observers of [`Theme`]
/// hear of these swaps on every frame of such a bar. No observer of
/// [`Theme`] may therefore draw again or refresh the windows because it
/// heard of a change: one that does draws without end. The shell sets a
/// new theme with `set_global` and refreshes the windows itself.
pub struct ThemeScope {
    pub theme: Theme,
    pub child: AnyElement,
}

impl ThemeScope {
    /// Runs `work` with the theme of the scope in place.
    fn within<R>(theme: Theme, cx: &mut App, work: impl FnOnce(&mut App) -> R) -> R {
        let outer = std::mem::replace(cx.global_mut::<Theme>(), theme);
        let result = work(cx);
        *cx.global_mut::<Theme>() = outer;
        result
    }
}

impl IntoElement for ThemeScope {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for ThemeScope {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = &mut self.child;
        let layout = Self::within(self.theme, cx, |cx| child.request_layout(window, cx));
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        Self::within(self.theme, cx, |cx| {
            child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        Self::within(self.theme, cx, |cx| child.paint(window, cx));
    }
}
