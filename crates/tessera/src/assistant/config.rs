// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What `[assistant]` says: who answers, and when answers are spoken.

use serde::Deserialize;

/// Whose model answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Claude,
    /// OpenAI, or whoever speaks its protocol at `url`.
    OpenAi,
    /// A model on this machine.
    Ollama,
}

impl Provider {
    /// What it is called, which its key is kept under too.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::OpenAi => "OpenAI",
            Self::Ollama => "Ollama",
        }
    }

    /// Where it is asked unless `url` says otherwise.
    const fn address(self) -> &'static str {
        match self {
            Self::Claude => "https://api.anthropic.com",
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Ollama => "http://127.0.0.1:11434/v1",
        }
    }

    /// The model asked unless `model` names another; the others have none
    /// that every account or machine has.
    const fn model(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("claude-opus-5-6"),
            Self::OpenAi | Self::Ollama => None,
        }
    }

    /// Whether it answers only to who has a key.
    pub const fn needs_key(self) -> bool {
        !matches!(self, Self::Ollama)
    }
}

/// When an answer is read out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speak {
    /// Where the question was spoken too.
    #[default]
    Spoken,
    Always,
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct AssistantConfig {
    pub provider: Provider,
    model: String,
    url: String,
    pub speak: Speak,
    /// Whether it may do things, rather than answer alone.
    pub actions: bool,
}

impl Default for AssistantConfig {
    fn default() -> Self {
        Self {
            provider: Provider::default(),
            model: String::new(),
            url: String::new(),
            speak: Speak::default(),
            actions: true,
        }
    }
}

impl AssistantConfig {
    pub fn model(&self) -> Option<&str> {
        match self.model.trim() {
            "" => self.provider.model(),
            model => Some(model),
        }
    }

    pub fn address(&self) -> &str {
        match self.url.trim().trim_end_matches('/') {
            "" => self.provider.address(),
            url => url,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_out_comes_from_the_provider() {
        let config = AssistantConfig::default();
        assert_eq!(config.model(), Some("claude-opus-5-6"));
        assert_eq!(config.address(), "https://api.anthropic.com");
        let config: AssistantConfig =
            toml::from_str("provider = \"ollama\"\nurl = \"http://10.0.0.5:11434/v1/\"").unwrap();
        assert_eq!(config.model(), None);
        assert_eq!(config.address(), "http://10.0.0.5:11434/v1");
    }
}
