// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The applications, each with its icon and a button that chooses another
//! picture for it, shown under **Application icons** in the settings.

use gpui::{
    AnyElement, AnyView, App, AppContext, AsyncApp, Context, Entity, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window, div,
};

use crate::field::TextField;
use crate::i18n::Language;
use crate::icons::own::{self, Application};
use crate::icons::{AppIcons, IconBudget};
use crate::modules::settings::Settings;
use crate::platform::{AppWindow, ShellThread, program_name};
use crate::popup::Popups;
use crate::shell::Shell;
use crate::theme::Theme;
use crate::ui::focus::{KeyboardStop, Stops};
use crate::ui::{STRONG, chip, list_row, one_line, round_button, tooltip};

/// The page of the settings the list is on.
pub const PAGE: &str = "Application icons";

/// How many icons are looked for while one frame is drawn.
const ICONS_PER_FRAME: usize = 3;

/// How many applications are listed at first, and with each click more.
const STEP: usize = 20;

const ICON_APP: &str = "\u{ecaa}";
const ICON_RESET: &str = "\u{e7a7}";
const ICON_SEARCH: &str = "\u{e721}";

/// A new list of the applications.
pub fn list(cx: &mut App) -> AnyView {
    cx.new(ApplicationIcons::new).into()
}

/// A control of the list.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Stop {
    Choose(String),
    Reset(String),
    More,
}

struct ApplicationIcons {
    /// `None` until they were read.
    applications: Option<Vec<Application>>,
    search: Entity<TextField>,
    /// How many of those found are listed.
    most: usize,
    /// Why the last change was not made.
    failure: Option<SharedString>,
    /// The icons the frame being drawn may still look for.
    icons: IconBudget,
    stops: Stops<Stop>,
}

impl ApplicationIcons {
    fn new(cx: &mut Context<Self>) -> Self {
        let running: Vec<_> = { AppWindow::enumerate().into_iter() }
            .filter_map(|window| window.executable)
            .collect();
        let read = ShellThread::call(move || {
            let running = running.into_iter().map(|path| {
                let name = program_name(&path);
                (path, name)
            });
            Application::all(running.collect())
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let read = read.recv().await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.applications = Some(read);
                cx.notify();
            })
            .ok();
        })
        .detach();
        let hint = Language::of(cx).say("Find an application");
        let search = cx.new(|cx| TextField::new(hint.into(), cx).with_glyph(ICON_SEARCH));
        cx.observe(&search, |this: &mut Self, _, cx| {
            this.most = STEP;
            cx.notify();
        })
        .detach();
        Self {
            applications: None,
            search,
            most: STEP,
            failure: None,
            icons: IconBudget::new(ICONS_PER_FRAME),
            stops: Stops::default(),
        }
    }

    /// Has Windows ask for a picture for the application `key`; the
    /// settings open again on this page after it.
    fn choose(key: String, cx: &mut App) {
        let prompt = Language::of(cx).say("Choose an icon");
        Popups::choose_path(false, prompt.into(), cx, move |picture, cx| {
            let Some(picture) = picture else {
                Settings::open_at(PAGE, None, cx);
                return;
            };
            let chosen =
                { cx.background_executor() }.spawn(async move { own::choose(&key, &picture) });
            cx.spawn(async move |cx: &mut AsyncApp| {
                let chosen = chosen.await;
                cx.update(|cx| {
                    match &chosen {
                        Ok(()) => Shell::config_changed(cx),
                        Err(error) => report!("the icon is not taken: {error}"),
                    }
                    if chosen.is_err() {
                        cx.set_global(Refused);
                    }
                    Settings::open_at(PAGE, None, cx);
                })
                .ok();
            })
            .detach();
        });
    }

    fn reset(&mut self, key: &str, cx: &mut Context<Self>) {
        self.failure = own::reset(key).err().map(Into::into);
        cx.defer(Shell::config_changed);
        cx.notify();
    }

    fn row(
        &mut self,
        application: &Application,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let language = Language::of(cx);
        let Application { shortcut, key } = application;
        let icons = cx.global::<AppIcons>();
        let chosen = icons.is_chosen(key);
        let image = { self.icons.allows(icons.has(&shortcut.path)) }
            .then(|| icons.of_shortcut(shortcut))
            .flatten();
        let mark = image.map_or_else(|| ICON_APP.into(), crate::ui::RowMark::Image);
        let name = shortcut.name.clone();
        let row = list_row(theme, mark, chosen, name, key.clone());
        let id = |what: &str| SharedString::from(format!("{what} {key}"));
        let reset = chosen.then(|| {
            let focus = self.stops.of(Stop::Reset(key.clone()), cx);
            let color = theme.colors.on_surface_variant;
            let key = key.clone();
            round_button(id("reset"), theme, ICON_RESET, color)
                .keyboard_stop(&focus, window, cx)
                .tooltip(tooltip(language.say("Its own icon").into()))
                .on_click(cx.listener(move |this, _, _, cx| this.reset(&key, cx)))
        });
        let focus = self.stops.of(Stop::Choose(key.clone()), cx);
        let key = key.clone();
        let choose = chip(id("choose"), theme, language.say("Choose an icon"), false)
            .keyboard_stop(&focus, window, cx)
            .on_click(move |_, _, cx| Self::choose(key.clone(), cx));
        row.children(reset).child(choose).into_any_element()
    }
}

/// That the picture chosen last could not be used, for the list to say
/// once the settings are open again.
struct Refused;

impl gpui::Global for Refused {}

/// The applications `typed` finds, those with an icon of the user first.
fn found(
    applications: &[Application],
    typed: &str,
    is_chosen: impl Fn(&str) -> bool,
) -> Vec<Application> {
    let typed = typed.to_lowercase();
    let holds = |one: &&Application| {
        let name = one.shortcut.name.to_lowercase();
        { typed.split_whitespace() }.all(|word| name.contains(word) || one.key.contains(word))
    };
    let mut found: Vec<_> = applications.iter().filter(holds).cloned().collect();
    found.sort_by_key(|one| !is_chosen(&one.key));
    found
}

impl Render for ApplicationIcons {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        if cx.has_global::<Refused>() {
            cx.remove_global::<Refused>();
            let refused = "The picture could not be used. It can be a PNG, JPEG or ICO file.";
            self.failure = Some(language.say(refused).into());
        }
        let quiet = |text: &'static str| {
            div()
                .text_color(theme.colors.on_surface_variant)
                .child(one_line(language.say(text)))
        };
        let frame = div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .child(self.search.clone())
            .children(self.failure.clone().map(|failure| {
                div()
                    .font_weight(STRONG)
                    .text_color(theme.colors.error)
                    .child(failure)
            }));
        let Some(applications) = &self.applications else {
            return frame.child(quiet("Reading…"));
        };
        let typed = self.search.read(cx).text();
        let icons = cx.global::<AppIcons>();
        let found = found(applications, &typed, |key| icons.is_chosen(key));
        if found.is_empty() {
            return frame.child(quiet("Nothing was found."));
        }
        self.icons.renew();
        let rows: Vec<AnyElement> = { found.iter().take(self.most) }
            .map(|application| self.row(application, &theme, window, cx))
            .collect();
        // The rows that went without an icon get it in the next frames.
        if self.icons.owed() {
            window.request_animation_frame();
        }
        let more = (found.len() > self.most).then(|| {
            let focus = self.stops.of(Stop::More, cx);
            let more = chip("more", &theme, language.say("Show more"), false)
                .keyboard_stop(&focus, window, cx)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.most += STEP;
                    cx.notify();
                }));
            div().flex().justify_center().child(more)
        });
        frame.children(rows).children(more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::Shortcut;

    #[test]
    fn those_with_a_chosen_icon_are_found_first() {
        let application = |name: &str, key: &str| Application {
            shortcut: Shortcut {
                name: name.to_owned(),
                path: key.into(),
            },
            key: key.to_owned(),
        };
        let all = [
            application("Блокнот", "notepad.exe"),
            application("Почта", "mail.lnk"),
        ];
        let names = |typed| {
            let found = found(&all, typed, |key| key == "mail.lnk");
            found.into_iter().map(|one| one.key).collect::<Vec<_>>()
        };
        assert_eq!(names(""), ["mail.lnk", "notepad.exe"]);
        assert_eq!(names("БЛОК"), ["notepad.exe"]);
        assert_eq!(names("notepad"), ["notepad.exe"]);
        assert!(names("нет такого").is_empty());
    }
}
