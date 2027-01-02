// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The rows of a declared list or pairs, which are typed, dragged to
//! another place, taken out and added. A list of choices shows what each
//! is called, and offers those it does not hold.

mod view;

use gpui::{
    App, AppContext, AsyncApp, Context, Entity, EventEmitter, FocusHandle, KeyDownEvent,
    SharedString, Task, WeakEntity, Window,
};

use super::controls::{Commit, TYPING_PAUSE};
use crate::field::TextField;
use crate::i18n::Language;
use crate::options::{Choice, Kind, OptionDecl};
use crate::ui::focus::Stops;

/// One row of a list.
enum ListRow {
    /// A text, and for pairs its value.
    Typed {
        name: Entity<TextField>,
        value: Option<Entity<TextField>>,
    },
    /// One of the choices, by what is written for it.
    Chosen(String),
}

/// A row of a list on its way to another place.
struct CarriedRow {
    from: usize,
    title: SharedString,
}

/// The rows of a declared list or pairs: a field for each text, or a name
/// and a value, with a handle to drag it to another place and a button
/// that takes it out, and a button that adds one.
pub(super) struct DeclaredList {
    /// What may stand in it.
    decl: OptionDecl,
    rows: Vec<ListRow>,
    /// What the file held when it was shown last.
    written: Vec<(String, String)>,
    /// Whether what is typed has not been written yet.
    typed: bool,
    /// The row being dragged.
    lifted: Option<usize>,
    pause: Option<Task<()>>,
    focus: FocusHandle,
    stops: Stops<(&'static str, usize)>,
}

impl EventEmitter<Commit> for DeclaredList {}

impl DeclaredList {
    pub(super) fn new(decl: OptionDecl, cx: &mut Context<Self>) -> Self {
        Self {
            decl,
            rows: Vec::new(),
            written: Vec::new(),
            typed: false,
            lifted: None,
            pause: None,
            focus: cx.focus_handle(),
            stops: Stops::default(),
        }
    }

    fn pairs(&self) -> bool {
        self.decl.kind == Kind::Pairs
    }

    /// Whether rows are typed, and not only chosen.
    fn is_typed(&self) -> bool {
        self.decl.choices.is_empty() || self.decl.free
    }

    /// The choice written as `text`.
    fn choice(&self, text: &str) -> Option<&Choice> {
        let mut choices = self.decl.choices.iter();
        choices.find(|choice| choice.value.as_str() == Some(text))
    }

    /// A field that is watched for what is typed in it.
    fn field(
        &mut self,
        text: &str,
        placeholder: &'static str,
        cx: &mut Context<Self>,
    ) -> Entity<TextField> {
        let placeholder = Language::of(cx).say(placeholder);
        let field = cx.new(|cx| {
            let mut field = TextField::new(placeholder.into(), cx).compact();
            field.put_text(text, cx);
            field
        });
        cx.observe(&field, |this: &mut Self, _, cx| this.typing(cx))
            .detach();
        field
    }

    fn row(&mut self, (name, value): &(String, String), cx: &mut Context<Self>) -> ListRow {
        if self.choice(name).is_some() {
            return ListRow::Chosen(name.clone());
        }
        let pairs = self.pairs();
        let hint = if pairs { "Name" } else { "Text" };
        ListRow::Typed {
            name: self.field(name, hint, cx),
            value: pairs.then(|| self.field(value, "Value", cx)),
        }
    }

    /// What the rows hold, those without a text left out.
    fn items(&self, cx: &App) -> Vec<(String, String)> {
        let text = |field: &Entity<TextField>| field.read(cx).text().trim().to_owned();
        let items = self.rows.iter().map(|row| match row {
            ListRow::Typed { name, value } => {
                (text(name), value.as_ref().map(text).unwrap_or_default())
            }
            ListRow::Chosen(value) => (value.clone(), String::new()),
        });
        items
            .filter(|(name, value)| !name.is_empty() && (!self.pairs() || !value.is_empty()))
            .collect()
    }

    /// Shows `items`, what the file holds, unless something is typed.
    pub(super) fn show(&mut self, items: Vec<(String, String)>, cx: &mut Context<Self>) {
        if self.typed || self.written == items {
            return;
        }
        self.rows = items.iter().map(|item| self.row(item, cx)).collect();
        self.written = items;
        cx.notify();
    }

    fn typing(&mut self, cx: &mut Context<Self>) {
        if self.items(cx) == self.written {
            return;
        }
        self.typed = true;
        self.pause = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor().timer(TYPING_PAUSE).await;
                this.update(cx, |this, cx| this.commit(cx)).ok();
            }),
        );
    }

    /// Asks for what the rows hold to be written: as a list of texts, or
    /// as pairs; no value where there is nothing. Pairs that would not be
    /// read back as they are, such as a name with a `=`, are not written:
    /// they stay as typed, and the settings say why.
    fn commit(&mut self, cx: &mut Context<Self>) {
        self.pause = None;
        let items = self.items(cx);
        if items == self.written {
            self.typed = false;
            return;
        }
        if self.pairs()
            && let Err(error) = crate::options::check_pairs(&items)
        {
            self.typed = true;
            cx.emit(Commit(Err(error)));
            return;
        }
        self.typed = false;
        self.written = items.clone();
        let value = (!items.is_empty()).then(|| {
            if self.pairs() {
                toml::Value::String(crate::options::write_pairs(&items))
            } else {
                toml::Value::Array(items.into_iter().map(|(name, _)| name.into()).collect())
            }
        });
        cx.emit(Commit(Ok(value)));
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.row(&(String::new(), String::new()), cx);
        if let ListRow::Typed { name, .. } = &row {
            name.read(cx).focus(window);
        }
        self.rows.push(row);
        cx.notify();
    }

    /// Puts the choice written as `value` at the end.
    fn choose(&mut self, value: String, cx: &mut Context<Self>) {
        self.rows.push(ListRow::Chosen(value));
        self.commit(cx);
        cx.notify();
    }

    fn remove(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.rows.len() {
            self.rows.remove(index);
            self.commit(cx);
            cx.notify();
        }
    }

    /// Moves the row dragged from `from` to stand before `to`, or last.
    fn land(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.lifted = None;
        if from >= self.rows.len() || from == to {
            return;
        }
        let row = self.rows.remove(from);
        let to = if to > from { to - 1 } else { to };
        self.rows.insert(to.min(self.rows.len()), row);
        self.commit(cx);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key == "enter" {
            self.commit(cx);
        }
    }
}
