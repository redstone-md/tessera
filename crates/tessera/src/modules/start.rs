// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The parts of a Start menu besides the search: the pinned applications,
//! what is recommended (start/recommended.rs) and the buttons that end
//! the session. Widgets: `apps`, `recommended`, `power`.
//!
//! A right click on a pinned application opens its menu (start/menu.rs),
//! the one the rows of the launcher have too.

mod fold;
mod listing;
mod menu;
mod recommended;

use std::collections::HashMap;
use std::time::Duration;

use gpui::{
    AnyElement, AnyView, App, AppContext, AsyncApp, Context, Entity, Global, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Render, SharedString,
    StatefulInteractiveElement, Styled, WeakEntity, Window, div, img, prelude::FluentBuilder, px,
    relative,
};

use crate::config::edit::ConfigFile;
use crate::files::Files;
use crate::i18n::Language;
use crate::icons::AppIcons;
use crate::module::{Module, WidgetContext, WidgetRegistry};
use crate::modules::user::account_pill;
use crate::motion::{Interaction, Spring};
use crate::platform::{PowerAction, PowerChoices, Shortcut};
use crate::popup::Popups;
use crate::runners::{History, app_key};
use crate::shell::Shell;
use crate::theme::Theme;
use crate::ui::{STRONG, absent, icon, state_layer, state_layer_of};

use fold::{FOLD_TRAVEL, Fold};
pub use listing::{Listing, StartConfig, menu_folders};
pub use menu::{AppMenu, ItemKind, MenuSlot, Remover};

/// How many pinned applications a row holds unless the layout says.
const DEFAULT_COLUMNS: usize = 5;

/// How many tiles stand in a row of Home of the launcher, and how many
/// rows of applications started often.
const HOME_COLUMNS: usize = 6;
const HOME_ROWS: usize = 2;

/// The side of the icon of a pinned application.
const TILE_ICON: Pixels = px(36.);

/// How far below its place a tile starts when it appears.
const TILE_TRAVEL: f32 = 12.;

/// The part of the appearing that the last tile waits before it starts.
const STAGGER: f32 = 0.5;

/// The side of a power button, and the most its question adds to it.
const POWER_BUTTON: Pixels = px(40.);
const QUESTION_WIDTH: Pixels = px(160.);

/// How long a button waits for the click that confirms it.
const CONFIRMATION: Duration = Duration::from_secs(4);

pub struct StartModule;

impl Module for StartModule {
    fn name(&self) -> &'static str {
        "start"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("apps", |context, cx| {
            let pinned = context.texts("pinned").unwrap_or_default();
            let columns = columns_of(context, DEFAULT_COLUMNS);
            let pins = Pins::shared(cx);
            pins.update(cx, |pins, cx| pins.show(pinned, cx));
            cx.new(|cx| Apps::new(pins, columns, None, cx)).into()
        })?;
        widgets.register_panel("recommended", |context, cx| {
            recommended::Recommended::view(context, cx).into()
        })?;
        widgets.register_panel("power", |context, cx| {
            let named = context.texts("actions");
            let mut actions: Vec<PowerAction> = match named {
                Some(names) => names.iter().filter_map(|name| action_named(name)).collect(),
                // Hibernation is switched off on many machines, so it is
                // offered only where a layout asks for it.
                None => ACTIONS
                    .iter()
                    .map(|&(action, ..)| action)
                    .filter(|&action| !OFFERED_WHEN_ASKED.contains(&action))
                    .collect(),
            };
            if context.flag("updates").unwrap_or(true) {
                actions = with_updates(&actions);
            }
            let account = (context.flag("account") == Some(true)).then(|| account_pill(cx));
            let folded = context.flag("folded") == Some(true);
            cx.new(|cx| Power::new(actions, account, folded, cx)).into()
        })
    }
}

/// How many tiles the layout has in a row, or else `default`.
fn columns_of(context: &WidgetContext, default: usize) -> usize {
    { context.number("columns") }.map_or(default, |columns| (columns as usize).clamp(1, 12))
}

/// What Home of the launcher holds: what is pinned with what is started
/// often under it, and what is recommended.
pub fn home(context: &WidgetContext, cx: &mut App) -> Vec<AnyView> {
    let columns = columns_of(context, HOME_COLUMNS);
    let pins = Pins::shared(cx);
    let apps = cx.new(|cx| Apps::new(pins, columns, Some(HOME_ROWS * columns), cx));
    // The columns the layout names are those of the tiles.
    let mut entries = context.clone();
    entries.options.remove("columns");
    let recommended = recommended::Recommended::view(&entries, cx);
    vec![apps.into(), recommended.into()]
}

/// `pinned` with `name` taken out if it is there, whatever its case, and
/// appended if it is not.
fn toggled(pinned: &[String], name: &str) -> Vec<String> {
    let same = |pin: &String| pin.to_lowercase() == name.to_lowercase();
    if pinned.iter().any(same) {
        pinned.iter().filter(|pin| !same(pin)).cloned().collect()
    } else {
        let mut pinned = pinned.to_vec();
        pinned.push(name.to_owned());
        pinned
    }
}

/// The applications pinned to the Start menu, by the name of their
/// shortcut. Shared by the `apps` widget and the search, which pins.
pub struct Pins {
    names: Vec<String>,
    /// Whether an `apps` widget has shown them, so that pinning has an
    /// effect to see.
    shown: bool,
}

struct SharedPins(Entity<Pins>);

impl Global for SharedPins {}

impl Pins {
    /// The one instance, created when the first widget asks for it.
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<SharedPins>() {
            return shared.0.clone();
        }
        let pins = cx.new(|_| Self {
            names: Vec::new(),
            shown: false,
        });
        cx.set_global(SharedPins(pins.clone()));
        pins
    }

    /// Whether pinning shows anywhere.
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// The names of the pinned applications, in their order.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn holds(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.names.iter().any(|pin| pin.to_lowercase() == name)
    }

    /// Takes over what a launcher says is pinned, `pinned`. One with
    /// `tabs` shows the pins itself, so they can be changed there even
    /// where none is named.
    pub fn of_launcher(pinned: Option<Vec<String>>, tabs: bool, cx: &mut App) {
        if pinned.is_none() && !tabs {
            return;
        }
        Self::shared(cx).update(cx, |pins, cx| match pinned {
            Some(pinned) => pins.show(pinned, cx),
            None => pins.shown = true,
        });
    }

    /// Takes over what the layout pins.
    fn show(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        self.names = names;
        self.shown = true;
        cx.notify();
    }

    /// Pins the application `name`, or unpins it if it is pinned, in the
    /// configuration file as well.
    pub fn toggle(&mut self, name: &str, cx: &mut Context<Self>) {
        let names = toggled(&self.names, name);
        let written = ConfigFile::change(|file| {
            if !file.set_start_pinned(&names) {
                return Err("no popup holds an `apps` or a `launcher` widget to pin to".to_owned());
            }
            Ok(())
        });
        match written {
            Ok(()) => {
                self.names = names;
                cx.defer(Shell::config_changed);
            }
            Err(error) => {
                report!("{error}");
                self.shown = false;
            }
        }
        cx.notify();
    }
}

/// The pinned applications as a grid of icons with names.
struct Apps {
    pins: Entity<Pins>,
    shortcuts: Vec<Shortcut>,
    columns: usize,
    /// How many of the applications started often stand under the pinned
    /// ones, in a grid of their own; both are titled then.
    often: Option<usize>,
    /// 0 when the grid is created, 1 once every tile is in place.
    appear: Spring,
    /// Pointer feedback of the tiles, by the name they stand for.
    interactions: HashMap<String, Interaction>,
    /// The menu of a tile, while it is open.
    menu: MenuSlot,
}

impl Apps {
    fn new(
        pins: Entity<Pins>,
        columns: usize,
        often: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&pins, |_, _, cx| cx.notify()).detach();
        cx.observe_global::<Listing>(|_, cx| cx.notify()).detach();
        let (shortcuts, newer) = Shortcut::start_menu_at_once();
        if let Some(newer) = newer {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let Ok(shortcuts) = newer.recv().await else {
                    return;
                };
                this.update(cx, |this, cx| {
                    this.shortcuts = shortcuts;
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        let mut appear = Spring::new(cx.global::<Theme>().motion.spatial, 0.);
        appear.animate_to(1.);
        Self {
            pins,
            shortcuts,
            columns,
            often,
            appear,
            interactions: HashMap::new(),
            menu: MenuSlot::default(),
        }
    }

    fn shortcut(&self, name: &str) -> Option<&Shortcut> {
        let name = name.to_lowercase();
        let named = |shortcut: &&Shortcut| shortcut.name.to_lowercase() == name;
        self.shortcuts.iter().find(named)
    }

    /// The title and the names of what stands under the pins: the
    /// applications started most often from Tessera, or, until any was,
    /// the first ones by name; at most `count`, without those `pinned`.
    fn unpinned(&self, count: usize, pinned: &[String], cx: &App) -> (&'static str, Vec<String>) {
        let history = cx.try_global::<History>();
        let listing = Listing::of(cx);
        let ranked = { self.shortcuts.iter() }
            .filter(|shortcut| {
                listing.lists(shortcut)
                    && !{ pinned.iter() }.any(|pin| pin.eq_ignore_ascii_case(&shortcut.name))
            })
            .map(|shortcut| {
                let boost = history.map_or(0, |history| history.boost(&app_key(&shortcut.name)));
                (shortcut.name.clone(), boost)
            });
        let (often, names) = often_first(ranked.collect(), count);
        (if often { "Often used" } else { "Applications" }, names)
    }

    fn tile(
        &mut self,
        index: usize,
        count: usize,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let state = self
            .interactions
            .entry(name.to_owned())
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        // Later tiles start later, and all have arrived at 1.
        let wait = STAGGER * index as f32 / count.max(1) as f32;
        let arrived = ((self.appear.value(window) - wait) / (1. - STAGGER)).clamp(0., 1.);
        let shortcut = self.shortcut(name).cloned();
        let image = shortcut
            .as_ref()
            .and_then(|shortcut| cx.global::<AppIcons>().of_shortcut(shortcut));
        let image = match image {
            Some(image) => img(image).size(TILE_ICON).flex_none().into_any_element(),
            None => div()
                .size(TILE_ICON)
                .flex_none()
                .rounded(theme.shape.small)
                .bg(theme.colors.outline)
                .into_any_element(),
        };
        let (found, unpinned, tracked) = (shortcut.is_some(), name.to_owned(), name.to_owned());
        let tile = div()
            .id(("pinned-app", index))
            .w(relative(1. / self.columns as f32))
            .relative()
            .top(px(TILE_TRAVEL * (1. - arrived)))
            .opacity(arrived)
            .py(theme.spacing.small)
            .px(theme.spacing.tiny)
            .flex()
            .flex_col()
            .items_center()
            .gap(theme.spacing.tiny)
            .rounded(theme.shape.medium)
            .bg(state_layer(&theme, theme.colors.surface_container, state))
            // A pin whose shortcut is gone is shown, but dimmed.
            .text_color(if found {
                theme.colors.on_surface
            } else {
                theme.colors.outline
            })
            .child(image)
            .child(
                // A long name takes a second line and is cut after it.
                div()
                    .w_full()
                    .text_center()
                    .overflow_hidden()
                    .line_clamp(2)
                    .child(SharedString::new(name)),
            )
            .on_click(cx.listener(move |_, _, _, cx| {
                if let Some(shortcut) = &shortcut {
                    History::chose(&app_key(&shortcut.name), cx);
                    Files::launch(shortcut, cx);
                    cx.defer(Popups::close);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    // A pin whose shortcut is gone has nothing but itself
                    // to take away.
                    let Some(shortcut) = this.shortcut(&unpinned).cloned() else {
                        this.interactions.remove(&unpinned);
                        this.pins.update(cx, |pins, cx| pins.toggle(&unpinned, cx));
                        return;
                    };
                    let make =
                        |cx: &mut Context<AppMenu>| AppMenu::new(shortcut, ItemKind::App, None, cx);
                    this.menu
                        .open(event.position, make, |this: &mut Self| &mut this.menu, cx);
                }),
            );
        Interaction::track(tile, cx, move |this: &mut Self| {
            this.interactions.get_mut(&tracked)
        })
        .into_any_element()
    }
}

impl Render for Apps {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pinned = self.pins.read(cx).names.clone();
        let under = self.often.map(|count| self.unpinned(count, &pinned, cx));
        let (title, others) = under.unwrap_or_default();
        let count = pinned.len() + others.len();
        if count == 0 {
            return absent();
        }
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let mut index = 0;
        let mut groups = Vec::new();
        for (title, names) in [("Pinned", pinned), (title, others)] {
            if names.is_empty() {
                continue;
            }
            let mut tiles = Vec::new();
            for name in &names {
                tiles.push(self.tile(index, count, name, window, cx));
                index += 1;
            }
            let title = self
                .often
                .map(|_| div().font_weight(STRONG).child(language.say(title)));
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.small)
                    .children(title)
                    .child(div().flex().flex_wrap().children(tiles)),
            );
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(theme.spacing.medium)
            .children(groups)
            .children(self.menu.render())
    }
}

/// The names of `apps`, each with how often it was started, that were
/// started most often, at most `count`, and `true`; where none was, the
/// first ones and `false`.
fn often_first(mut apps: Vec<(String, u16)>, count: usize) -> (bool, Vec<String>) {
    let often = apps.iter().any(|&(_, boost)| boost > 0);
    if often {
        apps.retain(|&(_, boost)| boost > 0);
        apps.sort_by_key(|&(_, boost)| std::cmp::Reverse(boost));
    }
    let names = apps.into_iter().take(count).map(|(name, _)| name);
    (often, names.collect())
}

/// The actions in the order their buttons stand, each with the name a
/// layout calls it by, its icon and what it asks before it acts.
const ACTIONS: [(PowerAction, &str, &str, &str); 9] = [
    (PowerAction::Lock, "lock", "\u{e72e}", ""),
    (PowerAction::SwitchUser, "switch-user", "\u{e748}", ""),
    (PowerAction::Sleep, "sleep", "\u{e708}", "Sleep?"),
    (
        PowerAction::Hibernate,
        "hibernate",
        "\u{e74e}",
        "Hibernate?",
    ),
    (PowerAction::SignOut, "sign-out", "\u{f3b1}", "Sign out?"),
    (
        PowerAction::UpdateRestart,
        "update-restart",
        "\u{e895}",
        "Update, restart?",
    ),
    (PowerAction::Restart, "restart", "\u{e777}", "Restart?"),
    (
        PowerAction::UpdateShutDown,
        "update-shut-down",
        "\u{e895}",
        "Update, shut down?",
    ),
    (PowerAction::ShutDown, "shut-down", "\u{e7e8}", "Shut down?"),
];

/// The actions offered only where a layout names them: hibernation is
/// switched off on many machines, switching the user is rarely wanted
/// from a bar, and the two that install updates come by themselves next
/// to restarting and shutting down while updates wait.
const OFFERED_WHEN_ASKED: [PowerAction; 4] = [
    PowerAction::Hibernate,
    PowerAction::SwitchUser,
    PowerAction::UpdateRestart,
    PowerAction::UpdateShutDown,
];

/// `actions` with the action that installs updates before restarting or
/// shutting down put before restarting and shutting down, where it is not
/// there already. Whether updates wait is asked when the buttons are
/// shown; until then, and where none wait, those buttons are left out.
fn with_updates(actions: &[PowerAction]) -> Vec<PowerAction> {
    let mut with = Vec::with_capacity(actions.len() + 2);
    for &action in actions {
        let before = match action {
            PowerAction::Restart => Some(PowerAction::UpdateRestart),
            PowerAction::ShutDown => Some(PowerAction::UpdateShutDown),
            _ => None,
        };
        if let Some(before) = before
            && !actions.contains(&before)
        {
            with.push(before);
        }
        with.push(action);
    }
    with
}

fn action_named(name: &str) -> Option<PowerAction> {
    let known = ACTIONS.iter().find(|(_, known, ..)| *known == name);
    if known.is_none() {
        report!("`{name}` is not something the `power` widget does");
    }
    known.map(|&(action, ..)| action)
}

/// What a click on the button of `pressed` leads to while `armed` waits
/// for its confirmation: the action that waits afterwards, and whether
/// `pressed` is carried out. Only locking, which loses nothing, acts at
/// the first click.
fn press(armed: Option<PowerAction>, pressed: PowerAction) -> (Option<PowerAction>, bool) {
    let harmless = matches!(pressed, PowerAction::Lock | PowerAction::SwitchUser);
    if harmless || armed == Some(pressed) {
        (None, true)
    } else {
        (Some(pressed), false)
    }
}

/// A button's pointer feedback, and how far its question has opened.
struct PowerButton {
    interaction: Interaction,
    question: Spring,
}

/// Buttons that lock the session, put the computer to sleep, sign out,
/// restart and shut down.
struct Power {
    actions: Vec<PowerAction>,
    /// Who is signed in, at the other end of the row, where the layout
    /// asks for it.
    account: Option<AnyView>,
    /// The button the others come out of, where the layout folds them.
    fold: Option<Fold>,
    /// What the computer can do, once it has been read; until then only
    /// what needs no asking is shown.
    choices: Option<PowerChoices>,
    /// The action whose button was clicked once and asks to be clicked
    /// again.
    armed: Option<PowerAction>,
    /// Counts the clicks, so that a wait that was overtaken changes nothing.
    clicks: u64,
    buttons: HashMap<PowerAction, PowerButton>,
}

impl Power {
    fn new(
        actions: Vec<PowerAction>,
        account: Option<AnyView>,
        folded: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let asked = actions.iter().any(|&action| {
            matches!(
                action,
                PowerAction::UpdateRestart | PowerAction::UpdateShutDown
            )
        });
        if asked {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let choices = cx
                    .background_executor()
                    .spawn(async { PowerChoices::read() });
                let choices = choices.await;
                this.update(cx, |this, cx| {
                    this.choices = Some(choices);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        Self {
            actions,
            account,
            fold: folded.then(|| Fold::new(&cx.global::<Theme>().motion)),
            choices: None,
            armed: None,
            clicks: 0,
            buttons: HashMap::new(),
        }
    }

    /// Whether the button of `action` stands: one that installs updates
    /// only once it is known that updates wait. A layout that names
    /// sleep or hibernation gets them whatever the computer says.
    fn shows(&self, action: PowerAction) -> bool {
        match action {
            PowerAction::UpdateRestart | PowerAction::UpdateShutDown => {
                self.choices.is_some_and(|choices| choices.offers(action))
            }
            _ => true,
        }
    }

    fn arm(&mut self, armed: Option<PowerAction>, cx: &mut Context<Self>) {
        self.armed = armed;
        for (action, button) in &mut self.buttons {
            let open = Some(*action) == armed;
            button.question.animate_to(if open { 1. } else { 0. });
        }
        cx.notify();
    }

    fn click(&mut self, action: PowerAction, cx: &mut Context<Self>) {
        let (armed, act) = press(self.armed, action);
        self.clicks += 1;
        self.arm(armed, cx);
        if act {
            action.perform();
            cx.defer(Popups::close);
            return;
        }
        let clicks = self.clicks;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(CONFIRMATION).await;
            let forget = |this: &mut Self, cx: &mut Context<Self>| {
                if this.clicks == clicks {
                    this.arm(None, cx);
                }
            };
            this.update(cx, forget).ok();
        })
        .detach();
    }

    fn button(
        &mut self,
        action: PowerAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let (_, name, glyph, question) = ACTIONS
            .into_iter()
            .find(|&(known, ..)| known == action)
            .expect("every action is listed");
        let button = self.buttons.entry(action).or_insert_with(|| PowerButton {
            interaction: Interaction::new(&theme.motion),
            question: Spring::new(theme.motion.spatial_fast, 0.),
        });
        let state = button.interaction.state(window);
        let asked = button.question.value(window);
        let armed = self.armed == Some(action);
        let (base, color) = if armed {
            (theme.colors.primary, theme.colors.on_primary)
        } else {
            (
                theme.colors.surface_container_highest,
                theme.colors.on_surface,
            )
        };
        let element = div()
            .id(name)
            .flex_none()
            .h(POWER_BUTTON)
            .min_w(POWER_BUTTON)
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.control_radius())
            .bg(state_layer_of(base, color, state))
            .text_color(color)
            .child(
                div()
                    .w(POWER_BUTTON)
                    .flex()
                    .justify_center()
                    .child(icon(&theme, glyph)),
            )
            .child(
                div()
                    .max_w(QUESTION_WIDTH * asked.clamp(0., 1.))
                    .opacity(asked.clamp(0., 1.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .pr(theme.spacing.medium)
                            .child(Language::of(cx).say(question)),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.click(action, cx)));
        Interaction::track(element, cx, move |this: &mut Self| {
            let button = this.buttons.get_mut(&action)?;
            Some(&mut button.interaction)
        })
        .into_any_element()
    }
}

impl Render for Power {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let open = { self.fold.as_mut() }.map_or(1., |fold| fold.open.value(window).clamp(0., 1.));
        let mut buttons = Vec::new();
        for action in self.actions.clone() {
            if self.shows(action) {
                buttons.push(self.button(action, window, cx));
            }
        }
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(theme.spacing.small)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .children(self.account.clone()),
            )
            .when(open > 0.01, |row| {
                let buttons = div()
                    .flex()
                    .gap(theme.spacing.small)
                    .opacity(open)
                    .relative()
                    .left(FOLD_TRAVEL * (1. - open))
                    .children(buttons);
                row.child(buttons)
            })
            .children(self.render_fold(&theme, window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinning_appends_and_unpinning_ignores_case() {
        let pinned = ["Paint".to_owned(), "Notepad".to_owned()];
        assert_eq!(
            toggled(&pinned, "Calculator"),
            ["Paint", "Notepad", "Calculator"]
        );
        assert_eq!(toggled(&pinned, "paint"), ["Notepad"]);
        assert_eq!(toggled(&[], "Paint"), ["Paint"]);
    }

    #[test]
    fn what_was_started_often_comes_first_and_alone() {
        let apps = |boosts: [u16; 3]| {
            { ["Edge", "Mail", "Paint"].into_iter().zip(boosts) }
                .map(|(name, boost)| (name.to_owned(), boost))
                .collect::<Vec<_>>()
        };
        let named = |names: [&str; 2]| names.map(str::to_owned).to_vec();
        assert_eq!(
            often_first(apps([5, 0, 90]), 6),
            (true, named(["Paint", "Edge"]))
        );
        assert_eq!(
            often_first(apps([0, 0, 0]), 2),
            (false, named(["Edge", "Mail"]))
        );
    }

    #[test]
    fn only_locking_acts_at_the_first_click() {
        use PowerAction::{Lock, Restart, ShutDown};
        assert_eq!(press(None, Lock), (None, true));
        assert_eq!(press(None, ShutDown), (Some(ShutDown), false));
        assert_eq!(press(Some(ShutDown), ShutDown), (None, true));
        // Another button takes the question over instead of acting.
        assert_eq!(press(Some(ShutDown), Restart), (Some(Restart), false));
        assert_eq!(press(Some(Restart), Lock), (None, true));
    }

    #[test]
    fn the_buttons_that_install_updates_stand_before_restarting_and_shutting_down() {
        use PowerAction::{Lock, Restart, ShutDown, Sleep, UpdateRestart, UpdateShutDown};
        assert_eq!(
            with_updates(&[Lock, Sleep, Restart, ShutDown]),
            [
                Lock,
                Sleep,
                UpdateRestart,
                Restart,
                UpdateShutDown,
                ShutDown
            ]
        );
        assert_eq!(
            with_updates(&[ShutDown, UpdateShutDown]),
            [ShutDown, UpdateShutDown]
        );
        assert_eq!(with_updates(&[Lock]), [Lock]);
    }

    #[test]
    fn switching_the_user_acts_at_the_first_click() {
        assert_eq!(press(None, PowerAction::SwitchUser), (None, true));
    }

    #[test]
    fn a_layout_names_the_actions() {
        assert_eq!(
            action_named("update-restart"),
            Some(PowerAction::UpdateRestart)
        );
        assert_eq!(action_named("switch-user"), Some(PowerAction::SwitchUser));
        assert_eq!(action_named("sign-out"), Some(PowerAction::SignOut));
        assert_eq!(action_named("hibernate"), Some(PowerAction::Hibernate));
        assert_eq!(action_named("explode"), None);
    }
}
