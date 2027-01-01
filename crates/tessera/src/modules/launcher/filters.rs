// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The chips under the field of a launcher that narrow what is searched to
//! one kind: the applications, or the files of a kind.

use std::path::Path;

use gpui::{
    AnyElement, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
};

use crate::i18n::Language;
use crate::theme::Theme;
use crate::ui::chip;

/// What is searched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    Everything,
    Apps,
    Folders,
    Documents,
    Pictures,
    Videos,
    Music,
}

const ALL: [Filter; 7] = [
    Filter::Everything,
    Filter::Apps,
    Filter::Folders,
    Filter::Documents,
    Filter::Pictures,
    Filter::Videos,
    Filter::Music,
];

const DOCUMENTS: &[&str] = &[
    "doc", "docx", "odt", "rtf", "txt", "md", "pdf", "xls", "xlsx", "ods", "csv", "ppt", "pptx",
    "odp", "epub",
];
const PICTURES: &[&str] = &[
    "png", "jpg", "jpeg", "jfif", "gif", "bmp", "webp", "tif", "tiff", "heic", "heif", "avif",
    "svg", "ico",
];
const VIDEOS: &[&str] = &[
    "mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v", "mpg", "mpeg",
];
const MUSIC: &[&str] = &["mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "wma"];

impl Filter {
    fn label(self) -> &'static str {
        match self {
            Self::Everything => "Everything",
            Self::Apps => "Applications",
            Self::Folders => "Folders",
            Self::Documents => "Documents",
            Self::Pictures => "Pictures",
            Self::Videos => "Videos",
            Self::Music => "Music",
        }
    }

    /// The word Windows Search has for the kind, and the endings of its
    /// files for where the folders are read instead.
    fn kind(self) -> Option<(&'static str, &'static [&'static str])> {
        match self {
            Self::Everything | Self::Apps => None,
            Self::Folders => Some(("folder", &[])),
            Self::Documents => Some(("document", DOCUMENTS)),
            Self::Pictures => Some(("picture", PICTURES)),
            Self::Videos => Some(("video", VIDEOS)),
            Self::Music => Some(("music", MUSIC)),
        }
    }

    /// Whether files of a kind are searched, and nothing else.
    pub fn is_of_files(self) -> bool {
        self.kind().is_some()
    }

    /// What Windows Search is asked for `text`.
    pub fn question(self, text: &str) -> String {
        match self.kind() {
            Some((kind, _)) => format!("kind:{kind} {}", text.trim()),
            None => text.trim().to_owned(),
        }
    }

    /// Whether the file at `path`, whose name is all that is looked at, is
    /// of the kind.
    pub fn takes(self, path: &Path) -> bool {
        let Some((_, endings)) = self.kind() else {
            return self == Self::Everything;
        };
        match path.extension().and_then(|ending| ending.to_str()) {
            Some(ending) => endings
                .iter()
                .any(|known| ending.eq_ignore_ascii_case(known)),
            None => self == Self::Folders,
        }
    }

    /// The filter `steps` further in the row, around its ends.
    pub fn beside(self, steps: isize) -> Self {
        let at = ALL.iter().position(|filter| *filter == self).unwrap_or(0);
        ALL[(at as isize + steps).rem_euclid(ALL.len() as isize) as usize]
    }
}

/// The row of chips, with `chosen` lit; a click on one has `choose` take
/// it.
pub fn render_filters<V: 'static>(
    chosen: Filter,
    theme: &Theme,
    cx: &mut Context<V>,
    choose: fn(&mut V, Filter, &mut Context<V>),
) -> AnyElement {
    let language = Language::of(cx);
    let chips = { ALL.into_iter().enumerate() }.map(|(index, filter)| {
        let text = language.say(filter.label());
        chip(("launcher-filter", index), theme, text, filter == chosen)
            .on_click(cx.listener(move |this, _, _, cx| choose(this, filter, cx)))
    });
    div()
        .flex_none()
        .flex()
        .flex_wrap()
        .gap(theme.spacing.small)
        .children(chips)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filter_asks_for_its_kind_and_takes_its_files() {
        assert_eq!(Filter::Everything.question(" cat "), "cat");
        assert_eq!(Filter::Pictures.question("cat"), "kind:picture cat");
        assert!(Filter::Pictures.takes(Path::new("cat.PNG")));
        assert!(!Filter::Pictures.takes(Path::new("cat.txt")));
        assert!(Filter::Folders.takes(Path::new("Cats")));
        assert!(!Filter::Apps.takes(Path::new("cat.exe")));
        assert_eq!(Filter::Everything.beside(-1), Filter::Music);
    }
}
