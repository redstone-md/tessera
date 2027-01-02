// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What is declared of the configuration holds against the configuration.

use std::collections::BTreeSet;

use super::declared::{FILES, OwnFile, SHARED, declared};
use super::*;
use crate::config::edit::ConfigFile;
use crate::modules::settings::owners::edit_value;
use crate::options::{Kind, Label};
use crate::theme::touches;

/// Names and ways to write a color, which are the same in every language.
const NAMES: [&str; 9] = [
    "#3d7bd9",
    "hsl(216, 67%, 55%)",
    "rgb(61, 123, 217)",
    "Adobe",
    "Alt",
    "Bing",
    "Tessera",
    "Wallpaper Engine",
    "Wikimedia Commons",
];

/// Every text of the declarations that is shown, but for the examples in
/// empty fields, to look up in the languages.
fn texts() -> Vec<String> {
    fn plain(label: &Option<Label>) -> Option<String> {
        match label {
            Some(Label::Plain(text)) => Some(text.clone()),
            _ => None,
        }
    }
    let of_decl = |decl: &OptionDecl| {
        let labels = [
            Some(decl.label.clone()),
            decl.description.clone(),
            decl.section.clone(),
            decl.unset_label.clone(),
        ];
        let choices = decl.choices.iter().map(|choice| choice.label.clone());
        let all = labels.into_iter().chain(choices);
        all.filter_map(|label| plain(&label)).collect::<Vec<_>>()
    };
    let declared = declared();
    let sets = { declared.cards.iter().map(|card| &card.set) }
        .chain(declared.widgets.iter().map(|widget| &widget.set))
        .chain([&declared.shared, touches()]);
    let titles = { declared.cards.iter() }
        .flat_map(|card| [Some(card.title), card.remark])
        .flatten()
        .map(str::to_owned);
    sets.flat_map(|set| &set.decls)
        .flat_map(of_decl)
        .chain(titles)
        .collect()
}

#[test]
fn what_is_declared_is_usable() {
    for text in FILES.iter().chain([&SHARED]) {
        let file: OwnFile = toml::from_str(text).unwrap();
        let sets = { file.card.into_iter().map(|card| card.setting) }
            .chain(file.widget.into_iter().map(|widget| widget.setting));
        for set in sets {
            assert_eq!(OptionSet::checked(set).1, Vec::<String>::new());
        }
    }
}

/// A value the control of `decl` can write.
fn sample(decl: &OptionDecl) -> Vec<toml::Value> {
    let of_choices = || decl.choices.iter().filter(|one| !one.is_unset());
    let named = |value: &toml::Value| !value.as_str().is_some_and(|one| one.starts_with('@'));
    match decl.kind {
        Kind::Toggle => vec![true.into(), false.into()],
        Kind::Number | Kind::Slider => { [decl.min, decl.max].into_iter().flatten() }
            .map(|number| decl.number_value(number))
            .collect(),
        Kind::Choice => of_choices()
            .map(|one| one.value.clone())
            .filter(named)
            .collect(),
        Kind::List if !decl.choices.is_empty() => {
            let all = of_choices().map(|one| one.value.clone()).filter(named);
            vec![toml::Value::Array(all.collect())]
        }
        Kind::Color => vec!["#3d7bd9".into()],
        _ => Vec::new(),
    }
}

#[test]
fn what_the_controls_write_is_read_as_a_configuration() {
    for card in cards() {
        for decl in &card.set.decls {
            for value in sample(decl) {
                let mut file = ConfigFile::parse("").unwrap();
                let owner = match &card.of {
                    Of::Table(path) => Owner::Table(path),
                    Of::Entries(entries) => {
                        let new: Vec<_> = { entries.new.iter() }
                            .map(|(key, value)| (key.clone(), edit_value(value)))
                            .collect();
                        assert!(file.add_entry(entries.path, &new));
                        Owner::Entry(entries.path, 0)
                    }
                };
                let value = decl.validate(&value).unwrap();
                assert!(owner.write(&mut file, &decl.key, Some(&value)));
                let read = file.config().map(|_| ());
                assert_eq!(read, Ok(()), "{} {} = {value}", card.title, decl.key);
            }
        }
    }
}

#[test]
fn every_text_is_said_in_russian() {
    let lacking: BTreeSet<String> = { texts().into_iter() }
        .filter(|text| text.chars().any(char::is_alphabetic))
        .filter(|text| !NAMES.contains(&text.as_str()) && !Language::Russian.has(text))
        .collect();
    assert!(lacking.is_empty(), "{lacking:#?}");
}
