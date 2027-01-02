// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the user sets of the tokens by hand, which holds over whatever
//! themes are in use: `[theme_options.own]` of the configuration, whose
//! keys `touches.toml` declares.

use std::sync::OnceLock;

use gpui::{Hsla, Rgba};

use super::{Merge, Theme, ThemeFile, overlay_at, token_value};
use crate::options::OptionSet;

/// The table of `[theme_options]` they are in. No theme file is read for
/// this name.
pub const OWN_TOUCHES: &str = "own";

/// What can be set, without defaults: those are what the themes make.
pub fn touches() -> &'static OptionSet {
    static TOUCHES: OnceLock<OptionSet> = OnceLock::new();
    TOUCHES.get_or_init(|| {
        let file: ThemeFile =
            toml::from_str(include_str!("touches.toml")).expect("the touches are valid");
        let (set, problems) = file.declared();
        for problem in problems {
            report!("the touches: {problem}");
        }
        set
    })
}

/// Lays `inner` into `outer`, table by table.
fn lay(outer: &mut toml::Table, inner: toml::Table) {
    for (key, value) in inner {
        match (outer.get_mut(&key), value) {
            (Some(toml::Value::Table(held)), toml::Value::Table(more)) => lay(held, more),
            (_, value) => {
                outer.insert(key, value);
            }
        }
    }
}

impl Merge {
    /// Applies what `values` set of the tokens, all at once, as some follow
    /// from others where they are not set.
    pub(super) fn touch(&mut self, values: &toml::Table) {
        let mut tokens = toml::Table::new();
        for (key, value) in values {
            let Some(decl) = touches().get(key) else {
                report!("`theme_options.{OWN_TOUCHES}` has no setting `{key}`");
                continue;
            };
            match decl.validate(value) {
                Ok(value) => {
                    for path in &decl.affects {
                        lay(&mut tokens, overlay_at(path, token_value(decl, &value)));
                    }
                }
                Err(error) => report!("`theme_options.{OWN_TOUCHES}.{key}` {error}"),
            }
        }
        match ThemeFile::from_table(tokens) {
            Ok(file) => self.tokens(OWN_TOUCHES, &file),
            Err(error) => report!("`theme_options.{OWN_TOUCHES}` {error}"),
        }
    }
}

fn written(color: Hsla) -> toml::Value {
    let Rgba { r, g, b, .. } = color.into();
    let [r, g, b] = [r, g, b].map(|part| (part * 255.).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}").into()
}

impl Theme {
    /// What the token `path` is, as a theme file would write it; `None`
    /// where it has no value of its own.
    pub fn token(&self, path: &str) -> Option<toml::Value> {
        let number = |number: f32| {
            let exact: f64 = (f64::from(number) * 1000.).round() / 1000.;
            Some(toml::Value::Float(exact))
        };
        let colors = &self.colors;
        let (section, name) = path.split_once('.')?;
        match (section, name) {
            ("colors", name) => Some(written(match name {
                "surface_container" => colors.surface_container,
                "surface_container_high" => colors.surface_container_high,
                "surface_container_highest" => colors.surface_container_highest,
                "on_surface" => colors.on_surface,
                "on_surface_variant" => colors.on_surface_variant,
                "outline" => colors.outline,
                "outline_variant" => colors.outline_variant,
                "primary" => colors.primary,
                "on_primary" => colors.on_primary,
                "secondary_container" => colors.secondary_container,
                "tertiary" => colors.tertiary,
                "error" => colors.error,
                _ => return None,
            })),
            ("motion", name) => {
                let (spring, part) = name.split_once('.')?;
                let spring = match spring {
                    "spatial" => &self.motion.spatial,
                    "spatial_fast" => &self.motion.spatial_fast,
                    "effects" => &self.motion.effects,
                    _ => return None,
                };
                number(match part {
                    "stiffness" => spring.stiffness,
                    "damping_ratio" => spring.damping_ratio,
                    _ => return None,
                })
            }
            ("shape", "full") => number(f32::from(self.shape.full)),
            ("glass", "opacity") => number(self.glass.opacity),
            ("bar", "flat") => Some(self.bar.flat.into()),
            ("bar", "color") => self.bar.color.map(written),
            ("typography", "family") => Some(self.typography.family.into()),
            _ => {
                let mut copy = *self;
                number(f32::from(*copy.length_mut(path)?))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::{Kind, same};

    #[test]
    fn every_token_can_be_set_by_hand_and_is_then_what_was_set() {
        for decl in &touches().decls {
            let value: toml::Value = match decl.kind {
                Kind::Color => "#123456".into(),
                Kind::Toggle => true.into(),
                Kind::Font => "Consolas".into(),
                _ => decl.number_value(decl.max.unwrap()),
            };
            let mut merge = Merge::default();
            merge.touch(&toml::Table::from_iter([(decl.key.clone(), value.clone())]));
            let now = merge.theme.token(&decl.affects[0]).unwrap();
            assert!(same(&now, &value), "{}: {now} and not {value}", decl.key);
        }
    }
}
