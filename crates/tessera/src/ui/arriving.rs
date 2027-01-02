// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Something that slides and fades into its place when it is first drawn,
//! without the view that draws it keeping anything of that.

use std::panic::Location;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Point, Window, point, px,
};

use crate::motion::{Calm, Spring, SpringSpec};

/// How what arrives moves: softly, without going past its place.
const ARRIVAL: SpringSpec = SpringSpec {
    stiffness: 340.,
    damping_ratio: 1.,
};

/// How much later each of several things starts than the one before it,
/// as a share of the way, and how many of them wait for each other.
const STAGGER: f32 = 0.16;
const ONE_BY_ONE: usize = 7;

/// How far below its place something starts that says nothing else.
const RISE: f32 = 12.;

/// How far above its place a menu starts, which hangs from a button.
const DROP: f32 = 8.;

/// Draws its child on its way to its place, from when an element of this
/// identifier is first drawn. It is no box of its own: the child is laid
/// out as if it stood alone.
pub struct Arriving {
    id: ElementId,
    order: usize,
    from: Point<f32>,
    child: AnyElement,
}

/// `child` as it arrives; another `id` has it arrive again.
pub fn arriving(id: impl Into<ElementId>, child: impl IntoElement) -> Arriving {
    Arriving {
        id: id.into(),
        order: 0,
        from: point(0., RISE),
        child: child.into_any_element(),
    }
}

impl Arriving {
    /// The child after `order` others that arrive with it.
    pub fn after(mut self, order: usize) -> Self {
        self.order = order.min(ONE_BY_ONE);
        self
    }

    /// The child from `across` beside and `down` below its place.
    pub fn from(mut self, across: f32, down: f32) -> Self {
        self.from = point(across, down);
        self
    }

    /// The child from above, as a menu comes down from its button.
    pub fn hanging(self) -> Self {
        self.from(0., -DROP)
    }
}

/// How far along its way something is, from 0 to 1.
#[derive(Clone, Copy)]
pub struct Along(f32);

impl IntoElement for Arriving {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Arriving {
    type RequestLayoutState = Along;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Along) {
        let begun = || {
            let mut spring = Spring::new(ARRIVAL, -STAGGER * self.order as f32);
            spring.animate_to(1.);
            spring
        };
        let along = id.map_or(1., |id| {
            window.with_element_state(id, |spring: Option<Spring>, window| {
                let mut spring = spring.unwrap_or_else(begun);
                (spring.value(window), spring)
            })
        });
        let layout = self.child.request_layout(window, cx);
        (layout, Along(along.clamp(0., 1.)))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        Along(along): &mut Along,
        window: &mut Window,
        cx: &mut App,
    ) {
        let offset = offset(self.from, *along, Calm::now());
        window.with_element_offset(offset, |window| self.child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        Along(along): &mut Along,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_element_opacity(Some(*along), |window| self.child.paint(window, cx));
    }
}

/// How far beside its place something from `from` is, `along` its way.
fn offset(from: Point<f32>, along: f32, calm: Calm) -> Point<Pixels> {
    // A calmer shell fades things in where they are.
    let left = match calm {
        Calm::Full => 1. - along,
        Calm::Reduced | Calm::Still => 0.,
    };
    point(px(from.x * left), px(from.y * left))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{Context, ParentElement, Render, Styled, TestAppContext, canvas, div};

    use super::*;

    /// Two boxes that share a row, and where the second was drawn.
    struct Row(Rc<Cell<Bounds<Pixels>>>);

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let drawn = self.0.clone();
            let place = canvas(move |bounds, _, _| drawn.set(bounds), |_, (), _, _| {});
            div()
                .w(px(200.))
                .h(px(50.))
                .flex()
                .child(div().flex_1())
                .child(arriving("box", place.flex_1().h_full()).from(0., 40.))
        }
    }

    #[gpui::test]
    fn what_arrives_keeps_its_room(cx: &mut TestAppContext) {
        let drawn = Rc::new(Cell::new(Bounds::default()));
        cx.add_window_view(|_, _| Row(drawn.clone()));
        let bounds = drawn.get();
        assert_eq!(bounds.size.width, px(100.));
        assert_eq!(bounds.origin.x, px(100.));
    }

    // The calm is handed over: the one in force belongs to the process, and
    // other tests change it meanwhile.
    #[test]
    fn what_arrives_starts_beside_its_place_unless_the_shell_is_calm() {
        let from = point(0., 40.);
        assert_eq!(offset(from, 0., Calm::Full), point(px(0.), px(40.)));
        assert_eq!(offset(from, 1., Calm::Full), Point::default());
        assert_eq!(offset(from, 0., Calm::Reduced), Point::default());
    }
}
