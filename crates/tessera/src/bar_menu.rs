// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The menu a click with the right button opens on a bar, as the panels of
//! KDE Plasma and the toolbar of Seelen UI have one: on a widget it gives
//! the choices the settings have for it, moves the widget to another slot,
//! takes it out, or adds another; on the bar
//! itself it changes the edge, the thickness, the hiding, the length and
//! the displays of the bar, adds a bar at a free edge or removes this one.
//! Every change is written to the configuration file, which the shell then
//! applies as it applies any change to the file.

use gpui::{App, SharedString};

use crate::bar_options::{add_bar, bar_options, edge_label, free_edges};
use crate::config::edit::{ConfigFile, Place, Slot};
use crate::config::{Config, SurfaceConfig};
use crate::i18n::Language;
use crate::menu::{MenuEntry, Menus};
use crate::module::WidgetRegistry;
use crate::modules::{Settings, widget_choices};
use crate::panel::{Arranging, rewrite};
use crate::popup::PopupAnchor;
use crate::shell::{KnownDisplays, Shell};

const ICON_ADD: &str = "\u{e710}";
const ICON_REMOVE: &str = "\u{e74d}";
const ICON_ARRANGE: &str = "\u{e70f}";
const ICON_MOVE: &str = "\u{e7c2}";
const ICON_BAR: &str = "\u{e8a0}";
const ICON_SETTINGS: &str = "\u{e713}";
const ICON_NONE: &str = "";

/// What the right button was clicked on.
#[derive(Clone, Debug)]
pub enum BarTarget {
    /// A widget at `place`; `editable` says whether its slot is the one of
    /// the file, which an override for the display may have replaced.
    Widget {
        place: Place,
        name: SharedString,
        editable: bool,
    },
    /// The bar where no widget is; what is added goes to `slot`.
    Bar { slot: Slot },
}

/// The menu of a bar.
pub struct BarMenu;

impl BarMenu {
    /// Opens the menu for `target` on the bar that shows the surface at
    /// `surface` of the configuration.
    pub fn open(surface: usize, target: BarTarget, anchor: PopupAnchor, cx: &mut App) {
        let language = Language::of(cx);
        let config = Shell::config(cx).clone();
        let Some(layout) = config.surfaces.get(surface) else {
            return;
        };
        let bar = Self::bar_entries(surface, layout, &config, cx);
        let mut entries = Vec::new();
        match target {
            BarTarget::Widget {
                place,
                name,
                editable,
            } => {
                let choices = Self::choices(&name, &config, language);
                entries.push(MenuEntry::heading(name));
                if editable {
                    entries.extend(choices);
                    entries.extend(Self::moves(place, language));
                    entries.push(MenuEntry::new(
                        ICON_REMOVE,
                        language.say("Remove widget"),
                        move |cx| later(cx, move |file| file.remove(place)),
                    ));
                    entries.push(MenuEntry::submenu(
                        ICON_ADD,
                        language.say("Add widget"),
                        Self::addable(surface, place.slot, cx),
                    ));
                }
                entries.push(Self::arrange(language));
                entries.push(MenuEntry::submenu(ICON_BAR, language.say("Bar"), bar));
            }
            BarTarget::Bar { slot } => {
                entries.push(MenuEntry::submenu(
                    ICON_ADD,
                    language.say("Add widget"),
                    Self::addable(surface, slot, cx),
                ));
                entries.push(Self::arrange(language));
                entries.extend(bar);
            }
        }
        Menus::open(entries, anchor, cx);
    }

    /// The widgets that can stand on a bar, each of which is added to
    /// `slot` of the surface at `surface` when it is chosen: those the
    /// settings offer, without those made to fill a popup or a card.
    pub fn addable(surface: usize, slot: Slot, cx: &App) -> Vec<MenuEntry> {
        let registry = cx.global::<WidgetRegistry>();
        let names = registry.names().into_iter();
        { names }
            .filter(|name| !registry.is_panel(name))
            .map(|name| {
                let widget = name.clone();
                MenuEntry::new(ICON_ADD, name, move |cx| {
                    let widget = widget.clone();
                    later(cx, move |file| file.add(surface, slot, &widget));
                })
            })
            .collect()
    }

    /// The choices the settings have for the widgets `name`, each a list
    /// of its answers. As in the settings, an answer goes to every widget
    /// of that name.
    fn choices(name: &SharedString, config: &Config, language: Language) -> Vec<MenuEntry> {
        { widget_choices(name, config, language).into_iter() }
            .map(|choice| {
                let key = choice.key;
                let answers = { choice.answers.into_iter() }
                    .map(|answer| {
                        let (name, value) = (name.clone(), answer.value);
                        MenuEntry::new(ICON_NONE, answer.label, move |cx| {
                            let (name, value) = (name.clone(), value.clone());
                            later(cx, move |file| file.set_option(&name, key, value));
                        })
                        .checked(answer.chosen)
                    })
                    .collect();
                MenuEntry::submenu(ICON_SETTINGS, language.say(choice.title), answers)
            })
            .collect()
    }

    /// The entries that move the widget at `place` to the end of another
    /// slot.
    fn moves(place: Place, language: Language) -> Vec<MenuEntry> {
        let label = |slot: Slot| match slot {
            Slot::Start => "Move to the start",
            Slot::Center => "Move to the middle",
            Slot::End => "Move to the end",
        };
        Slot::ALL
            .into_iter()
            .filter(|slot| *slot != place.slot)
            .map(|slot| {
                let to = Place {
                    surface: place.surface,
                    slot,
                    index: usize::MAX,
                };
                MenuEntry::new(ICON_MOVE, language.say(label(slot)), move |cx| {
                    later(cx, move |file| file.transfer(place, to));
                })
            })
            .collect()
    }

    fn arrange(language: Language) -> MenuEntry {
        MenuEntry::new(ICON_ARRANGE, language.say("Arrange widgets"), |cx| {
            Arranging::set(true, cx);
        })
    }

    /// The entries about the bar itself: its options, a bar for the same
    /// displays added at an edge it keeps clear at, removing this one, and
    /// the settings.
    fn bar_entries(
        surface: usize,
        layout: &SurfaceConfig,
        config: &Config,
        cx: &App,
    ) -> Vec<MenuEntry> {
        let language = Language::of(cx);
        let say = |text: &'static str| language.say(text);
        let options = bar_options(layout, KnownDisplays::all(cx), language);
        let mut entries: Vec<MenuEntry> = { options.into_iter() }
            .map(|option| {
                let icon = option.setting.icon();
                let answers = { option.answers.into_iter() }
                    .map(|answer| {
                        let change = answer.change;
                        MenuEntry::new(icon, answer.label, move |cx| {
                            let change = change.clone();
                            later(cx, move |file| change.write(surface, file));
                        })
                        .checked(answer.chosen)
                    })
                    .collect();
                MenuEntry::submenu(icon, say(option.setting.title()), answers)
            })
            .collect();
        let displays = layout.displays.clone();
        let free = free_edges(config, &displays, KnownDisplays::all(cx));
        let adds: Vec<MenuEntry> = free
            .into_iter()
            .map(|edge| {
                let displays = displays.clone();
                MenuEntry::new(ICON_ADD, say(edge_label(edge)), move |cx| {
                    let displays = displays.clone();
                    let known = KnownDisplays::all(cx).to_vec();
                    later(cx, move |file| add_bar(file, edge, &displays, &known));
                })
            })
            .collect();
        entries.push(MenuEntry::submenu(ICON_ADD, say("Add bar"), adds));
        if config.surfaces.len() > 1 {
            let asked = vec![
                MenuEntry::heading(say("Remove this bar?")),
                MenuEntry::new(ICON_REMOVE, say("Remove"), move |cx| {
                    later(cx, move |file| file.remove_surface(surface));
                }),
                MenuEntry::new(ICON_NONE, say("Cancel"), |_| {}),
            ];
            entries.push(MenuEntry::submenu(ICON_REMOVE, say("Remove bar"), asked));
        }
        entries.push(MenuEntry::new(ICON_SETTINGS, say("Settings"), |cx| {
            // The menu is still handling the click that chose this.
            cx.defer(|cx| Settings::open_at("bars", None, cx));
        }));
        entries
    }
}

/// Writes `change` to the configuration once the menu is done with the
/// click that chose it, and has the shell apply it.
fn later(cx: &mut App, change: impl FnOnce(&mut ConfigFile) -> bool + 'static) {
    cx.defer(move |cx| rewrite(cx, change));
}
