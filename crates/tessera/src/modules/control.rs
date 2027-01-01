// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The control center, as that of macOS: tiles of different sizes that
//! stand by themselves on a grid, each on a ground of its own.
//!
//! The widget `control-center` lays out the widgets its option `tiles`
//! lists. Beside its own options, each takes `size`, how many cells it is
//! wide and high, and `title`, a heading over it.

mod grid;
mod tiles;

use gpui::{
    AnyElement, AnyView, AppContext, Context, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::config::WidgetSpec;
use crate::glass;
use crate::i18n::Language;
use crate::module::{Module, WidgetContext, WidgetRegistry};
use crate::modules::quick::tile_specs;
use crate::theme::Theme;
use crate::ui::{STRONG, arriving, one_line, outline_ring, tooltip};
use grid::Span;

/// The side of a cell, and the space between two.
const CELL: f32 = 64.;
const GAP: f32 = 12.;

/// How far a tile with a heading keeps from its round ends.
const INSET: f32 = 20.;

/// How many cells stand in a row.
const COLUMNS: usize = 4;

pub struct ControlModule;

impl Module for ControlModule {
    fn name(&self) -> &'static str {
        "control"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        tiles::register(widgets)?;
        widgets.bare("control-center");
        widgets.register_panel("control-center", |context, cx| {
            cx.new(|cx| ControlCenter::new(context, cx)).into()
        })
    }
}

struct Cell {
    view: AnyView,
    span: Span,
    title: Option<String>,
    /// Whether the widget is a button that fills the cell.
    fills: bool,
    /// What a cell that shows only an icon is called.
    name: Option<String>,
}

impl Cell {
    fn new(
        mut spec: WidgetSpec,
        context: &WidgetContext,
        cx: &mut Context<ControlCenter>,
    ) -> Option<Self> {
        let size = spec.options.remove("size");
        let title = spec.options.remove("title");
        let text = |key: &str| Some(spec.options.get(key)?.as_str()?.to_owned());
        let look = text("look");
        Some(Self {
            span: span_of(size.as_ref()),
            title: title.and_then(|title| Some(title.as_str()?.to_owned())),
            name: text("name"),
            fills: look.is_some(),
            view: WidgetRegistry::build(&spec, context.display, cx)?,
        })
    }
}

/// The size the option `size` gives a cell, one by one without it.
fn span_of(size: Option<&toml::Value>) -> Span {
    let side = |at: usize| {
        let side = size?.as_array()?.get(at)?.as_integer()?;
        usize::try_from(side).ok().filter(|side| *side > 0)
    };
    (
        side(0).unwrap_or(1).min(COLUMNS),
        side(1).unwrap_or(1).min(COLUMNS),
    )
}

/// How long `cells` cells in a row are.
fn length(cells: usize) -> f32 {
    cells as f32 * (CELL + GAP) - GAP
}

struct ControlCenter {
    cells: Vec<Cell>,
}

impl ControlCenter {
    fn new(context: &WidgetContext, cx: &mut Context<Self>) -> Self {
        let specs = tile_specs(context);
        Self {
            cells: { specs.into_iter() }
                .filter_map(|spec| Cell::new(spec, context, cx))
                .collect(),
        }
    }
}

fn cell(index: usize, cell: &Cell, at: Span, theme: &Theme, language: Language) -> AnyElement {
    let radius = px(CELL / 2.);
    let frame = div()
        .id(("control", index))
        .absolute()
        .left(px(at.0 as f32 * (CELL + GAP)))
        .top(px(at.1 as f32 * (CELL + GAP)))
        .w(px(length(cell.span.0)))
        .h(px(length(cell.span.1)))
        .rounded(radius);
    let frame = glass::on_glass(frame, theme, radius);
    let frame = match &cell.name {
        Some(name) => frame.tooltip(tooltip(SharedString::from(language.said(name)))),
        None => frame,
    };
    let inside = div().absolute().top_0().left_0().size_full();
    let inside = match cell.fills {
        true => inside.child(cell.view.clone()),
        false => inside
            .px(px(if cell.title.is_some() { INSET } else { 14. }))
            .py(theme.spacing.small)
            .flex()
            .flex_col()
            .justify_center()
            .children(cell.title.as_ref().map(|title| {
                // In line with the icon at the start of the slider under it.
                let inset = (theme.slider.height() - theme.typography.icon_size) / 2.;
                div()
                    .pl(inset)
                    .font_weight(STRONG)
                    .child(one_line(language.said(title)))
            }))
            .child(cell.view.clone()),
    };
    frame
        .child(glass::scope(theme, inside))
        .child(outline_ring(theme, radius))
        .into_any_element()
}

impl Render for ControlCenter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let spans: Vec<_> = self.cells.iter().map(|cell| cell.span).collect();
        let (places, rows) = grid::places(&spans, COLUMNS);
        let cells = { self.cells.iter().zip(places).enumerate() }.map(|(index, (shown, at))| {
            let cell = cell(index, shown, at, &theme, language);
            arriving(("cell-arrival", index), cell).after(index)
        });
        div()
            .relative()
            .flex_none()
            .w(px(length(COLUMNS)))
            .h(px(length(rows)))
            .children(cells)
    }
}
