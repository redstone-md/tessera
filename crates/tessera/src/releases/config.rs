// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the configuration says about the releases of Tessera.

use serde::Deserialize;

/// `[update]`: whether and where Tessera looks for its releases.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UpdateConfig {
    /// Whether it looks for them by itself.
    pub check: bool,
    /// Whether one it finds by itself is put in place without being asked.
    pub install: bool,
    /// Whether releases that are previews count.
    pub previews: bool,
    /// The hours between two looks, at least one.
    pub hours: f64,
    /// The address of the repository on GitHub that releases it.
    pub repository: String,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self {
            check: true,
            install: true,
            previews: false,
            hours: 24.,
            repository: env!("CARGO_PKG_REPOSITORY").to_owned(),
        }
    }
}
