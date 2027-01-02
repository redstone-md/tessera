// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Finds and starts applications from the Start menu, opens the files
//! the index of Tessera (crate::file_index) or Windows Search knows or
//! those of the folders its `folders` option names, and shows what the runners answer to what is typed (see
//! crate::runners): calculations, conversions, web searches, windows,
//! commands, pages of the settings and more. Until something is written
//! the applications stand as tiles in rows, the way the Start menu of
//! Windows lists them. Widget: `launcher`.
//!
//! The answers the runners are sure of stand above the applications, the
//! others after the files. Enter does what the chosen row does, Shift+
//! Enter runs a command in a terminal, Ctrl+Shift+Enter as an
//! administrator, and Ctrl+C copies the result of a calculation or a
//! conversion. Ending the session or a process asks for Enter once more.
//! A right click on an application or a file, the Menu key or Shift+F10
//! opens its menu (modules/start/menu.rs).
//!
//! The `runner` widget of modules/runner.rs is the same search in a
//! compact form: a field, and the rows only once something is typed.
//!
//! While nothing is typed the applications are shown all of them, as the
//! favorites or by category (launcher/views.rs), as the option `view`
//! says; with `tabs` a row of tabs switches between those.

mod filters;
mod preview;
mod views;

use std::cmp::Reverse;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{
    AnyElement, AnyView, App, AppContext, AsyncApp, ClipboardItem, Context, Entity, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, Modifiers, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, Render, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Task, WeakEntity, Window, div, img, point, prelude::FluentBuilder, px, relative,
};

use crate::field::TextField;
use crate::file_index::FileIndex;
use crate::files::Files;
use crate::i18n::Language;
use crate::icons::plate::program_icon;
use crate::icons::{AppIcons, IconBudget};
use crate::module::{Module, WidgetContext, WidgetRegistry};
use crate::modules::start::{self, AppMenu, ItemKind, Listing, MenuSlot, Pins};
use crate::motion::Spring;
use crate::platform::{FileSearch, Launch, SearchIndex, Shortcut};
use crate::popup;
use crate::popup::Popups;
use crate::runners::{
    Answer, AnswerAction, COMMAND_KEY, History, Query, RunnerOptions, Runners, STRONG, app_key,
};
use crate::theme::{Controls, Theme};
use crate::ui::{self, arriving, icon, one_line, round_button};

use filters::Filter;
use preview::{Preview, Shown};
use views::{Groups, View};

const ICON_SEARCH: &str = "\u{e721}";
const ICON_PIN: &str = "\u{e718}";
const ICON_PINNED: &str = "\u{e841}";

/// How high the tile of an application is, the side of its icon, how
/// wide a tile is at the least, which says how many stand in a row, and
/// how many do at the most.
#[derive(Debug)]
struct Tile {
    height: Pixels,
    icon: Pixels,
    least_width: f32,
}
const TILE: Tile = Tile {
    height: px(92.),
    icon: px(36.),
    least_width: 100.,
};
const LARGE_TILE: Tile = Tile {
    height: px(136.),
    icon: px(64.),
    least_width: 130.,
};
const TILES_IN_A_ROW: usize = 8;

/// How wide what a row says beside its name may be, for a file and for
/// an answer.
const FOLDER_WIDTH: Pixels = px(160.);
const DETAIL_WIDTH: Pixels = px(260.);

/// What the file manager of Tessera is looked for by besides its name.
const FILES_CALLED: [&str; 3] = ["Files", "File manager", "Explorer"];

const DEFAULT_PLACEHOLDER: &str = "Search applications";

/// Rows prepared before the height of the list is known.
const ROWS_BEFORE_LAYOUT: usize = 16;

/// How many letters the search needs before it looks among the files,
/// and how many files it shows at most.
const LETTERS_FOR_FILES: usize = 2;
const FILES_SHOWN: usize = 30;

/// How many letters a search needs before Windows Search is asked what
/// files hold where no name has what is written.
const LETTERS_FOR_CONTENT: usize = 4;

/// How deep under a folder files are looked for, the folder itself being
/// the first level, and how many are remembered at most.
const FOLDER_DEPTH: usize = 4;
const FILES_KEPT: usize = 20_000;

/// The folders whose files the search finds where the layout names none
/// and Windows Search cannot be asked: those of the user that Windows
/// keeps documents in.
const DEFAULT_FOLDERS: [&str; 6] = [
    "~/Desktop",
    "~/Documents",
    "~/Downloads",
    "~/Pictures",
    "~/Music",
    "~/Videos",
];

/// How many icons are looked for while one frame is drawn. Finding one
/// takes long enough to hold back the letters typed, so the rest of the
/// rows wait for the next frames.
const ICONS_PER_FRAME: usize = 2;

/// The attributes of a file or folder that is hidden or belongs to the
/// system.
const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;

/// How long a runner that is still finding out waits before it is asked
/// again, and how many times it is.
const ASK_AGAIN: Duration = Duration::from_millis(800);
const ASKED_AGAIN_AT_MOST: usize = 20;

pub struct LauncherModule;

impl Module for LauncherModule {
    fn name(&self) -> &'static str {
        "launcher"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.fill("launcher");
        widgets.register_panel("launcher", |context, cx| {
            launcher_view(context, Form::Full, cx)
        })
    }
}

/// How a launcher looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The search of the Start menu: tiles or a list of the applications
    /// until something is typed.
    Full,
    /// The runner: a field, and rows only for what is typed, or the
    /// documents opened lately.
    Compact,
}

/// A launcher of `form` as the options of `context` set it up.
pub fn launcher_view(context: &WidgetContext, form: Form, cx: &mut App) -> AnyView {
    let language = Language::of(cx);
    let placeholder = match (context.text("placeholder"), form) {
        (Some(placeholder), _) => placeholder.to_owned(),
        (None, Form::Full) => language.say(DEFAULT_PLACEHOLDER).to_owned(),
        (None, Form::Compact) => language.say("Search, calculate, run…").to_owned(),
    };
    let folders = context.texts("folders");
    let folders = folders.map(|folders| folders.iter().map(|f| folder_named(f)).collect());
    let (view, tiles) = View::named(context.text("view"));
    let tiles = form == Form::Full && tiles;
    // The tabs are there where the layout asks for a view of its own.
    let chose = matches!(view, View::Home | View::Favorites | View::Categories);
    let corner = context.text("tabs") == Some("corner");
    let tabs = form == Form::Full && (corner || context.flag("tabs").unwrap_or(chose));
    let defaults = RunnerOptions {
        recent_when_empty: form == Form::Compact,
    };
    let runners = Runners::of_widget(context, defaults);
    let tile = match context.text("tiles") {
        None | Some("medium") => &TILE,
        Some("large") => &LARGE_TILE,
        Some(other) => {
            report!("the tiles of the launcher are `medium` or `large`, not `{other}`");
            &TILE
        }
    };
    if form == Form::Full {
        Pins::of_launcher(context.texts("pinned"), tabs, cx);
    }
    let home = match view {
        View::Home => start::home(context, cx),
        _ => Vec::new(),
    };
    let setup = Setup {
        filters: context.flag("filters").unwrap_or(false),
        previews: context.flag("preview").unwrap_or(false),
        tile,
        home,
        placeholder: SharedString::new(placeholder),
        folders,
        tiles,
        view,
        tabs,
        corner,
        form,
        runners,
    };
    cx.new(|cx| Launcher::new(setup, cx)).into()
}

/// The positions in `names` of those containing `query`, ignoring case:
/// names that start with it first, then names with a word that does, then
/// the rest; within each group those `boost` ranks higher first, and
/// otherwise in their given order.
fn search<'a>(
    names: impl Iterator<Item = &'a str>,
    query: &str,
    boost: impl Fn(&str) -> u16,
) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<(u8, u16, usize)> = names
        .enumerate()
        .filter_map(|(index, name)| {
            let rank = crate::runners::rank(name, &query)?;
            Some((rank, boost(name), index))
        })
        .collect();
    found.sort_by_key(|&(rank, boost, _)| (rank, Reverse(boost)));
    found.into_iter().map(|(.., index)| index).collect()
}

/// `answers` in the order they are shown: the higher their score with
/// what `boost` adds for their key, the earlier; equals keep their order.
fn ranked(mut answers: Vec<Answer>, boost: impl Fn(&str) -> u16) -> Vec<Answer> {
    for answer in &mut answers {
        answer.score = answer.score.saturating_add(boost(&answer.key));
    }
    answers.sort_by_key(|answer| Reverse(answer.score));
    answers
}

/// Whether the answer of `key` runs what was typed as a command although
/// it is how one of the `applications` begins: `tessera fi` is on its way
/// to Tessera Files, and not Tessera with an argument.
fn begins_a_name(key: &str, applications: &[&str]) -> bool {
    key.strip_prefix(COMMAND_KEY).is_some_and(|typed| {
        let begins = |name: &&str| name.to_lowercase().starts_with(typed);
        applications.iter().any(begins)
    })
}

/// What a row of the list opens: a shortcut of the applications or the
/// files, or an answer of a runner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Shortcut(usize),
    Answer(usize),
}

/// The entry a row showed, which the rows of other answers do not move
/// the selection off: a shortcut by its place, an answer by its key, or
/// by its title where it has none.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Picked {
    Shortcut(usize),
    Answer { key: String, title: String },
}

/// What a shortcut is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    App,
    File,
}

/// The folder `name` stands for: a `~` it begins with is the folder of
/// the user.
fn folder_named(name: &str) -> PathBuf {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    match (name.strip_prefix('~'), home) {
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches(['/', '\\'])),
        _ => PathBuf::from(name),
    }
}

/// The files and folders under `folders`, each with its name, down to
/// [`FOLDER_DEPTH`] and at most [`FILES_KEPT`] of them; hidden ones, those
/// of the system and those whose names begin with a dot are left out with
/// all that is in them. The nearest to a folder come first.
fn files_under(folders: &[PathBuf]) -> Vec<Shortcut> {
    let mut found = Vec::new();
    let mut level: Vec<PathBuf> = folders.to_vec();
    for _ in 0..FOLDER_DEPTH {
        let mut deeper = Vec::new();
        for folder in &level {
            let Ok(entries) = fs::read_dir(folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(metadata) = entry.metadata() else {
                    continue;
                };
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || metadata.file_attributes() & HIDDEN_OR_SYSTEM != 0 {
                    continue;
                }
                if found.len() == FILES_KEPT {
                    return found;
                }
                let path = entry.path();
                if metadata.is_dir() {
                    deeper.push(path.clone());
                }
                found.push(Shortcut { name, path });
            }
        }
        level = deeper;
    }
    found
}

/// The files for `text`: those its filters ask for, or those whose names
/// have its words, or else those that hold them. The index of Tessera
/// tells the names, where it is there, and Windows Search the rest.
fn files_for(text: &str) -> anyhow::Result<Vec<PathBuf>> {
    let search = FileSearch::parse(text);
    if let Some(found) = FileIndex::find(&search, FILES_SHOWN) {
        if !found.is_empty() || search.has_filters() || text.chars().count() < LETTERS_FOR_CONTENT {
            return Ok(found);
        }
        // Without the service nothing tells what files hold.
        let holding = SearchIndex::files_matching(&search.loosely(), FILES_SHOWN);
        return Ok(holding.unwrap_or_default());
    }
    if search.has_filters() {
        return SearchIndex::files_matching(&search, FILES_SHOWN);
    }
    let named = SearchIndex::files_named(text, FILES_SHOWN)?;
    if !named.is_empty() || text.chars().count() < LETTERS_FOR_CONTENT {
        return Ok(named);
    }
    // The index was just asked, so a loose question it turns down, as one
    // of only words it ignores, finds nothing rather than turning it off.
    Ok(SearchIndex::files_matching(&search.loosely(), FILES_SHOWN).unwrap_or(named))
}

/// The places of the applications of `apps` that the lists show.
fn listed(apps: &[Shortcut], cx: &App) -> Vec<usize> {
    let listing = Listing::of(cx);
    { apps.iter().enumerate() }
        .filter(|(_, app)| listing.lists(app))
        .map(|(place, _)| place)
        .collect()
}

/// What the row of a file says beside its name: the folder it lies in.
fn folder_of(path: &Path) -> Option<String> {
    let folder = path.parent()?.file_name()?;
    Some(folder.to_string_lossy().into_owned())
}

/// The first of `count` rows of height `row` to draw and how many, for a
/// list scrolled down by `scrolled` that is `viewport` high.
fn visible_rows(count: usize, row: f32, scrolled: f32, viewport: f32) -> (usize, usize) {
    if viewport <= 0. || row <= 0. {
        return (0, count.min(ROWS_BEFORE_LAYOUT));
    }
    let first = ((scrolled.max(0.) / row) as usize).min(count);
    let shown = (viewport / row).ceil() as usize + 1;
    (first, shown.min(count - first))
}

/// How high a row of tiles at least `least` high is for whole rows to fill
/// a list `viewport` high, so that it does not end in the middle of one.
fn tile_row(viewport: f32, least: f32) -> f32 {
    match (viewport / least).floor() {
        rows if rows >= 1. => viewport / rows,
        _ => least,
    }
}

/// How many tiles stand in a row of a list `width` wide.
fn tiles_across(width: f32, least: f32) -> usize {
    ((width / least) as usize).clamp(1, TILES_IN_A_ROW)
}

/// What the keys held with Enter ask for: to run as an administrator,
/// and to run in a terminal.
fn modified(keys: &Modifiers) -> (bool, bool) {
    let admin = keys.control && keys.shift;
    (admin, keys.shift && !admin)
}

/// What a launcher is made with.
struct Setup {
    filters: bool,
    previews: bool,
    placeholder: SharedString,
    folders: Option<Vec<PathBuf>>,
    tiles: bool,
    tile: &'static Tile,
    view: View,
    home: Vec<AnyView>,
    tabs: bool,
    /// Whether one button in the corner takes the place of the tabs.
    corner: bool,
    form: Form,
    runners: Runners,
}

/// A search field over the list of Start menu shortcuts, the files of
/// the folders that are searched and the answers of the runners.
struct Launcher {
    /// The applications, and after them the files.
    shortcuts: Vec<Shortcut>,
    /// How many of `shortcuts` are applications.
    apps: usize,
    /// The places of those the lists show before anything is typed.
    listed: Vec<usize>,
    /// What the runners answered for what is written, the best first.
    answers: Vec<Answer>,
    /// What each runner answered last for what is written, by its place
    /// among `runners`: a runner asked again keeps its answers until it
    /// answers anew.
    told: Vec<Vec<Answer>>,
    runners: Runners,
    /// The runners being asked, while they are; asking again gives the
    /// question before up.
    asking: Option<Task<()>>,
    /// The action of an answer that waits for Enter once more, as ending
    /// the session does.
    armed: Option<AnswerAction>,
    form: Form,
    /// The field the search is typed into.
    field: Entity<TextField>,
    /// The rows that match the query, best first.
    matches: Vec<Row>,
    /// The rows of the applications and files among them, which the
    /// answers of the runners are put around.
    found: Vec<Row>,
    /// Whether the user moved the selection since the text changed: it
    /// then stays on its entry while the answers change around it.
    moved: bool,
    /// The position in `matches` that Enter starts.
    selected: usize,
    /// The row the selection highlight is drawn at, and the tile of that
    /// row; they follow `selected`.
    highlight: Spring,
    across: Spring,
    /// What the field said when the list was made, so that only another
    /// text starts it over: the field also tells of its caret.
    written: String,
    /// Whether the applications stand as tiles until something is
    /// written, and how many entries a row of the list holds now.
    tiles: bool,
    tile: &'static Tile,
    columns: usize,
    scroll: ScrollHandle,
    /// Whether the keys were given to the field yet.
    focused: bool,
    /// What is pinned to the Start menu, which a row can change.
    pins: Entity<Pins>,
    /// The icons the frame being drawn may still look for.
    icons: IconBudget,
    /// Whether the files are those an index finds for what is written, and
    /// not those read from folders.
    indexed: bool,
    /// Whether the layout names the folders to read.
    folders_given: bool,
    /// The question Windows Search was asked last, while it is awaited;
    /// one asked before it is given up.
    asked: Option<Task<()>>,
    /// What was written when Windows Search gave the files held now.
    answered: Option<String>,
    /// The menu of an application or a file, while it is open; it gives
    /// the keys back to the field when it goes.
    menu: MenuSlot,
    /// What is shown while nothing is typed, and whether the tabs that
    /// switch it are there.
    view: View,
    tabs: bool,
    /// Whether one button in the corner takes the place of the tabs.
    corner: bool,
    /// What [`View::Home`] holds; empty where the launcher has no Home.
    home: Vec<AnyView>,
    home_scroll: ScrollHandle,
    /// The categories of the applications, and the one shown.
    groups: Groups,
    group: usize,
    /// Whether the chips that narrow the search are there, and the chosen
    /// one.
    filters: bool,
    filter: Filter,
    /// Whether the chosen entry is shown beside the list, and what shows
    /// it, once there is one.
    previews: bool,
    preview: Option<Entity<Preview>>,
}

impl Launcher {
    fn new(setup: Setup, cx: &mut Context<Self>) -> Self {
        let (shortcuts, newer) = Shortcut::start_menu_at_once();
        let apps = shortcuts.len();
        let listed = listed(&shortcuts, cx);
        let groups = Groups::of(&shortcuts, &listed);
        let field = TextField::new(setup.placeholder, cx).with_glyph(ICON_SEARCH);
        let field = cx.new(|_| match setup.form {
            Form::Full => field,
            Form::Compact => field.bare(),
        });
        cx.observe(&field, |this, _, cx| this.typed(cx)).detach();
        let pins = Pins::shared(cx);
        cx.observe(&pins, |this, _, cx| {
            // The favorites are what is pinned.
            this.find(cx);
            cx.notify();
        })
        .detach();
        cx.observe_global::<Listing>(|this, cx| {
            this.list_anew(cx);
            cx.notify();
        })
        .detach();
        if let Some(newer) = newer {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                if let Ok(apps) = newer.recv().await {
                    this.update(cx, |this, cx| this.take_apps(apps, cx)).ok();
                }
            })
            .detach();
        }
        History::read(cx);
        let indexed = setup.folders.is_none();
        Self::read(setup.folders.unwrap_or_default(), cx);
        let mut launcher = Self {
            pins,
            matches: Vec::new(),
            found: Vec::new(),
            moved: false,
            apps,
            listed,
            shortcuts,
            answers: Vec::new(),
            told: Vec::new(),
            runners: setup.runners,
            asking: None,
            armed: None,
            form: setup.form,
            field,
            selected: 0,
            highlight: Spring::new(cx.global::<Theme>().motion.spatial_fast, 0.),
            across: Spring::new(cx.global::<Theme>().motion.spatial_fast, 0.),
            written: String::new(),
            tiles: setup.tiles,
            tile: setup.tile,
            home: setup.home,
            home_scroll: ScrollHandle::new(),
            columns: 1,
            scroll: ScrollHandle::new(),
            focused: false,
            icons: IconBudget::new(ICONS_PER_FRAME),
            indexed,
            folders_given: !indexed,
            asked: None,
            answered: None,
            menu: MenuSlot::default(),
            view: setup.view,
            tabs: setup.tabs,
            corner: setup.corner,
            groups,
            group: 0,
            filters: setup.filters,
            filter: Filter::Everything,
            previews: setup.previews,
            preview: None,
        };
        launcher.find(cx);
        // What the runners say before anything is typed, such as the
        // documents opened lately.
        launcher.consult(cx);
        launcher
    }

    /// Reads the files of `folders` aside, there may be many of them, and
    /// has them searched from then on.
    fn read(folders: Vec<PathBuf>, cx: &mut Context<Self>) {
        if folders.is_empty() {
            return;
        }
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let files = cx
                .background_executor()
                .spawn(async move { files_under(&folders) });
            let files = files.await;
            this.update(cx, |this, cx| this.take(files, cx)).ok();
        })
        .detach();
    }

    /// Has `apps` be the applications, where others came or went.
    fn take_apps(&mut self, mut apps: Vec<Shortcut>, cx: &mut Context<Self>) {
        if apps == self.shortcuts[..self.apps] {
            return;
        }
        let files = self.shortcuts.split_off(self.apps);
        self.apps = apps.len();
        apps.extend(files);
        self.shortcuts = apps;
        self.list_anew(cx);
        cx.notify();
    }

    /// Has the lists show the applications that are to be listed now.
    fn list_anew(&mut self, cx: &mut Context<Self>) {
        let chosen = self.groups.names.get(self.group).cloned();
        self.listed = listed(&self.shortcuts[..self.apps], cx);
        self.groups = Groups::of(&self.shortcuts[..self.apps], &self.listed);
        let group = { self.groups.names.iter() }.position(|name| Some(name) == chosen.as_ref());
        self.group = group.unwrap_or(0);
        self.find(cx);
    }

    /// Has `files` be the files that are searched.
    fn take(&mut self, files: Vec<Shortcut>, cx: &mut Context<Self>) {
        self.shortcuts.truncate(self.apps);
        self.shortcuts.extend(files);
        self.find(cx);
        cx.notify();
    }

    /// Asks the index for the files named like what is written, once
    /// enough letters are, or for those it holds the words of where none
    /// is named so; a search with filters (`kind:`, `ext:`, `modified:`,
    /// `size:`, `in:`, `content:`) asks for what they say. Until it
    /// answers the files of the answer before stay, those of them that
    /// still match. Where it cannot be asked the folders of the user are
    /// read instead, from then on.
    fn ask(&mut self, cx: &mut Context<Self>) {
        let text = self.filter.question(&self.text(cx));
        let indexed = self.indexed || (!self.folders_given && FileIndex::is_there());
        if !indexed || self.filter == Filter::Apps || text.chars().count() < LETTERS_FOR_FILES {
            self.asked = None;
            return;
        }
        let asked = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let found = cx.background_executor().spawn({
                let text = text.clone();
                async move { files_for(&text) }
            });
            let found = found.await;
            this.update(cx, |this, cx| match found {
                Ok(files) => {
                    let named = |path: PathBuf| {
                        let name = path.file_name()?.to_string_lossy().into_owned();
                        Some(Shortcut { name, path })
                    };
                    let files = files.into_iter().filter_map(named).collect();
                    this.answered = Some(text);
                    this.take(files, cx);
                }
                Err(error) => {
                    report!("Windows Search finds no files, folders are read: {error:#}");
                    if !this.indexed {
                        return;
                    }
                    this.indexed = false;
                    let folders = DEFAULT_FOLDERS.map(folder_named).to_vec();
                    Self::read(folders, cx);
                }
            })
            .ok();
        });
        self.asked = Some(asked);
    }

    /// Asks the runners what they make of what is written; each answer
    /// joins the list as its runner gives it. A runner that is still
    /// finding out is asked again in a moment, while the text stays, and
    /// its answers stay until it answers again.
    fn consult(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let language = Language::of(cx);
        let runners = self.runners.clone();
        let asking = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            for _ in 0..ASKED_AGAIN_AT_MOST {
                let query = Query::new(&text, language);
                let Ok(answers) = cx.update(|cx| runners.ask(query, cx.background_executor()))
                else {
                    return;
                };
                let mut waiting = false;
                while let Ok((runner, batch)) = answers.recv().await {
                    waiting |= batch.iter().any(|answer| answer.waiting);
                    let updated = this.update(cx, |this, cx| {
                        this.answered_by_runners(&text, runner, batch, cx);
                    });
                    if updated.is_err() {
                        return;
                    }
                }
                if !waiting {
                    return;
                }
                cx.background_executor().timer(ASK_AGAIN).await;
            }
        });
        self.asking = Some(asking);
    }

    /// Has `answers` be what the runner at `runner` answered to `text`,
    /// unless the field says something else by now or it answered the
    /// same before. Only the rows of the answers are put anew, and the
    /// selection stays on the entry the user moved it to.
    fn answered_by_runners(
        &mut self,
        text: &str,
        runner: usize,
        answers: Vec<Answer>,
        cx: &mut Context<Self>,
    ) {
        if text != self.written {
            return;
        }
        if self.told.len() <= runner {
            self.told.resize_with(runner + 1, Vec::new);
        }
        if self.told[runner] == answers {
            return;
        }
        self.told[runner] = answers;
        let picked = self.moved.then(|| self.picked()).flatten();
        let history = cx.default_global::<History>();
        self.answers = ranked(self.told.concat(), |key| history.boost(key));
        self.arrange();
        let again = |picked: Picked| self.matches.iter().position(|row| self.is(row, &picked));
        let row = picked.and_then(again).unwrap_or(self.selected);
        self.select(row, cx);
        cx.notify();
    }

    /// What the selected row is, to find it again among other rows.
    fn picked(&self) -> Option<Picked> {
        Some(match *self.matches.get(self.selected)? {
            Row::Shortcut(index) => Picked::Shortcut(index),
            Row::Answer(index) => {
                let answer = &self.answers[index];
                Picked::Answer {
                    key: answer.key.clone(),
                    title: answer.title.clone(),
                }
            }
        })
    }

    /// Whether `row` is the entry `picked` was.
    fn is(&self, row: &Row, picked: &Picked) -> bool {
        match (*row, picked) {
            (Row::Shortcut(index), Picked::Shortcut(known)) => index == *known,
            (Row::Answer(index), Picked::Answer { key, title }) => {
                let answer = &self.answers[index];
                match key.is_empty() {
                    true => answer.key.is_empty() && answer.title == *title,
                    false => answer.key == *key,
                }
            }
            _ => false,
        }
    }

    /// What the field shows and the list is searched for.
    fn text(&self, cx: &App) -> String {
        self.field.read(cx).text()
    }

    /// The field says something else: the list starts over.
    fn typed(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        if text == self.written {
            return;
        }
        self.written = text;
        self.armed = None;
        // The answers to the text before are not shown, nor done by an
        // Enter that comes before the runners answer this one.
        self.told.clear();
        self.answers.clear();
        self.moved = false;
        if !self.tiled() {
            self.columns = 1;
        }
        self.find(cx);
        self.ask(cx);
        self.consult(cx);
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.select(0, cx);
        cx.notify();
    }

    /// Whether the entries stand as tiles: nothing is looked for, and the
    /// categories are not shown, which are a list.
    fn tiled(&self) -> bool {
        self.tiles && self.browsing() && !matches!(self.view, View::Home | View::Categories)
    }

    /// Whether Home is shown.
    fn at_home(&self) -> bool {
        self.browsing() && self.view == View::Home
    }

    /// Whether the applications are looked through rather than searched:
    /// nothing is written in the search of the Start menu.
    fn browsing(&self) -> bool {
        self.form == Form::Full
            && self.written.trim().is_empty()
            && self.filter == Filter::Everything
    }

    /// Searches only what `filter` takes.
    fn choose_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        self.filter = filter;
        self.answered = None;
        self.shortcuts.truncate(self.apps);
        self.ask(cx);
        self.shown_anew(cx);
    }

    /// Shows `view` while nothing is written.
    fn choose_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.shown_anew(cx);
    }

    /// Shows the category at `group` of the categories.
    fn choose_group(&mut self, group: usize, cx: &mut Context<Self>) {
        self.group = group.min(self.groups.names.len().saturating_sub(1));
        self.shown_anew(cx);
    }

    /// Other entries are shown: the list starts at the top.
    fn shown_anew(&mut self, cx: &mut Context<Self>) {
        if !self.tiled() {
            self.columns = 1;
        }
        self.find(cx);
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.select(0, cx);
        cx.notify();
    }

    /// The applications the view shows while nothing is written, by their
    /// places among `shortcuts`.
    fn browsed(&self, cx: &App) -> Vec<usize> {
        match self.view {
            // Its widgets show themselves.
            View::Home => Vec::new(),
            View::All => self.listed.clone(),
            View::Favorites => {
                views::favorites(&self.shortcuts[..self.apps], self.pins.read(cx).names())
            }
            View::Categories => self.groups.members(self.group),
        }
    }

    /// Has the highlight go to the selected entry.
    fn point(&mut self) {
        self.highlight
            .animate_to((self.selected / self.columns) as f32);
        self.across
            .animate_to((self.selected % self.columns) as f32);
    }

    /// What the shortcut at `index` of `shortcuts` is.
    fn kind(&self, index: usize) -> Kind {
        match index < self.apps {
            true => Kind::App,
            false => Kind::File,
        }
    }

    /// Looks for what the field asks for: the answers the runners are sure
    /// of first, then the applications, the files once enough letters
    /// are written, and the other answers last. While nothing is written
    /// the tiles show the applications alone, and the compact form only
    /// what the runners answer.
    fn find(&mut self, cx: &App) {
        self.found = self.shortcuts_found(cx);
        self.arrange();
    }

    /// The rows of the applications and files that match what is written,
    /// best first.
    fn shortcuts_found(&self, cx: &App) -> Vec<Row> {
        let text = self.text(cx);
        let typed = !text.trim().is_empty();
        let (apps, files) = self.shortcuts.split_at(self.apps);
        fn names(shortcuts: &[Shortcut]) -> impl Iterator<Item = &str> {
            shortcuts.iter().map(|shortcut| shortcut.name.as_str())
        }
        let mut matches: Vec<Row> = Vec::new();
        if !typed && self.filter == Filter::Apps {
            return self.listed.iter().copied().map(Row::Shortcut).collect();
        }
        if !typed && self.form == Form::Full && !self.filter.is_of_files() {
            return self.browsed(cx).into_iter().map(Row::Shortcut).collect();
        }
        if typed && !self.filter.is_of_files() {
            let history = cx.try_global::<History>();
            let boost = |name: &str| match (typed, history) {
                (true, Some(history)) => history.boost(&app_key(name)),
                _ => 0,
            };
            let mut found = search(names(apps), &text, boost);
            // The file manager is looked for by what it is, too.
            let own = apps.iter().position(Shortcut::is_files);
            let meant = || {
                let language = Language::of(cx);
                let calls = FILES_CALLED
                    .iter()
                    .flat_map(|name| [name, language.say(name)]);
                { calls }
                    .any(|name| crate::runners::rank(name, &text.trim().to_lowercase()).is_some())
            };
            if let Some(own) = own.filter(|own| !found.contains(own) && meant()) {
                found.insert(0, own);
            }
            matches.extend(found.into_iter().map(Row::Shortcut));
        }
        let question = self.filter.question(&text);
        if self.filter != Filter::Apps && question.chars().count() >= LETTERS_FOR_FILES {
            // What the index found for these very letters is shown as it
            // is: it matches words, each on its own.
            let found: Vec<usize> = match self.answered.as_deref() == Some(&question) {
                true => (0..files.len()).collect(),
                false => {
                    let found = search(names(files), &text, |_| 0).into_iter();
                    found
                        .filter(|&index| self.filter.takes(&files[index].path))
                        .collect()
                }
            };
            let found = found.into_iter().take(FILES_SHOWN);
            matches.extend(found.map(|index| Row::Shortcut(index + self.apps)));
        }
        matches
    }

    /// Puts the rows together: the answers the runners are sure of, the
    /// applications and files found, and the other answers.
    fn arrange(&mut self) {
        let mut matches: Vec<Row> = Vec::new();
        // The favorites and a category are shown without the answers to
        // nothing, such as the documents opened lately.
        let answers = self.filter == Filter::Everything
            && !self.tiled()
            && !(self.browsing() && self.view != View::All);
        let applications = { self.found.iter() }.filter_map(|row| match row {
            Row::Shortcut(index) if *index < self.apps => Some(&*self.shortcuts[*index].name),
            _ => None,
        });
        let applications: Vec<&str> = applications.collect();
        let (first, last): (Vec<usize>, Vec<usize>) = (0..self.answers.len()).partition(|&index| {
            let answer = &self.answers[index];
            answer.score >= STRONG && !begins_a_name(&answer.key, &applications)
        });
        if answers {
            matches.extend(first.into_iter().map(Row::Answer));
        }
        matches.extend_from_slice(&self.found);
        if answers {
            matches.extend(last.into_iter().map(Row::Answer));
        }
        self.matches = matches;
        if self.selected >= self.matches.len() {
            self.selected = self.matches.len().saturating_sub(1);
        }
    }

    fn select(&mut self, row: usize, cx: &mut Context<Self>) {
        let row = row.min(self.matches.len().saturating_sub(1));
        if row != self.selected {
            self.selected = row;
            cx.notify();
        }
        self.point();
    }

    /// Selects the entry `steps` away, if there is one that far before,
    /// and scrolls it into view.
    fn step(&mut self, steps: isize, cx: &mut Context<Self>) {
        let Some(wanted) = self.selected.checked_add_signed(steps) else {
            return;
        };
        self.moved = true;
        self.select(wanted, cx);
        let row = match self.tiled() {
            true => self.tile_height(),
            false => cx.global::<Theme>().launcher.row_height,
        };
        let viewport = self.scroll.bounds().size.height;
        let top = row * (self.selected / self.columns) as f32;
        let scrolled = -self.scroll.offset().y;
        let wanted = scrolled.clamp(top + row - viewport, top).max(px(0.));
        self.scroll.set_offset(point(px(0.), -wanted));
        cx.notify();
    }

    /// Does what the entry in `row` does, as Enter or a click asks with
    /// `keys` held, and closes the popup this is shown in. An answer that
    /// loses something waits for a second time first.
    fn launch(&mut self, row: usize, keys: &Modifiers, cx: &mut Context<Self>) {
        let (admin, terminal) = modified(keys);
        match self.matches.get(row).copied() {
            Some(Row::Shortcut(index)) => {
                let shortcut = self.shortcuts[index].clone();
                if self.kind(index) == Kind::App {
                    History::chose(&app_key(&shortcut.name), cx);
                }
                if admin && !shortcut.is_files() {
                    Launch::new(&shortcut.path)
                        .verb("runas")
                        .named(format!("`{}`", shortcut.name))
                        .start();
                } else if !Files::open_folder(&shortcut.path, cx) {
                    Files::launch(&shortcut, cx);
                }
            }
            Some(Row::Answer(index)) => {
                let answer = &self.answers[index];
                let action = answer.action.clone();
                if action.needs_confirmation() && self.armed.as_ref() != Some(&action) {
                    self.armed = Some(action);
                    cx.notify();
                    return;
                }
                self.armed = None;
                if action == AnswerAction::Nothing {
                    return;
                }
                // The help puts the name of a runner in the field, to go
                // on typing after it.
                if let AnswerAction::Insert(text) = &action {
                    self.field.update(cx, |field, cx| field.put_text(text, cx));
                    return;
                }
                History::chose(&answer.key, cx);
                action.perform(admin, terminal, cx);
            }
            None => return,
        }
        cx.defer(Popups::close);
    }

    /// Copies what the selected answer gives to copy, where the field has
    /// nothing selected to copy itself.
    fn copy(&mut self, cx: &mut Context<Self>) {
        if self.field.read(cx).has_selection() {
            return;
        }
        let Some(Row::Answer(index)) = self.matches.get(self.selected).copied() else {
            return;
        };
        if let Some(copy) = self.answers[index].copy.clone() {
            cx.write_to_clipboard(ClipboardItem::new_string(copy));
        }
    }

    /// Opens the menu of the application or file in `row` at `at`, a
    /// point of the window; the answers of the runners have none.
    fn open_menu(&mut self, row: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(Row::Shortcut(index)) = self.matches.get(row).copied() else {
            return;
        };
        let kind = match self.kind(index) {
            Kind::App => ItemKind::App,
            Kind::File => ItemKind::File,
        };
        let shortcut = self.shortcuts[index].clone();
        self.select(row, cx);
        let make = |cx: &mut Context<AppMenu>| AppMenu::new(shortcut, kind, None, cx);
        self.menu
            .open(at, make, |this: &mut Self| &mut this.menu, cx);
    }

    /// Where the menu of the selected entry opens from the keyboard: at
    /// the lower left of its row or tile, in the window.
    fn menu_point(&self, cx: &App) -> Point<Pixels> {
        let list = self.scroll.bounds();
        let (row, part) = match self.tiled() {
            true => (self.tile_height(), list.size.width / self.columns as f32),
            false => (cx.global::<Theme>().launcher.row_height, px(0.)),
        };
        let line = (self.selected / self.columns) as f32;
        let across = (self.selected % self.columns) as f32;
        let top = list.origin.y + self.scroll.offset().y + row * (line + 1.);
        point(list.origin.x + part * across + px(16.), top)
    }

    /// Handles the keys that are not text; text goes to the field.
    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keys = &event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            "menu" => self.open_menu(self.selected, self.menu_point(cx), cx),
            "f10" if keys.shift => self.open_menu(self.selected, self.menu_point(cx), cx),
            "escape" => cx.defer(Popups::close),
            "enter" => self.launch(self.selected, keys, cx),
            "tab" if self.filters => {
                let steps = if keys.shift { -1 } else { 1 };
                self.choose_filter(self.filter.beside(steps), cx);
            }
            "c" if keys.control && !keys.shift => self.copy(cx),
            "down" => self.step(self.columns as isize, cx),
            "up" => self.step(-(self.columns as isize), cx),
            // The field is empty while there are tiles, so these keys
            // have no caret to move.
            "right" if self.tiled() => self.step(1, cx),
            "left" if self.tiled() => self.step(-1, cx),
            // The field is empty here too: the arrows go through the
            // categories.
            "right" if self.browsing() && self.view == View::Categories => {
                self.choose_group(self.group + 1, cx);
            }
            "left" if self.browsing() && self.view == View::Categories => {
                self.choose_group(self.group.saturating_sub(1), cx);
            }
            _ => {}
        }
    }

    /// What the entry in `row` is called.
    fn name_of(&self, row: usize) -> SharedString {
        match self.matches[row] {
            Row::Shortcut(index) => self.shortcuts[index].name.clone().into(),
            Row::Answer(index) => self.answers[index].title.clone().into(),
        }
    }

    /// Whether only the field is shown, as nothing was asked yet: a search
    /// over the desktop is one line until something is typed.
    fn is_one_line(&self, theme: &Theme) -> bool {
        self.form == Form::Compact
            && self.written.trim().is_empty()
            && self.filter == Filter::Everything
            && (self.matches.is_empty() || theme.controls == Controls::MacOs)
    }

    /// The icon of the entry in `row`, `size` wide and high: a blank
    /// square where none was looked for yet, its first letter where there
    /// is none.
    fn render_icon(
        &self,
        row: usize,
        size: Pixels,
        theme: &Theme,
        cx: &Context<Self>,
    ) -> AnyElement {
        let icons = cx.global::<AppIcons>();
        let image = match self.matches[row] {
            Row::Shortcut(index) => {
                let shortcut = &self.shortcuts[index];
                match self.kind(index) {
                    Kind::App => {
                        let known = icons.has(&shortcut.path);
                        self.icons
                            .allows(known)
                            .then(|| icons.of_shortcut(shortcut))
                            .flatten()
                    }
                    Kind::File => {
                        let known = icons.has_of_file(&shortcut.path);
                        self.icons
                            .allows(known)
                            .then(|| icons.of_file(&shortcut.path))
                            .flatten()
                    }
                }
            }
            Row::Answer(index) => {
                let answer = &self.answers[index];
                let file = answer.icon.as_deref();
                let program = file.is_some_and(|file| {
                    { file.extension() }.is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                });
                let image = file.and_then(|file| match program {
                    true => {
                        let known = icons.has(file);
                        self.icons
                            .allows(known)
                            .then(|| icons.of_executable(file))
                            .flatten()
                    }
                    false => {
                        let known = icons.has_of_file(file);
                        self.icons
                            .allows(known)
                            .then(|| icons.of_file(file))
                            .flatten()
                    }
                });
                if image.is_none() {
                    return glyph_box(size, theme, answer.glyph, theme.colors.primary);
                }
                image
            }
        };
        match image {
            Some(image) => match self.matches[row] {
                Row::Shortcut(index) if self.kind(index) == Kind::App => {
                    program_icon(image, size, theme, cx)
                }
                _ => img(image).size(size).flex_none().into_any_element(),
            },
            None => match self.icons.owed() {
                // It may yet be found in one of the next frames.
                true => div().size(size).flex_none().into_any_element(),
                false => letter_box(size, theme, &self.name_of(row)),
            },
        }
    }

    /// How high a row of tiles is in the list as it was drawn last.
    fn tile_height(&self) -> Pixels {
        let viewport = self.scroll.bounds().size.height;
        px(tile_row(viewport.into(), self.tile.height.into()))
    }

    /// The application in `row` as a tile: its icon over its name.
    fn render_tile(
        &self,
        row: usize,
        theme: &Theme,
        lit: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Row::Shortcut(index) = self.matches[row] else {
            return div().into_any_element();
        };
        let columns = self.columns;
        let part = 1. / columns as f32;
        let height = self.tile_height();
        let name = self.shortcuts[index].name.clone();
        let pin = self.render_pin(row, row == lit, theme, cx).map(|pin| {
            div()
                .absolute()
                .top(theme.spacing.tiny)
                .right(theme.spacing.tiny)
                .child(pin)
        });
        div()
            .id(("launcher-tile", row))
            .absolute()
            .top(height * (row / columns) as f32)
            .left(relative(part * (row % columns) as f32))
            .w(relative(part))
            .h(height)
            .px(theme.spacing.small)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme.spacing.small)
            .child(self.render_icon(row, self.tile.icon, theme, cx))
            .child(
                div()
                    .max_w_full()
                    .text_size(theme.typography.label_size)
                    .child(one_line(SharedString::new(name))),
            )
            .children(pin)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.open_menu(row, event.position, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.select(row, cx)))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                this.launch(row, &event.modifiers(), cx);
            }))
            .into_any_element()
    }

    /// What the row in `row` is called and what it says beside that, in
    /// which color.
    fn describe(&self, row: usize, cx: &App) -> (String, Option<(String, Hsla, Pixels)>) {
        let theme = cx.global::<Theme>();
        let language = Language::of(cx);
        match self.matches[row] {
            Row::Shortcut(index) => {
                let shortcut = &self.shortcuts[index];
                // A file says where it lies.
                let folder = match self.kind(index) {
                    Kind::App => None,
                    Kind::File => folder_of(&shortcut.path),
                };
                let side =
                    folder.map(|folder| (folder, theme.colors.on_surface_variant, FOLDER_WIDTH));
                (shortcut.name.clone(), side)
            }
            Row::Answer(index) => {
                let answer = &self.answers[index];
                let armed = self.armed.as_ref() == Some(&answer.action);
                let side = match armed {
                    true => (
                        language.say("Press Enter again to confirm").to_owned(),
                        theme.colors.primary,
                        DETAIL_WIDTH,
                    ),
                    false => (
                        answer.detail.clone(),
                        theme.colors.on_surface_variant,
                        DETAIL_WIDTH,
                    ),
                };
                (answer.title.clone(), Some(side))
            }
        }
    }

    fn render_row(
        &self,
        row: usize,
        theme: &Theme,
        top: Pixels,
        lit: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (name, side) = self.describe(row, cx);
        let side = side.map(|(text, color, width)| {
            div()
                .flex_none()
                .max_w(width)
                .text_size(theme.typography.label_size)
                .text_color(color)
                .child(one_line(SharedString::new(text)))
        });
        let image = self.render_icon(row, theme.launcher.icon_size, theme, cx);
        let button = match self.matches[row] {
            Row::Shortcut(_) => self.render_pin(row, row == lit, theme, cx),
            Row::Answer(_) => self.render_answer_button(row, row == lit, theme, cx),
        };
        div()
            .id(("launcher-row", row))
            .absolute()
            .top(top)
            .w_full()
            .h(theme.launcher.row_height)
            .px(theme.spacing.medium)
            .flex()
            .items_center()
            .gap(theme.spacing.medium)
            .child(image)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(one_line(SharedString::new(name))),
            )
            .children(side)
            .children(button)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.open_menu(row, event.position, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.select(row, cx)))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                this.launch(row, &event.modifiers(), cx);
            }))
            .into_any_element()
    }

    /// The button that pins the application of `row` to the Start menu or
    /// unpins it. It is there on the row the highlight is on (`lit`) and on
    /// pinned ones, and only if something shows the pins.
    fn render_pin(
        &self,
        row: usize,
        lit: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        // Only applications are pinned.
        let Row::Shortcut(index) = self.matches[row] else {
            return None;
        };
        if self.kind(index) != Kind::App {
            return None;
        }
        let name = self.shortcuts[index].name.clone();
        let pins = self.pins.read(cx);
        let pinned = pins.holds(&name);
        if !pins.is_shown() || !(pinned || lit) {
            return None;
        }
        let (glyph, color) = if pinned {
            (ICON_PINNED, theme.colors.primary)
        } else {
            (ICON_PIN, theme.colors.on_surface_variant)
        };
        let button = round_button(("launcher-pin", row), theme, glyph, color).on_click(
            cx.listener(move |this, _, _, cx| {
                // The row under the button would start the application.
                cx.stop_propagation();
                this.pins.update(cx, |pins, cx| pins.toggle(&name, cx));
            }),
        );
        Some(button.into_any_element())
    }

    /// The button of the second thing the answer in `row` does, such as
    /// copying its result or closing its window, on the row the highlight
    /// is on.
    fn render_answer_button(
        &self,
        row: usize,
        lit: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Row::Answer(index) = self.matches[row] else {
            return None;
        };
        let (glyph, action) = self.answers[index].button.clone()?;
        if !lit {
            return None;
        }
        let color = theme.colors.on_surface_variant;
        let button = round_button(("launcher-answer", row), theme, glyph, color).on_click(
            cx.listener(move |this, _, _, cx| {
                // The row under the button would do its own action.
                cx.stop_propagation();
                action.perform(false, false, cx);
                // A closed window leaves the answers.
                if let AnswerAction::Close(_) = action {
                    this.consult(cx);
                }
            }),
        );
        Some(button.into_any_element())
    }

    /// What the list shows while it has no rows.
    /// The chosen entry, shown beside the list where there is room.
    fn render_preview(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Preview>> {
        if window.viewport_size().width < preview::ROOM {
            return None;
        }
        let icons = cx.global::<AppIcons>();
        let (shown, icon) = match *self.matches.get(self.selected)? {
            Row::Shortcut(index) => {
                let shortcut = &self.shortcuts[index];
                match self.kind(index) {
                    Kind::App => {
                        let note = Language::of(cx).say("Application").to_owned();
                        let name = shortcut.name.clone();
                        (Shown::Other { name, note }, icons.of_shortcut(shortcut))
                    }
                    Kind::File => (
                        Shown::File(shortcut.path.clone()),
                        icons.of_file(&shortcut.path),
                    ),
                }
            }
            Row::Answer(index) => {
                let answer = &self.answers[index];
                let (name, note) = (answer.title.clone(), answer.detail.clone());
                match answer.icon.as_ref().filter(|file| file.is_file()) {
                    Some(file) => (Shown::File(file.clone()), icons.of_file(file)),
                    None => (Shown::Other { name, note }, None),
                }
            }
        };
        let preview = match &self.preview {
            Some(preview) => preview.clone(),
            None => cx.new(|cx| Preview::new(window, cx)),
        };
        preview.update(cx, |preview, cx| preview.show(shown, icon, cx));
        self.preview = Some(preview.clone());
        Some(preview)
    }

    fn render_empty(&self, theme: &Theme, cx: &Context<Self>) -> AnyElement {
        let language = Language::of(cx);
        let said = match (self.form, self.written.trim().is_empty()) {
            (Form::Compact, true) => {
                language.say("Applications, windows, commands, calculations and more")
            }
            (Form::Full, true) => views::empty_text(self.view, language),
            _ => language.say("Nothing matches"),
        };
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.colors.on_surface_variant)
            .child(said)
            .into_any_element()
    }

    fn render_list(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.matches.is_empty() {
            return self.render_empty(theme, cx);
        }
        // Tiles stand as many in a row as the list is wide for, which
        // is known once it was drawn.
        let tiled = self.tiled();
        let columns = match tiled {
            true => {
                let width = self.scroll.bounds().size.width;
                let width = match width > px(0.) {
                    true => width,
                    false => window.viewport_size().width,
                };
                tiles_across(f32::from(width), self.tile.least_width)
            }
            false => 1,
        };
        if columns != self.columns {
            self.columns = columns;
            self.point();
        }
        let row = match tiled {
            true => self.tile_height(),
            false => theme.launcher.row_height,
        };
        let count = self.matches.len();
        let lines = count.div_ceil(columns);
        let (first, shown) = visible_rows(
            lines,
            f32::from(row),
            -f32::from(self.scroll.offset().y),
            f32::from(self.scroll.bounds().size.height),
        );
        // The highlight moves to the selected entry; what goes with it
        // is drawn on the entry it has reached.
        let at = self.highlight.value(window).max(0.);
        let across = self.across.value(window).max(0.);
        let lit = at.round() as usize * columns + across.round() as usize;
        let part = 1. / columns as f32;
        let highlight = div()
            .absolute()
            .top(row * at)
            .left(relative(part * across))
            .w(relative(part))
            .h(row)
            .rounded(theme.shape.medium)
            .bg(theme.colors.secondary_container);
        self.icons.renew();
        let entries = first * columns..((first + shown) * columns).min(count);
        let rows: Vec<AnyElement> = entries
            .map(|index| match tiled {
                true => self.render_tile(index, theme, lit, cx),
                false => self.render_row(index, theme, row * index as f32, lit, cx),
            })
            .collect();
        // The rows that went without an icon get it in the next frames.
        if self.icons.owed() {
            window.request_animation_frame();
        }
        div()
            .id("launcher-list")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(row * lines as f32)
                    .child(highlight)
                    .children(rows),
            )
            .into_any_element()
    }
}

/// A tile of `size` with the first letter of `name`, for what has no icon.
fn letter_box(size: Pixels, theme: &Theme, name: &str) -> AnyElement {
    let letter: String = { name.trim().chars() }
        .take(1)
        .flat_map(char::to_uppercase)
        .collect();
    div()
        .size(size)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(size * 0.22)
        .bg(theme.colors.surface_container_highest)
        .text_color(theme.colors.on_surface_variant)
        .text_size(size * 0.5)
        .font_weight(ui::STRONG)
        .child(SharedString::from(letter))
        .into_any_element()
}

/// A square of `size` with `glyph` in its middle, in `color`.
fn glyph_box(size: Pixels, theme: &Theme, glyph: &'static str, color: Hsla) -> AnyElement {
    div()
        .size(size)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .text_color(color)
        .child(icon(theme, glyph))
        .into_any_element()
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        if !self.focused {
            self.focused = true;
            self.field.read(cx).focus(window);
        }
        if self.is_one_line(&theme) {
            return div()
                .flex_none()
                .flex()
                .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
                .child(self.field.clone());
        }
        let browsing = self.browsing();
        let first = match self.home.is_empty() {
            true => View::All,
            false => View::Home,
        };
        let corner = (self.corner && browsing).then(|| {
            views::render_corner(self.view, &theme, cx, |this: &mut Self, view, cx| {
                this.choose_view(view, cx);
            })
        });
        let tabs = (self.tabs && !self.corner && browsing).then(|| {
            views::render_tabs(first, self.view, &theme, cx, |this: &mut Self, view, cx| {
                this.choose_view(view, cx);
            })
        });
        let filters = (self.filters && !(browsing && self.form == Form::Full)).then(|| {
            filters::render_filters(self.filter, &theme, cx, |this: &mut Self, filter, cx| {
                this.choose_filter(filter, cx);
            })
        });
        let list = match self.at_home() {
            true => div()
                .id("launcher-home")
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_col()
                .gap(theme.spacing.medium)
                .overflow_y_scroll()
                .track_scroll(&self.home_scroll)
                .children(self.home.iter().cloned())
                .into_any_element(),
            false => self.render_list(&theme, window, cx),
        };
        let body = match browsing && self.view == View::Categories {
            true => div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .gap(theme.spacing.small)
                .child(views::render_rail(
                    &self.groups,
                    self.group,
                    &theme,
                    cx,
                    |this: &mut Self, group, cx| {
                        this.choose_group(group, cx);
                    },
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(list),
                )
                .into_any_element(),
            false => list,
        };
        let preview = match self.previews && !browsing && !self.matches.is_empty() {
            true => self.render_preview(window, cx),
            false => None,
        };
        let body = match preview {
            Some(preview) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(theme.spacing.medium)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(body),
                )
                .child(div().flex_none().w(preview::WIDTH).h_full().child(preview))
                .into_any_element(),
            None => body,
        };
        // What is shown comes in as it takes the place of something else,
        // not with every letter.
        let shown = match (browsing, self.at_home()) {
            (false, _) => "launcher-found".to_owned(),
            (true, true) => "launcher-at-home".to_owned(),
            (true, false) => format!("launcher-{:?}-{:?}", self.view, self.group),
        };
        let body = arriving(SharedString::from(shown), body);
        // Home has the button beside its first title, another view under a
        // title of its own.
        let (title, aside) = match self.at_home() {
            true => (None, corner),
            false => (corner, None),
        };
        div()
            .map(|all| match self.form {
                Form::Full => all.flex_1().min_h(px(0.)),
                // Its popup is as high as what it holds.
                Form::Compact => all.flex_none().h(popup::room(&theme, window)),
            })
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .child(div().flex_none().flex().child(self.field.clone()))
            .children(filters)
            .children(tabs)
            .children(title)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .child(body)
                    .children(aside.map(|aside| div().absolute().top_0().right_0().child(aside))),
            )
            .children(self.menu.render())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(title: &str, score: u16, key: &str) -> Answer {
        Answer::new(title, "", "", score, AnswerAction::Nothing).keyed(key)
    }

    #[test]
    fn better_matches_come_first() {
        let names = ["Paint", "Notepad", "Windows Terminal", "Terminal Preview"];
        let found = search(names.into_iter(), " TE ", |_| 0);
        // Starts with it, then a word starts with it, then merely contains.
        assert_eq!(found, [3, 2, 1]);
        assert_eq!(search(names.into_iter(), "", |_| 0).len(), 4);
        assert!(search(names.into_iter(), "xyz", |_| 0).is_empty());
    }

    #[test]
    fn what_was_chosen_before_comes_first_among_equals() {
        let names = ["Terminal Preview", "Terminal"];
        let boost = |name: &str| if name == "Terminal" { 40 } else { 0 };
        assert_eq!(search(names.into_iter(), "term", boost), [1, 0]);
        // A better match stays before a name chosen often.
        let names = ["Windows Terminal", "Terminal"];
        let boost = |name: &str| if name == "Windows Terminal" { 150 } else { 0 };
        assert_eq!(search(names.into_iter(), "term", boost), [1, 0]);
    }

    #[test]
    fn whole_rows_of_tiles_fill_the_list() {
        assert_eq!(tile_row(600., 136.), 150.);
        // Until the list was drawn, and in one lower than a row.
        assert_eq!((tile_row(0., 136.), tile_row(90., 136.)), (136., 136.));
    }

    #[test]
    fn a_command_gives_way_to_the_application_it_begins() {
        let found = ["Tessera Files"];
        assert!(begins_a_name("command:tessera fi", &found));
        assert!(!begins_a_name("command:notepad a.txt", &found));
        assert!(!begins_a_name("calc:tessera fi", &found));
    }

    #[test]
    fn answers_are_ordered_by_their_score_and_their_history() {
        let answers = vec![
            answer("page", 400, "settings:Sound"),
            answer("result", 900, ""),
            answer("window", 700, "window"),
        ];
        let boost = |key: &str| if key == "settings:Sound" { 150 } else { 0 };
        let titles: Vec<String> = { ranked(answers, boost).into_iter() }
            .map(|answer| answer.title)
            .collect();
        assert_eq!(titles, ["result", "window", "page"]);
    }

    #[test]
    fn the_keys_held_with_enter_choose_how_a_command_runs() {
        let keys = |control: bool, shift: bool| Modifiers {
            control,
            shift,
            ..Modifiers::default()
        };
        assert_eq!(modified(&keys(false, false)), (false, false));
        assert_eq!(modified(&keys(false, true)), (false, true));
        assert_eq!(modified(&keys(true, true)), (true, false));
        assert_eq!(modified(&keys(true, false)), (false, false));
    }

    #[test]
    fn files_are_found_under_a_folder_without_the_hidden_ones() {
        let folder = std::env::temp_dir().join(format!("tessera-files-{}", std::process::id()));
        let inner = folder.join("one").join("two").join("three").join("four");
        fs::create_dir_all(&inner).unwrap();
        fs::create_dir_all(folder.join(".git")).unwrap();
        fs::write(folder.join("Report.txt"), "").unwrap();
        fs::write(folder.join(".git").join("config"), "").unwrap();
        fs::write(folder.join("one").join("notes.md"), "").unwrap();
        fs::write(inner.join("deep.txt"), "").unwrap();
        let found = files_under(std::slice::from_ref(&folder));
        fs::remove_dir_all(&folder).unwrap();
        let mut names: Vec<&str> = found.iter().map(|file| file.name.as_str()).collect();
        // The first level comes before what lies deeper.
        assert!(names[..2].contains(&"Report.txt") && names[..2].contains(&"one"));
        names.sort_unstable();
        // What is in `four` lies too deep, and `.git` is left out.
        assert_eq!(
            names,
            ["Report.txt", "four", "notes.md", "one", "three", "two"]
        );
        let notes = found.iter().find(|file| file.name == "notes.md").unwrap();
        assert_eq!(folder_of(&notes.path).as_deref(), Some("one"));
    }

    #[test]
    fn a_folder_may_be_named_from_the_folder_of_the_user() {
        assert_eq!(folder_named("D:/music"), PathBuf::from("D:/music"));
        if let Some(home) = std::env::var_os("USERPROFILE") {
            assert_eq!(
                folder_named("~/Documents"),
                PathBuf::from(home).join("Documents")
            );
        }
    }

    #[test]
    fn a_wider_list_holds_more_tiles_in_a_row() {
        assert_eq!(tiles_across(0., TILE.least_width), 1);
        assert_eq!(tiles_across(390., TILE.least_width), 3);
        assert_eq!(tiles_across(608., TILE.least_width), 6);
        assert_eq!(tiles_across(4000., TILE.least_width), TILES_IN_A_ROW);
    }

    #[test]
    fn only_rows_in_view_are_drawn() {
        assert_eq!(visible_rows(100, 40., 0., 0.), (0, ROWS_BEFORE_LAYOUT));
        assert_eq!(visible_rows(100, 40., 90., 200.), (2, 6));
        assert_eq!(visible_rows(100, 40., 3900., 200.), (97, 3));
        assert_eq!(visible_rows(3, 40., 0., 200.), (0, 3));
    }
}
