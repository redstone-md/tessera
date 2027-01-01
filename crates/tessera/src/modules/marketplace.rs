// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Offers the extensions, themes, icon packs, wallpapers and tiling
//! layouts of the registries for installing, updating and removing.
//! Widget: `marketplace`, with a tab for each kind it shows. Also the
//! action and the popup `install-resource`, which follow `tessera://`
//! links.

mod card_parts;
mod cards;
mod link;
mod updates;

use std::mem;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::Context as _;
use gpui::{
    AnyElement, App, AppContext, AsyncApp, Context, EventEmitter, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window,
    div, prelude::FluentBuilder,
};

pub use self::updates::Updates;
use crate::actions::Actions;
use crate::config::edit::ConfigFile;
use crate::config::{PopupConfig, PopupPlace, WidgetSpec, config_dir};
use crate::extension::extensions_dir;
use crate::extension::registry::{Catalog, Installed, Kind, Offer, Package, Placement};
use crate::i18n::Language;
use crate::icons::{AppIcons, Icon, image_of_bytes};
use crate::module::{Module, WidgetRegistry};
use crate::modules::Settings;
use crate::motion::{Interaction, InteractionState, Spring};
use crate::shell::Shell;
use crate::theme::Theme;
use crate::ui::{one_line, state_layer};

/// How many pixels a picture is decoded to at most on its longer side.
const PICTURE_SIZE: u32 = 640;

/// The most columns the offers stand in.
const COLUMNS_LIMIT: f64 = 4.;

/// How much of the button that reads the registries shows while they are
/// read.
const READING: f32 = 0.5;

/// The option that says what is offered: a kind, a list of kinds, or
/// nothing for every kind.
const SHOW_OPTION: &str = "show";

/// The option that says in how many columns.
const COLUMNS_OPTION: &str = "columns";

/// The size of the popup that follows a link.
const LINK_POPUP_SIZE: (f32, f32) = (420., 320.);

/// The name of the popup that shows every kind the registries offer.
const POPUP: &str = "marketplace";

/// Its size.
const POPUP_SIZE: (f32, f32) = (720., 560.);

pub struct MarketplaceModule {
    /// Where the registries to read are.
    pub registries: Vec<String>,
}

impl Module for MarketplaceModule {
    fn name(&self) -> &'static str {
        "marketplace"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        let registries = self.registries.clone();
        widgets.fill("marketplace");
        widgets.register_panel("marketplace", move |context, cx| {
            // The registries of the layout in use are those the shell reads.
            Updates::configure(registries.clone(), cx);
            let kinds = kinds_shown(context.options.get(SHOW_OPTION));
            let columns = context.number(COLUMNS_OPTION).unwrap_or(1.);
            let columns = columns.clamp(1., COLUMNS_LIMIT) as usize;
            cx.new(|cx| Marketplace::new(kinds, columns, cx)).into()
        })?;
        widgets.register_panel(link::NAME, |_, cx| cx.new(link::InstallPrompt::new).into())?;
        widgets.register_popup(centered(link::NAME, link::NAME, LINK_POPUP_SIZE))?;
        // The settings show the extensions and the themes; every kind,
        // with its updates, is shown here.
        widgets.register_popup(centered(POPUP, "marketplace", POPUP_SIZE))
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        actions.register(link::NAME, link::action())
    }
}

/// A popup in the middle of the display holding the widget `widget`
/// alone, without options.
fn centered(name: &str, widget: &str, (width, height): (f32, f32)) -> PopupConfig {
    PopupConfig {
        name: name.to_owned(),
        place: PopupPlace::Center,
        width,
        height,
        content: vec![WidgetSpec {
            widget: widget.to_owned(),
            popup: None,
            options: toml::Table::new(),
        }],
        side: Vec::new(),
    }
}

/// The kinds the option `show` names, in the order of the tabs; every
/// kind where it names none. A name that is no kind is reported.
fn kinds_shown(option: Option<&toml::Value>) -> Vec<Kind> {
    let names: Vec<&str> = match option {
        None => return Kind::ALL.to_vec(),
        Some(toml::Value::String(name)) => vec![name.as_str()],
        Some(toml::Value::Array(names)) => names.iter().filter_map(toml::Value::as_str).collect(),
        Some(other) => {
            report!("the marketplace's `show` is a kind or a list of kinds, not `{other}`");
            return Kind::ALL.to_vec();
        }
    };
    let mut kinds = Vec::new();
    for name in names {
        match Kind::named(name) {
            Some(kind) if !kinds.contains(&kind) => kinds.push(kind),
            Some(_) => {}
            None => report!(
                "the marketplace shows \"extensions\", \"themes\", \"icon-packs\", \"wallpapers\" or \"tiling-layouts\", not `{name}`"
            ),
        }
    }
    if kinds.is_empty() {
        kinds.push(Kind::Extension);
    }
    kinds
}

/// Where what is of `kind` is installed: the extensions directory, or
/// the directory of the configuration named after the kind.
fn directory(kind: Kind) -> Option<PathBuf> {
    match kind {
        Kind::Extension => extensions_dir(),
        _ => config_dir().map(|directory| directory.join(kind.name())),
    }
}

/// Whether the theme `name` is the base theme or stacked over it.
fn theme_in_use(name: &str, cx: &App) -> bool {
    let config = Shell::config(cx);
    config.theme.as_deref() == Some(name) || config.theme_layers.iter().any(|layer| layer == name)
}

/// What of `kind` is installed now.
fn installed(kind: Kind) -> Vec<Installed> {
    directory(kind).map_or_else(Vec::new, |directory| Installed::of(kind, &directory))
}

/// What installing an offer of `kind` that is not an extension does, as
/// the question before it.
fn kind_question(kind: Kind) -> &'static str {
    match kind {
        Kind::Theme => "A theme changes how Tessera looks and nothing else.",
        Kind::IconPack => "An icon pack changes the pictures of icons and nothing else.",
        Kind::Wallpaper => "A wallpaper is a picture and changes nothing else.",
        Kind::TilingLayout | Kind::Extension => {
            "A tiling layout says where windows go and nothing else."
        }
    }
}

/// What removing something of `kind` does, as the question before it.
fn leave_question(kind: Kind) -> &'static str {
    match kind {
        Kind::Extension => "Deletes the extension and what it remembered.",
        Kind::Theme => "Deletes the theme file.",
        Kind::IconPack => "Deletes the icon pack.",
        Kind::Wallpaper => "Deletes the picture.",
        Kind::TilingLayout => "Deletes the layout file.",
    }
}

/// What the marketplace says when the registries offer nothing of `kind`.
fn nothing_offered(kind: Kind) -> &'static str {
    match kind {
        Kind::Extension => "The registries offer no extensions",
        Kind::Theme => "The registries offer no themes",
        Kind::IconPack => "The registries offer no icon packs",
        Kind::Wallpaper => "The registries offer no wallpapers",
        Kind::TilingLayout => "The registries offer no tiling layouts",
    }
}

/// Changes the configuration file with `change` and has the shell apply
/// it once the update under way is over.
fn change_config(cx: &mut App, change: impl FnOnce(&mut ConfigFile) -> bool) -> Result<(), String> {
    ConfigFile::change(|file| {
        if !change(file) {
            return Err("the configuration has no place for it".to_owned());
        }
        Ok(())
    })?;
    cx.defer(Shell::config_changed);
    Ok(())
}

/// Puts the icon pack `id` first among those in use, or with `on` false
/// takes it out of them.
fn use_pack(id: &str, on: bool, cx: &mut App) -> Result<(), String> {
    let mut packs = cx.global::<AppIcons>().packs().ids().to_vec();
    packs.retain(|known| known != id);
    if on {
        packs.insert(0, id.to_owned());
    }
    change_config(cx, |file| {
        file.set_icon_packs(&packs);
        true
    })
}

/// Shows the picture `file` as the wallpaper.
fn apply_wallpaper(file: &Path, cx: &mut App) -> Result<(), String> {
    change_config(cx, |file_of_config| file_of_config.apply_wallpaper(file))
}

/// Puts `widget` where `place` says.
fn place_widget(widget: &str, place: &Placement, cx: &mut App) -> Result<(), String> {
    let slot = place.slot().ok_or("the place names no part of a surface")?;
    change_config(cx, |file| file.place_widget(place.in_dock(), slot, widget))
}

/// What can be done right after an install, with one more click.
#[derive(Clone, Debug)]
enum Placing {
    /// Use the icon pack.
    Pack(String),
    /// Show the wallpaper.
    Wallpaper(PathBuf),
}

impl Placing {
    /// The step after installing an offer of `kind` as `id` to `place`.
    fn after(kind: Kind, id: &str, place: &Path) -> Option<Self> {
        match kind {
            Kind::IconPack => Some(Self::Pack(id.to_owned())),
            Kind::Wallpaper => Some(Self::Wallpaper(place.to_owned())),
            Kind::Extension | Kind::Theme | Kind::TilingLayout => None,
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Self::Pack(_) => "Use",
            Self::Wallpaper(_) => "Apply",
        }
    }

    /// Takes the step.
    fn take(self, cx: &mut App) -> Result<(), String> {
        match self {
            Self::Pack(id) => use_pack(&id, true, cx),
            Self::Wallpaper(file) => apply_wallpaper(&file, cx),
        }
    }
}

/// What the button that installs an extension and puts its widget where
/// its registry suggests says.
fn placing_label(place: &Placement) -> &'static str {
    match place.in_dock() {
        true => "Allow, install and add to the dock",
        false => "Allow, install and add to the bar",
    }
}

/// The widget `package` suggests placing, and where, to place once it is
/// installed.
fn suggested(package: &Package) -> Option<(String, Placement)> {
    let (widget, place) = package.suggested_widget()?;
    Some((widget.to_owned(), place.clone()))
}

/// Told to who watches a marketplace when something was installed or
/// removed.
pub struct Changed;

/// What the user is doing with an offer.
enum Stage {
    Idle,
    /// Being downloaded.
    Downloading,
    /// Being installed or deleted, away from the user interface; the text
    /// says which.
    Working(&'static str),
    /// Downloaded and checked; the user is asked to allow what it asks for.
    Offered(Box<Package>),
    /// The user is asked whether to delete it.
    Leaving,
}

struct Row {
    offer: Offer,
    installed: Option<Installed>,
    stage: Stage,
    /// Why the last attempt failed.
    failure: Option<SharedString>,
    /// 0 when the row appears, 1 once it is in place.
    presence: Spring,
    /// How far the question of the row is unfolded, 0 to 1.
    question: Spring,
    /// What the row asked last, which stays while the question folds.
    asked: SharedString,
    buttons: [Interaction; 3],
    /// The picture the registry shows of the offer, once it is here.
    picture: Icon,
}

impl Row {
    /// Moves on to `stage`. Its buttons are other ones than those shown
    /// until now, so they start out untouched.
    fn turn(&mut self, stage: Stage, cx: &Context<Marketplace>) -> Stage {
        self.buttons = [Interaction::new(&cx.global::<Theme>().motion); 3];
        mem::replace(&mut self.stage, stage)
    }

    fn refresh(&mut self) {
        self.installed = installed(self.offer.kind())
            .into_iter()
            .find(|installed| installed.id == self.offer.id);
    }

    /// Whether what is installed is from a registry and in another
    /// version than the one offered.
    fn has_update(&self) -> bool {
        let version = self
            .installed
            .as_ref()
            .and_then(|known| known.version.as_ref());
        version.is_some_and(|version| *version != self.offer.version)
    }
}

pub struct Marketplace {
    /// What is offered here, one tab each.
    kinds: Vec<Kind>,
    /// The tab shown.
    kind: Kind,
    /// In how many columns.
    columns: usize,
    /// The reading of the registries the rows were made from.
    shown: Option<Rc<Catalog>>,
    problems: Vec<SharedString>,
    /// The offers of every kind shown.
    rows: Vec<Row>,
    /// What is installed and offered by no registry that was read.
    others: Vec<Installed>,
    /// Check for updates, and update all.
    controls: [Interaction; 2],
    tabs: Vec<Interaction>,
}

/// The install or the removal of an offer, done away from the user
/// interface.
type Work = Box<dyn FnOnce() -> anyhow::Result<()> + Send>;

/// What a press of a button of the row at an index does.
type Action = fn(&mut Marketplace, usize, &mut Context<Marketplace>);

/// Something a row lets the user do.
struct Choice {
    label: &'static str,
    /// Whether it is what the row suggests.
    prominent: bool,
    action: Action,
}

impl Choice {
    fn suggested(label: &'static str, action: Action) -> Self {
        Self {
            label,
            prominent: true,
            action,
        }
    }

    fn other(label: &'static str, action: Action) -> Self {
        Self {
            label,
            prominent: false,
            action,
        }
    }
}

impl EventEmitter<Changed> for Marketplace {}

impl Marketplace {
    fn new(kinds: Vec<Kind>, columns: usize, cx: &mut Context<Self>) -> Self {
        let motion = cx.global::<Theme>().motion;
        let mut this = Self {
            kind: kinds[0],
            tabs: kinds.iter().map(|_| Interaction::new(&motion)).collect(),
            kinds,
            columns,
            shown: None,
            problems: Vec::new(),
            rows: Vec::new(),
            others: Vec::new(),
            controls: [Interaction::new(&motion); 2],
        };
        cx.observe_global::<Updates>(|this: &mut Self, cx| this.follow(cx))
            .detach();
        Updates::check_if_stale(cx);
        this.follow(cx);
        this
    }

    /// Shows the latest reading of the registries, if it is new.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let catalog = Updates::catalog(cx);
        let same = match (&catalog, &self.shown) {
            (Some(new), Some(old)) => Rc::ptr_eq(new, old),
            (None, None) => true,
            _ => false,
        };
        if !same && let Some(catalog) = catalog {
            self.show(catalog, cx);
        }
        cx.notify();
    }

    /// Reads the registries again; what they offer replaces the rows.
    fn read(&mut self, _: usize, cx: &mut Context<Self>) {
        Updates::check(cx);
    }

    fn show(&mut self, catalog: Rc<Catalog>, cx: &mut Context<Self>) {
        let motion = cx.global::<Theme>().motion;
        let mut installed: Vec<Installed> = { self.kinds.iter() }
            .flat_map(|&kind| installed(kind))
            .collect();
        self.problems = catalog.problems.iter().cloned().map(Into::into).collect();
        let mut old = mem::take(&mut self.rows);
        let offers = { catalog.offers.iter() }.filter(|offer| self.kinds.contains(&offer.kind()));
        let rows = offers.cloned().map(|offer| {
            let same = |known: &Installed| known.kind() == offer.kind() && known.id == offer.id;
            let known = installed.iter().position(same);
            let installed = known.map(|index| installed.swap_remove(index));
            let earlier = { old.iter() }
                .position(|row| row.offer.kind() == offer.kind() && row.offer.id == offer.id);
            // A row that was there keeps what the user is doing with it.
            if let Some(earlier) = earlier {
                let mut row = old.swap_remove(earlier);
                row.offer = offer;
                row.installed = installed;
                return row;
            }
            let mut presence = Spring::new(motion.effects, 0.);
            presence.animate_to(1.);
            Row {
                installed,
                offer,
                stage: Stage::Idle,
                failure: None,
                presence,
                question: Spring::new(motion.effects, 0.),
                asked: SharedString::default(),
                buttons: [Interaction::new(&motion); 3],
                picture: None,
            }
        });
        self.rows = rows.collect();
        self.others = installed;
        self.shown = Some(catalog);
        self.fetch_pictures(cx);
        cx.notify();
    }

    /// Downloads the pictures of the offers, away from the user interface,
    /// and shows each as it comes. One that cannot be had is reported and
    /// leaves its offer with the initial of its name.
    fn fetch_pictures(&mut self, cx: &mut Context<Self>) {
        let offers: Vec<Offer> = { self.rows.iter() }
            .filter(|row| row.offer.has_preview() && row.picture.is_none())
            .map(|row| row.offer.clone())
            .collect();
        for offer in offers {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let (kind, id) = (offer.kind(), offer.id.clone());
                let picture = cx
                    .background_executor()
                    .spawn(async move {
                        let bytes = offer.fetch_preview()?;
                        bytes
                            .map(|bytes| image_of_bytes(&bytes, PICTURE_SIZE))
                            .transpose()
                    })
                    .await;
                this.update(cx, |this, cx| match picture {
                    Ok(picture) => {
                        let row = { this.rows.iter_mut() }
                            .find(|row| row.offer.kind() == kind && row.offer.id == id);
                        if let Some(row) = row {
                            row.picture = picture.flatten();
                            cx.notify();
                        }
                    }
                    Err(error) => report!("a picture of the marketplace is missing: {error:#}"),
                })
                .ok();
            })
            .detach();
        }
    }

    /// Shows the tab of `kind`, where the marketplace has one.
    pub fn show_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if self.kinds.contains(&kind) {
            self.kind = kind;
            cx.notify();
        }
    }

    /// Downloads every update of what is shown here. An update is
    /// installed as soon as it is here, but for an extension that asks
    /// for other things than the installed version, which asks first.
    fn update_all(&mut self, _: usize, cx: &mut Context<Self>) {
        let waiting: Vec<usize> = { self.rows.iter().enumerate() }
            .filter(|(_, row)| row.has_update() && matches!(row.stage, Stage::Idle))
            .map(|(index, _)| index)
            .collect();
        for index in waiting {
            self.fetch(index, true, cx);
        }
    }

    /// Downloads the offer of the row, then asks before installing it.
    fn download(&mut self, index: usize, cx: &mut Context<Self>) {
        self.fetch(index, false, cx);
    }

    /// Downloads the offer of the row, then asks before installing it, or
    /// with `then_install` installs it unless it is an extension that asks
    /// for other things than its installed version.
    fn fetch(&mut self, index: usize, then_install: bool, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get_mut(index) else {
            return;
        };
        row.turn(Stage::Downloading, cx);
        row.failure = None;
        let offer = row.offer.clone();
        let language = Language::of(cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let (kind, id) = (offer.kind(), offer.id.clone());
            let package = cx
                .background_executor()
                .spawn(async move { offer.fetch(language) })
                .await;
            let shown = this.update(cx, |this, cx| {
                // The registries may have been read again meanwhile.
                let waiting = this.rows.iter().position(|row| {
                    row.offer.kind() == kind
                        && row.offer.id == id
                        && matches!(row.stage, Stage::Downloading)
                });
                let Some(index) = waiting else {
                    return;
                };
                let row = &mut this.rows[index];
                match package {
                    Ok(package) => {
                        let installed_wishes =
                            row.installed.as_ref().map(|known| known.wishes(language));
                        let same = installed_wishes.as_ref() == Some(&package.wishes);
                        let at_once = then_install && (kind != Kind::Extension || same);
                        row.turn(Stage::Offered(Box::new(package)), cx);
                        if at_once {
                            this.confirm(index, cx);
                            return;
                        }
                        row.question.animate_to(1.);
                    }
                    Err(error) => {
                        row.turn(Stage::Idle, cx);
                        row.failure = Some(format!("{error:#}").into());
                    }
                }
                cx.notify();
            });
            shown.ok();
        })
        .detach();
        cx.notify();
    }

    /// Asks whether to delete what the row installed.
    fn ask_to_remove(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get_mut(index) {
            row.turn(Stage::Leaving, cx);
            row.failure = None;
            row.question.animate_to(1.);
            cx.notify();
        }
    }

    /// Does what the row asked about: installs or deletes what it offers.
    /// The shell loads the extensions again after one of them changed.
    fn confirm(&mut self, index: usize, cx: &mut Context<Self>) {
        self.settle(index, None, cx);
    }

    /// Installs the extension of the row, as [`Self::confirm`] does, and
    /// then puts its widget where its registry suggests. The extensions
    /// are loaded again before the layout is, so that the widget is known
    /// when the bar is built.
    fn confirm_placing(&mut self, index: usize, cx: &mut Context<Self>) {
        let placing = match self.rows.get(index).map(|row| &row.stage) {
            Some(Stage::Offered(package)) => suggested(package),
            _ => None,
        };
        self.settle(index, placing, cx);
    }

    /// Installs or deletes what the row asked about away from the user
    /// interface, as an icon pack may be many files, and then puts the
    /// widget of `placing` where it says.
    fn settle(
        &mut self,
        index: usize,
        placing: Option<(String, Placement)>,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.rows.get_mut(index) else {
            return;
        };
        let kind = row.offer.kind();
        let id = row.offer.id.clone();
        let (work, text): (Work, _) = match row.turn(Stage::Idle, cx) {
            Stage::Offered(package) => {
                let directory = directory(kind);
                let work = Box::new(move || {
                    let directory = directory.context("the configuration directory is unknown")?;
                    package.install(&directory).map(|_| ())
                });
                (work, "Installing…")
            }
            Stage::Leaving => {
                let installed = row.installed.take();
                let work = Box::new(move || installed.as_ref().map_or(Ok(()), Installed::remove));
                (work, "Removing…")
            }
            stage => {
                row.stage = stage;
                return;
            }
        };
        let removing = text == "Removing…";
        row.turn(Stage::Working(text), cx);
        row.failure = None;
        row.question.animate_to(0.);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let looked_up = id.clone();
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let done = work();
                    let installed =
                        { installed(kind).into_iter() }.find(|installed| installed.id == looked_up);
                    (done, installed)
                })
                .await;
            this.update(cx, |this, cx| {
                this.settled(kind, &id, removing, outcome, placing, cx)
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Shows on the rows of the offer what [`Self::settle`] did, and what
    /// is installed after it.
    fn settled(
        &mut self,
        kind: Kind,
        id: &str,
        removing: bool,
        (done, mut installed): (anyhow::Result<()>, Option<Installed>),
        placing: Option<(String, Placement)>,
        cx: &mut Context<Self>,
    ) {
        // An icon pack that is gone is no longer used.
        if removing
            && done.is_ok()
            && kind == Kind::IconPack
            && cx
                .global::<AppIcons>()
                .packs()
                .ids()
                .iter()
                .any(|known| known == id)
            && let Err(error) = use_pack(id, false, cx)
        {
            report!("{error}");
        }
        let mut failure = done.err().map(|error| format!("{error:#}"));
        if kind == Kind::Extension {
            cx.defer(Shell::extensions_changed);
        }
        if failure.is_none()
            && let Some((widget, place)) = placing
        {
            failure = place_widget(&widget, &place, cx).err();
        }
        // The registries may have been read again meanwhile; every row of
        // the offer shows what is installed now.
        let mut shown = false;
        for row in
            { self.rows.iter_mut() }.filter(|row| row.offer.kind() == kind && row.offer.id == id)
        {
            if matches!(row.stage, Stage::Working(_)) {
                row.turn(Stage::Idle, cx);
                row.failure = failure.clone().map(Into::into);
                shown = true;
            }
            row.installed = installed.take();
            if row.installed.is_none() {
                row.refresh();
            }
        }
        if !shown && let Some(failure) = failure {
            report!("{failure}");
        }
        cx.emit(Changed);
        cx.notify();
    }

    fn cancel(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get_mut(index) {
            row.turn(Stage::Idle, cx);
            row.question.animate_to(0.);
            cx.notify();
        }
    }

    /// Opens the settings at the card of the extension or theme of the row
    /// at `index`, where what it declares is set.
    fn open_settings(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        let section = match row.offer.kind() {
            Kind::Theme => "themes",
            _ => "extensions",
        };
        let id = row.offer.id.clone();
        // The click that chose this is still being handled.
        cx.defer(move |cx| Settings::open_at(section, Some(&id), cx));
    }

    /// Uses the icon pack of the row, or takes it out of use, or applies
    /// its wallpaper.
    fn take_step(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get_mut(index) else {
            return;
        };
        let id = row.offer.id.clone();
        let in_use = cx.global::<AppIcons>().packs().ids().contains(&id);
        let place = row.installed.as_ref().map(|known| known.place().to_owned());
        let done = match (row.offer.kind(), place) {
            (Kind::IconPack, _) => use_pack(&id, !in_use, cx),
            (Kind::Wallpaper, Some(place)) => apply_wallpaper(&place, cx),
            _ => return,
        };
        if let Some(row) = self.rows.get_mut(index) {
            row.turn(Stage::Idle, cx);
            row.question.animate_to(0.);
            row.failure = done.err().map(Into::into);
        }
        cx.notify();
    }

    /// A button of the row at `index`; `slot` says which of its
    /// interactions it drives.
    fn button(
        index: usize,
        slot: usize,
        choice: Choice,
        state: InteractionState,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Choice {
            label,
            prominent,
            action,
        } = choice;
        let button = pill(label, (label, index), prominent, state, theme, cx)
            .on_click(cx.listener(move |this, _, _, cx| action(this, index, cx)));
        Interaction::track(button, cx, move |this: &mut Self| {
            Some(&mut this.rows.get_mut(index)?.buttons[slot])
        })
        .into_any_element()
    }

    /// A button of the head of the marketplace.
    fn control(
        &mut self,
        slot: usize,
        label: &'static str,
        prominent: bool,
        action: Action,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let state = self.controls[slot].state(window);
        let button = pill(label, label, prominent, state, &theme, cx)
            .on_click(cx.listener(move |this, _, _, cx| action(this, slot, cx)));
        Interaction::track(button, cx, move |this: &mut Self| {
            Some(&mut this.controls[slot])
        })
        .into_any_element()
    }

    /// How many offers of `kind` are updates of what is installed.
    fn updates_of(&self, kind: Kind) -> usize {
        let rows = self.rows.iter();
        rows.filter(|row| row.offer.kind() == kind && row.has_update())
            .count()
    }

    /// The tabs of the kinds, each with the number of its updates.
    fn render_tabs(
        &mut self,
        window: &Window,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let language = Language::of(cx);
        let kinds = self.kinds.clone();
        let tabs = kinds.into_iter().enumerate().map(|(index, kind)| {
            let state = self.tabs[index].state(window);
            let chosen = kind == self.kind;
            let base = match chosen {
                true => theme.colors.secondary_container,
                false => theme.colors.surface_container,
            };
            let count = self.updates_of(kind);
            let label = match count {
                0 => language.say(kind.label()).to_owned(),
                count => format!("{} · {count}", language.say(kind.label())),
            };
            let tab = div()
                .id(("kind", index))
                .flex_none()
                .px(theme.spacing.small + theme.spacing.tiny)
                .py(theme.spacing.tiny)
                .rounded(theme.control_radius())
                .text_color(match chosen {
                    true => theme.colors.primary,
                    false => theme.colors.on_surface_variant,
                })
                .bg(state_layer(theme, base, state))
                .on_click(cx.listener(move |this, _, _, cx| this.show_kind(kind, cx)))
                .child(label);
            Interaction::track(tab, cx, move |this: &mut Self| this.tabs.get_mut(index))
                .into_any_element()
        });
        let tabs: Vec<AnyElement> = tabs.collect();
        div()
            .flex_none()
            .pb(theme.spacing.small)
            .flex()
            .flex_wrap()
            .gap(theme.spacing.tiny)
            .children(tabs)
            .into_any_element()
    }
}

/// A round button labelled `label`, prominent or not.
fn pill(
    label: &'static str,
    id: impl Into<gpui::ElementId>,
    prominent: bool,
    state: InteractionState,
    theme: &Theme,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let base = if prominent {
        theme.colors.secondary_container
    } else {
        theme.colors.surface_container_highest
    };
    div()
        .id(id)
        .flex_none()
        .px(theme.spacing.small + theme.spacing.tiny)
        .py(theme.spacing.tiny)
        .rounded(theme.control_radius())
        .text_color(theme.colors.primary)
        .bg(state_layer(theme, base, state))
        .child(Language::of(cx).say(label))
}

/// What installing `package` allows it, in a sentence.
fn asks(package: &Package, language: Language) -> String {
    let say = |text| language.say(text);
    if package.wishes.is_empty() {
        say("Asks for nothing beyond showing its widgets.").to_owned()
    } else {
        let joint = format!(" {} ", say("and to"));
        format!("{} {}.", say("Asks to"), package.wishes.join(&joint))
    }
}

impl Render for Marketplace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let caption_size = theme.typography.label_medium();
        let kind = self.kind;
        let others = self.others.iter().filter(|other| other.kind() == kind);
        let mut cards: Vec<AnyElement> = others
            .map(|other| card_parts::other_card(other, &theme, language))
            .collect();
        for index in 0..self.rows.len() {
            if self.rows[index].offer.kind() == kind {
                cards.push(self.render_row(index, window, cx));
            }
        }

        let reading = Updates::reading(cx);
        let updates: usize = self.kinds.iter().map(|&kind| self.updates_of(kind)).sum();
        // The button stays in its place while the registries are read, so
        // that the head does not move.
        let check = self.control(0, "Check for updates", false, Self::read, window, cx);
        let check = div()
            .when(reading, |check| check.opacity(READING))
            .child(check);
        let update_all = (updates > 0 && !reading)
            .then(|| self.control(1, "Update all", true, Self::update_all, window, cx));
        let count = (updates > 0).then(|| {
            div()
                .text_size(caption_size)
                .child(format!("{} {updates}", language.say("Updates:")))
        });
        let header = div()
            .min_h(theme.bar.pill_height)
            .pb(theme.spacing.small)
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme.spacing.small)
            .text_color(theme.colors.on_surface_variant)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(one_line(language.say("From the registries"))),
            )
            .children(count)
            .children(update_all)
            .child(check);
        let tabs = (self.kinds.len() > 1).then(|| self.render_tabs(window, &theme, cx));
        let problems = self.problems.iter().map(|problem| {
            div()
                .flex_none()
                .pb(theme.spacing.tiny)
                .text_size(caption_size)
                .text_color(theme.colors.on_surface_variant)
                .child(problem.clone())
        });
        let problems: Vec<_> = problems.collect();
        let list = cards::grid(cards, self.columns, kind, reading, &theme, language);
        div()
            .flex()
            .flex_col()
            .text_size(theme.typography.label_size)
            .children(tabs)
            .child(header)
            .children(problems)
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_extension_asks_for_is_said_in_full() {
        let package =
            |wishes: &[&str]| Package::asking(wishes.iter().map(|&wish| wish.to_owned()).collect());
        let english = Language::English;
        assert_eq!(
            asks(&package(&[]), english),
            "Asks for nothing beyond showing its widgets."
        );
        assert_eq!(
            asks(
                &package(&["contact a.example, b.example", "read ~/x"]),
                english
            ),
            "Asks to contact a.example, b.example and to read ~/x."
        );
        assert_eq!(
            asks(
                &package(&[
                    "обращаться к a.example",
                    "узнавать об устройствах bluetooth"
                ]),
                Language::Russian
            ),
            "Просит разрешения обращаться к a.example и узнавать об устройствах bluetooth."
        );
    }

    #[test]
    fn the_marketplace_shows_the_kinds_it_is_asked_for() {
        let value = |text: &str| -> toml::Value {
            toml::from_str::<toml::Table>(&format!("show = {text}")).unwrap()["show"].clone()
        };
        assert_eq!(kinds_shown(None), Kind::ALL);
        assert_eq!(kinds_shown(Some(&value("\"themes\""))), [Kind::Theme]);
        assert_eq!(
            kinds_shown(Some(&value(
                "[\"wallpapers\", \"icon-pack\", \"wallpapers\"]"
            ))),
            [Kind::Wallpaper, Kind::IconPack]
        );
        assert_eq!(kinds_shown(Some(&value("\"plugins\""))), [Kind::Extension]);
    }
}
