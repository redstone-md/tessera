// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The key combinations, as Keyboard Manager of PowerToys and the key
//! bindings of VS Code list them: a row for each, the keys it presses,
//! what it does and a button that takes it out. The keys are recorded as
//! they are pressed, and a row says why its combination does nothing.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Pixels, SharedString, Styled, Task,
    Window, div, px,
};

use super::{Across, CHIP_HEIGHT, Control, Face, Menu, SMALL_BUTTON, Settings, card, choose, note};
use crate::config::KeyConfig;
use crate::config::edit::DEEDS;
use crate::i18n::Language;
use crate::keys::{KeyTrouble, Press, Shortcuts};
use crate::motion::InteractionState;
use crate::platform::{KeyRecording, Recorded};
use crate::theme::Theme;
use crate::tiling::TileLayout;
use crate::ui::{icon, one_line, state_layer, text_width};
use choose::Offer;

/// The deeds of a key combination as they are shown, in the order of
/// [`DEEDS`], and then an action, which `DEEDS` has not, each with the
/// label of the line of what it is done with. The last two are not chosen
/// here: they are texts written by hand.
const DEED_TITLES: [(&str, &str); 8] = [
    ("Popup", "Opens"),
    ("Tiling", "Layout"),
    ("Focus", "Side"),
    ("Move", "Side"),
    ("Windows", "Order"),
    ("Dock", "Number"),
    ("Program", "Command"),
    ("Action", "Command"),
];
const DEED_RUN: usize = 6;
const DEED_ACTION: usize = 7;
const SIDES: [&str; 4] = ["left", "right", "up", "down"];

/// How wide the field is that shows the keys of a combination; the
/// longest, Ctrl, Alt, Shift and Win with a named key, fits in it.
const KEYS_WIDTH: Pixels = px(248.);
/// How high a key is drawn in it.
const CAP_HEIGHT: Pixels = px(20.);

const ICON_DELETE: &str = "\u{e74d}";
const ICON_WARNING: &str = "\u{e7ba}";

/// A key combination being recorded, for the entry at `of` or for a new
/// one where it is `None`, and what waits for the keys. `lone` once a key
/// was pressed that makes no combination.
pub(super) struct Recording {
    of: Option<usize>,
    lone: bool,
    _keys: KeyRecording,
    _waiting: Task<()>,
}

/// What the field of the keys of a combination shows.
pub(super) enum Keys {
    /// What stands on each of the keys, those held first.
    Caps(Vec<SharedString>),
    /// The combination as the file has it, which is none Tessera can hold.
    Written(SharedString),
    /// That keys are waited for, while they are recorded.
    Waiting(SharedString),
}

/// Which of [`DEED_TITLES`] a key combination does, and with what. An
/// action is shown as its name and `arg`; a folder of the file manager as
/// the action `files` it is the same as.
pub(super) fn deed_of(key: &KeyConfig) -> Option<(usize, String)> {
    let run = key.run.as_ref().map(|run| run.join(" "));
    let dock = key.dock.map(|number| number.to_string());
    let action = match (&key.action, &key.files) {
        (Some(name), _) => Some(name.clone()),
        (None, Some(_)) => Some("files".to_owned()),
        (None, None) => None,
    };
    let arg = key
        .arg
        .as_ref()
        .or(key.files.as_ref().filter(|_| key.action.is_none()));
    let action = action.map(|name| match arg {
        Some(arg) => format!("{name} {arg}"),
        None => name,
    });
    let deeds = [
        &key.popup,
        &key.tiling,
        &key.focus,
        &key.carry,
        &key.switch,
        &dock,
        &run,
        &action,
    ];
    let mut deeds = deeds.into_iter().enumerate();
    deeds.find_map(|(kind, deed)| Some((kind, deed.clone()?)))
}

/// What the answer `answer` of a deed is called.
fn answer_title(answer: &str, language: Language) -> SharedString {
    let title = match answer {
        "next" => "Next",
        "off" => "Off",
        "previous" => "Previous",
        "left" => "Left",
        "right" => "Right",
        "up" => "Up",
        "down" => "Down",
        _ => {
            let named = |layout: &&TileLayout| layout.name().eq_ignore_ascii_case(answer);
            match TileLayout::ALL.iter().find(named) {
                Some(layout) => layout.name(),
                None => return SharedString::new(answer),
            }
        }
    };
    language.say(title).into()
}

/// What a row says of a combination that does nothing.
fn trouble_text(trouble: KeyTrouble) -> &'static str {
    match trouble {
        KeyTrouble::Unreadable => "These are not keys Tessera can hold.",
        KeyTrouble::UnknownDeed => "The file asks it for what Tessera does not know.",
        KeyTrouble::Repeated => "A combination above presses the same keys.",
        KeyTrouble::Held => "Windows, another program or the workspaces hold these keys.",
    }
}

/// The field that shows the keys of a combination, outlined in the
/// accent color while they are recorded.
pub(super) fn keys_field(theme: &Theme, keys: Keys, state: InteractionState) -> Div {
    let waiting = matches!(keys, Keys::Waiting(_));
    let field = div()
        .flex_none()
        .w(KEYS_WIDTH)
        .h(CHIP_HEIGHT)
        .px(theme.spacing.small)
        .flex()
        .items_center()
        .gap(theme.spacing.tiny)
        .overflow_hidden()
        .rounded(theme.shape.small)
        .border_1()
        .border_color(if waiting {
            theme.colors.primary
        } else {
            theme.colors.outline_variant
        })
        .bg(state_layer(
            theme,
            theme.colors.surface_container_highest,
            state,
        ));
    match keys {
        Keys::Caps(caps) => field.children(caps.into_iter().map(|text| cap(theme, text))),
        Keys::Written(text) => field
            .text_color(theme.colors.on_surface_variant)
            .child(one_line(text)),
        Keys::Waiting(text) => field.text_color(theme.colors.primary).child(one_line(text)),
    }
}

/// A key, as it stands on the keyboard.
fn cap(theme: &Theme, text: SharedString) -> Div {
    div()
        .flex_none()
        .h(CAP_HEIGHT)
        .px(theme.spacing.tiny + px(2.))
        .flex()
        .items_center()
        .rounded(theme.shape.small)
        .border_1()
        .border_b_2()
        .border_color(theme.colors.outline_variant)
        .bg(theme.colors.surface_container)
        .text_size(theme.typography.label_small())
        .text_color(theme.colors.on_surface)
        .child(text)
}

impl Settings {
    /// What the deed at `kind` of [`DEEDS`] can be done with, as the file
    /// writes it. A program is not among it: it is a text.
    pub(super) fn answers(&self, kind: usize) -> Vec<String> {
        let layouts = TileLayout::ALL.iter();
        let layouts = layouts.map(|layout| layout.name().to_ascii_lowercase());
        match DEEDS.get(kind) {
            Some(&"popup") => self.popups.clone(),
            Some(&"tiling") => { ["next", "off"].map(str::to_owned).into_iter() }
                .chain(layouts)
                .collect(),
            Some(&"focus" | &"move") => SIDES.map(str::to_owned).to_vec(),
            Some(&"switch") => ["next", "previous"].map(str::to_owned).to_vec(),
            Some(&"dock") => (1..=9).map(|number| number.to_string()).collect(),
            _ => Vec::new(),
        }
    }

    /// Records the keys of the combination at `of`, or of a new one where
    /// it is `None`; asked again while it records, it stops.
    pub(super) fn record(&mut self, of: Option<usize>, cx: &mut Context<Self>) {
        let again = self.recording_of(of).is_some();
        // The recording before ends before another begins.
        self.recording = None;
        cx.notify();
        if again {
            return;
        }
        let (keys, recorded) = match KeyRecording::start() {
            Ok(started) => started,
            Err(error) => return report!("keys cannot be recorded: {error:#}"),
        };
        let waiting = cx.spawn(async move |this, cx| {
            while let Ok(recorded) = recorded.recv().await {
                let going_on = this.update(cx, |this, cx| this.recorded(recorded, cx));
                if !going_on.unwrap_or(false) {
                    break;
                }
            }
        });
        self.recording = Some(Recording {
            of,
            lone: false,
            _keys: keys,
            _waiting: waiting,
        });
    }

    /// Takes in a key pressed while recording, and writes the keys of a
    /// combination; a new one tiles the windows until it is given another
    /// deed. Says whether the recording goes on.
    fn recorded(&mut self, recorded: Recorded, cx: &mut Context<Self>) -> bool {
        cx.notify();
        if recorded == Recorded::Lone {
            if let Some(recording) = &mut self.recording {
                recording.lone = true;
            }
            return self.recording.is_some();
        }
        let Some(recording) = self.recording.take() else {
            return false;
        };
        let Recorded::Combination { held, key } = recorded else {
            return false;
        };
        let Some(press) = (Press { held, key }).written() else {
            return false;
        };
        match recording.of {
            Some(index) => self.change(cx, |file| file.set_hotkey_press(index, &press)),
            None => self.change(cx, |file| file.add_hotkey(&press)),
        }
        false
    }

    /// Stops recording keys, if they are recorded; says whether they were.
    pub(super) fn stop_recording(&mut self) -> bool {
        self.recording.take().is_some()
    }

    /// The recording of the keys of the combination at `of`, or of a new
    /// one where it is `None`, if they are being recorded.
    fn recording_of(&self, of: Option<usize>) -> Option<&Recording> {
        self.recording
            .as_ref()
            .filter(|recording| recording.of == of)
    }

    /// What the field of the keys of the combination at `of` shows while
    /// they are recorded: what to press, which a key that makes no
    /// combination says more of.
    fn waiting(&self, of: Option<usize>, language: Language) -> Option<Keys> {
        let text = match self.recording_of(of)? {
            Recording { lone: true, .. } => "Hold Ctrl, Alt or Win, then press a key.",
            _ => "Press the keys…",
        };
        Some(Keys::Waiting(language.say(text).into()))
    }

    /// The card of the key combinations: a row for each, and the button
    /// that records another.
    pub(super) fn keys(
        &mut self,
        keys: &[KeyConfig],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let about = "Key combinations Tessera answers wherever they are pressed.";
        let adding = self.waiting(None, language);
        let mut section =
            card(&theme, language.say("Keys")).child(note(&theme, language.say(about)));
        if keys.is_empty() && adding.is_none() {
            section = section.child(note(&theme, language.say("No key combination is set.")));
        } else {
            let label = |text: &'static str| {
                div()
                    .text_size(theme.typography.label_small())
                    .text_color(theme.colors.on_surface_variant)
                    .child(language.say(text))
            };
            section = section.child(
                div()
                    .flex()
                    .gap(theme.spacing.small)
                    .child(label("Combination").flex_none().w(KEYS_WIDTH))
                    .child(label("Does")),
            );
        }
        for (index, key) in keys.iter().enumerate() {
            section = section.child(self.key_row(index, key, window, cx));
        }
        let add = if let Some(waiting) = adding {
            self.control(Control::Record(None), Face::Keys(waiting), window, cx)
        } else {
            let face = Face::Chip {
                text: language.say("Add a key").into(),
                selected: true,
            };
            self.control(Control::Record(None), face, window, cx)
        };
        section.child(div().flex().child(add)).into_any_element()
    }

    /// The row of the key combination at `index`: its keys, what it does
    /// and with what, the button that takes it out, and why it does
    /// nothing if it does nothing.
    fn key_row(
        &mut self,
        index: usize,
        key: &KeyConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let keys =
            self.waiting(Some(index), language)
                .unwrap_or_else(|| match Press::parse(&key.press) {
                    Some(press) => {
                        Keys::Caps(press.caps().into_iter().map(SharedString::from).collect())
                    }
                    None => Keys::Written(key.press.clone().into()),
                });
        let keys = self.control(Control::Record(Some(index)), Face::Keys(keys), window, cx);

        // What the row leaves for the column of the deed.
        let column = self.room_in(Across::Page, &theme, window)
            - KEYS_WIDTH
            - SMALL_BUTTON
            - theme.spacing.small * 2.;
        let deed = deed_of(key);
        let kind = deed.as_ref().map(|(kind, _)| *kind);
        // A program and an action are shown where the file has one and not
        // offered.
        let offers: Vec<Offer> = { DEED_TITLES.into_iter().enumerate() }
            .filter(|&(at, _)| (at != DEED_RUN && at != DEED_ACTION) || kind == Some(at))
            .map(|(at, (title, _))| Offer {
                text: language.say(title).into(),
                control: Control::KeyDeed(index, at),
                chosen: kind == Some(at),
            })
            .collect();
        let deeds = self.one_of(Control::Menu(Menu::Deed(index)), offers, column, window, cx);
        let with = deed.map(|(kind, value)| {
            let title = language.say(DEED_TITLES[kind].1);
            let chooser = if kind == DEED_RUN || kind == DEED_ACTION {
                div()
                    .min_w_0()
                    .text_color(theme.colors.on_surface_variant)
                    .child(one_line(value))
                    .into_any_element()
            } else {
                let offers = { self.answers(kind).into_iter().enumerate() }
                    .map(|(at, answer)| Offer {
                        text: answer_title(&answer, language),
                        control: Control::KeyValue(index, at),
                        chosen: answer == value,
                    })
                    .collect();
                let label = text_width(
                    &title.into(),
                    theme.typography.family,
                    theme.typography.label_size,
                    window,
                );
                let room = column - label - theme.spacing.small;
                self.one_of(Control::Menu(Menu::Answer(index)), offers, room, window, cx)
            };
            div()
                .min_h(CHIP_HEIGHT)
                .flex()
                .items_center()
                .gap(theme.spacing.small)
                .child(
                    div()
                        .text_color(theme.colors.on_surface_variant)
                        .child(title),
                )
                .child(chooser)
        });
        let does = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(theme.spacing.tiny)
            .child(div().flex().child(deeds))
            .children(with);
        let remove = self.control(
            Control::DropKey(index),
            Face::Glyph(ICON_DELETE),
            window,
            cx,
        );
        let remove = div().h(CHIP_HEIGHT).flex().items_center().child(remove);

        let trouble = cx
            .try_global::<Shortcuts>()
            .and_then(|keys| keys.trouble(index));
        let trouble = trouble.map(|trouble| {
            div()
                .flex()
                .items_center()
                .gap(theme.spacing.tiny)
                .text_color(theme.colors.error)
                .child(icon(&theme, ICON_WARNING).text_size(theme.typography.label_size))
                .child(language.say(trouble_text(trouble)))
        });
        div()
            .flex()
            .flex_col()
            .gap(theme.spacing.tiny)
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(theme.spacing.small)
                    .child(keys)
                    .child(does)
                    .child(remove),
            )
            .children(trouble)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_that_names_an_action_is_shown_as_doing_it() {
        let mut key = KeyConfig {
            action: Some("desktop".to_owned()),
            arg: Some("minimize".to_owned()),
            ..KeyConfig::default()
        };
        assert_eq!(
            deed_of(&key),
            Some((DEED_ACTION, "desktop minimize".to_owned()))
        );
        key.arg = None;
        assert_eq!(deed_of(&key), Some((DEED_ACTION, "desktop".to_owned())));
        let folder = KeyConfig {
            files: Some("~".to_owned()),
            ..KeyConfig::default()
        };
        assert_eq!(deed_of(&folder), Some((DEED_ACTION, "files ~".to_owned())));
        let popup = KeyConfig {
            popup: Some("launcher".to_owned()),
            ..KeyConfig::default()
        };
        assert_eq!(deed_of(&popup), Some((0, "launcher".to_owned())));
        assert_eq!(DEED_TITLES[DEED_ACTION].0, "Action");
    }
}
