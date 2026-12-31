// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How it stands with the releases of Tessera, on the card of the
//! updates: the version running, what is known of a newer one, and the
//! button for what can be done about it.

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window, div,
};

use super::{Control, Face, Settings, line_of, note};
use crate::i18n::Language;
use crate::releases::{After, RUNNING, Releases, Stage};
use crate::theme::Theme;

/// The card its settings stand on.
pub(super) const CARD: &str = "Updates";

/// What the button of the card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum UpdateDeed {
    Check,
    Install,
    /// Opens the page of the release.
    Read,
}

impl UpdateDeed {
    pub(super) fn act(self, cx: &mut Context<Settings>) {
        match self {
            Self::Check => Releases::check(cx),
            Self::Install => Releases::install(After::Restart, cx),
            Self::Read => Releases::open_page(cx),
        }
    }
}

impl Settings {
    /// The line above the settings of the updates.
    pub(super) fn update_line(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let say = |text| language.say(text).to_owned();
        let named = |text, release: &str| format!("{}: {release}", language.say(text));
        let check = Some((UpdateDeed::Check, "Check now"));
        let (standing, main) = match Releases::stage(cx) {
            Stage::Unknown => (say("Not checked yet"), check),
            Stage::Checking => (say("Checking for updates"), None),
            Stage::Current => (say("This is the newest version"), check),
            Stage::Unread(why) => (named("The releases could not be read", &why), check),
            Stage::Found(release) => (
                named("A newer version is out", &release),
                Some((UpdateDeed::Install, "Update")),
            ),
            Stage::Fetching(release) => (named("Downloading", &release), None),
            Stage::Ready(release) => (
                named("Installed, used after a restart", &release),
                Some((UpdateDeed::Install, "Restart now")),
            ),
            Stage::Failed(_, why) => (
                named("The update was not installed", &why),
                Some((UpdateDeed::Install, "Try again")),
            ),
        };
        let mut buttons = Vec::new();
        for (deed, label) in [Some((UpdateDeed::Read, "What is new")), main]
            .into_iter()
            .flatten()
        {
            let face = Face::Chip {
                text: SharedString::from(language.say(label)),
                selected: deed != UpdateDeed::Read,
            };
            buttons.push(self.control(Control::Update(deed), face, window, cx));
        }
        let version = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("Tessera {RUNNING}")),
            )
            .child(note(&theme, standing));
        let buttons = div()
            .flex()
            .flex_none()
            .gap(theme.spacing.small)
            .children(buttons);
        line_of(&theme, version, buttons).into_any_element()
    }
}
