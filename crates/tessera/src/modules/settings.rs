// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the configuration file holds, changed without editing it by hand:
//! a rail of parts on the left, and the cards of the part chosen on the
//! right. Widget: `settings`, made for a popup in the middle of the display.
//! The settings that extensions and themes declare are drawn by the
//! controls of [`controls`].

mod bars;
mod choose;
mod controls;
mod key_list;
mod links;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{NaiveDate, NaiveDateTime};
use gpui::{
    AnyElement, AnyView, AppContext, AsyncApp, Context, CursorStyle, Div, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, Render, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Subscription, WeakEntity, Window, div, img, px,
    transparent_black,
};

use crate::bar_options::{BarChange, BarSetting};
use crate::config::edit::{CardLength, ConfigFile, DEEDS, LAYOUTS, Place, Slot};
use crate::config::{Config, Displays, SurfaceConfig, WidgetSpec, config_dir, theme_file};
use crate::desk::{CardConfig, Corner};
use crate::extension::registry::Kind as OfferKind;
use crate::flyout::FlyoutPlace;
use crate::i18n::Language;
use crate::icons::{AppIcons, Icon};
use crate::keys::Shortcuts;
use crate::module::{Module, WidgetRegistry};
use crate::modules::marketplace::{Changed, Marketplace};
use crate::motion::{Interaction, Spring, mix, staggered};
use crate::options::{Label, OptionDecl};
use crate::panel::Arranging;
use crate::platform::{AppWindow, ScreenEdge, program_name};
use crate::popup::Popups;
use crate::shell::Shell;
use crate::theme::{ACCENT_THEME, BUILTIN_THEME, Theme, WALLPAPER_THEME, theme_name};
use crate::ui::focus::{self, KeyboardStop, Stops};
use crate::ui::{Pick, STRONG, choice_row, icon, segment, state_layer, switch, text_width};
use choose::Offer;
use controls::{DeclaredState, Deed, Owner, RowKey};
use key_list::{Keys, Recording, deed_of};
use links::Links;

/// The directory of the configuration directory that holds theme files.
const THEMES_DIRECTORY: &str = "themes";

/// The height of a chip.
const CHIP_HEIGHT: Pixels = px(28.);

/// How far the text of a chip keeps from its sides.
fn chip_padding(theme: &Theme) -> Pixels {
    theme.spacing.small + theme.spacing.tiny
}
/// The side of a round button in a chip or row, the least a pointer
/// target is given.
const SMALL_BUTTON: Pixels = px(24.);
/// The side of a picture or a color shown in a chip or row.
const CHIP_MARK: Pixels = px(20.);

/// How much of the content color a chip that holds buttons has, to stand
/// out from its card.
const CHIP_TINT: f32 = 0.07;

/// How tall the list of widgets to add is taken to be while it opens.
const OFFERS_HEIGHT: Pixels = px(420.);
/// How much of the color of what is dragged a slot takes while that is
/// over it.
const ZONE_TINT: f32 = 0.14;
/// How much is seen of a widget while it is dragged away.
const LIFTED: f32 = 0.35;

/// The width of the rail of parts, and the height of a part in it.
const RAIL_WIDTH: Pixels = px(196.);
const RAIL_ITEM: Pixels = px(40.);
const RAIL_GAP: Pixels = px(4.);

/// The size of the title over the rail.
const TITLE_SIZE: Pixels = px(20.);

/// How far below its place a card starts when its part is chosen.
const CARD_RISE: f32 = 18.;

/// The width kept for the number between the buttons that change it.
const COUNT_WIDTH: Pixels = px(64.);

const ICON_BACK: &str = "\u{e76b}";
const ICON_FORWARD: &str = "\u{e76c}";
const ICON_REMOVE: &str = "\u{e711}";
const ICON_LESS: &str = "\u{e738}";
const ICON_MORE: &str = "\u{e710}";
const ICON_QUIT: &str = "\u{e7e8}";
const ICON_RESTART: &str = "\u{e72c}";
/// The mark of the answer chosen in a menu.
const ICON_CHOSEN: &str = "\u{e73e}";

/// The widget that offers what the registries hold, and its option that
/// says what of it.
const MARKETPLACE_WIDGET: &str = "marketplace";
const MARKETPLACE_SHOWS: &str = "show";
const MARKETPLACE_COLUMNS: &str = "columns";

/// In how many columns the marketplace of the settings stands.
const MARKET_COLUMNS: i64 = 2;

/// The parts the settings are divided into, in the order of the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Section {
    General,
    Startup,
    Bars,
    Desktop,
    Widgets,
    Dock,
    Tray,
    Windows,
    Keys,
    Themes,
    Extensions,
}

impl Section {
    const ALL: [Self; 11] = [
        Self::General,
        Self::Startup,
        Self::Bars,
        Self::Desktop,
        Self::Widgets,
        Self::Dock,
        Self::Tray,
        Self::Windows,
        Self::Keys,
        Self::Themes,
        Self::Extensions,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Startup => "Startup apps",
            Self::Bars => "Bars",
            Self::Desktop => "Desktop",
            Self::Widgets => "Widgets",
            Self::Dock => "Dock",
            Self::Tray => "Tray",
            Self::Windows => "Windows",
            Self::Keys => "Keys",
            Self::Themes => "Themes",
            Self::Extensions => "Extensions",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::General => "\u{e713}",
            Self::Startup => "\u{ec4a}",
            Self::Bars => "\u{e700}",
            Self::Desktop => "\u{e7f4}",
            Self::Widgets => "\u{e71d}",
            Self::Dock => "\u{e7c4}",
            Self::Tray => "\u{e712}",
            Self::Windows => "\u{e8a7}",
            Self::Keys => "\u{e765}",
            Self::Themes => "\u{e790}",
            Self::Extensions => "\u{e719}",
        }
    }

    /// The kinds the marketplace shows in this part, if it has one: what
    /// changes the looks under Themes, what adds to the shell under
    /// Extensions.
    fn market(self) -> Option<&'static [OfferKind]> {
        match self {
            Self::Themes => Some(&[OfferKind::Theme, OfferKind::IconPack, OfferKind::Wallpaper]),
            Self::Extensions => Some(&[OfferKind::Extension, OfferKind::TilingLayout]),
            _ => None,
        }
    }
}

/// Where a setting is written in the file.
#[derive(Clone, Copy)]
enum Target {
    /// An option of every widget of this name.
    Widget(&'static str, &'static str),
    /// A key at the top of the file.
    Key(&'static str),
    /// A key of a table.
    Table(&'static str, &'static str),
}

/// What a setting can be set to.
#[derive(Clone, Copy, PartialEq)]
enum Answer {
    /// The key is not in the file.
    Unset,
    Text(&'static str),
    Number(i64),
    Flag(bool),
}

impl Answer {
    /// Whether the file holding `current` holds this answer.
    fn is(self, current: Option<&toml::Value>) -> bool {
        match (self, current) {
            (Self::Unset, None) => true,
            (Self::Text(text), Some(value)) => value.as_str() == Some(text),
            (Self::Number(number), Some(value)) => value.as_integer() == Some(number),
            (Self::Flag(flag), Some(value)) => value.as_bool() == Some(flag),
            _ => false,
        }
    }

    fn value(self) -> Option<toml_edit::Value> {
        match self {
            Self::Unset => None,
            Self::Text(text) => Some(text.into()),
            Self::Number(number) => Some(number.into()),
            Self::Flag(flag) => Some(flag.into()),
        }
    }
}

/// How a setting is chosen.
#[derive(Clone, Copy)]
enum Kind {
    /// One of a few answers, each with what it says.
    Choice(&'static [(&'static str, Answer)]),
    /// One of a few patterns of a moment (`strftime`), each shown as what
    /// it writes at [`sample_moment`] in the language in use; `Unset`
    /// says "Default".
    Moment(&'static [Answer]),
    /// One of the nine places of the screen, read row by row, each with
    /// its name: chosen on a grid of three by three.
    Grid(&'static [(&'static str, Answer)]),
    /// A number from `min` to `max` that buttons change by `step`. One
    /// step under `min` the key leaves the file, which `unset` describes;
    /// a step up from there gives `start`.
    Count {
        min: i64,
        max: i64,
        step: i64,
        start: i64,
        unset: &'static str,
    },
    /// On or off.
    Switch { on: Answer, off: Answer },
}

impl Kind {
    /// The answers of a choice, in order, each with what it says in
    /// `language`; none for a number or a switch.
    fn offered(self, language: Language) -> Vec<(SharedString, Answer)> {
        match self {
            Self::Choice(answers) | Self::Grid(answers) => { answers.iter() }
                .map(|&(label, answer)| (language.say(label).into(), answer))
                .collect(),
            Self::Moment(answers) => { answers.iter() }
                .map(|&answer| (moment_shown(answer, language), answer))
                .collect(),
            Self::Count { .. } | Self::Switch { .. } => Vec::new(),
        }
    }

    /// Whether a switch between `on` and `off` is on in a file that holds
    /// `current`.
    fn is_on(on: Answer, off: Answer, current: Option<&toml::Value>) -> bool {
        if off == Answer::Unset {
            on.is(current)
        } else {
            !off.is(current)
        }
    }

    /// The answer one step from `current`, up or down, by the rule a
    /// declared number steps by.
    fn stepped(self, current: Option<i64>, up: bool) -> Option<Answer> {
        let Self::Count {
            min,
            max,
            step,
            start,
            ..
        } = self
        else {
            return None;
        };
        let decl = OptionDecl::counter(min as f64, max as f64, step as f64, start as f64);
        let number = decl.stepped(current.map(|number| number as f64), up);
        Some(number.map_or(
            Answer::Unset,
            |number| Answer::Number(number.round() as i64),
        ))
    }
}

/// When a setting is shown on its card.
#[derive(Clone, Copy)]
enum Shown {
    Always,
    /// While the configuration, as the shell runs it, has on what the
    /// setting depends on.
    While(fn(&Config) -> bool),
}

impl Shown {
    fn now(self, config: &Config) -> bool {
        match self {
            Self::Always => true,
            Self::While(on) => on(config),
        }
    }
}

/// One line of a card: something of the file, and how it is chosen.
struct Setting {
    section: Section,
    /// The card it stands on; settings of one card follow each other.
    card: &'static str,
    title: &'static str,
    target: Target,
    shown: Shown,
    kind: Kind,
}

/// A choice the settings offer for a widget, for the menu of the widget
/// on its bar to offer as well.
pub struct WidgetChoice {
    /// What is chosen, to be said in the language of the shell.
    pub title: &'static str,
    /// The option of the widget it is written to.
    pub key: &'static str,
    pub answers: Vec<WidgetAnswer>,
}

/// One answer of a [`WidgetChoice`].
pub struct WidgetAnswer {
    pub label: SharedString,
    /// What is written; `None` takes the option out of the file.
    pub value: Option<toml_edit::Value>,
    pub chosen: bool,
}

/// The choices the settings offer for the widget `name`, with what
/// `config` holds marked as chosen, said in `language`.
pub fn widget_choices(name: &str, config: &Config, language: Language) -> Vec<WidgetChoice> {
    { SETTINGS.iter() }
        .filter(|setting| setting.shown.now(config))
        .filter_map(|setting| {
            let Target::Widget(widget, key) = setting.target else {
                return None;
            };
            let offered = setting.kind.offered(language);
            if widget != name || offered.is_empty() {
                return None;
            }
            let current = config.option(widget, key);
            let answers = { offered.into_iter() }
                .map(|(label, answer)| WidgetAnswer {
                    label,
                    value: answer.value(),
                    chosen: answer.is(current),
                })
                .collect();
            Some(WidgetChoice {
                title: setting.title,
                key,
                answers,
            })
        })
        .collect()
}

/// What the settings of tiling depend on: tiling from the start.
const TILING: Shown = Shown::While(|config| config.tiling.enabled);

const STYLES: Kind = Kind::Choice(&[("Wave", Answer::Unset), ("Text", Answer::Text("text"))]);

/// Where a flyout may hang, as the places lie on the screen, each with
/// its name; the place a flyout hangs at by default is without the key.
const FLYOUT_PLACES: [(&str, Answer); FlyoutPlace::ALL.len()] = {
    let mut places = [("", Answer::Unset); FlyoutPlace::ALL.len()];
    let mut at = 0;
    while at < places.len() {
        let place = FlyoutPlace::ALL[at];
        let answer = match place {
            FlyoutPlace::Bottom => Answer::Unset,
            _ => Answer::Text(place.name()),
        };
        places[at] = (place.title(), answer);
        at += 1;
    }
    places
};

const SETTINGS: &[Setting] = &[
    Setting {
        section: Section::General,
        card: "Windows key",
        title: "Opens the launcher",
        target: Target::Key("windows_key"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Text("launcher"),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::General,
        card: "Contrast",
        title: "Keep text readable (WCAG 2.1 AA)",
        target: Target::Key("contrast"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Unset,
            off: Answer::Flag(false),
        },
    },
    Setting {
        section: Section::General,
        card: "Notifications",
        title: "Banners",
        target: Target::Table("notifications", "banners"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Flag(true),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::General,
        card: "Notifications",
        title: "Do not disturb",
        target: Target::Table("notifications", "quiet"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Flag(true),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::General,
        card: "Notifications",
        title: "Seconds shown",
        target: Target::Table("notifications", "seconds"),
        shown: Shown::Always,
        kind: Kind::Count {
            min: 2,
            max: 30,
            step: 2,
            start: 6,
            unset: "Default",
        },
    },
    Setting {
        section: Section::General,
        card: "Notifications",
        title: "Volume flyout",
        target: Target::Table("flyout", "volume"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Flag(true),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::General,
        card: "Notifications",
        title: "Where flyouts appear",
        target: Target::Table("flyout", "place"),
        shown: Shown::While(|config| config.flyout.shows_any()),
        kind: Kind::Grid(&FLYOUT_PLACES),
    },
    Setting {
        section: Section::General,
        card: "File manager",
        title: "Open folders in Tessera",
        target: Target::Table("files", "own"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Unset,
            off: Answer::Flag(false),
        },
    },
    Setting {
        section: Section::General,
        card: "File manager",
        title: "Show hidden files",
        target: Target::Table("files", "hidden"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Flag(true),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::Widgets,
        card: "Clock",
        title: "Format",
        target: Target::Widget("clock", "format"),
        shown: Shown::Always,
        kind: Kind::Moment(&[
            Answer::Unset,
            Answer::Text("%H:%M"),
            Answer::Text("%-I:%M %p"),
            Answer::Text("%H:%M  %d.%m.%Y"),
            Answer::Text("%a, %-d %b  %H:%M"),
        ]),
    },
    Setting {
        section: Section::Widgets,
        card: "Calendar",
        title: "Week starts on",
        target: Target::Widget("calendar", "week_start"),
        shown: Shown::Always,
        kind: Kind::Choice(&[
            ("Monday", Answer::Unset),
            ("Sunday", Answer::Text("sunday")),
        ]),
    },
    Setting {
        section: Section::Widgets,
        card: "Processor",
        title: "Style",
        target: Target::Widget("cpu", "style"),
        shown: Shown::Always,
        kind: STYLES,
    },
    Setting {
        section: Section::Widgets,
        card: "Memory",
        title: "Style",
        target: Target::Widget("memory", "style"),
        shown: Shown::Always,
        kind: STYLES,
    },
    Setting {
        section: Section::Widgets,
        card: "Memory",
        title: "Shows",
        target: Target::Widget("memory", "show"),
        shown: Shown::Always,
        kind: Kind::Choice(&[
            ("Percent", Answer::Unset),
            ("Gigabytes", Answer::Text("used")),
        ]),
    },
    Setting {
        section: Section::Widgets,
        card: "Battery",
        title: "Style",
        target: Target::Widget("battery", "style"),
        shown: Shown::Always,
        kind: STYLES,
    },
    Setting {
        section: Section::Widgets,
        card: "Network",
        title: "Shows",
        target: Target::Widget("network", "show"),
        shown: Shown::Always,
        kind: Kind::Choice(&[("Name", Answer::Unset), ("Icon", Answer::Text("icon"))]),
    },
    Setting {
        section: Section::Dock,
        card: "Dock",
        title: "Windows of every display",
        target: Target::Widget("windows", "all_displays"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Flag(true),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::Dock,
        card: "Start menu",
        title: "Columns",
        target: Target::Widget("apps", "columns"),
        shown: Shown::Always,
        kind: Kind::Count {
            min: 3,
            max: 8,
            step: 1,
            start: 6,
            unset: "Default",
        },
    },
    Setting {
        section: Section::Tray,
        card: "Tray",
        title: "Icons shown",
        target: Target::Widget("tray", "limit"),
        shown: Shown::Always,
        kind: Kind::Count {
            min: 1,
            max: 30,
            step: 1,
            start: 6,
            unset: "All",
        },
    },
    Setting {
        section: Section::Tray,
        card: "Tray",
        title: "Descriptions under the pointer",
        target: Target::Widget("tray", "tips"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Unset,
            off: Answer::Flag(false),
        },
    },
    Setting {
        section: Section::Windows,
        card: "Tiling",
        title: "Tile windows",
        target: Target::Table("tiling", "enabled"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Flag(true),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::Windows,
        card: "Tiling",
        title: "Layout",
        target: Target::Table("tiling", "layout"),
        shown: TILING,
        kind: Kind::Choice(&[
            ("Master", Answer::Unset),
            ("Columns", Answer::Text("columns")),
            ("Rows", Answer::Text("rows")),
            ("Grid", Answer::Text("grid")),
            ("Monocle", Answer::Text("monocle")),
        ]),
    },
    Setting {
        section: Section::Windows,
        card: "Tiling",
        title: "Gap",
        target: Target::Table("tiling", "gap"),
        shown: TILING,
        kind: Kind::Count {
            min: 0,
            max: 48,
            step: 4,
            start: 0,
            unset: "Default",
        },
    },
    Setting {
        section: Section::Windows,
        card: "Tiling",
        title: "Border of the window in front",
        target: Target::Table("tiling", "border"),
        shown: TILING,
        kind: Kind::Switch {
            on: Answer::Flag(true),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::Windows,
        card: "Window switcher",
        title: "Window previews",
        target: Target::Table("switcher", "previews"),
        shown: Shown::Always,
        kind: Kind::Switch {
            on: Answer::Flag(true),
            off: Answer::Unset,
        },
    },
    Setting {
        section: Section::Windows,
        card: "Window switcher",
        title: "Style",
        target: Target::Table("switcher", "style"),
        shown: Shown::Always,
        kind: Kind::Choice(&[
            ("Icon tiles", Answer::Unset),
            ("Large pictures", Answer::Text("thumbnails")),
            ("Compact list", Answer::Text("list")),
            ("Row of icons", Answer::Text("icons")),
        ]),
    },
    Setting {
        section: Section::Windows,
        card: "Window switcher",
        title: "Which windows",
        target: Target::Table("switcher", "scope"),
        shown: Shown::Always,
        kind: Kind::Choice(&[
            ("This workspace", Answer::Unset),
            ("This display", Answer::Text("display")),
            ("All workspaces", Answer::Text("all")),
        ]),
    },
    Setting {
        section: Section::Windows,
        card: "Window switcher",
        title: "Minimized windows",
        target: Target::Table("switcher", "minimized"),
        shown: Shown::Always,
        kind: Kind::Choice(&[
            ("In their place", Answer::Unset),
            ("After the others", Answer::Text("last")),
            ("Left out", Answer::Text("hide")),
        ]),
    },
    Setting {
        section: Section::Windows,
        card: "Workspaces",
        title: "Own workspaces",
        target: Target::Table("workspaces", "own"),
        shown: Shown::Always,
        kind: Kind::Count {
            min: 2,
            max: 9,
            step: 1,
            start: 2,
            unset: "Off",
        },
    },
    Setting {
        section: Section::Windows,
        card: "Workspaces",
        title: "Keys with a digit",
        target: Target::Table("workspaces", "keys"),
        shown: Shown::While(|config| config.workspaces.owns()),
        kind: Kind::Choice(&[
            ("Off", Answer::Unset),
            ("Alt", Answer::Text("alt")),
            ("Ctrl+Alt", Answer::Text("ctrl+alt")),
            ("Win+Alt", Answer::Text("win+alt")),
        ]),
    },
];

pub struct SettingsModule;

impl Module for SettingsModule {
    fn name(&self) -> &'static str {
        "settings"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.fill("settings");
        widgets.register_panel("settings", |_, cx| cx.new(Settings::new).into())
    }
}

/// A card of a part: how much room it is taken to need, in lines, and
/// what it shows.
type Card = (usize, AnyElement);

/// The cards in the two columns they are laid out in: each goes, in
/// order, where less stands so far, and is given with its place in that
/// order.
fn masonry<T>(cards: Vec<(usize, T)>) -> [Vec<(usize, T)>; 2] {
    let mut columns = [Vec::new(), Vec::new()];
    let mut heights = [0; 2];
    for (index, (weight, card)) in cards.into_iter().enumerate() {
        let column = usize::from(heights[1] < heights[0]);
        heights[column] += weight;
        columns[column].push((index, card));
    }
    columns
}

/// Something to click, which also names its pointer feedback.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Control {
    /// Shows a part.
    Section(Section),
    Quit,
    /// Ends Tessera and starts it again.
    Restart,
    /// Counts the arrangements Tessera comes with.
    Layout(usize),
    /// Starts arranging the widgets on the bars themselves.
    Arrange,
    Language(Language),
    /// Gives the setting at this place this one of its answers.
    Set(usize, usize),
    /// Opens or closes a menu of answers.
    Menu(Menu),
    /// Takes the number of the setting at this place a step up, or down.
    Step(usize, bool),
    /// Switches the setting at this place.
    Toggle(usize),
    /// Stands for the widget at this place of a bar, which is dragged.
    Grab(Place),
    Remove(Place),
    /// Gives the option for this setting of the bar at this place this
    /// one of its answers.
    BarAnswer(usize, BarSetting, usize),
    /// Asks whether to remove the bar at this place, or stops asking.
    AskRemoveBar(Option<usize>),
    RemoveBar(usize),
    /// Adds a bar for every display at this edge.
    AddBar(ScreenEdge),
    /// Opens or closes the list of widgets to add to a slot or a card.
    Adding(Holder),
    /// Adds the widget at this place of the list to what is being added to.
    Add(usize),
    /// Lays another card on the desktop.
    NewCard,
    /// Counts the cards of the desktop.
    DropCard(usize),
    /// Puts a card at this one of the corners.
    CardCorner(usize, usize),
    /// Shows a card on the primary display only, or on all of them.
    CardDisplays(usize, bool),
    /// Takes a length of a card a step up, or down.
    CardStep(usize, CardLength, bool),
    /// Moves the widget at this place of a card down, or up.
    CardShift(usize, usize, bool),
    /// Takes the widget at this place out of a card.
    CardTake(usize, usize),
    /// Counts the pinned applications.
    Unpin(usize),
    /// Counts the running applications that are offered for pinning.
    Pin(usize),
    /// Counts the theme files; `None` is the built-in theme.
    Theme(Option<usize>),
    /// Records the keys of the combination at this place, or of a new
    /// one, or stops recording them.
    Record(Option<usize>),
    /// Counts the key combinations.
    DropKey(usize),
    /// Has a combination do this one of the deeds.
    KeyDeed(usize, usize),
    /// Gives the deed of a combination this one of its answers.
    KeyValue(usize, usize),
    /// Does this to a setting an extension or a theme declares.
    Declared(RowKey, Deed),
    /// Takes every declared setting of an extension or a theme out of the
    /// file.
    ResetAll(Owner),
    /// Puts what is at this place of what can be stacked at the end of
    /// the stack: a theme over the others, or an icon pack after those in
    /// use.
    AddLayer(Stack, usize),
    /// Takes what is at this place of the stack off it.
    DropLayer(Stack, usize),
    /// Moves what is at this place of the stack up it, or down.
    ShiftLayer(Stack, usize, bool),
    /// Shows the marketplace at what it offers of this kind.
    Market(OfferKind),
    /// Hands `tessera://` links to this Tessera, or takes them back.
    Links,
}

/// What the settings keep in an order of its own, changed by the same
/// buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Stack {
    /// The themes stacked over the base theme, `theme_layers`.
    Layers,
    /// The icon packs in use, the first one first, `icon_packs`.
    IconPacks,
}

/// What the card of a [`Stack`] says.
struct StackTexts {
    title: &'static str,
    about: &'static str,
    /// Said when the stack holds nothing.
    empty: &'static str,
    /// Shown, alone, when it holds nothing and nothing can be put on it.
    nothing: Lacking,
    /// Over what can be put on it.
    add: &'static str,
}

/// What a card shows when there is nothing in it and nothing to put in it.
#[derive(Clone, Copy)]
enum Lacking {
    Note(&'static str),
    /// A button that shows the marketplace at what it offers of a kind.
    Market(OfferKind),
}

impl Stack {
    /// What `config` has on the stack, in order.
    fn of(self, config: &Config) -> &[String] {
        match self {
            Self::Layers => &config.theme_layers,
            Self::IconPacks => &config.icon_packs,
        }
    }

    fn texts(self) -> StackTexts {
        match self {
            Self::Layers => StackTexts {
                title: "Layers",
                about: "Themes stacked over the theme, in order: each changes only what it sets, and the last one wins.",
                empty: "Nothing is stacked over the theme.",
                nothing: Lacking::Note("Nothing is stacked over the theme."),
                add: "Add a layer",
            },
            Self::IconPacks => StackTexts {
                title: "Icon packs",
                about: "The icon packs in use, in order: the first that has an icon for a program or a kind of file gives it.",
                empty: "No icon pack is in use.",
                nothing: Lacking::Market(OfferKind::IconPack),
                add: "Use an icon pack",
            },
        }
    }
}

/// A line of a card: what is chosen, and the chooser.
fn line(theme: &Theme, title: &'static str, chooser: impl IntoElement) -> gpui::Div {
    let label = div().text_color(theme.colors.on_surface).child(title);
    line_of(theme, label, chooser)
}

/// A line of a card with `label` made by the caller. The label and the
/// chooser each stand in a box as high as a chip, so that a label stays
/// beside the first row of a chooser that takes more.
fn line_of(theme: &Theme, label: gpui::Div, chooser: impl IntoElement) -> gpui::Div {
    let first_row = || div().min_h(CHIP_HEIGHT).flex().items_center();
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(theme.spacing.small)
        .child(first_row().flex_1().min_w_0().child(label))
        .child(first_row().flex_none().child(chooser))
}

/// Where a card stands on the page: across it, or in one of the two
/// columns the cards of settings share.
#[derive(Clone, Copy)]
enum Across {
    Page,
    Column,
}

/// What widgets are added to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Holder {
    /// A slot of the surface at this place.
    Slot(usize, Slot),
    /// The card at this place.
    Card(usize),
}

/// What a menu of answers is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Menu {
    /// The setting at this place.
    Setting(usize),
    /// The deed of the key combination at this place.
    Deed(usize),
    /// What that deed is done with.
    Answer(usize),
    /// The option for this setting of the bar at this place.
    Bar(usize, BarSetting),
    /// The corner the card of the desktop at this place stands at.
    Corner(usize),
    /// The displays that card is shown on.
    Displays(usize),
}

/// How a control looks.
enum Face {
    /// A small round button with a character of the icon font.
    Glyph(&'static str),
    /// A chip with a text, tinted while `selected`.
    Chip { text: SharedString, selected: bool },
    /// An answer of a segmented button, `first` or `last` of its row.
    Segment {
        text: SharedString,
        chosen: bool,
        first: bool,
        last: bool,
    },
    /// A tinted chip of a program: its icon, where it has one, and its
    /// name.
    Program { name: SharedString, image: Icon },
    /// An answer in a menu.
    Item { text: SharedString, chosen: bool },
    /// A place of the grid that chooses a place of the screen.
    Cell { chosen: bool },
    /// The field that shows the keys of a combination.
    Keys(Keys),
}

/// What the widgets of Tessera are called, by the names a layout has for
/// them.
const WIDGET_LABELS: &[(&str, &str)] = &[
    ("appearance", "Appearance"),
    ("battery", "Battery"),
    ("bluetooth-button", "Bluetooth"),
    ("brightness", "Brightness"),
    ("calendar", "Calendar"),
    ("clock", "Clock"),
    ("command", "Command"),
    ("cpu", "Processor"),
    ("desktop", "Show desktop"),
    ("devices", "Devices"),
    ("files", "File manager"),
    ("focused", "Window title"),
    ("gpu", "Graphics"),
    ("hdr", "HDR"),
    ("keyboard", "Keyboard layout"),
    ("label", "Label"),
    ("media", "Now playing"),
    ("memory", "Memory"),
    ("network", "Network"),
    ("network-speed", "Network speed"),
    ("notifications", "Notifications"),
    ("plan", "Power plan"),
    ("privacy", "Privacy"),
    ("problems", "Problems"),
    ("quit", "Quit"),
    ("settings", "Settings"),
    ("startup", "Startup apps"),
    ("tiling", "Tiling"),
    ("trash", "Recycle Bin"),
    ("tray", "Tray"),
    ("update", "Updates"),
    ("user", "Account"),
    ("volume", "Volume"),
    ("wallpaper", "Wallpaper"),
    ("windows", "Windows"),
    ("winx", "Win+X menu"),
    ("workspaces", "Workspaces"),
];

/// What the widget a layout names `name` is called: one of Tessera by
/// what it shows, one of an extension by the label it has in `labels`,
/// else by the extension and its own name, any other by `name` itself.
fn widget_name(name: &str, labels: &HashMap<String, Label>, language: Language) -> String {
    if let Some(label) = labels.get(name) {
        return label.text(language);
    }
    if let Some((owner, title)) = name.split_once('.') {
        return format!("{owner} \u{b7} {title}");
    }
    let label = WIDGET_LABELS.iter().find(|(widget, _)| *widget == name);
    label.map_or_else(
        || name.to_owned(),
        |(_, label)| language.say(label).to_owned(),
    )
}

/// What a widget of the layout is called: its name, and its text where it
/// has one, which tells several of a kind apart.
fn widget_title(spec: &WidgetSpec, labels: &HashMap<String, Label>, language: Language) -> String {
    let name = widget_name(&spec.widget, labels, language);
    match spec.options.get("text").and_then(toml::Value::as_str) {
        Some(text) => format!("{name}: {text}"),
        None => name,
    }
}

/// The widgets of a slot of a surface.
fn held(surface: &SurfaceConfig, slot: Slot) -> &[WidgetSpec] {
    match slot {
        Slot::Start => &surface.start,
        Slot::Center => &surface.center,
        Slot::End => &surface.end,
    }
}

/// A widget of a bar on its way to another place.
struct Carried {
    /// Where it stood.
    from: Place,
    title: SharedString,
}

/// What follows the pointer while a widget is dragged.
struct Lifted {
    title: SharedString,
}

impl Render for Lifted {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .h(CHIP_HEIGHT)
            .px(chip_padding(&theme))
            .flex()
            .items_center()
            .rounded(theme.shape.full)
            .bg(theme.colors.primary)
            .font_family(theme.typography.family)
            .text_size(theme.typography.label_size)
            .text_color(theme.colors.on_primary)
            .whitespace_nowrap()
            .child(self.title.clone())
    }
}

/// What tells the arrangements apart: the edges of the bars and how thick
/// they are.
fn outline(config: &Config) -> Vec<(ScreenEdge, f32)> {
    let surfaces = config.surfaces.iter();
    surfaces
        .map(|surface| (surface.edge, surface.thickness))
        .collect()
}

/// A path the way it is compared and written to the file.
fn plain(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// What a pinned application is called: the name `names` has for its
/// program, else the file name without its extension, for a path; the
/// name itself otherwise.
fn pin_title(pin: &str, names: &HashMap<PathBuf, Option<SharedString>>) -> SharedString {
    let path = Path::new(pin);
    if path.is_absolute() {
        program_title(path, names)
    } else {
        SharedString::new(pin)
    }
}

/// What the program at `path` is called: the name `names` has for it,
/// else its file name without the extension.
fn program_title(path: &Path, names: &HashMap<PathBuf, Option<SharedString>>) -> SharedString {
    let stem = || {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };
    names
        .get(path)
        .cloned()
        .flatten()
        .unwrap_or_else(|| stem().into())
}

/// Whether the windows of `program` are those of another program or of
/// Windows itself, so that it is no application to pin: the shell of
/// Windows, the frame of packaged applications, and the helpers that draw
/// the windows of a program, such as `steamwebhelper` those of Steam.
fn serves_another(program: &Path) -> bool {
    let name = program.file_stem().unwrap_or_default();
    let name = name.to_string_lossy().to_lowercase();
    ["explorer", "applicationframehost"].contains(&name.as_str()) || name.ends_with("webhelper")
}

/// The themes there are to choose, by the names of their files, and what
/// each calls itself.
#[derive(Default)]
struct ThemeFiles {
    /// The names of the files, in order, those of the colors of Windows
    /// and of the wallpaper first.
    ids: Vec<String>,
    /// What each file gives as its name, with when the file had been
    /// written when it was read.
    names: HashMap<String, (Option<SystemTime>, Option<SharedString>)>,
}

impl ThemeFiles {
    /// Lists the themes of the themes directory again, and reads the name
    /// of each file that is new or was written since it was last read.
    fn refresh(&mut self) {
        self.ids = themes();
        let written = |id: &str| {
            let file = config_dir()?.join(theme_file(id));
            fs::metadata(file).and_then(|file| file.modified()).ok()
        };
        let mut names = HashMap::new();
        for id in &self.ids {
            let at = written(id);
            let named = match self.names.remove(id) {
                Some((read_at, name)) if read_at == at => name,
                _ => theme_name(id).map(SharedString::from),
            };
            names.insert(id.clone(), (at, named));
        }
        self.names = names;
    }

    /// What the theme `id` is called: the themes Tessera makes in
    /// `language`, any other by the name its file gives, else by the name
    /// of its file.
    fn title(&self, id: &str, language: Language) -> SharedString {
        match id {
            BUILTIN_THEME => language.say("Built-in").into(),
            ACCENT_THEME => language.say("Windows accent").into(),
            WALLPAPER_THEME => language.say("Wallpaper colors").into(),
            _ => { self.names.get(id) }
                .and_then(|(_, name)| name.clone())
                .unwrap_or_else(|| SharedString::new(id)),
        }
    }
}

/// The names of the theme files, in order.
fn themes() -> Vec<String> {
    let entries = config_dir()
        .and_then(|directory| fs::read_dir(directory.join(THEMES_DIRECTORY)).ok())
        .into_iter()
        .flatten();
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.retain(|name| name != ACCENT_THEME);
    names.retain(|name| name != WALLPAPER_THEME);
    names.sort();
    // The colors of Windows are a choice like a file.
    names.insert(0, ACCENT_THEME.to_owned());
    // So are those of the wallpaper.
    names.insert(1, WALLPAPER_THEME.to_owned());
    names
}

/// The moment the answers of a [`Kind::Moment`] are shown writing: a
/// Saturday afternoon late in the year, whose day and month tell apart
/// every way of writing them.
fn sample_moment() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 11, 21)
        .and_then(|day| day.and_hms_opt(14, 5, 0))
        .unwrap_or_default()
}

/// What an answer of a [`Kind::Moment`] says in `language`: the moment
/// its pattern writes, or "Default" for none.
fn moment_shown(answer: Answer, language: Language) -> SharedString {
    match answer {
        Answer::Text(format) => language.moment(sample_moment(), format).into(),
        _ => language.say("Default").into(),
    }
}

/// Shows the configuration and changes its file.
pub struct Settings {
    /// What the file held when it was last read, as the shell runs it;
    /// `None` if it is unusable.
    config: Option<Config>,
    /// The same as a table, for the keys looked up one by one.
    table: Option<toml::Table>,
    /// The part shown.
    section: Section,
    /// The place of that part in the rail, which the mark behind it
    /// travels to.
    mark: Spring,
    /// 0 when a part is chosen, 1 once its cards have arrived.
    arrival: Spring,
    /// 1 for each switch that is on, by the control that flips it.
    switches: HashMap<Control, Spring>,
    /// Whether `tessera://` links are handed to this Tessera.
    links: Links,
    /// The outlines of the arrangements Tessera comes with.
    layouts: Vec<Vec<(ScreenEdge, f32)>>,
    /// The marketplaces of the parts that have one, made when first shown.
    markets: HashMap<Section, AnyView>,
    /// Why the last change was not made, or the file not read.
    failure: Option<SharedString>,
    /// The widgets a layout can name.
    available: Vec<String>,
    /// What those of extensions that say what they are called are called.
    widget_labels: HashMap<String, Label>,
    /// Which of them are made to fill a popup or a card, not for a bar.
    panels: HashSet<String>,
    /// The programs with an open window that are not pinned.
    running: Vec<PathBuf>,
    /// What the programs pinned or running are called, by their paths,
    /// read once for each, away from the thread that draws, as they are
    /// first listed; `None` while it is read.
    program_names: HashMap<PathBuf, Option<SharedString>>,
    themes: ThemeFiles,
    /// The languages there are to choose.
    languages: Vec<Language>,
    /// The widget of a bar that is being dragged.
    lifted: Option<Place>,
    /// What has its list of widgets to add open, kept while it closes.
    adding: Option<Holder>,
    /// The bar whose removal is being asked about.
    removing_bar: Option<usize>,
    /// What the answers of each option of each bar, as last shown, write.
    bar_answers: HashMap<(usize, BarSetting), Vec<BarChange>>,
    /// 1 while that list is open, 0 while it is closed.
    add_list: Spring,
    /// The popups a key combination can open.
    popups: Vec<String>,
    /// The control whose menu, or list of fonts, is open.
    unfolded: Option<Control>,
    interactions: HashMap<Control, Interaction>,
    /// What has the keyboard when no control has it, so that Tab reaches
    /// the controls: when the settings are first shown in a window where
    /// nothing has it, and when the control that had it is gone, as a
    /// list closes or a row is removed.
    focus: FocusHandle,
    /// Gives it back once the control that had it is gone; made when the
    /// settings are first shown.
    _focus_lost: Option<Subscription>,
    /// The focus of each control. They are kept when the file changes, so
    /// that a control pressed with the keyboard keeps the focus.
    stops: Stops<Control>,
    /// The programs that start with the session, read when first shown.
    startup: Option<AnyView>,
    /// What extensions and themes declare can be set, and their controls.
    declared: DeclaredState,
    /// The key combination being recorded, if one is.
    recording: Option<Recording>,
    /// Shows again why a combination does nothing once that changes.
    _troubles: Subscription,
    /// Stops recording keys once the window is left; made with
    /// `_focus_lost`.
    _left: Option<Subscription>,
}

impl Settings {
    fn new(cx: &mut Context<Self>) -> Self {
        let motion = cx.global::<Theme>().motion;
        let layouts = LAYOUTS.iter().map(|(_, layout)| {
            let layout = toml::from_str::<Config>(layout);
            layout.map(|layout| outline(&layout)).unwrap_or_default()
        });
        let mut arrival = Spring::new(motion.spatial, 0.);
        arrival.animate_to(1.);
        let mut this = Self {
            config: None,
            table: None,
            section: Section::General,
            mark: Spring::new(motion.spatial_fast, 0.),
            arrival,
            switches: HashMap::new(),
            links: Links::default(),
            layouts: layouts.collect(),
            markets: HashMap::new(),
            failure: None,
            available: Vec::new(),
            widget_labels: HashMap::new(),
            panels: HashSet::new(),
            running: Vec::new(),
            program_names: HashMap::new(),
            themes: ThemeFiles::default(),
            languages: Vec::new(),
            lifted: None,
            adding: None,
            removing_bar: None,
            bar_answers: HashMap::new(),
            add_list: Spring::new(motion.spatial_fast, 0.),
            popups: Vec::new(),
            unfolded: None,
            interactions: HashMap::new(),
            focus: cx.focus_handle(),
            _focus_lost: None,
            stops: Stops::default(),
            startup: None,
            declared: DeclaredState::new(),
            recording: None,
            _troubles: cx.observe_global::<Shortcuts>(|_, cx| cx.notify()),
            _left: None,
        };
        match ConfigFile::open().and_then(|file| Ok((file.config()?, file.table()))) {
            Ok((config, table)) => this.hold(config, table),
            Err(error) => this.failure = Some(error.into()),
        }
        this.look_around(cx);
        this.read_declared(cx);
        this.ask_about_links(cx);
        this.arrive(cx);
        this
    }

    /// Reads what the choices depend on besides the file.
    fn look_around(&mut self, cx: &mut Context<Self>) {
        let registry = cx.global::<WidgetRegistry>();
        self.available = registry.names();
        self.widget_labels = registry.labels().clone();
        let panels = self.available.iter();
        self.panels = panels.filter(|id| registry.is_panel(id)).cloned().collect();
        self.themes.refresh();
        self.languages = Language::installed();
        let mut popups = cx.global::<WidgetRegistry>().popup_names();
        let own = self.config.iter().flat_map(|config| &config.popups);
        popups.extend(own.map(|popup| popup.name.clone()));
        popups.sort();
        popups.dedup();
        self.popups = popups;
        let pinned = self
            .config
            .as_ref()
            .and_then(Config::pinned)
            .unwrap_or_default();
        let pins: Vec<String> = pinned.iter().map(|pin| pin.to_lowercase()).collect();
        let mut running: Vec<PathBuf> = Vec::new();
        for window in AppWindow::enumerate() {
            let Some(program) = window.executable else {
                continue;
            };
            let name = plain(&program).to_lowercase();
            let known = |other: &PathBuf| plain(other).to_lowercase() == name;
            if !pins.contains(&name) && !running.iter().any(known) && !serves_another(&program) {
                running.push(program);
            }
        }
        let pinned = pinned
            .iter()
            .map(PathBuf::from)
            .filter(|pin| pin.is_absolute());
        let unnamed: Vec<PathBuf> = { pinned.chain(running.iter().cloned()) }
            .filter(|program| !self.program_names.contains_key(program))
            .collect();
        self.running = running;
        self.name_programs(unnamed, cx);
    }

    /// Reads what each of `programs` is called, away from the thread that
    /// draws, and shows it once read.
    fn name_programs(&mut self, programs: Vec<PathBuf>, cx: &mut Context<Self>) {
        if programs.is_empty() {
            return;
        }
        for program in &programs {
            self.program_names.insert(program.clone(), None);
        }
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let read = cx.background_executor().spawn(async move {
                { programs.into_iter() }
                    .map(|program| {
                        let name = SharedString::from(program_name(&program));
                        (program, Some(name))
                    })
                    .collect::<Vec<_>>()
            });
            let named = read.await;
            this.update(cx, |this, cx| {
                this.program_names.extend(named);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Keeps what the file holds now: `config` as the shell runs it, with
    /// what it does by itself as the shell, and `table` as written.
    fn hold(&mut self, mut config: Config, table: Option<toml::Table>) {
        crate::session::adjust(&mut config);
        self.config = Some(config);
        // The bars may be others now.
        self.removing_bar = None;
        self.table = table;
    }

    /// Reads the file, applies `change` to it, writes it and has the shell
    /// take it over. A change that no longer fits the file is not made.
    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut ConfigFile) -> bool) {
        let changed = ConfigFile::change(|file| {
            if !change(file) {
                return Err("the configuration has changed in the meantime".to_owned());
            }
            Ok((file.config()?, file.table()))
        });
        match changed {
            Ok((config, table)) => {
                self.hold(config, table);
                self.failure = None;
                // The controls now stand for other things.
                self.interactions.clear();
                cx.defer(Shell::config_changed);
            }
            Err(error) => {
                report!("{error}");
                self.failure = Some(error.into());
            }
        }
        self.look_around(cx);
        cx.notify();
    }

    /// What the file holds at `target`.
    fn current(&self, target: Target) -> Option<&toml::Value> {
        match target {
            Target::Widget(widget, key) => self.config.as_ref()?.option(widget, key),
            Target::Key(key) => self.table.as_ref()?.get(key),
            Target::Table(table, key) => self.table.as_ref()?.get(table)?.get(key),
        }
    }

    /// Writes `answer` at `target`.
    fn put(&mut self, target: Target, answer: Answer, cx: &mut Context<Self>) {
        let value = answer.value();
        self.change(cx, |file| match target {
            Target::Widget(widget, key) => file.set_option(widget, key, value),
            Target::Table(table, key) => file.set_in(table, key, value),
            Target::Key(key) => {
                file.set_key(key, value);
                true
            }
        });
    }

    /// Shows `section`: its cards arrive, and its marketplace is made.
    fn show(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.section == section {
            return;
        }
        self.section = section;
        self.removing_bar = None;
        // One handle scrolls the page of every section, which opens at
        // its top.
        self.declared.scroll.set_offset(gpui::Point::default());
        let place = Section::ALL.iter().position(|other| *other == section);
        self.mark.animate_to(place.unwrap_or_default() as f32);
        self.arrival.jump_to(0.);
        self.arrival.animate_to(1.);
        if let Some(shown) = section.market()
            && !self.markets.contains_key(&section)
        {
            let mut options = toml::Table::new();
            let shown = shown.iter().map(|kind| toml::Value::from(kind.name()));
            options.insert(
                MARKETPLACE_SHOWS.to_owned(),
                toml::Value::Array(shown.collect()),
            );
            options.insert(MARKETPLACE_COLUMNS.to_owned(), MARKET_COLUMNS.into());
            let spec = WidgetSpec {
                widget: MARKETPLACE_WIDGET.to_owned(),
                popup: None,
                options,
            };
            if let Some(market) = WidgetRegistry::build(&spec, None, cx) {
                // A theme that was installed or removed is one to choose
                // or one no more.
                if let Ok(market) = market.clone().downcast::<Marketplace>() {
                    let changed = |this: &mut Self, _, _: &Changed, cx: &mut Context<Self>| {
                        this.themes.refresh();
                        this.read_declared(cx);
                        cx.notify();
                    };
                    cx.subscribe(&market, changed).detach();
                }
                self.markets.insert(section, market);
            }
        }
        cx.notify();
    }

    /// Shows the part whose marketplace offers `kind`, at its tab, with
    /// the marketplace brought into sight.
    fn show_market(&mut self, kind: OfferKind, cx: &mut Context<Self>) {
        let offers =
            |section: &Section| section.market().is_some_and(|kinds| kinds.contains(&kind));
        let Some(section) = Section::ALL.into_iter().find(offers) else {
            return;
        };
        self.show(section, cx);
        let market = self.markets.get(&section).cloned();
        if let Some(market) = market.and_then(|market| market.downcast::<Marketplace>().ok()) {
            market.update(cx, |market, cx| market.show_kind(kind, cx));
            self.bring_into_sight(MARKETPLACE_WIDGET.to_owned());
        }
    }

    fn act(&mut self, control: &Control, cx: &mut Context<Self>) {
        // An answer taken from a menu closes it; its opener closes it too,
        // below.
        if self.unfolded.as_ref().is_some_and(|open| open != control) {
            self.unfolded = None;
        }
        // So does anything else that is pressed to keys being recorded.
        if !matches!(control, Control::Record(_)) {
            self.stop_recording();
        }
        if self.act_declared(control, cx) {
            return;
        }
        match *control {
            Control::Section(section) => self.show(section, cx),
            Control::Market(kind) => self.show_market(kind, cx),
            Control::Links => self.toggle_links(cx),
            Control::Quit => cx.quit(),
            Control::Restart => crate::shell::restart(cx),
            Control::Layout(index) => {
                if let Some((_, layout)) = LAYOUTS.get(index) {
                    self.change(cx, |file| file.set_layout(layout));
                }
            }
            Control::Arrange => {
                Arranging::set(true, cx);
                // The settings give way to the bars; this window cannot
                // be told to close while it handles the click.
                cx.defer(Popups::close);
            }
            Control::Language(language) => {
                let answer = if language == Language::default() {
                    Answer::Unset
                } else {
                    Answer::Text(language.code())
                };
                self.put(Target::Key("language"), answer, cx);
            }
            Control::Set(index, choice) => {
                let Some(setting) = SETTINGS.get(index) else {
                    return;
                };
                let offered = setting.kind.offered(Language::of(cx));
                if let Some(&(_, answer)) = offered.get(choice) {
                    self.put(setting.target, answer, cx);
                }
            }
            Control::Menu(_) => self.unfold(control, cx),
            Control::Step(index, up) => {
                let Some(setting) = SETTINGS.get(index) else {
                    return;
                };
                let current = self.current(setting.target);
                let current = current.and_then(toml::Value::as_integer);
                if let Some(answer) = setting.kind.stepped(current, up) {
                    self.put(setting.target, answer, cx);
                }
            }
            Control::Toggle(index) => {
                let Some(setting) = SETTINGS.get(index) else {
                    return;
                };
                if let Kind::Switch { on, off } = setting.kind {
                    let is_on = Kind::is_on(on, off, self.current(setting.target));
                    self.put(setting.target, if is_on { off } else { on }, cx);
                }
            }
            Control::Grab(_) => {}
            Control::Remove(place) => self.change(cx, |file| file.remove(place)),
            Control::Adding(holder) => {
                let open = self.add_list.target() > 0.;
                if open && self.adding == Some(holder) {
                    self.add_list.animate_to(0.);
                } else {
                    if self.adding != Some(holder) {
                        self.add_list.jump_to(0.);
                    }
                    self.adding = Some(holder);
                    self.add_list.animate_to(1.);
                }
                cx.notify();
            }
            Control::Add(index) => {
                let (Some(holder), Some(widget)) =
                    (self.adding, self.available.get(index).cloned())
                else {
                    return;
                };
                self.change(cx, |file| match holder {
                    Holder::Slot(surface, slot) => file.add(surface, slot, &widget),
                    Holder::Card(card) => file.add_to_card(card, &widget),
                });
            }
            Control::NewCard => self.change(cx, ConfigFile::add_card),
            Control::DropCard(card) => {
                // The cards after it are counted anew.
                if matches!(self.adding, Some(Holder::Card(_))) {
                    self.adding = None;
                }
                self.change(cx, |file| file.remove_card(card));
            }
            Control::CardCorner(card, corner) => {
                if let Some(corner) = Corner::ALL.get(corner) {
                    let name = corner.name();
                    self.change(cx, |file| file.set_card(card, "corner", Some(name.into())));
                }
            }
            Control::BarAnswer(surface, setting, at) => self.answer_bar(surface, setting, at, cx),
            Control::AskRemoveBar(asked) => {
                self.removing_bar = asked;
                cx.notify();
            }
            Control::RemoveBar(surface) => self.remove_bar(surface, cx),
            Control::AddBar(edge) => self.add_bar(edge, cx),
            Control::CardDisplays(card, primary) => {
                let displays = primary.then(|| "primary".into());
                self.change(cx, |file| file.set_card(card, "displays", displays));
            }
            Control::CardStep(card, length, up) => {
                self.change(cx, |file| file.step_card(card, length, up));
            }
            Control::CardShift(card, index, forward) => {
                self.change(cx, |file| file.shift_in_card(card, index, forward));
            }
            Control::CardTake(card, index) => {
                self.change(cx, |file| file.remove_from_card(card, index));
            }
            Control::Unpin(index) => {
                let Some(mut pins) = self.config.as_ref().and_then(Config::pinned) else {
                    return;
                };
                if index < pins.len() {
                    pins.remove(index);
                    self.change(cx, |file| file.set_pinned(&pins));
                }
            }
            Control::Pin(index) => {
                let (Some(mut pins), Some(program)) = (
                    self.config.as_ref().and_then(Config::pinned),
                    self.running.get(index),
                ) else {
                    return;
                };
                pins.push(plain(program));
                self.change(cx, |file| file.set_pinned(&pins));
            }
            Control::Record(of) => self.record(of, cx),
            Control::DropKey(key) => self.change(cx, |file| file.remove_hotkey(key)),
            Control::KeyDeed(key, kind) => {
                let first = self.answers(kind).into_iter().next();
                if let (Some(deed), Some(answer)) = (DEEDS.get(kind), first) {
                    self.change(cx, |file| file.set_hotkey_deed(key, deed, &answer));
                }
            }
            Control::KeyValue(key, at) => {
                let keys = self.config.as_ref().map(|config| &config.keys);
                let deed = keys.and_then(|keys| deed_of(keys.get(key)?));
                let Some((kind, _)) = deed else {
                    return;
                };
                if let Some(answer) = self.answers(kind).into_iter().nth(at) {
                    self.change(cx, |file| file.set_hotkey_deed(key, DEEDS[kind], &answer));
                }
            }
            Control::Theme(choice) => {
                let theme = choice.and_then(|index| self.themes.ids.get(index).cloned());
                if choice.is_some() && theme.is_none() {
                    return;
                }
                self.change(cx, |file| {
                    file.set_theme(theme.as_deref());
                    true
                });
            }
            // Done above.
            Control::Declared(..)
            | Control::ResetAll(_)
            | Control::AddLayer(..)
            | Control::DropLayer(..)
            | Control::ShiftLayer(..) => {}
        }
    }

    /// A control that looks like `face` and follows the pointer.
    fn control(
        &mut self,
        control: Control,
        face: Face,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.button(control, face, window, cx).into_any_element()
    }

    /// The same, for more to be said of it.
    fn button(
        &mut self,
        control: Control,
        face: Face,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = *cx.global::<Theme>();
        let state = self
            .interactions
            .entry(control.clone())
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let round = || {
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.shape.full)
        };
        let button = match face {
            Face::Glyph(glyph) => round()
                .size(SMALL_BUTTON)
                .bg(state_layer(
                    &theme,
                    theme.colors.surface_container_highest,
                    state,
                ))
                .text_color(theme.colors.on_surface_variant)
                .child(icon(&theme, glyph).text_size(theme.typography.label_size)),
            Face::Chip { text, selected } => {
                let (base, color) = if selected {
                    (theme.colors.secondary_container, theme.colors.primary)
                } else {
                    (
                        theme.colors.surface_container_highest,
                        theme.colors.on_surface,
                    )
                };
                round()
                    .h(CHIP_HEIGHT)
                    .px(chip_padding(&theme))
                    .bg(state_layer(&theme, base, state))
                    .text_color(color)
                    .child(text)
            }
            Face::Segment {
                text,
                chosen,
                first,
                last,
            } => segment(&theme, text, chosen, first, last, state).h(CHIP_HEIGHT),
            Face::Program { name, image } => round()
                .h(CHIP_HEIGHT)
                .px(chip_padding(&theme))
                .gap(theme.spacing.tiny + theme.spacing.tiny)
                .bg(state_layer(&theme, theme.colors.secondary_container, state))
                .text_color(theme.colors.primary)
                .children(image.map(|image| img(image).size(CHIP_MARK).flex_none()))
                .child(name),
            Face::Item { text, chosen } => {
                let mark = if chosen { ICON_CHOSEN } else { "" };
                choice_row(&theme, mark, text, None, chosen, state)
            }
            Face::Cell { chosen } => choose::cell(&theme, chosen).bg(state_layer(
                &theme,
                theme.colors.surface_container_highest,
                state,
            )),
            Face::Keys(keys) => key_list::keys_field(&theme, keys, state),
        };
        let action = control.clone();
        let button = button.id(SharedString::from(format!("{control:?}")));
        let button = { button.keyboard_stop(&self.stops.of(control.clone(), cx), window, cx) }
            .on_click(cx.listener(move |this, _, _, cx| this.act(&action, cx)));
        Interaction::track(button, cx, move |this: &mut Self| {
            this.interactions.get_mut(&control)
        })
    }

    /// A widget of a card: its name, and buttons that move it back,
    /// move it forward and remove it, which is what `controls` do.
    fn widget_chip(
        &mut self,
        controls: [Control; 3],
        spec: &WidgetSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let known = self.available.contains(&spec.widget);
        let [back, forward, remove] = controls;
        let buttons = [
            (back, ICON_BACK),
            (forward, ICON_FORWARD),
            (remove, ICON_REMOVE),
        ]
        .map(|(control, glyph)| self.control(control, Face::Glyph(glyph), window, cx));
        div()
            .flex_none()
            .h(CHIP_HEIGHT)
            .pl(chip_padding(&theme))
            .pr(theme.spacing.tiny)
            .flex()
            .items_center()
            .gap(theme.spacing.tiny)
            .rounded(theme.shape.full)
            .bg(mix(
                theme.colors.surface_container_highest,
                theme.colors.on_surface,
                CHIP_TINT,
            ))
            // A widget no module provides is shown, but dimmed.
            .text_color(if known {
                theme.colors.on_surface
            } else {
                theme.colors.outline
            })
            .child(div().pr(theme.spacing.tiny).child(widget_title(
                spec,
                &self.widget_labels,
                language,
            )))
            .children(buttons)
            .into_any_element()
    }

    /// A widget of a bar: what it is called and a button that takes it
    /// out. It is dragged to another place, and what is let go over it
    /// goes before it.
    fn pill(
        &mut self,
        place: Place,
        spec: &WidgetSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let known = self.available.contains(&spec.widget);
        let title: SharedString = widget_title(spec, &self.widget_labels, language).into();
        let grab = Control::Grab(place);
        let state = self
            .interactions
            .entry(grab.clone())
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let remove = self.control(Control::Remove(place), Face::Glyph(ICON_REMOVE), window, cx);
        let carried = Carried {
            from: place,
            title: title.clone(),
        };
        let view = cx.entity().downgrade();
        let base = mix(
            theme.colors.surface_container_highest,
            theme.colors.on_surface,
            CHIP_TINT,
        );
        let body = div()
            .id(SharedString::from(format!("{grab:?}")))
            .flex_none()
            .h(CHIP_HEIGHT)
            .pl(chip_padding(&theme))
            .pr(theme.spacing.tiny)
            .flex()
            .items_center()
            .gap(theme.spacing.tiny)
            .rounded(theme.shape.full)
            .bg(state_layer(&theme, base, state))
            // A widget no module provides is shown, but dimmed.
            .text_color(if known {
                theme.colors.on_surface
            } else {
                theme.colors.outline
            })
            .cursor(CursorStyle::OpenHand)
            .child(div().pr(theme.spacing.tiny).child(title))
            .child(remove)
            .on_drag(carried, move |carried: &Carried, _, _, cx| {
                let from = carried.from;
                let lifted = view.update(cx, |this, cx| {
                    this.lifted = Some(from);
                    cx.notify();
                });
                lifted.ok();
                let title = carried.title.clone();
                cx.new(|_| Lifted { title })
            });
        let body = Interaction::track(body, cx, move |this: &mut Self| {
            this.interactions.get_mut(&grab)
        });
        let mark = theme.colors.primary;
        div()
            .flex_none()
            .pl(theme.spacing.tiny)
            .border_l_2()
            .border_color(transparent_black())
            .opacity(if self.lifted == Some(place) {
                LIFTED
            } else {
                1.
            })
            .drag_over::<Carried>(move |style, _, _, _| style.border_color(mark))
            .on_drop(cx.listener(move |this, carried: &Carried, _, cx| {
                this.land(carried, place, cx);
            }))
            .child(body)
            .into_any_element()
    }

    /// A slot of a bar, standing where it stands in the bar: its widgets,
    /// the plus that opens the list of widgets to add to it, and room to
    /// let a dragged widget go after the others.
    fn zone(
        &mut self,
        surface: usize,
        slot: Slot,
        specs: &[WidgetSpec],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let holder = Holder::Slot(surface, slot);
        let open = if self.adding == Some(holder) {
            self.add_list.value(window).clamp(0., 1.)
        } else {
            0.
        };
        let mut pills = Vec::new();
        for (index, spec) in specs.iter().enumerate() {
            let place = Place {
                surface,
                slot,
                index,
            };
            pills.push(self.pill(place, spec, window, cx));
        }
        pills.push(self.control(Control::Adding(holder), Face::Glyph(ICON_MORE), window, cx));
        let last = Place {
            surface,
            slot,
            index: specs.len(),
        };
        let held = wrap(&theme).min_h(CHIP_HEIGHT).children(pills);
        let caption = div()
            .flex()
            .text_size(theme.typography.label_medium())
            .text_color(mix(
                theme.colors.on_surface_variant,
                theme.colors.primary,
                open,
            ))
            .child(language.say(slot.label()));
        let (held, caption) = match slot {
            Slot::Start => (held.justify_start(), caption.justify_start()),
            Slot::Center => (held.justify_center(), caption.justify_center()),
            Slot::End => (held.justify_end(), caption.justify_end()),
        };
        let (rest, lit) = (theme.colors.surface_container, theme.colors.primary);
        let over = mix(rest, lit, ZONE_TINT);
        div()
            .flex_1()
            .min_w(px(0.))
            .p(theme.spacing.small)
            .flex()
            .flex_col()
            .gap(theme.spacing.tiny)
            .rounded(theme.in_card_radius())
            .border_1()
            .border_color(mix(rest, lit, open))
            .bg(rest)
            .drag_over::<Carried>(move |style, _, _, _| style.bg(over).border_color(lit))
            .on_drop(cx.listener(move |this, carried: &Carried, _, cx| {
                this.land(carried, last, cx);
            }))
            .child(caption)
            .child(held)
            .into_any_element()
    }

    /// Moves the dragged widget to stand before what is at `to`, or last
    /// in that slot.
    fn land(&mut self, carried: &Carried, to: Place, cx: &mut Context<Self>) {
        let from = carried.from;
        self.change(cx, |file| file.transfer(from, to));
    }

    /// The chip that opens the list of widgets to add to `holder`.
    fn add_chip(
        &mut self,
        holder: Holder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let face = Face::Chip {
            text: Language::of(cx).say("Add").into(),
            selected: self.adding == Some(holder) && self.add_list.target() > 0.,
        };
        self.control(Control::Adding(holder), face, window, cx)
    }

    /// The list of widgets to add to `holder`, while it is open there.
    fn offers(
        &mut self,
        holder: Holder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let theme = *cx.global::<Theme>();
        let add_list = self.add_list.value(window);
        if self.adding != Some(holder) || add_list <= 0. {
            return None;
        }
        let language = Language::of(cx);
        // Those of Tessera first, then those of each extension under its
        // name.
        let mut groups: BTreeMap<Option<String>, Vec<AnyElement>> = BTreeMap::new();
        for at in 0..self.available.len() {
            let name = self.available[at].clone();
            // A bar is offered no widget made to fill a popup or a card.
            if matches!(holder, Holder::Slot(..)) && self.panels.contains(&name) {
                continue;
            }
            let labels = &self.widget_labels;
            let (owner, title) = match name.split_once('.') {
                // Under the name of its extension, its own name is enough.
                Some((owner, own)) => {
                    let title = { labels.get(&name) }
                        .map_or_else(|| own.to_owned(), |label| label.text(language));
                    (Some(owner.to_owned()), title)
                }
                None => (None, widget_name(&name, labels, language)),
            };
            let face = Face::Chip {
                text: title.into(),
                selected: true,
            };
            let chip = self.control(Control::Add(at), face, window, cx);
            groups.entry(owner).or_default().push(chip);
        }
        // `None`, which is Tessera, sorts first.
        let groups = groups.into_iter().map(|(owner, chips)| {
            let title = match owner {
                Some(owner) => format!("{} {owner}", language.say("Extension")),
                None => "Tessera".to_owned(),
            };
            div()
                .flex()
                .flex_col()
                .gap(theme.spacing.tiny)
                .child(note(&theme, title).text_size(theme.typography.label_medium()))
                .child(wrap(&theme).children(chips))
        });
        // It is as tall as what it holds, so that the wheel turns the page
        // and nothing inside it; it is cut only while it opens or closes.
        let list = div().opacity(add_list.clamp(0., 1.));
        let list = if add_list < 1. {
            list.max_h(OFFERS_HEIGHT * add_list).overflow_hidden()
        } else {
            list
        };
        let list = list
            .p(theme.spacing.small)
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .rounded(theme.in_card_radius())
            .bg(theme.colors.surface_container)
            .children(groups);
        Some(div().child(list))
    }

    fn desk(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let about = "Panels of widgets that lie on the desktop, below every window.";
        let face = Face::Chip {
            text: language.say("Add a card").into(),
            selected: true,
        };
        let add = self.control(Control::NewCard, face, window, cx);
        card(&theme, language.say("Cards"))
            .child(note(&theme, language.say(about)))
            .child(div().flex().child(add))
            .into_any_element()
    }

    /// A card of the desktop: where it is, how large, and its widgets.
    fn desk_card(
        &mut self,
        index: usize,
        config: &CardConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let line =
            |title: &'static str, chooser: AnyElement| line(&theme, language.say(title), chooser);
        let title = format!("{} {}", language.say("Card"), index + 1);
        let mut section = card(&theme, title);

        let offers = { Corner::ALL.into_iter().enumerate() }
            .map(|(at, corner)| Offer {
                text: language.say(corner.label()).into(),
                control: Control::CardCorner(index, at),
                chosen: config.corner == corner,
            })
            .collect();
        let room = self.room_beside(language.say("Place"), Across::Page, &theme, window);
        let corners = self.one_of(Control::Menu(Menu::Corner(index)), offers, room, window, cx);
        section = section.child(line("Place", corners));

        let offers =
            [("All displays", false), ("Primary display", true)].map(|(label, primary)| Offer {
                text: language.say(label).into(),
                control: Control::CardDisplays(index, primary),
                // Others and chosen displays are neither of these.
                chosen: config.displays
                    == if primary {
                        Displays::Primary
                    } else {
                        Displays::All
                    },
            });
        let room = self.room_beside(language.say("Displays"), Across::Page, &theme, window);
        let menu = Control::Menu(Menu::Displays(index));
        let displays = self.one_of(menu, offers.into(), room, window, cx);
        section = section.child(line("Displays", displays));

        for length in CardLength::ALL {
            let now = match length {
                CardLength::Width => config.width,
                CardLength::Height => config.height,
                CardLength::X => config.x,
                CardLength::Y => config.y,
            };
            let [less, more] = [(false, ICON_LESS), (true, ICON_MORE)].map(|(up, glyph)| {
                let control = Control::CardStep(index, length, up);
                self.control(control, Face::Glyph(glyph), window, cx)
            });
            let stepper = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(theme.spacing.tiny)
                .child(less)
                .child(
                    div()
                        .w(COUNT_WIDTH)
                        .flex()
                        .justify_center()
                        .child(format!("{}", now.round() as i64)),
                )
                .child(more);
            section = section.child(line(length.label(), stepper.into_any_element()));
        }

        let holder = Holder::Card(index);
        let mut chips = Vec::new();
        for (at, spec) in config.content.iter().enumerate() {
            let controls = [
                Control::CardShift(index, at, false),
                Control::CardShift(index, at, true),
                Control::CardTake(index, at),
            ];
            chips.push(self.widget_chip(controls, spec, window, cx));
        }
        chips.push(self.add_chip(holder, window, cx));
        section = section
            .child(
                div()
                    .text_color(theme.colors.on_surface_variant)
                    .child(language.say("Widgets of the card")),
            )
            .child(wrap(&theme).children(chips))
            .children(self.offers(holder, window, cx));

        let face = Face::Chip {
            text: language.say("Remove the card").into(),
            selected: false,
        };
        let remove = self.control(Control::DropCard(index), face, window, cx);
        section
            .child(div().flex().justify_end().child(remove))
            .into_any_element()
    }

    fn pins(&mut self, pins: &[String], window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut pinned = Vec::new();
        for (index, pin) in pins.iter().enumerate() {
            let remove = self.control(Control::Unpin(index), Face::Glyph(ICON_REMOVE), window, cx);
            let image = cx.global::<AppIcons>().of_executable(Path::new(pin));
            let title = pin_title(pin, &self.program_names);
            pinned.push(
                div()
                    .flex_none()
                    .h(CHIP_HEIGHT)
                    .pl(theme.spacing.small)
                    .pr(theme.spacing.tiny)
                    .flex()
                    .items_center()
                    .gap(theme.spacing.tiny + theme.spacing.tiny)
                    .rounded(theme.shape.full)
                    .bg(mix(
                        theme.colors.surface_container_highest,
                        theme.colors.on_surface,
                        CHIP_TINT,
                    ))
                    .children(image.map(|image| img(image).size(CHIP_MARK).flex_none()))
                    .child(title)
                    .child(remove),
            );
        }
        let mut offers = Vec::new();
        for index in 0..self.running.len() {
            let program = &self.running[index];
            let face = Face::Program {
                name: program_title(program, &self.program_names),
                image: cx.global::<AppIcons>().of_executable(program),
            };
            offers.push(self.control(Control::Pin(index), face, window, cx));
        }
        card(&theme, language.say("Pinned applications"))
            .child(if pinned.is_empty() {
                note(&theme, language.say("Nothing is pinned.")).into_any_element()
            } else {
                wrap(&theme).children(pinned).into_any_element()
            })
            .children(
                (!offers.is_empty())
                    .then(|| note(&theme, language.say("Running now, click to pin:"))),
            )
            .children((!offers.is_empty()).then(|| wrap(&theme).children(offers)))
            .into_any_element()
    }

    fn themes(
        &mut self,
        current: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut choices = vec![self.control(
            Control::Theme(None),
            Face::Chip {
                text: self.themes.title(BUILTIN_THEME, language),
                selected: current.is_none(),
            },
            window,
            cx,
        )];
        for index in 0..self.themes.ids.len() {
            let id = &self.themes.ids[index];
            let face = Face::Chip {
                text: self.themes.title(id, language),
                selected: current == Some(id.as_str()),
            };
            choices.push(self.control(Control::Theme(Some(index)), face, window, cx));
        }
        card(&theme, language.say("Theme"))
            .child(wrap(&theme).children(choices))
            .children((self.themes.ids.len() == 1).then(|| {
                note(
                    &theme,
                    language.say("Theme files are looked for in the themes directory of the configuration directory."),
                )
            }))
            .into_any_element()
    }

    /// The arrangements Tessera comes with, the one in use marked.
    fn arrangements(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Card {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let now = outline(config);
        let mut choices = Vec::new();
        for (index, (name, _)) in LAYOUTS.iter().enumerate() {
            let face = Face::Chip {
                text: (*name).into(),
                selected: self.layouts.get(index) == Some(&now),
            };
            choices.push(self.control(Control::Layout(index), face, window, cx));
        }
        let remark = "Replaces the bars and popups of the layout; pinned applications stay.";
        let card = card(&theme, language.say("Arrangement"))
            .child(wrap(&theme).children(choices))
            .child(note(&theme, language.say(remark)));
        (4, card.into_any_element())
    }

    /// The languages the settings speak.
    fn languages(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Card {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut choices = Vec::new();
        for other in self.languages.clone() {
            let face = Face::Chip {
                text: other.name().into(),
                selected: other == language,
            };
            choices.push(self.control(Control::Language(other), face, window, cx));
        }
        let card = card(&theme, language.say("Language"))
            .child(wrap(&theme).children(choices))
            .child(note(
                &theme,
                language
                    .say("Of the settings, the marketplace, the calendar, the clock and the notifications."),
            ));
        (3, card.into_any_element())
    }

    /// How wide what stands beside `label` on a line of a card standing
    /// `across` the page may be.
    fn room_beside(
        &self,
        label: impl Into<SharedString>,
        across: Across,
        theme: &Theme,
        window: &Window,
    ) -> Pixels {
        let typography = theme.typography;
        let label = text_width(
            &label.into(),
            typography.family,
            typography.label_size,
            window,
        );
        self.room_in(across, theme, window) - label - theme.spacing.small
    }

    /// How wide what a card standing `across` the page holds may be. The
    /// page is as wide as it was laid out last; before that, it is taken
    /// to fill the window beside the rail.
    fn room_in(&self, across: Across, theme: &Theme, window: &Window) -> Pixels {
        let laid = self.declared.scroll.bounds().size.width;
        let page = if laid > px(0.) {
            laid
        } else {
            window.viewport_size().width - RAIL_WIDTH - theme.spacing.medium * 3.
        };
        let card = match across {
            Across::Page => page,
            Across::Column => (page - theme.spacing.medium) / 2.,
        };
        card - theme.spacing.medium * 2.
    }

    /// What chooses the setting at `index`.
    fn chooser(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let setting = &SETTINGS[index];
        let current = self.current(setting.target).cloned();
        // Each answer of a choice, as the setting at `index` takes it.
        let offers = { setting.kind.offered(language).into_iter().enumerate() }
            .map(|(choice, (text, answer))| Offer {
                text,
                control: Control::Set(index, choice),
                chosen: answer.is(current.as_ref()),
            })
            .collect();
        match setting.kind {
            Kind::Choice(_) | Kind::Moment(_) => {
                let menu = Control::Menu(Menu::Setting(index));
                let room =
                    self.room_beside(language.say(setting.title), Across::Column, &theme, window);
                self.one_of(menu, offers, room, window, cx)
            }
            Kind::Grid(_) => self.place_grid(offers, window, cx),
            Kind::Count {
                min, max, unset, ..
            } => {
                let number = current.as_ref().and_then(toml::Value::as_integer);
                let unset: SharedString = language.say(unset).into();
                let shown = match number {
                    Some(number) => number.to_string().into(),
                    None => unset.clone(),
                };
                let shows = [unset, min.to_string().into(), max.to_string().into()];
                let room = stepper_room(&shows, COUNT_WIDTH, &theme, window);
                let less = self.control(
                    Control::Step(index, false),
                    Face::Glyph(ICON_LESS),
                    window,
                    cx,
                );
                let more = self.control(
                    Control::Step(index, true),
                    Face::Glyph(ICON_MORE),
                    window,
                    cx,
                );
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(theme.spacing.tiny)
                    .child(less)
                    .child(div().w(room).flex().justify_center().child(shown))
                    .child(more)
                    .into_any_element()
            }
            Kind::Switch { on, off } => {
                let is_on = Kind::is_on(on, off, current.as_ref());
                self.switch_of(Control::Toggle(index), is_on, window, cx)
            }
        }
    }

    /// A switch that `control` flips, sliding to where `on` says.
    fn switch_of(
        &mut self,
        control: Control,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let on = f32::from(u8::from(on));
        let spring = { self.switches.entry(control.clone()) }
            .or_insert_with(|| Spring::new(theme.motion.spatial_fast, on));
        if spring.target() != on {
            spring.animate_to(on);
        }
        let travel = spring.value(window);
        let state = self
            .interactions
            .entry(control.clone())
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let action = control.clone();
        let id = SharedString::from(format!("{control:?}"));
        let switch = switch(&theme, id, travel, state)
            .keyboard_stop(&self.stops.of(control.clone(), cx), window, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.act(&action, cx)));
        Interaction::track(switch, cx, move |this: &mut Self| {
            this.interactions.get_mut(&control)
        })
        .into_any_element()
    }

    /// The cards of the settings of `section`: those that follow each
    /// other with the same card stand on one. A setting of a widget the
    /// layout lacks is left out, and a card named as its part is not
    /// titled again.
    fn setting_cards(
        &mut self,
        section: Section,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Card> {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut cards: Vec<(&'static str, usize, gpui::Div)> = Vec::new();
        for (index, setting) in SETTINGS.iter().enumerate() {
            let missing = match setting.target {
                Target::Widget(widget, _) => config.widget(widget).is_none(),
                _ => false,
            };
            if setting.section != section || missing {
                continue;
            }
            if cards.last().is_none_or(|(name, ..)| *name != setting.card) {
                let titled = setting.card != section.title();
                let title = titled.then(|| heading(&theme, language.say(setting.card)));
                let card = ground(&theme).children(title);
                cards.push((setting.card, usize::from(titled), card));
            }
            let hidden = !setting.shown.now(config);
            let line = (!hidden).then(|| {
                let chooser = self.chooser(index, window, cx);
                line(&theme, language.say(setting.title), chooser)
            });
            let Some((_, weight, card)) = cards.pop() else {
                continue;
            };
            // A hidden setting weighs as a shown one, so that switching what
            // it depends on leaves the cards in their columns.
            let tall = matches!(setting.kind, Kind::Grid(_));
            let weight =
                weight + usize::from(line.is_some() || hidden) + GRID_LINES * usize::from(tall);
            cards.push((setting.card, weight, card.children(line)));
        }
        let cards = cards.into_iter();
        cards
            .map(|(_, weight, card)| (weight, card.into_any_element()))
            .collect()
    }

    /// The rail: the title, the parts with a mark behind the one shown,
    /// and at its end the buttons that start Tessera again and close it.
    fn rail(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mark = self.mark.value(window);
        let mut parts = Vec::new();
        for section in Section::ALL {
            parts.push(self.rail_item(
                Control::Section(section),
                section.glyph(),
                language.say(section.title()),
                section == self.section,
                window,
                cx,
            ));
        }
        let restart = self.rail_item(
            Control::Restart,
            ICON_RESTART,
            language.say("Restart Tessera"),
            false,
            window,
            cx,
        );
        let quit = self.rail_item(
            Control::Quit,
            ICON_QUIT,
            language.say("Quit Tessera"),
            false,
            window,
            cx,
        );
        div()
            .flex_none()
            .w(RAIL_WIDTH)
            .flex()
            .flex_col()
            .gap(theme.spacing.medium)
            .child(
                div()
                    .px(theme.spacing.small)
                    .text_size(TITLE_SIZE)
                    .font_weight(STRONG)
                    .child(language.say("Settings")),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(RAIL_GAP)
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .right(px(0.))
                            .top((RAIL_ITEM + RAIL_GAP) * mark)
                            .h(RAIL_ITEM)
                            .rounded(theme.shape.full)
                            .bg(theme.colors.secondary_container),
                    )
                    .children(parts),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(RAIL_GAP)
                    .child(restart)
                    .child(quit),
            )
            .into_any_element()
    }

    /// A line of the rail: an icon and a text.
    fn rail_item(
        &mut self,
        control: Control,
        glyph: &'static str,
        text: &'static str,
        chosen: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let state = self
            .interactions
            .entry(control.clone())
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let color = if chosen {
            theme.colors.primary
        } else {
            theme.colors.on_surface_variant
        };
        let layer = crate::ui::layer_share(state);
        let action = control.clone();
        let item = div()
            .id(SharedString::from(format!("{control:?}")))
            .relative()
            .h(RAIL_ITEM)
            .px(theme.spacing.medium)
            .flex()
            .items_center()
            .gap(theme.spacing.small + theme.spacing.tiny)
            .rounded(theme.shape.full)
            // The mark behind the part shown is seen through it.
            .bg(theme.colors.on_surface.opacity(layer.clamp(0., 1.)))
            .text_color(color)
            .child(icon(&theme, glyph))
            .child(text)
            .keyboard_stop(&self.stops.of(control.clone(), cx), window, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.act(&action, cx)));
        Interaction::track(item, cx, move |this: &mut Self| {
            this.interactions.get_mut(&control)
        })
        .into_any_element()
    }

    /// The cards of the part shown: those as wide as the page, and those
    /// that share it.
    fn cards(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, Vec<Card>) {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let section = self.section;
        let mut wide = Vec::new();
        let mut shared = Vec::new();
        match section {
            Section::General => {
                shared.push(self.arrangements(config, window, cx));
                shared.push(self.languages(window, cx));
                // A note, a line of packs and one of those to use, as most
                // often; with none installed, only a button.
                shared.push((4, self.icon_packs_card(config, window, cx)));
                shared.extend(self.links_card(window, cx));
            }
            Section::Startup => wide.push(self.startup(&theme, cx)),
            Section::Bars => wide.extend(self.bar_cards(config, window, cx)),
            Section::Desktop => {
                wide.push(self.desk(window, cx));
                for (index, card) in config.cards.iter().enumerate() {
                    wide.push(self.desk_card(index, card, window, cx));
                }
            }
            // Applications are pinned to the `windows` widget.
            Section::Dock => wide.extend(config.pinned().map(|pins| self.pins(&pins, window, cx))),
            Section::Keys => wide.push(self.keys(&config.keys, window, cx)),
            Section::Themes => {
                wide.push(self.themes(config.theme.as_deref(), window, cx));
                let first = usize::from(self.failure.is_some()) + wide.len();
                wide.extend(self.theme_cards(config, first, window, cx));
            }
            Section::Extensions => {
                let first = usize::from(self.failure.is_some()) + wide.len();
                wide.extend(self.extension_cards(config, first, window, cx));
            }
            Section::Widgets | Section::Tray | Section::Windows => {}
        }
        shared.extend(self.setting_cards(section, config, window, cx));
        // A part that sets only widgets is left empty without them.
        let of_widgets = matches!(section, Section::Widgets | Section::Dock | Section::Tray);
        if of_widgets && wide.is_empty() && shared.is_empty() {
            let lacking = "None of the widgets set here is in the layout.";
            wide.push(note(&theme, language.say(lacking)).into_any_element());
        }
        (wide, shared)
    }
}

impl Settings {
    /// The card of the programs that start with the session, untitled as
    /// the part it is alone in says what it is; the list is made, and
    /// read, when the part is first shown.
    fn startup(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let list = { self.startup.clone() }.unwrap_or_else(|| super::startup::list(cx));
        self.startup = Some(list.clone());
        ground(theme).child(list).into_any_element()
    }
}

/// How many lines more than one a grid of places takes.
const GRID_LINES: usize = 2;

/// How wide the value of a stepper is: as wide as the widest of `shows`,
/// what it can show, and no narrower than `least`, so that its buttons
/// stay where they are as it counts.
fn stepper_room(shows: &[SharedString], least: Pixels, theme: &Theme, window: &Window) -> Pixels {
    let typography = theme.typography;
    { shows.iter() }
        .map(|text| text_width(text, typography.family, typography.label_size, window))
        .fold(least, Pixels::max)
        .ceil()
}

/// A card: a rounded field with the title of what it holds.
fn card(theme: &Theme, title: impl Into<SharedString>) -> gpui::Div {
    ground(theme).child(heading(theme, title))
}

/// The rounded field of a card, without a title.
fn ground(theme: &Theme) -> gpui::Div {
    div()
        .p(theme.spacing.medium)
        .flex()
        .flex_col()
        .gap(theme.spacing.small + theme.spacing.tiny)
        .rounded(theme.card_radius())
        .bg(theme.colors.surface_container_high)
}

/// The title of a part of the settings.
fn heading(theme: &Theme, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .font_weight(STRONG)
        .text_color(theme.colors.on_surface)
        .child(text.into())
}

/// A remark in the quieter color.
fn note(theme: &Theme, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(theme.typography.label_medium())
        .text_color(theme.colors.on_surface_variant)
        .child(text.into())
}

/// A row of chips that continues on the next line.
fn wrap(theme: &Theme) -> gpui::Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme.spacing.tiny + theme.spacing.tiny)
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let rail = self.rail(window, cx);
        let arrival = self.arrival.value(window);
        // A card comes up into its place, each a little after the one before.
        let arriving = move |index: usize, count: usize, card: AnyElement| {
            let along = staggered(arrival, index, count);
            div()
                .relative()
                .top(px(CARD_RISE * (1. - along)))
                .opacity(along.clamp(0., 1.))
                .child(card)
        };
        let mut page = div()
            .id(SharedString::from(format!("{:?}", self.section)))
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.declared.scroll)
            .flex()
            .flex_col()
            .gap(theme.spacing.medium)
            .children(self.failure.clone().map(|failure| note(&theme, failure)));
        if let Some(config) = self.config.clone() {
            let (wide, shared) = self.cards(&config, window, cx);
            let count = wide.len() + shared.len() + 1;
            let before = wide.len();
            let columned = !shared.is_empty();
            let wide = wide.into_iter().enumerate();
            page = page.children(wide.map(|(index, card)| arriving(index, count, card)));
            if columned {
                let columns = masonry(shared).map(|column| {
                    let cards = column.into_iter();
                    let cards = cards.map(|(index, card)| arriving(before + index, count, card));
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(theme.spacing.medium)
                        .children(cards)
                });
                page = page.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(theme.spacing.medium)
                        .children(columns),
                );
            }
            // The marketplace follows the cards, in the one scroll of the
            // page.
            if let Some(market) = self.markets.get(&self.section).cloned() {
                let place = usize::from(self.failure.is_some()) + before + usize::from(columned);
                self.seek(MARKETPLACE_WIDGET, place);
                page = page.child(arriving(count - 1, count, market.into_any_element()));
            }
        }
        if self._focus_lost.is_none() {
            let lost = cx.on_focus_lost(window, |this, window, _| window.focus(&this.focus));
            self._focus_lost = Some(lost);
            let left = cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() && this.stop_recording() {
                    cx.notify();
                }
            });
            self._left = Some(left);
            // Where the settings are a card of the desktop, the desktop
            // keeps the keyboard.
            if window.focused(cx).is_none() {
                window.focus(&self.focus);
            }
        }
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if Pick::of(event) == Some(Pick::Leave) && this.unfolded.take().is_some() {
                    cx.stop_propagation();
                    cx.notify();
                } else if focus::tab(event, Some(&this.declared.scroll), window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_any_mouse_down(|_, window, cx| focus::pointer_pressed(window, cx))
            .flex_1()
            .min_h(px(0.))
            .flex()
            .gap(theme.spacing.medium)
            .child(rail)
            .child(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widget_is_called_by_what_it_shows_or_by_its_label_or_its_extension() {
        let translated = [("en", "Clicks"), ("ru", "Нажатия")];
        let translated = translated.map(|(code, text)| (code.to_owned(), text.to_owned()));
        let labels = HashMap::from([(
            "counter.clicks".to_owned(),
            Label::Translated(translated.into()),
        )]);
        assert_eq!(widget_name("cpu", &labels, Language::English), "Processor");
        assert_eq!(widget_name("cpu", &labels, Language::Russian), "Процессор");
        assert_eq!(
            widget_name("counter.clicks", &labels, Language::Russian),
            "Нажатия"
        );
        assert_eq!(
            widget_name("home.air", &labels, Language::Russian),
            "home \u{b7} air"
        );
        assert_eq!(
            widget_name("unheard-of", &labels, Language::English),
            "unheard-of"
        );
        for (_, label) in WIDGET_LABELS {
            let russian = Language::Russian.say(label);
            assert!(russian != *label || label.is_ascii() && label.len() <= 9);
        }
    }

    #[test]
    fn a_pinned_application_is_called_by_its_program_or_its_file_or_its_name() {
        let named = PathBuf::from("C:/Program Files/WindowsApps/wt.exe");
        let names = HashMap::from([(named, Some(SharedString::new("Terminal")))]);
        assert_eq!(
            pin_title("C:/Program Files/WindowsApps/wt.exe", &names),
            "Terminal"
        );
        assert_eq!(
            pin_title("C:/Windows/System32/charmap.exe", &names),
            "charmap"
        );
        assert_eq!(pin_title("Command Prompt", &names), "Command Prompt");
        assert_eq!(pin_title("notes.v2", &names), "notes.v2");
    }

    #[test]
    fn the_shell_and_the_helpers_of_other_programs_are_not_offered_to_pin() {
        assert!(serves_another(Path::new(r"C:\Windows\explorer.exe")));
        let steam = r"C:\Program Files (x86)\Steam\bin\cef\cef.win7x64\steamwebhelper.exe";
        assert!(serves_another(Path::new(steam)));
        let frame = r"C:\Windows\System32\ApplicationFrameHost.exe";
        assert!(serves_another(Path::new(frame)));
        assert!(!serves_another(Path::new(
            r"C:\Windows\System32\SnippingTool.exe"
        )));
    }

    #[test]
    fn a_pattern_of_a_moment_is_shown_as_it_writes_in_the_language() {
        let pattern = Answer::Text("%a, %-d %b  %H:%M");
        assert_eq!(
            moment_shown(pattern, Language::English),
            "Sat, 21 Nov  14:05"
        );
        assert_eq!(
            moment_shown(pattern, Language::Russian),
            "Сб, 21 ноя  14:05"
        );
        assert_eq!(
            moment_shown(Answer::Unset, Language::Russian),
            "По умолчанию"
        );
    }

    #[test]
    fn cards_go_where_less_stands() {
        let [left, right] = masonry(vec![(4, 'a'), (2, 'b'), (2, 'c'), (1, 'd'), (3, 'e')]);
        assert_eq!(left, [(0, 'a'), (3, 'd')]);
        assert_eq!(right, [(1, 'b'), (2, 'c'), (4, 'e')]);
    }

    #[test]
    fn a_number_leaves_the_file_a_step_under_its_least() {
        let count = Kind::Count {
            min: 2,
            max: 4,
            step: 1,
            start: 3,
            unset: "Off",
        };
        assert!(count.stepped(None, true) == Some(Answer::Number(3)));
        assert!(count.stepped(Some(4), true) == Some(Answer::Number(4)));
        assert!(count.stepped(Some(3), false) == Some(Answer::Number(2)));
        assert!(count.stepped(Some(2), false) == Some(Answer::Unset));
        assert!(count.stepped(None, false) == Some(Answer::Unset));
    }

    #[test]
    fn a_switch_is_on_by_what_the_file_holds() {
        let (shown, hidden) = (Answer::Unset, Answer::Flag(false));
        assert!(Kind::is_on(shown, hidden, None));
        assert!(Kind::is_on(shown, hidden, Some(&"left".into())));
        assert!(!Kind::is_on(shown, hidden, Some(&false.into())));
        let (tiled, left_alone) = (Answer::Flag(true), Answer::Unset);
        assert!(!Kind::is_on(tiled, left_alone, None));
        assert!(!Kind::is_on(tiled, left_alone, Some(&false.into())));
        assert!(Kind::is_on(tiled, left_alone, Some(&true.into())));
    }

    #[test]
    fn a_widget_is_offered_the_choices_of_its_settings() {
        let chosen = |text: &str| {
            let config: Config = toml::from_str(text).unwrap();
            let choices = widget_choices("network", &config, Language::English);
            let [choice] = choices.as_slice() else {
                panic!("the network has {} choices", choices.len());
            };
            assert_eq!(choice.key, "show");
            { choice.answers.iter() }
                .map(|answer| (answer.label.to_string(), answer.chosen))
                .collect::<Vec<_>>()
        };
        let bar =
            |widget: &str| format!("[[surface]]\nedge = \"top\"\nthickness = 48\nend = [{widget}]");
        let answers = |name, icon| vec![("Name".to_owned(), name), ("Icon".to_owned(), icon)];
        assert_eq!(chosen(&bar("\"network\"")), answers(true, false));
        assert_eq!(
            chosen(&bar("{ widget = \"network\", show = \"icon\" }")),
            answers(false, true)
        );
        // A number is stepped in the settings alone.
        let config: Config = toml::from_str(&bar("\"tray\"")).unwrap();
        assert!(widget_choices("tray", &config, Language::English).is_empty());
    }

    #[test]
    fn every_setting_stands_on_one_card() {
        for (index, setting) in SETTINGS.iter().enumerate() {
            let card = (setting.section, setting.card);
            let before = &SETTINGS[..index];
            let last = before.last().map(|last| (last.section, last.card));
            let earlier = before
                .iter()
                .any(|other| (other.section, other.card) == card);
            assert!(
                !earlier || last == Some(card),
                "`{}` is split",
                setting.card
            );
        }
    }

    #[test]
    fn a_setting_is_shown_while_what_it_depends_on_is_on() {
        let shown = |title: &str, text: &str| {
            let setting = SETTINGS.iter().find(|setting| setting.title == title);
            let config: Config = toml::from_str(text).unwrap();
            setting.unwrap().shown.now(&config)
        };
        assert!(shown("Tile windows", ""));
        assert!(!shown("Gap", ""));
        assert!(!shown("Gap", "[tiling]\nenabled = false"));
        assert!(shown("Gap", "[tiling]\nenabled = true"));
        assert!(!shown("Keys with a digit", ""));
        assert!(shown("Keys with a digit", "[workspaces]\nown = 3"));
        assert!(!shown("Keys with a digit", "[workspaces]\nown = 0"));
        assert!(!shown("Where flyouts appear", "[flyout]\nvolume = false"));
        assert!(shown("Where flyouts appear", "[flyout]\nlocks = true"));
    }

    #[test]
    fn a_card_keeps_a_setting_that_is_always_shown() {
        for setting in SETTINGS {
            let card = (setting.section, setting.card);
            let kept = SETTINGS.iter().any(|other| {
                (other.section, other.card) == card && matches!(other.shown, Shown::Always)
            });
            assert!(kept, "`{}` can be left empty", setting.card);
        }
    }

    #[test]
    fn paths_are_written_with_forward_slashes() {
        assert_eq!(plain(Path::new(r"C:\Apps\app.exe")), "C:/Apps/app.exe");
    }
}
