// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `rings`, for a card of the desktop: meters as rings beside
//! one another, each with its value in the middle and its name under it.

use gpui::{
    AppContext, Context, Div, Entity, IntoElement, ParentElement, Pixels, Render, SharedString,
    Styled, Subscription, Window, canvas, div, px,
};

use super::{DiskGauge, Gauge, GpuGauge, MemoryGauge, Meter, ProcessorGauge, Style};
use crate::module::WidgetContext;
use crate::theme::Theme;
use crate::ui::{STRONG, paint_arc};

/// What the rings show when the layout names nothing.
const SHOWN: [&str; 3] = ["cpu", "memory", "disk"];

/// How wide a ring is, and its line in parts of that.
const RING: Pixels = px(84.);
const LINE: f32 = 0.11;

pub(super) struct Rings {
    meters: Vec<Entity<Meter>>,
    _read: Vec<Subscription>,
}

impl Rings {
    pub(super) fn new(context: &WidgetContext, cx: &mut Context<Self>) -> Self {
        let shown = { context.texts("show") }.unwrap_or_else(|| SHOWN.map(str::to_owned).to_vec());
        let meter = |name: &String| {
            let Some((gauge, caption)) = gauge(name, context) else {
                report!("`rings` shows no meter named `{name}`");
                return None;
            };
            Some(cx.new(|cx| {
                let mut meter = Meter::new(gauge, context, cx);
                meter.style = Style::Ring(caption);
                meter
            }))
        };
        let meters: Vec<_> = shown.iter().filter_map(meter).collect();
        // A meter has its place among the others once it has been read.
        let read = { meters.iter() }
            .map(|meter| cx.observe(meter, |_, _, cx| cx.notify()))
            .collect();
        Self {
            meters,
            _read: read,
        }
    }
}

/// The meter a layout calls `name`, and what stands under its ring.
fn gauge(name: &str, context: &WidgetContext) -> Option<(Box<dyn Gauge>, &'static str)> {
    Some(match name {
        "cpu" => (Box::new(ProcessorGauge), "Processor"),
        "memory" => (Box::new(MemoryGauge { amount: false }), "Memory"),
        "disk" => {
            let root = context.text("drive").unwrap_or("C:\\").into();
            (
                Box::new(DiskGauge {
                    root,
                    amount: false,
                }),
                "Disk",
            )
        }
        "gpu" => (Box::new(GpuGauge { amount: false }), "Graphics"),
        _ => return None,
    })
}

impl Render for Rings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // One that reads nothing, as on a computer without its device, takes
        // no room.
        let read = |meter: &&Entity<Meter>| meter.read(cx).reading.is_some();
        let meters: Vec<_> = self.meters.iter().filter(read).cloned().collect();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_around()
            .children(meters)
    }
}

/// A ring filled to `level` round `value`, over `caption`.
pub(super) fn ring(theme: &Theme, level: f32, value: SharedString, caption: &'static str) -> Div {
    let colors = theme.colors;
    let arc = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            paint_arc(bounds, LINE, 1., colors.surface_container_highest, window);
            paint_arc(bounds, LINE, level.clamp(0., 1.), colors.primary, window);
        },
    );
    div()
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .gap(theme.spacing.small)
        .child(
            div()
                .relative()
                .size(RING)
                .flex()
                .items_center()
                .justify_center()
                .child(arc.absolute().top_0().left_0().size_full())
                .child(
                    div()
                        .text_size(theme.typography.title_medium())
                        .font_weight(STRONG)
                        .child(value),
                ),
        )
        .child(
            div()
                .text_size(theme.typography.label_medium())
                .text_color(colors.on_surface_variant)
                .child(caption),
        )
}
