// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Each color, size and spring of the theme, to be set over the themes in
//! use.

use gpui::{AnyElement, Context, SharedString, Window};

use super::Settings;
use super::owners::Owner;
use crate::options::{OptionDecl, OptionSet};
use crate::theme::{OWN_TOUCHES, Theme, touches};

const HOLDS: &str = "What is set here holds over every theme and every look.";

/// `decl` with what the theme in use has as its default, for the control
/// to show what there is.
fn shown(decl: &OptionDecl, theme: &Theme) -> OptionDecl {
    let now = decl.affects.first().and_then(|path| theme.token(path));
    OptionDecl {
        default: now,
        section: None,
        ..decl.clone()
    }
}

/// What can be set of `key` by hand.
pub(super) fn touch(key: &str, theme: &Theme) -> Option<OptionDecl> {
    touches().get(key).map(|decl| shown(decl, theme))
}

impl Settings {
    /// The cards of the tokens, one for each section of them.
    pub(super) fn touch_cards(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = *cx.global::<Theme>();
        let language = crate::i18n::Language::of(cx);
        let decls = &touches().decls;
        let sections = decls.chunk_by(|one, other| one.section == other.section);
        sections
            .map(|section| {
                let title = { section[0].section.as_ref() }
                    .map(|title| title.text(language))
                    .unwrap_or_default();
                let set = OptionSet {
                    decls: section.iter().map(|decl| shown(decl, &theme)).collect(),
                };
                let owner = Owner::Theme(OWN_TOUCHES.to_owned());
                let title = SharedString::from(title);
                // Said once, over them all.
                let remark = (section[0].key == decls[0].key).then_some(HOLDS);
                self.declared_card(owner, title, &set, &[], remark, None, window, cx)
            })
            .collect()
    }
}
