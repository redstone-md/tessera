// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The conversation with the model the configuration names.

use gpui::App;

use super::talk::{Failure, Reply, Said};
use super::{AssistantConfig, Provider, claude, compatible, tools};
use crate::platform::Secret;

/// A conversation with a model. A question is asked of a copy, which takes
/// its place once the answer is whole: one that failed or was given up
/// leaves no half of itself behind.
#[derive(Clone)]
pub enum Talk {
    Claude(Box<claude::Claude>),
    Compatible(compatible::Compatible),
}

impl Talk {
    pub fn start(config: &AssistantConfig, cx: &App) -> Result<Self, Failure> {
        let provider = config.provider;
        let key = Secret::named(provider.name()).read();
        if provider.needs_key() && key.is_none() {
            return Err(Failure::Key);
        }
        let model = config.model().ok_or(Failure::Model)?;
        let tools = match config.actions {
            true => tools::specs(),
            false => Vec::new(),
        };
        let address = config.address();
        Ok(match provider {
            Provider::Claude => {
                let executor = cx.background_executor().clone();
                let asked = (address, &*key.unwrap_or_default(), model);
                Self::Claude(Box::new(claude::Claude::new(asked, &tools, executor)?))
            }
            Provider::OpenAi | Provider::Ollama => {
                Self::Compatible(compatible::Compatible::new((address, key, model), &tools))
            }
        })
    }

    pub async fn answer(&mut self, said: Said) -> Result<Reply, Failure> {
        match self {
            Self::Claude(talk) => talk.answer(said).await,
            Self::Compatible(talk) => talk.answer(said),
        }
    }
}
