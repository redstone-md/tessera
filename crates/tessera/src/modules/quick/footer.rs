// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The line under the quick settings, as Windows has one: the charge of
//! the battery at its start and the button of the settings at its end.
//! Widget: `quick-footer`.

use gpui::{
    AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div,
};

use crate::config::WidgetSpec;
use crate::module::{WidgetContext, WidgetRegistry};
use crate::theme::Theme;

const ICON_SETTINGS: &str = "\u{e713}";

pub struct Footer {
    battery: Option<AnyView>,
    settings: Option<AnyView>,
}

impl Footer {
    pub fn view(context: &WidgetContext, cx: &mut App) -> AnyView {
        let options = [
            ("icon", ICON_SETTINGS),
            ("action", "popup"),
            ("arg", "settings"),
        ];
        let mut build = |widget: &str, options: &[(&str, &str)]| {
            let options = options
                .iter()
                .map(|&(key, value)| (key.to_owned(), value.into()));
            let spec = WidgetSpec {
                widget: widget.to_owned(),
                popup: None,
                options: options.collect(),
            };
            WidgetRegistry::build(&spec, context.display, cx)
        };
        let footer = Self {
            battery: build("battery", &[]),
            settings: build("label", &options),
        };
        cx.new(|_| footer).into()
    }
}

impl Render for Footer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .pt(theme.spacing.small)
            .border_t_1()
            .border_color(theme.colors.outline_variant)
            .child(div().children(self.battery.clone()))
            .children(self.settings.clone())
    }
}
