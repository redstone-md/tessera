// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The notification center, as that of macOS: the notifications as stacks
//! of glass cards that stand on the desktop by themselves, and under them
//! the widgets its option `widgets` lists, each on a card of its own.

use gpui::{
    AnyView, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div,
    px,
};

use super::NotificationList;
use super::stack::GAP;
use crate::config::{PopupConfig, WidgetSpec};
use crate::glass;
use crate::module::{WidgetContext, WidgetRegistry};
use crate::modules::quick::listed_specs;
use crate::theme::Theme;
use crate::ui::{arriving, outline_ring};

/// The widget and the popup that holds it where the layout has none.
const NAME: &str = "notification-center";

/// What stands under the notifications where the layout does not say.
const WIDGETS: &[&str] = &["calendar"];

pub(super) fn register(widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
    widgets.bare(NAME);
    widgets.register_panel(NAME, |context, cx| {
        cx.new(|cx| NotificationCenter::new(context, cx)).into()
    })?;
    widgets.register_popup(PopupConfig {
        name: NAME.to_owned(),
        place: Default::default(),
        width: 356.,
        height: 1000.,
        side: Vec::new(),
        content: vec![plain(NAME)],
    })
}

fn plain(widget: &str) -> WidgetSpec {
    WidgetSpec {
        widget: widget.to_owned(),
        popup: None,
        options: toml::Table::new(),
    }
}

struct NotificationCenter {
    list: Entity<NotificationList>,
    widgets: Vec<AnyView>,
}

impl NotificationCenter {
    fn new(context: &WidgetContext, cx: &mut Context<Self>) -> Self {
        let specs = match context.options.contains_key("widgets") {
            true => listed_specs(context, "widgets"),
            false => WIDGETS.iter().map(|name| plain(name)).collect(),
        };
        Self {
            list: cx.new(|cx| NotificationList {
                stacked: true,
                ..NotificationList::new(cx)
            }),
            widgets: { specs.iter() }
                .filter_map(|spec| WidgetRegistry::build(spec, context.display, cx))
                .collect(),
        }
    }
}

impl Render for NotificationCenter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let radius = theme.shape.large;
        let cards = { self.widgets.iter().enumerate() }.map(|(index, widget)| {
            let card = div().relative().w_full().flex_none().rounded(radius);
            let inside = div()
                .relative()
                .p(theme.spacing.medium)
                .flex()
                .flex_col()
                .child(widget.clone());
            let card = glass::on_glass(card, &theme, radius)
                .child(glass::scope(&theme, inside))
                .child(outline_ring(&theme, radius));
            arriving(("center-widget", index), card).after(index + 1)
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            // The last card of the list keeps its gap to what follows.
            .child(div().w_full().mb(px(-GAP)).child(self.list.clone()))
            .children(cards)
    }
}
