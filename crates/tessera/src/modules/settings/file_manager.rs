// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The part of the settings about Tessera Files: what opens it, where it
//! is pinned, and who sends folders to it.

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div};

use super::handlers::Handled;
use super::page::{card, line, note, ruled};
use super::{Control, Face, Settings};
use crate::config::{Config, KeyConfig};
use crate::i18n::Language;
use crate::keys::Press;
use crate::platform::FILES_NAME;
use crate::theme::Theme;

/// The keys that open the file manager of Windows.
pub(super) const EXPLORER_KEYS: &str = "win+e";

/// The place among `keys` of the combination that opens the file manager
/// of Tessera in place of Explorer.
pub(super) fn explorer_key(keys: &[KeyConfig]) -> Option<usize> {
    keys.iter().position(|key| {
        let opens = key.files.is_some() || key.action.as_deref() == Some("files");
        opens && Press::parse(&key.press) == Press::parse(EXPLORER_KEYS)
    })
}

/// Whether `pins` of the dock hold the file manager.
pub(super) fn is_pinned(pins: &[String]) -> bool {
    pins.iter().any(|pin| pin.eq_ignore_ascii_case(FILES_NAME))
}

impl Settings {
    /// The card that opens the file manager and says what else does.
    pub(super) fn file_manager(
        &mut self,
        config: &Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let open = Face::Chip {
            text: language.say("Open").into(),
            selected: true,
        };
        let open = self.control(Control::OpenFiles, open, window, cx);
        let mut rows = vec![line(&theme, FILES_NAME, open).into_any_element()];
        if let Some(pins) = config.pinned() {
            let pin = self.switch_of(Control::PinFiles, is_pinned(&pins), window, cx);
            rows.push(line(&theme, language.say("Pin to the dock"), pin).into_any_element());
        }
        let bound = explorer_key(&config.keys).is_some();
        let keys = self.switch_of(Control::FilesKey, bound, window, cx);
        rows.push(line(&theme, language.say("Open with Win+E"), keys).into_any_element());
        let folders = "Folders of other programs open here";
        rows.push(self.handled_line(Handled::Folders, folders, window, cx));
        let about =
            "It is in the Start menu and the search as well, and a widget of a bar opens it.";
        card(&theme, language.say("File manager"))
            .child(note(&theme, language.say(about)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.small)
                    .children(ruled(&theme, rows)),
            )
            .into_any_element()
    }

    /// Pins the file manager to the dock, or unpins it.
    pub(super) fn toggle_files_pin(&mut self, cx: &mut Context<Self>) {
        let Some(mut pins) = self.config.as_ref().and_then(Config::pinned) else {
            return;
        };
        match is_pinned(&pins) {
            true => pins.retain(|pin| !pin.eq_ignore_ascii_case(FILES_NAME)),
            false => pins.insert(0, FILES_NAME.to_owned()),
        }
        self.change(cx, |file| file.set_pinned(&pins));
    }

    /// Gives Win+E to the file manager, or back to Windows.
    pub(super) fn toggle_files_key(&mut self, cx: &mut Context<Self>) {
        let keys = self.config.as_ref().map(|config| &config.keys);
        let bound = keys.and_then(|keys| explorer_key(keys));
        self.change(cx, |file| match bound {
            Some(key) => file.remove_hotkey(key),
            None => file.add_action_key(EXPLORER_KEYS, "files"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_keys_of_explorer_that_open_files_count() {
        let keys = |text: &str| toml::from_str::<Config>(text).unwrap().keys;
        let bound = keys(
            "[[key]]\npress = \"win+f\"\naction = \"files\"\n[[key]]\npress = \"Win+E\"\nfiles = \"~\"",
        );
        assert_eq!(explorer_key(&bound), Some(1));
        let other = keys("[[key]]\npress = \"win+e\"\npopup = \"launcher\"");
        assert_eq!(explorer_key(&other), None);
    }
}
