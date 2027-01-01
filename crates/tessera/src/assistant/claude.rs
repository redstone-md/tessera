// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Claude, asked with the official client, whose requests go through the
//! HTTP client the rest of Tessera uses.

use std::time::Duration;

use anthropic::transport::{AttemptOptions, Body, TransportError, client_fn, sleep_fn};
use anthropic::types::beta::messages::{
    BetaContentBlock, BetaEffortLevel, BetaFallbacksParam, BetaMessage, BetaMessageParam,
    BetaOutputConfig, BetaStopReason, BetaTool, BetaToolInputSchema, BetaToolResultBlockParam,
    MessageCreateParams,
};
use anthropic::{CallError, Client};
use gpui::BackgroundExecutor;
use ureq::http::{Request, Response};

use super::talk::{Call, Failure, LONGEST, Outcome, ROLE, Reply, Said, ToolSpec};
use crate::extension::http;

/// Models that may decline a question and have another one of the provider
/// that is asked in their place.
const WITH_FALLBACK: [&str; 3] = ["claude-opus-5", "claude-sonnet-5-", "claude-fable-5-"];
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// Models that take how much effort they are to make.
const WITH_EFFORT: [&str; 4] = [
    "claude-opus-5",
    "claude-sonnet-5",
    "claude-haiku-5",
    "claude-fable-5",
];

/// A conversation with Claude. It only ever grows at its end: what Claude
/// thought is sent back as it came, and is valid in that place alone.
#[derive(Clone)]
pub struct Claude {
    client: Client,
    talk: MessageCreateParams,
}

impl Claude {
    pub fn new(
        (address, key, model): (&str, &str, &str),
        tools: &[ToolSpec],
        executor: BackgroundExecutor,
    ) -> Result<Self, Failure> {
        let other = |error: &dyn std::fmt::Display| Failure::Other(error.to_string());
        let client = { Client::builder().api_key(key).base_url(address) }
            .http_client(client_fn(send))
            .async_sleep(sleep_fn(move |time| executor.timer(time)))
            .build()
            .map_err(|error| other(&error))?;
        let mut talk =
            MessageCreateParams::new(model, [] as [BetaMessageParam; 0], LONGEST).system(ROLE);
        for tool in tools {
            let takes =
                BetaToolInputSchema::try_from(tool.takes.clone()).map_err(|error| other(&error))?;
            talk = talk.add_tool(BetaTool::new(tool.name, takes).description(&*tool.description));
        }
        let is_one = |models: &[&str]| models.iter().any(|known| model.starts_with(known));
        if is_one(&WITH_EFFORT) {
            // Whoever speaks to a desktop waits for the answer.
            talk = talk.output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Low));
        }
        if is_one(&WITH_FALLBACK) {
            talk = { talk.add_beta(FALLBACK_BETA) }.fallbacks(BetaFallbacksParam::Default);
        }
        Ok(Self { client, talk })
    }

    pub async fn answer(&mut self, said: Said) -> Result<Reply, Failure> {
        let message = match said {
            Said::Words(words) => BetaMessageParam::user(words),
            Said::Done(outcomes) => BetaMessageParam::user(
                { outcomes.into_iter().map(result) }.collect::<Vec<BetaToolResultBlockParam>>(),
            ),
        };
        self.talk = self.talk.clone().add_message(message);
        let asked = self.client.beta().messages().create(&self.talk).await;
        let mut message = asked.map_err(failure)?;
        tidy(&mut message);
        match &message.stop_reason {
            Some(BetaStopReason::EndTurn | BetaStopReason::ToolUse)
                if !message.content.is_empty() => {}
            Some(BetaStopReason::Refusal) => return Err(Failure::Refused),
            // A call in an answer that broke off may be incomplete.
            _ => return Err(Failure::Unfinished),
        }
        let reply = Reply {
            text: message.text().trim().to_owned(),
            calls: { message.tool_uses() }
                .map(|call| Call {
                    id: call.id.clone(),
                    tool: call.name.clone(),
                    given: serde_json::to_value(&call.input).unwrap_or_default(),
                })
                .collect(),
        };
        self.talk = self.talk.clone().add_message(message);
        Ok(reply)
    }
}

/// Leaves out of `message` what may not be sent back: empty texts, and the
/// thinking and the calls of a model that declined before another took over.
fn tidy(message: &mut BetaMessage) {
    let taken_over = { message.content.iter() }.rposition(|block| block.kind() == "fallback");
    let mut index = 0;
    message.content.retain(|block| {
        let before = taken_over.is_some_and(|at| index < at);
        index += 1;
        match block {
            BetaContentBlock::Text(text) => !text.text.is_empty(),
            _ => !before || !matches!(block.kind(), "thinking" | "redacted_thinking" | "tool_use"),
        }
    });
}

fn result(outcome: Outcome) -> BetaToolResultBlockParam {
    let block = BetaToolResultBlockParam::new(outcome.id);
    match outcome.result {
        Ok(text) => block.content(text),
        Err(text) => block.content(text).is_error(true),
    }
}

fn failure(error: CallError) -> Failure {
    match error {
        CallError::Api(error) => {
            Failure::of_status(error.status().as_u16(), error.message().unwrap_or_default())
        }
        CallError::Timeout(_) | CallError::Connection(_) => Failure::Offline,
        error => Failure::Other(error.to_string()),
    }
}

/// Sends a request of the client; it waits on the thread it is called on,
/// one of those in the background.
async fn send(
    request: Request<Body>,
    options: AttemptOptions,
) -> Result<Response<Body>, TransportError> {
    /// What a question may take where the client sets no limit.
    const WAIT: Duration = Duration::from_secs(120);
    let (parts, body) = request.into_parts();
    let body = body.bytes().await.map_err(TransportError::io)?;
    let request = Request::from_parts(parts, body.to_vec());
    let wait = options.timeout.map_or(WAIT, |limit| limit.min(WAIT));
    { http::exchange(request, wait).map_err(TransportError::connect) }
        .map(|response| response.map(Body::from))
}
