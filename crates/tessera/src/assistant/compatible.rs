// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Models behind the chat protocol of OpenAI, which Ollama and many
//! others speak as well.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use ureq::http::Request;

use super::talk::{Call, Failure, ROLE, Reply, Said, ToolSpec};
use crate::extension::http;

/// What a question may take; a model on this machine is loaded first.
const WAIT: Duration = Duration::from_secs(180);

#[derive(Clone, Debug)]
pub struct Compatible {
    address: String,
    key: Option<String>,
    model: String,
    tools: Vec<Value>,
    talk: Vec<Value>,
}

/// The parts of an answer that are read.
#[derive(Deserialize)]
struct Answer {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
    refusal: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<ToolCall>>,
}

#[derive(Deserialize)]
struct ToolCall {
    id: String,
    function: Function,
}

#[derive(Deserialize)]
struct Function {
    name: String,
    /// JSON within a text.
    arguments: String,
}

impl Compatible {
    pub fn new((address, key, model): (&str, Option<String>, &str), tools: &[ToolSpec]) -> Self {
        let tool = |tool: &ToolSpec| {
            let function = json!({
                "name": tool.name, "description": tool.description, "parameters": tool.takes,
            });
            json!({ "type": "function", "function": function })
        };
        Self {
            address: address.to_owned(),
            key,
            model: model.to_owned(),
            tools: tools.iter().map(tool).collect(),
            talk: vec![json!({ "role": "system", "content": ROLE })],
        }
    }

    pub fn answer(&mut self, said: Said) -> Result<Reply, Failure> {
        match said {
            Said::Words(words) => self.talk.push(json!({ "role": "user", "content": words })),
            Said::Done(outcomes) => self.talk.extend(outcomes.into_iter().map(|outcome| {
                let content = outcome
                    .result
                    .unwrap_or_else(|error| format!("Error: {error}"));
                json!({ "role": "tool", "tool_call_id": outcome.id, "content": content })
            })),
        }
        let (status, body) = self.ask()?;
        if !(200..300).contains(&status) {
            return Err(Failure::of_status(status, &complaint(&body)));
        }
        let (reply, message) = read(&body)?;
        self.talk.push(message);
        Ok(reply)
    }

    fn ask(&self) -> Result<(u16, Vec<u8>), Failure> {
        let mut question = json!({ "model": self.model, "messages": self.talk });
        if !self.tools.is_empty() {
            question["tools"] = self.tools.clone().into();
        }
        let request = Request::post(format!("{}/chat/completions", self.address))
            .header("content-type", "application/json");
        let request = match &self.key {
            Some(key) => request.header("authorization", format!("Bearer {key}")),
            None => request,
        };
        let request = { request.body(question.to_string().into_bytes()) }
            .map_err(|error| Failure::Other(error.to_string()))?;
        let response = http::exchange(request, WAIT).map_err(|_| Failure::Offline)?;
        Ok((response.status().as_u16(), response.into_body()))
    }
}

/// What a server says is wrong.
fn complaint(body: &[u8]) -> String {
    let said: Value = serde_json::from_slice(body).unwrap_or_default();
    let said = said["error"]["message"].as_str().or(said["error"].as_str());
    said.unwrap_or_default().to_owned()
}

/// The answer in `body`, and the message of it that goes back with the
/// next question.
fn read(body: &[u8]) -> Result<(Reply, Value), Failure> {
    let broken = |error: serde_json::Error| Failure::Other(error.to_string());
    let whole: Value = serde_json::from_slice(body).map_err(broken)?;
    let answer = Answer::deserialize(&whole).map_err(broken)?;
    let choice = { answer.choices.into_iter().next() }.ok_or(Failure::Unfinished)?;
    match choice.finish_reason.as_deref() {
        Some("content_filter") => return Err(Failure::Refused),
        Some("length") => return Err(Failure::Unfinished),
        _ if choice.message.refusal.is_some() => return Err(Failure::Refused),
        _ => {}
    }
    let calls = { choice.message.tool_calls.unwrap_or_default().into_iter() }
        .map(|call| Call {
            id: call.id,
            tool: call.function.name,
            given: serde_json::from_str(&call.function.arguments).unwrap_or_default(),
        })
        .collect();
    let text = choice.message.content.unwrap_or_default().trim().to_owned();
    Ok((
        Reply { text, calls },
        whole["choices"][0]["message"].clone(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_and_an_answer_cut_short_are_told_apart() {
        let body = json!({ "choices": [{ "finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": null, "tool_calls": [{ "id": "a", "type": "function",
            "function": { "name": "set_volume", "arguments": "{\"percent\":30}" } }] } }] });
        let (reply, message) = read(body.to_string().as_bytes()).unwrap();
        assert_eq!(reply.calls[0].given["percent"], 30);
        assert_eq!(message["tool_calls"][0]["id"], "a");
        let body = json!({ "choices": [{ "finish_reason": "length",
            "message": { "content": "The answer is" } }] });
        assert_eq!(
            read(body.to_string().as_bytes()).unwrap_err(),
            Failure::Unfinished
        );
    }
}
