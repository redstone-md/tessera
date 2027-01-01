// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The seam between the shell and the features plugged into it.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use anyhow::bail;
use gpui::{AnyView, App, Global};

use crate::actions::Actions;
use crate::config::{PopupConfig, WidgetSpec};
use crate::options::Label;
use crate::platform::DisplayKey;

/// A unit of shell functionality. Everything a surface shows comes from one.
pub trait Module {
    /// A short name for diagnostics.
    fn name(&self) -> &'static str;

    /// Contributes the module's widgets and popups.
    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()>;

    /// Contributes the module's actions, which `[[key]]` entries and
    /// `tessera do` name. Asked once, when the shell starts; most modules
    /// have none.
    fn actions(&self, _actions: &mut Actions) -> anyhow::Result<()> {
        Ok(())
    }
}

/// Where and how a widget instance is being placed.
#[derive(Clone, Debug)]
pub struct WidgetContext {
    /// The display of the hosting surface, when known.
    pub display: Option<DisplayKey>,
    /// What the layout says about this instance, beyond its name.
    pub options: toml::Table,
}

impl WidgetContext {
    /// The text option `key`. A value of another type is reported and
    /// treated as absent.
    pub fn text(&self, key: &str) -> Option<&str> {
        let value = self.options.get(key)?;
        let text = value.as_str();
        if text.is_none() {
            report!("the widget option `{key}` must be text, `{value}` is ignored");
        }
        text
    }

    /// The yes-or-no option `key`. A value of another type is reported and
    /// treated as absent.
    pub fn flag(&self, key: &str) -> Option<bool> {
        let value = self.options.get(key)?;
        let flag = value.as_bool();
        if flag.is_none() {
            report!("the widget option `{key}` must be true or false, `{value}` is ignored");
        }
        flag
    }

    /// The number option `key`. A value of another type is reported and
    /// treated as absent.
    pub fn number(&self, key: &str) -> Option<f64> {
        let value = self.options.get(key)?;
        let number = value
            .as_float()
            .or_else(|| value.as_integer().map(|whole| whole as f64));
        if number.is_none() {
            report!("the widget option `{key}` must be a number, `{value}` is ignored");
        }
        number
    }

    /// The option `key` as a list of texts. Anything else is reported and
    /// treated as absent.
    pub fn texts(&self, key: &str) -> Option<Vec<String>> {
        let value = self.options.get(key)?;
        let texts = value.as_array().and_then(|items| {
            items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<String>>>()
        });
        if texts.is_none() {
            report!("the widget option `{key}` must be a list of texts, `{value}` is ignored");
        }
        texts
    }
}

type WidgetFactory = Rc<dyn Fn(&WidgetContext, &mut App) -> AnyView>;

/// What modules contribute: the widgets a layout can refer to, by
/// identifier, and the popups that come with them.
#[derive(Default)]
pub struct WidgetRegistry {
    factories: HashMap<String, WidgetFactory>,
    popups: HashMap<String, PopupConfig>,
    /// The popup a click on a widget opens when the layout names none, by
    /// widget identifier.
    opened: HashMap<String, String>,
    /// The widgets made to fill a popup or a card, not to stand in a bar.
    panels: HashSet<String>,
    /// The widgets that take all the room their popup has, such as a list
    /// with a search over it, which is not to jump as it is typed in.
    filling: HashSet<String>,
    /// The widgets with grounds of their own.
    bare: HashSet<String>,
    /// How high a popup with the widget may grow at the least, whatever it
    /// is configured with.
    room: HashMap<String, f32>,
    /// What the widgets of extensions are called, where they say.
    labels: HashMap<String, Label>,
}

impl WidgetRegistry {
    /// Collects the widgets of `modules`. A module that fails to register is
    /// reported and skipped; widgets it added before failing stay available.
    pub fn from_modules(modules: &[Box<dyn Module>]) -> Self {
        let mut registry = Self::default();
        for module in modules {
            if let Err(error) = module.register(&mut registry) {
                report!("module `{}` is not fully loaded: {error:#}", module.name());
            }
        }
        registry
    }

    /// Makes `factory` available to layouts as `id`.
    pub fn register(
        &mut self,
        id: &str,
        factory: impl Fn(&WidgetContext, &mut App) -> AnyView + 'static,
    ) -> anyhow::Result<()> {
        if self.factories.contains_key(id) {
            bail!("a widget named `{id}` is already registered");
        }
        self.factories.insert(id.to_owned(), Rc::new(factory));
        Ok(())
    }

    /// Makes `factory` available to layouts as `id`, as a widget made to
    /// fill a popup or a card of the desktop: the settings do not offer
    /// it for a bar.
    pub fn register_panel(
        &mut self,
        id: &str,
        factory: impl Fn(&WidgetContext, &mut App) -> AnyView + 'static,
    ) -> anyhow::Result<()> {
        self.register(id, factory)?;
        self.panels.insert(id.to_owned());
        Ok(())
    }

    /// Whether the widget `id` is made to fill a popup or a card.
    pub fn is_panel(&self, id: &str) -> bool {
        self.panels.contains(id)
    }

    /// Makes `popup` available to layouts under its name. A popup of the
    /// same name in the user's configuration is used instead of it. What
    /// it holds counts as made for a popup.
    pub fn register_popup(&mut self, popup: PopupConfig) -> anyhow::Result<()> {
        if self.popups.contains_key(&popup.name) {
            bail!("a popup named `{}` is already registered", popup.name);
        }
        let held = popup.content.iter().chain(&popup.side);
        self.panels.extend(held.map(|spec| spec.widget.clone()));
        self.popups.insert(popup.name.clone(), popup);
        Ok(())
    }

    /// Has a popup that holds the widget `id` stand as high as it is
    /// configured. Other popups are as high as what they hold.
    pub fn fill(&mut self, id: &str) {
        self.filling.insert(id.to_owned());
    }

    /// Has a popup that holds only the widget `id` be without a panel: the
    /// widget has grounds of its own.
    pub fn bare(&mut self, id: &str) {
        self.bare.insert(id.to_owned());
    }

    /// Whether there is no panel around what `popup` holds.
    pub fn is_bare(&self, popup: &PopupConfig) -> bool {
        { popup.widgets() }.all(|spec| self.bare.contains(&spec.widget))
    }

    /// Whether `popup` is as high as what it holds, up to the height it is
    /// configured with.
    pub fn fits(&self, popup: &PopupConfig) -> bool {
        !{ popup.widgets() }.any(|spec| self.filling.contains(&spec.widget))
    }

    /// Lets a popup that holds the widget `id` grow to `height`, though it
    /// is configured lower: for one that cannot do with less, but shows
    /// all of it only at times.
    pub fn give_room(&mut self, id: &str, height: f32) {
        self.room.insert(id.to_owned(), height);
    }

    /// The most `popup` grows to, or its height where it does not fit what
    /// it holds.
    pub fn height(&self, popup: &PopupConfig) -> f32 {
        if !self.fits(popup) {
            return popup.height;
        }
        { popup.widgets() }
            .filter_map(|spec| self.room.get(&spec.widget).copied())
            .fold(popup.height, f32::max)
    }

    /// Makes a click on the widget `widget` open `popup` wherever the
    /// layout names no popup for it.
    pub fn open_with(&mut self, widget: &str, popup: &str) {
        self.opened.insert(widget.to_owned(), popup.to_owned());
    }

    /// The popup a module registered as `name`.
    pub fn popup(&self, name: &str) -> Option<&PopupConfig> {
        self.popups.get(name)
    }

    /// The popup `spec` opens: the one the layout names, or else the one
    /// the widget's module chose. An empty name in the layout means none.
    pub fn popup_of(&self, spec: &WidgetSpec) -> Option<String> {
        let popup = match &spec.popup {
            Some(popup) => popup,
            None => self.opened.get(&spec.widget)?,
        };
        (!popup.is_empty()).then(|| popup.clone())
    }

    /// The identifiers of the widgets a layout can name, in order.
    /// The names of the popups that come with the widgets.
    pub fn popup_names(&self) -> Vec<String> {
        self.popups.keys().cloned().collect()
    }

    /// Calls the widget `id` by `label` in the settings.
    pub fn set_label(&mut self, id: &str, label: Label) {
        self.labels.insert(id.to_owned(), label);
    }

    /// What the widgets that say what they are called are called, by
    /// identifier.
    pub fn labels(&self) -> &HashMap<String, Label> {
        &self.labels
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.factories.keys().cloned().collect();
        names.sort();
        names
    }

    /// Builds a new instance of the widget `spec` names for a surface on
    /// `display`. A name no module provides is reported.
    pub fn build(spec: &WidgetSpec, display: Option<DisplayKey>, cx: &mut App) -> Option<AnyView> {
        let Some(factory) = cx.global::<Self>().factories.get(&spec.widget).cloned() else {
            report!("no module provides the widget `{}`", spec.widget);
            return None;
        };
        let context = WidgetContext {
            display,
            options: spec.options.clone(),
        };
        Some(factory(&context, cx))
    }
}

impl Global for WidgetRegistry {}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(widget: &str, popup: Option<&str>) -> WidgetSpec {
        WidgetSpec {
            widget: widget.to_owned(),
            popup: popup.map(str::to_owned),
            options: toml::Table::new(),
        }
    }

    #[test]
    fn the_layout_decides_which_popup_a_widget_opens() {
        let mut registry = WidgetRegistry::default();
        registry.open_with("lights.button", "lights.panel");
        let opened = |spec: &WidgetSpec| registry.popup_of(spec);
        assert_eq!(
            opened(&spec("lights.button", None)).as_deref(),
            Some("lights.panel")
        );
        assert_eq!(
            opened(&spec("lights.button", Some("mine"))).as_deref(),
            Some("mine")
        );
        assert_eq!(opened(&spec("lights.button", Some(""))), None);
        assert_eq!(opened(&spec("clock", None)), None);
    }

    #[test]
    fn a_popup_fits_what_it_holds_unless_a_widget_fills_it() {
        let mut registry = WidgetRegistry::default();
        registry.fill("clipboard");
        let popup = |content: &[&str], side: &[&str]| PopupConfig {
            content: content.iter().map(|id| spec(id, None)).collect(),
            side: side.iter().map(|id| spec(id, None)).collect(),
            ..toml::from_str("name = \"popup\"\nwidth = 1\nheight = 1").unwrap()
        };
        assert!(registry.fits(&popup(&["calendar"], &["notifications"])));
        assert!(!registry.fits(&popup(&["calendar", "clipboard"], &[])));
        assert!(!registry.fits(&popup(&["calendar"], &["clipboard"])));
    }

    #[test]
    fn a_widget_has_a_popup_grow_past_its_height_unless_another_fills_it() {
        let mut registry = WidgetRegistry::default();
        registry.fill("clipboard");
        registry.give_room("media-controls", 240.);
        let popup = |height: f32, content: &[&str]| PopupConfig {
            height,
            content: content.iter().map(|id| spec(id, None)).collect(),
            ..toml::from_str("name = \"popup\"\nwidth = 1\nheight = 1").unwrap()
        };
        let height = |popup| registry.height(&popup);
        assert_eq!(height(popup(164., &["media-controls"])), 240.);
        assert_eq!(height(popup(500., &["media-controls"])), 500.);
        assert_eq!(height(popup(164., &["calendar"])), 164.);
        assert_eq!(height(popup(164., &["media-controls", "clipboard"])), 164.);
    }
}
