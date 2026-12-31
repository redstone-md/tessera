// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The releases of Tessera: looks for a newer one, puts it in the place of
//! the program and tells the user, as `[update]` says. It is used from the
//! next start on; Tessera never starts again by itself.

mod config;
mod package;
mod version;

use std::path::PathBuf;
use std::time::Duration;

use gpui::{App, AsyncApp, BorrowAppContext, Global};

use crate::banners::{Banners, Notice, NoticeAction};
use crate::extension::http::download;
use crate::i18n::Language;
use crate::platform::{Installation, Shortcut};
pub use config::UpdateConfig;
use version::{TAG_MARK, Version, newer_release};

/// The version of the program running.
pub const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// How long after the start the releases are first asked for, so that the
/// start itself is not held up.
const FIRST_CHECK: Duration = Duration::from_secs(20);

/// The most of the list of releases that is read.
const FEED_LIMIT: u64 = 1 << 20;

const ICON_UPDATE: &str = "\u{e896}";

/// How it stands with the releases.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// They were not asked for yet.
    #[default]
    Unknown,
    Checking,
    /// None is newer.
    Current,
    /// This one is newer.
    Found(String),
    /// This one is being fetched.
    Fetching(String),
    /// This one is in place and used from the next start on.
    Ready(String),
    /// The releases could not be read.
    Unread(String),
    /// This one could not be put in place, and why.
    Failed(String, String),
}

/// What follows once a release is in place.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// The user is told, and starts Tessera again when they like.
    Tell,
    /// Tessera starts again at once, as the user asked for the update.
    Restart,
}

/// The releases of Tessera, for whoever shows how it stands with them.
#[derive(Default)]
pub struct Releases {
    config: UpdateConfig,
    stage: Stage,
    /// Counts the changes of the configuration: what an earlier one
    /// started to wait for no longer counts.
    generation: u64,
    /// The release the user was told of, so that each is told of once.
    told: Option<String>,
}

impl Global for Releases {}

impl Releases {
    /// Takes `[update]` and looks for releases from now on, as often as it
    /// says.
    pub fn start(config: &UpdateConfig, cx: &mut App) {
        cx.background_executor()
            .spawn(async {
                if let Ok(executable) = std::env::current_exe() {
                    package::clear(&executable);
                }
                Installation::tell_version(RUNNING);
            })
            .detach();
        cx.set_global(Self::default());
        Self::follow(config.clone(), cx);
    }

    /// Takes a changed `[update]`.
    pub fn configure(config: &UpdateConfig, cx: &mut App) {
        if cx.global::<Self>().config != *config {
            Self::follow(config.clone(), cx);
        }
    }

    fn follow(config: UpdateConfig, cx: &mut App) {
        let every = Duration::from_secs_f64(config.hours.clamp(1., 24. * 365.) * 3600.);
        let looks = config.check;
        let generation = cx.update_global(|this: &mut Self, _| {
            this.config = config;
            this.generation += 1;
            this.generation
        });
        if !looks {
            return;
        }
        cx.spawn(async move |cx: &mut AsyncApp| {
            cx.background_executor().timer(FIRST_CHECK).await;
            loop {
                let going = cx.update(|cx| {
                    let going = cx.global::<Self>().generation == generation;
                    if going {
                        Self::check(cx);
                    }
                    going
                });
                if !going.unwrap_or(false) {
                    break;
                }
                cx.background_executor().timer(every).await;
            }
        })
        .detach();
    }

    pub fn stage(cx: &App) -> Stage {
        cx.try_global::<Self>()
            .map(|this| this.stage.clone())
            .unwrap_or_default()
    }

    fn enter(stage: Stage, cx: &mut App) {
        cx.global_mut::<Self>().stage = stage;
    }

    /// Looks for a newer release now, unless one is being fetched or is in
    /// place already.
    pub fn check(cx: &mut App) {
        let this = cx.global::<Self>();
        let busy = matches!(
            this.stage,
            Stage::Checking | Stage::Fetching(_) | Stage::Ready(_)
        );
        if busy {
            return;
        }
        let feed = format!("{}/releases.atom", this.repository());
        let previews = this.config.previews;
        Self::enter(Stage::Checking, cx);
        cx.spawn(async move |cx: &mut AsyncApp| {
            let read = cx.background_executor().spawn(async move {
                let feed = download(&feed, FEED_LIMIT)?;
                let running = Version::parse(RUNNING).ok_or("this version has no number")?;
                let feed = String::from_utf8_lossy(&feed);
                Ok::<_, String>(newer_release(&feed, &running, previews))
            });
            let read = read.await;
            cx.update(|cx| match read {
                Ok(None) => Self::enter(Stage::Current, cx),
                Ok(Some(release)) => Self::found(release, cx),
                Err(why) => {
                    report!("the releases were not read: {why}");
                    Self::enter(Stage::Unread(why), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Takes in the newer `release`: puts it in place where that is asked
    /// for, else tells of it.
    fn found(release: String, cx: &mut App) {
        Self::enter(Stage::Found(release.clone()), cx);
        // A program someone builds is not replaced behind their back.
        if cx.global::<Self>().config.install && !cfg!(debug_assertions) {
            Self::install(After::Tell, cx);
            return;
        }
        let language = Language::of(cx);
        let actions = vec![
            NoticeAction::new(language.say("Update"), |cx| {
                Self::install(After::Restart, cx);
            }),
            NoticeAction::new(language.say("What is new"), Self::open_page),
        ];
        Self::tell(release, "Tessera can be updated", actions, cx);
    }

    /// Fetches the release that was found and puts it in place; `after`
    /// says what follows. With one in place already, only that follows.
    pub fn install(after: After, cx: &mut App) {
        let this = cx.global::<Self>();
        let release = match &this.stage {
            Stage::Found(release) | Stage::Failed(release, _) => release.clone(),
            Stage::Ready(_) if after == After::Restart => {
                crate::shell::restart(cx);
                return;
            }
            _ => return,
        };
        let repository = this.repository().to_owned();
        Self::enter(Stage::Fetching(release.clone()), cx);
        cx.spawn(async move |cx: &mut AsyncApp| {
            let wanted = release.clone();
            let fetched = cx.background_executor().spawn(async move {
                let executable = std::env::current_exe().map_err(|error| error.to_string())?;
                package::fetch(&repository, &wanted, &executable)
            });
            let fetched = fetched.await;
            cx.update(|cx| match fetched {
                Ok(()) => Self::installed(release, after, cx),
                Err(why) => {
                    report!("the update was not installed: {why}");
                    Self::enter(Stage::Failed(release.clone(), why), cx);
                    let page =
                        NoticeAction::new(Language::of(cx).say("Open the page"), Self::open_page);
                    Self::tell(release, "Tessera could not update itself", vec![page], cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn installed(release: String, after: After, cx: &mut App) {
        Self::enter(Stage::Ready(release.clone()), cx);
        if after == After::Restart {
            crate::shell::restart(cx);
            return;
        }
        let restart = NoticeAction::new(Language::of(cx).say("Restart now"), crate::shell::restart);
        let title = "The update is used once Tessera starts again";
        Self::tell(release, title, vec![restart], cx);
    }

    /// Tells the user `title` about `release`, once for each release and
    /// each title.
    fn tell(release: String, title: &'static str, actions: Vec<NoticeAction>, cx: &mut App) {
        let key = format!("{release} {title}");
        if cx.global::<Self>().told.as_ref() == Some(&key) {
            return;
        }
        cx.global_mut::<Self>().told = Some(key);
        let notice = Notice {
            app: "Tessera".to_owned(),
            title: Language::of(cx).say(title).to_owned(),
            body: format!("Tessera {release}"),
            glyph: Some(ICON_UPDATE),
            actions,
            ..Notice::default()
        };
        Banners::post(notice, cx);
    }

    fn repository(&self) -> &str {
        self.config.repository.trim_end_matches('/')
    }

    /// Opens the page of the release that was found, or else that of all
    /// of them, in the browser.
    pub fn open_page(cx: &mut App) {
        let this = cx.global::<Self>();
        let page = match &this.stage {
            Stage::Found(release)
            | Stage::Fetching(release)
            | Stage::Ready(release)
            | Stage::Failed(release, _) => format!("{}{TAG_MARK}{release}", this.repository()),
            _ => format!("{}/releases", this.repository()),
        };
        let page = Shortcut {
            name: page.clone(),
            path: PathBuf::from(page),
        };
        page.launch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks GitHub for the releases of Tessera; run by hand.
    #[test]
    #[ignore = "asks github.com"]
    fn the_releases_of_tessera_are_read() {
        let feed = format!("{}/releases.atom", UpdateConfig::default().repository);
        let feed = download(&feed, FEED_LIMIT).unwrap();
        let oldest = Version::parse("0.0.1").unwrap();
        let found = newer_release(&String::from_utf8_lossy(&feed), &oldest, true);
        assert!(found.is_some_and(|name| Version::parse(&name).is_some()));
    }
}
