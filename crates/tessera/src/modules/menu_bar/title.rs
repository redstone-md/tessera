// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What stands in the menu bar.

use gpui::{
    AnyElement, FontWeight, IntoElement, ParentElement, Pixels, SharedString, Styled, div, px,
};

use super::common::Common;
use crate::i18n::Language;
use crate::theme::Theme;
use crate::ui::{logo, one_line};

/// How wide the name of a program gets at the most.
const NAME_WIDTH: Pixels = px(260.);

/// A title in the bar, and the menu it stands for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Title {
    /// The mark of Tessera.
    System,
    /// The name of the program.
    Program,
    Common(Common),
    /// The menu of the program at this place in its bar.
    Own(u32, String),
}

impl Title {
    /// What it shows in the bar while the program `name` is in front.
    pub(super) fn face(&self, name: &str, theme: &Theme, language: Language) -> AnyElement {
        match self {
            Self::System => {
                logo(theme.typography.icon_size, theme.colors.on_surface).into_any_element()
            }
            Self::Program => div()
                .max_w(NAME_WIDTH)
                .font_weight(FontWeight::BOLD)
                .child(one_line(name.to_owned()))
                .into_any_element(),
            Self::Common(common) => language.say(common.label()).into_any_element(),
            Self::Own(_, text) => SharedString::from(text.clone()).into_any_element(),
        }
    }
}
