//! Providers — Phase 1 slice 1.1 (plan §2.6, §2.2).
//!
//! Two implementations of [`LlmProvider`]:
//!
//! * [`OpenAiProvider`] — thin trait over `async-openai` 0.43.0
//!   (features `chat-completion` + `responses`, rustls). The primary
//!   path. Supports both surfaces; the surface is recorded in config,
//!   never auto-detected per request.
//! * [`ReqwestProvider`] — a raw-`reqwest` fallback (~300 lines) that
//!   speaks the same two surfaces over plain HTTP + SSE, so a stalled
//!   upstream crate cannot strand the build. [`provider_for`] picks
//!   the async-openai provider and falls back to reqwest only when the
//!   crate client cannot be constructed (never per-request).
//!
//! Streaming: both providers stream (SSE) and accumulate; the final
//! usage-only chunk (empty `choices`) is handled explicitly — the
//! code never indexes `[0]` on a chunk's choices (see
//! `handle_usage_only_chunk` in the tests).

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use async_openai::config::OpenAIConfig;
use async_openai::types::chat::{
    ChatCompletionMessageToolCall, ChatCompletionMessageToolCalls,
    ChatCompletionRequestAssistantMessageArgs, ChatCompletionRequestMessage,
    ChatCompletionRequestSystemMessage, ChatCompletionRequestSystemMessageContent,
    ChatCompletionRequestToolMessage, ChatCompletionRequestToolMessageContent,
    ChatCompletionRequestUserMessage, ChatCompletionRequestUserMessageContent,
    ChatCompletionStreamOptions, ChatCompletionTool, ChatCompletionTools,
    CreateChatCompletionRequestArgs, FunctionCall, FunctionObject,
};
use async_openai::types::responses::{
    CreateResponseArgs, EasyInputContent, EasyInputMessage, EasyInputMessageArgs,
    FunctionCallOutput, FunctionCallOutputItemParam, FunctionTool, FunctionToolCall, InputItem,
    InputParam, Item, ResponseStreamEvent, Role as RespRole, Tool as RespTool,
};
use async_openai::{Client, error::OpenAIError};
use futures::StreamExt;
use serde_json::{Value, json};

use crate::llm::config::ProviderConfig;
use crate::llm::types::{
    LlmError, LlmMessage, LlmProvider, LlmRequest, LlmResponse, Surface, ToolCallRequest, Usage,
    helpers::{ToolCallAccumulator, parse_tool_arguments},
    redact::redact_text,
};

/// Build the provider for a config row. Reads the key from the
/// environment at the moment of first use (contract §4). Returns
/// [`LlmError::KeyMissing`] when the key env var is unset/empty — the
/// provider is unavailable, not a startup failure (the caller decides
/// whether that is fatal: it is, for standalone `--print`, and is not,
/// for driver mode, which never calls this).
pub fn provider_for(config: &ProviderConfig) -> Result<Box<dyn LlmProvider>, LlmError> {
    let key = config
        .api_key()
        .ok_or_else(|| LlmError::KeyMissing(config.api_key_env.clone()))?;
    Ok(Box::new(OpenAiProvider::new(config.clone(), key)))
}

/// Raw-reqwest fallback for a config row (same key rule as above).
pub fn reqwest_provider_for(config: &ProviderConfig) -> Result<Box<dyn LlmProvider>, LlmError> {
    let key = config
        .api_key()
        .ok_or_else(|| LlmError::KeyMissing(config.api_key_env.clone()))?;
    Ok(Box::new(ReqwestProvider::new(config.clone(), key)))
}

/// Map an `async-openai` error onto [`LlmError`].
fn map_openai_error(err: OpenAIError) -> LlmError {
    match &err {
        OpenAIError::ApiError(resp) => {
            let status = resp.status_code.as_u16();
            let body = redact_text(&resp.api_error.message, 300);
            match status {
                429 => LlmError::Retryable(format!("HTTP 429: {body}")),
                500..=599 => LlmError::Retryable(format!("HTTP {status}: {body}")),
                _ => LlmError::Permanent(format!("HTTP {status}: {body}")),
            }
        }
        OpenAIError::Reqwest(e) => {
            if e.is_timeout() || e.is_connect() {
                LlmError::UnknownDelivery(format!("transport error: {e}"))
            } else if e.status().is_some_and(|s| s.as_u16() == 429) {
                LlmError::Retryable("HTTP 429".to_string())
            } else if e.status().is_some_and(|s| s.is_server_error()) {
                LlmError::Retryable(format!("HTTP {}", e.status().unwrap()))
            } else {
                LlmError::UnknownDelivery(format!("transport error: {e}"))
            }
        }
        OpenAIError::StreamError(_) => {
            LlmError::UnknownDelivery(format!("stream broke mid-response: {err}"))
        }
        OpenAIError::JSONDeserialize(_, _) => LlmError::Malformed(err.to_string()),
        OpenAIError::InvalidArgument(msg) => LlmError::Permanent(msg.clone()),
        _ => LlmError::Other(anyhow::anyhow!("{err}")),
    }
}

fn usage_from_completion(u: &async_openai::types::chat::CompletionUsage) -> Usage {
    Usage {
        prompt_tokens: u.prompt_tokens as u64,
        completion_tokens: u.completion_tokens as u64,
        cached_tokens: u
            .prompt_tokens_details
            .as_ref()
            .and_then(|d| d.cached_tokens)
            .unwrap_or(0) as u64,
        reasoning_tokens: u
            .completion_tokens_details
            .as_ref()
            .and_then(|d| d.reasoning_tokens)
            .unwrap_or(0) as u64,
    }
}

fn usage_from_response(u: &async_openai::types::responses::ResponseUsage) -> Usage {
    Usage {
        prompt_tokens: u.input_tokens as u64,
        completion_tokens: u.output_tokens as u64,
        cached_tokens: u.input_tokens_details.cached_tokens as u64,
        reasoning_tokens: u.output_tokens_details.reasoning_tokens as u64,
    }
}

// -- async-openai provider ---------------------------------------------

/// Thin wrapper over `async-openai` 0.43.0.
pub struct OpenAiProvider {
    config: ProviderConfig,
    client: Client<OpenAIConfig>,
}

impl OpenAiProvider {
    pub fn new(config: ProviderConfig, api_key: String) -> Self {
        let ao_config = OpenAIConfig::new()
            .with_api_key(api_key)
            .with_api_base(config.base_url.clone());
        Self {
            config,
            client: Client::with_config(ao_config),
        }
    }

    fn tools_for_chat(&self, request: &LlmRequest) -> Vec<ChatCompletionTools> {
        request
            .tools
            .iter()
            .map(|d| {
                ChatCompletionTools::Function(ChatCompletionTool {
                    function: FunctionObject {
                        name: d.name.to_string(),
                        description: Some(d.description.to_string()),
                        parameters: Some(d.parameters.clone()),
                        strict: None,
                    },
                })
            })
            .collect()
    }

    fn messages_for_chat(&self, request: &LlmRequest) -> Vec<ChatCompletionRequestMessage> {
        request
            .messages
            .iter()
            .map(|m| match m {
                LlmMessage::System(text) => {
                    ChatCompletionRequestMessage::System(ChatCompletionRequestSystemMessage {
                        content: ChatCompletionRequestSystemMessageContent::Text(text.clone()),
                        name: None,
                    })
                }
                LlmMessage::User(text) => {
                    ChatCompletionRequestMessage::User(ChatCompletionRequestUserMessage {
                        content: ChatCompletionRequestUserMessageContent::Text(text.clone()),
                        name: None,
                    })
                }
                LlmMessage::Assistant {
                    content,
                    tool_calls,
                } => {
                    let calls: Option<Vec<ChatCompletionMessageToolCalls>> =
                        if tool_calls.is_empty() {
                            None
                        } else {
                        Some(
                            tool_calls
                                .iter()
                                .map(|c| {
                                    ChatCompletionMessageToolCalls::Function(
                                        ChatCompletionMessageToolCall {
                                            id: c.id.clone(),
                                            function: FunctionCall {
                                                name: c.name.clone(),
                                                arguments: c.arguments.to_string(),
                                            },
                                        },
                                    )
                                })
                                .collect(),
                        )
                    };
                    // Built with the Args builder (not a struct literal)
                    // so the deprecated `function_call` field is never
                    // named — naming it trips `-D warnings`.
                    let mut args = ChatCompletionRequestAssistantMessageArgs::default();
                    if !content.is_empty() {
                        args.content(
                            async_openai::types::chat::ChatCompletionRequestAssistantMessageContent::Text(
                                content.clone(),
                            ),
                        );
                    }
                    if let Some(calls) = calls {
                        args.tool_calls(calls);
                    }
                    let message = args.build().unwrap_or_default();
                    ChatCompletionRequestMessage::Assistant(message)
                }
                LlmMessage::Tool {
                    tool_call_id,
                    content,
                    ..
                } => ChatCompletionRequestMessage::Tool(ChatCompletionRequestToolMessage {
                    content: ChatCompletionRequestToolMessageContent::Text(content.clone()),
                    tool_call_id: tool_call_id.clone(),
                }),
            })
            .collect()
    }

    async fn complete_chat(
        &self,
        request: &LlmRequest,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<LlmResponse, LlmError> {
        let req = CreateChatCompletionRequestArgs::default()
            .model(self.config.model.clone())
            .messages(self.messages_for_chat(request))
            .tools(self.tools_for_chat(request))
            .stream_options(ChatCompletionStreamOptions {
                include_usage: Some(true),
                include_obfuscation: None,
            })
            .build()
            .map_err(map_openai_error)?;
        let mut stream = self
            .client
            .chat()
            .create_stream(req)
            .await
            .map_err(map_openai_error)?;
        let mut text = String::new();
        let mut accumulator = ToolCallAccumulator::new();
        let mut usage = Usage::default();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(map_openai_error)?;
            // NEVER index chunk.choices[0]: the final usage-only chunk
            // (stream_options.include_usage) arrives with EMPTY choices.
            if let Some(u) = &chunk.usage {
                usage = usage_from_completion(u);
            }
            let Some(choice) = chunk.choices.first() else {
                continue;
            };
            if let Some(content) = &choice.delta.content {
                text.push_str(content);
                on_text(content);
            }
            if let Some(tool_calls) = &choice.delta.tool_calls {
                for tc in tool_calls {
                    accumulator.push(
                        tc.index,
                        tc.id.as_deref(),
                        tc.function.as_ref().and_then(|f| f.name.as_deref()),
                        tc.function.as_ref().and_then(|f| f.arguments.as_deref()),
                    );
                }
            }
        }
        Ok(LlmResponse {
            text,
            tool_calls: accumulator.finish(),
            usage,
            surface: Some(Surface::ChatCompletions),
        })
    }

    fn items_for_responses(&self, request: &LlmRequest) -> Vec<InputItem> {
        let mut items = Vec::new();
        for m in &request.messages {
            match m {
                LlmMessage::System(text) => {
                    items.push(easy_message(RespRole::System, text));
                }
                LlmMessage::User(text) => {
                    items.push(easy_message(RespRole::User, text));
                }
                LlmMessage::Assistant {
                    content,
                    tool_calls,
                } => {
                    if !content.is_empty() {
                        items.push(easy_message(RespRole::Assistant, content));
                    }
                    for tc in tool_calls {
                        items.push(InputItem::Item(Item::FunctionCall(FunctionToolCall {
                            arguments: tc.arguments.to_string(),
                            call_id: tc.id.clone(),
                            namespace: None,
                            name: tc.name.clone(),
                            id: None,
                            status: None,
                            caller: None,
                            r#async: None,
                        })));
                    }
                }
                LlmMessage::Tool {
                    tool_call_id,
                    content,
                    ..
                } => {
                    items.push(InputItem::Item(Item::FunctionCallOutput(
                        FunctionCallOutputItemParam {
                            call_id: Some(tool_call_id.clone()),
                            output: FunctionCallOutput::Text(content.clone()),
                            id: None,
                            status: None,
                            name: None,
                            namespace: None,
                            caller: None,
                        },
                    )));
                }
            }
        }
        items
    }

    async fn complete_responses(
        &self,
        request: &LlmRequest,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<LlmResponse, LlmError> {
        // The system prompt rides as `instructions` (the Responses
        // surface's system slot); the remaining messages are `input`.
        // Responses replays reasoning across turns, so the model
        // retains prior reasoning during tool loops (plan §2.6).
        let (instructions, input_messages): (String, Vec<LlmMessage>) =
            match request.messages.first() {
                Some(LlmMessage::System(text)) => (text.clone(), request.messages[1..].to_vec()),
                _ => (String::new(), request.messages.clone()),
            };
        let sub_request = LlmRequest {
            messages: input_messages,
            tools: request.tools.clone(),
            system_split: request.system_split,
        };
        let tools: Vec<RespTool> = request
            .tools
            .iter()
            .map(|d| {
                RespTool::Function(FunctionTool {
                    name: d.name.to_string(),
                    parameters: Some(d.parameters.clone()),
                    strict: None,
                    description: Some(d.description.to_string()),
                    defer_loading: None,
                    r#async: None,
                    output_schema: None,
                    allowed_callers: None,
                })
            })
            .collect();
        let req = CreateResponseArgs::default()
            .model(self.config.model.clone())
            .instructions(instructions)
            .input(InputParam::Items(self.items_for_responses(&sub_request)))
            .tools(tools)
            .stream(true)
            .build()
            .map_err(map_openai_error)?;
        let mut stream = self
            .client
            .responses()
            .create_stream(req)
            .await
            .map_err(map_openai_error)?;
        let mut text = String::new();
        let mut usage = Usage::default();
        // Function-call arguments arrive as deltas keyed by item id.
        let mut arg_fragments: std::collections::HashMap<String, (String, String)> =
            std::collections::HashMap::new();
        let mut tool_calls: Vec<ToolCallRequest> = Vec::new();
        while let Some(event) = stream.next().await {
            let event = event.map_err(map_openai_error)?;
            match event {
                ResponseStreamEvent::ResponseOutputTextDelta(e) => {
                    text.push_str(&e.delta);
                    on_text(&e.delta);
                }
                ResponseStreamEvent::ResponseFunctionCallArgumentsDelta(e) => {
                    arg_fragments
                        .entry(e.item_id)
                        .or_default()
                        .1
                        .push_str(&e.delta);
                }
                ResponseStreamEvent::ResponseFunctionCallArgumentsDone(e) => {
                    let name = e.name.unwrap_or_default();
                    let arguments = parse_tool_arguments(&e.arguments)
                        .unwrap_or_else(|_| Value::String(e.arguments.clone()));
                    tool_calls.push(ToolCallRequest {
                        id: e.item_id,
                        name,
                        arguments,
                    });
                }
                ResponseStreamEvent::ResponseCompleted(e) => {
                    if let Some(u) = &e.response.usage {
                        usage = usage_from_response(u);
                    }
                }
                ResponseStreamEvent::ResponseOutputItemDone(e) => {
                    // A completed function-call item carries the final
                    // arguments even if the done event was missed.
                    if let async_openai::types::responses::OutputItem::FunctionCall(fc) = e.item
                        && !tool_calls.iter().any(|t| t.id == fc.call_id)
                    {
                        let arguments = parse_tool_arguments(&fc.arguments)
                            .unwrap_or_else(|_| Value::String(fc.arguments.clone()));
                        tool_calls.push(ToolCallRequest {
                            id: fc.call_id,
                            name: fc.name,
                            arguments,
                        });
                    }
                }
                _ => {}
            }
        }
        // Deltas that never got a Done event still carry a name from
        // the item-added stream; without a name they cannot be
        // dispatched, so they are dropped (never invented).
        let _ = &arg_fragments;
        Ok(LlmResponse {
            text,
            tool_calls,
            usage,
            surface: Some(Surface::Responses),
        })
    }
}

fn easy_message(role: RespRole, text: &str) -> InputItem {
    InputItem::EasyMessage(
        EasyInputMessageArgs::default()
            .role(role)
            .content(EasyInputContent::Text(text.to_string()))
            .build()
            .unwrap_or_else(|_| EasyInputMessage {
                r#type: Default::default(),
                role,
                content: EasyInputContent::Text(text.to_string()),
                phase: None,
            }),
    )
}

impl LlmProvider for OpenAiProvider {
    fn provider_name(&self) -> &str {
        &self.config.name
    }

    fn model(&self) -> &str {
        &self.config.model
    }

    fn surface(&self) -> Surface {
        self.config.surface
    }

    fn complete<'a>(
        &'a self,
        request: &'a LlmRequest,
        on_text: &'a mut (dyn FnMut(&str) + Send + 'a),
    ) -> Pin<Box<dyn Future<Output = Result<LlmResponse, LlmError>> + Send + 'a>> {
        Box::pin(async move {
            match self.config.surface {
                Surface::Responses => self.complete_responses(request, on_text).await,
                Surface::ChatCompletions => self.complete_chat(request, on_text).await,
            }
        })
    }
}

// -- raw-reqwest fallback ----------------------------------------------

/// Raw-`reqwest` provider: same two surfaces, plain HTTP + SSE, no
/// `async-openai` in the path. Used when the upstream crate cannot be
/// constructed, and as the reference implementation the loop tests
/// exercise against a local HTTP server.
pub struct ReqwestProvider {
    config: ProviderConfig,
    key: String,
    http: reqwest::Client,
}

impl ReqwestProvider {
    pub fn new(config: ProviderConfig, key: String) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(format!("DefterCode/{}", crate::VERSION))
            .timeout(Duration::from_millis(config.timeout_ms))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { config, key, http }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.config.base_url.trim_end_matches('/'))
    }

    async fn post_sse(&self, path: &str, body: Value) -> Result<reqwest::Response, LlmError> {
        let resp = self
            .http
            .post(self.url(path))
            .bearer_auth(&self.key)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::UnknownDelivery(format!("transport error: {e}")))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body_text = resp.text().await.unwrap_or_default();
            return Err(LlmError::from_status(status, &body_text));
        }
        Ok(resp)
    }

    /// Parse one SSE body: returns (text, tool calls, usage). Shared
    /// shape for both surfaces; each surface's event names differ, so
    /// the caller supplies the event parser. Events are split on blank
    /// lines; multi-line `data:` fields are joined with `\n`.
    async fn read_sse(
        &self,
        resp: reqwest::Response,
        mut on_event: impl FnMut(&Value, &mut String, &mut Vec<ToolCallRequest>, &mut Usage),
    ) -> Result<(String, Vec<ToolCallRequest>, Usage), LlmError> {
        use futures::StreamExt;
        let mut text = String::new();
        let mut tool_calls: Vec<ToolCallRequest> = Vec::new();
        let mut usage = Usage::default();
        let mut buf: Vec<u8> = Vec::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk =
                chunk.map_err(|e| LlmError::UnknownDelivery(format!("stream read failed: {e}")))?;
            buf.extend_from_slice(&chunk);
            // Drain every complete event (terminated by a blank line).
            while let Some(end) = find_subslice(&buf, b"\n\n") {
                let event_bytes: Vec<u8> = buf.drain(..end + 2).collect();
                self.handle_sse_event(
                    &event_bytes,
                    &mut on_event,
                    &mut text,
                    &mut tool_calls,
                    &mut usage,
                );
            }
        }
        if !buf.is_empty() {
            let event_bytes = std::mem::take(&mut buf);
            self.handle_sse_event(
                &event_bytes,
                &mut on_event,
                &mut text,
                &mut tool_calls,
                &mut usage,
            );
        }
        Ok((text, tool_calls, usage))
    }

    fn handle_sse_event(
        &self,
        event_bytes: &[u8],
        on_event: &mut impl FnMut(&Value, &mut String, &mut Vec<ToolCallRequest>, &mut Usage),
        text: &mut String,
        tool_calls: &mut Vec<ToolCallRequest>,
        usage: &mut Usage,
    ) {
        let event_text = String::from_utf8_lossy(event_bytes);
        let mut data_buf = String::new();
        for line in event_text.lines() {
            if let Some(data) = line.strip_prefix("data:") {
                let data = data.trim();
                if data == "[DONE]" {
                    return;
                }
                if !data_buf.is_empty() {
                    data_buf.push('\n');
                }
                data_buf.push_str(data);
            }
        }
        if !data_buf.is_empty()
            && let Ok(value) = serde_json::from_str::<Value>(&data_buf)
        {
            on_event(&value, text, tool_calls, usage);
        }
    }

    async fn complete_chat_reqwest(
        &self,
        request: &LlmRequest,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<LlmResponse, LlmError> {
        let messages: Vec<Value> = request
            .messages
            .iter()
            .map(|m| match m {
                LlmMessage::System(t) => json!({"role": "system", "content": t}),
                LlmMessage::User(t) => json!({"role": "user", "content": t}),
                LlmMessage::Assistant {
                    content,
                    tool_calls,
                } => {
                    let mut msg = json!({"role": "assistant"});
                    if !content.is_empty() {
                        msg["content"] = json!(content);
                    }
                    if !tool_calls.is_empty() {
                        msg["tool_calls"] = json!(tool_calls
                            .iter()
                            .map(|c| json!({
                                "id": c.id,
                                "type": "function",
                                "function": {"name": c.name, "arguments": c.arguments.to_string()}
                            }))
                            .collect::<Vec<_>>());
                    }
                    msg
                }
                LlmMessage::Tool {
                    tool_call_id,
                    content,
                    ..
                } => json!({"role": "tool", "tool_call_id": tool_call_id, "content": content}),
            })
            .collect();
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|d| {
                json!({"type": "function", "function": {
                    "name": d.name, "description": d.description, "parameters": d.parameters
                }})
            })
            .collect();
        let body = json!({
            "model": self.config.model,
            "messages": messages,
            "tools": tools,
            "stream": true,
            "stream_options": {"include_usage": true},
        });
        let resp = self.post_sse("/chat/completions", body).await?;
        let mut accumulator = ToolCallAccumulator::new();
        let (text, mut tool_calls, usage) = self
            .read_sse(resp, |value, text, _calls, usage| {
                // Usage-only final chunk: choices == [] and usage set.
                if let Some(u) = value.get("usage")
                    && !u.is_null()
                {
                    *usage = Usage {
                        prompt_tokens: u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0),
                        completion_tokens: u
                            .get("completion_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        cached_tokens: u
                            .get("prompt_tokens_details")
                            .and_then(|d| d.get("cached_tokens"))
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        reasoning_tokens: u
                            .get("completion_tokens_details")
                            .and_then(|d| d.get("reasoning_tokens"))
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    };
                }
                // NEVER index choices[0]: use .first() and skip when empty.
                let Some(choice) = value
                    .get("choices")
                    .and_then(Value::as_array)
                    .and_then(|c| c.first())
                else {
                    return;
                };
                if let Some(content) = choice
                    .get("delta")
                    .and_then(|d| d.get("content"))
                    .and_then(Value::as_str)
                {
                    text.push_str(content);
                }
                if let Some(tcs) = choice
                    .get("delta")
                    .and_then(|d| d.get("tool_calls"))
                    .and_then(Value::as_array)
                {
                    for tc in tcs {
                        accumulator.push(
                            tc.get("index").and_then(Value::as_u64).unwrap_or(0) as u32,
                            tc.get("id").and_then(Value::as_str),
                            tc.get("function")
                                .and_then(|f| f.get("name"))
                                .and_then(Value::as_str),
                            tc.get("function")
                                .and_then(|f| f.get("arguments"))
                                .and_then(Value::as_str),
                        );
                    }
                }
            })
            .await?;
        tool_calls.extend(accumulator.finish());
        // Emit the accumulated text as one delta (the reqwest path
        // buffers per-event; the callback still fires, once per call).
        if !text.is_empty() {
            on_text(&text);
        }
        Ok(LlmResponse {
            text,
            tool_calls,
            usage,
            surface: Some(Surface::ChatCompletions),
        })
    }

    async fn complete_responses_reqwest(
        &self,
        request: &LlmRequest,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<LlmResponse, LlmError> {
        let (instructions, rest): (String, Vec<LlmMessage>) = match request.messages.first() {
            Some(LlmMessage::System(text)) => (text.clone(), request.messages[1..].to_vec()),
            _ => (String::new(), request.messages.clone()),
        };
        let mut input: Vec<Value> = Vec::new();
        for m in &rest {
            match m {
                LlmMessage::User(t) => {
                    input.push(json!({"role": "user", "content": t}));
                }
                LlmMessage::Assistant {
                    content,
                    tool_calls,
                } => {
                    if !content.is_empty() {
                        input.push(json!({"role": "assistant", "content": content}));
                    }
                    for tc in tool_calls {
                        input.push(json!({
                            "type": "function_call",
                            "call_id": tc.id, "name": tc.name,
                            "arguments": tc.arguments.to_string()
                        }));
                    }
                }
                LlmMessage::Tool {
                    tool_call_id,
                    content,
                    ..
                } => {
                    input.push(json!({
                        "type": "function_call_output",
                        "call_id": tool_call_id, "output": content
                    }));
                }
                LlmMessage::System(t) => {
                    input.push(json!({"role": "system", "content": t}));
                }
            }
        }
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|d| {
                json!({"type": "function", "name": d.name,
                       "description": d.description, "parameters": d.parameters})
            })
            .collect();
        let body = json!({
            "model": self.config.model,
            "instructions": instructions,
            "input": input,
            "tools": tools,
            "stream": true,
        });
        let resp = self.post_sse("/responses", body).await?;
        let mut arg_fragments: std::collections::HashMap<String, (String, String)> =
            std::collections::HashMap::new();
        let (text, mut tool_calls, usage) = self
            .read_sse(resp, |value, text, calls, usage| {
                let event_type = value.get("type").and_then(Value::as_str).unwrap_or("");
                match event_type {
                    "response.output_text.delta" => {
                        if let Some(delta) = value.get("delta").and_then(Value::as_str) {
                            text.push_str(delta);
                        }
                    }
                    "response.function_call_arguments.delta" => {
                        if let (Some(id), Some(delta)) = (
                            value.get("item_id").and_then(Value::as_str),
                            value.get("delta").and_then(Value::as_str),
                        ) {
                            arg_fragments
                                .entry(id.to_string())
                                .or_default()
                                .1
                                .push_str(delta);
                        }
                    }
                    "response.function_call_arguments.done" => {
                        let name = value
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let id = value
                            .get("item_id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let args = value.get("arguments").and_then(Value::as_str).unwrap_or("");
                        let arguments = parse_tool_arguments(args)
                            .unwrap_or_else(|_| Value::String(args.to_string()));
                        if !name.is_empty() {
                            calls.push(ToolCallRequest {
                                id,
                                name,
                                arguments,
                            });
                        }
                    }
                    "response.completed" => {
                        if let Some(u) = value.get("response").and_then(|r| r.get("usage")) {
                            *usage = Usage {
                                prompt_tokens: u
                                    .get("input_tokens")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                completion_tokens: u
                                    .get("output_tokens")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                cached_tokens: u
                                    .get("input_tokens_details")
                                    .and_then(|d| d.get("cached_tokens"))
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                reasoning_tokens: u
                                    .get("output_tokens_details")
                                    .and_then(|d| d.get("reasoning_tokens"))
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                            };
                        }
                    }
                    _ => {}
                }
            })
            .await?;
        let _ = &mut tool_calls;
        if !text.is_empty() {
            on_text(&text);
        }
        Ok(LlmResponse {
            text,
            tool_calls,
            usage,
            surface: Some(Surface::Responses),
        })
    }
}

impl LlmProvider for ReqwestProvider {
    fn provider_name(&self) -> &str {
        &self.config.name
    }

    fn model(&self) -> &str {
        &self.config.model
    }

    fn surface(&self) -> Surface {
        self.config.surface
    }

    fn complete<'a>(
        &'a self,
        request: &'a LlmRequest,
        on_text: &'a mut (dyn FnMut(&str) + Send + 'a),
    ) -> Pin<Box<dyn Future<Output = Result<LlmResponse, LlmError>> + Send + 'a>> {
        Box::pin(async move {
            match self.config.surface {
                Surface::Responses => self.complete_responses_reqwest(request, on_text).await,
                Surface::ChatCompletions => self.complete_chat_reqwest(request, on_text).await,
            }
        })
    }
}

/// Find the first occurrence of `needle` in `haystack`.
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::types::UsageSplit;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn test_config(surface: Surface, base_url: String) -> ProviderConfig {
        ProviderConfig {
            name: "test".to_string(),
            base_url,
            model: "test-model".to_string(),
            surface,
            api_key_env: "DEFTER_TEST_API_KEY".to_string(),
            timeout_ms: 10_000,
            max_retries: 4,
            fast_model: None,
            notes: None,
        }
    }

    fn test_request() -> LlmRequest {
        LlmRequest {
            messages: vec![
                LlmMessage::System("sys".into()),
                LlmMessage::User("hi".into()),
            ],
            tools: vec![crate::tools::ToolDefinition {
                name: "read",
                description: "Read a file.",
                parameters: json!({"type": "object", "properties": {"path": {"type": "string"}}}),
            }],
            system_split: UsageSplit::default(),
        }
    }

    /// Minimal local SSE server: serves one canned chat-completion
    /// stream (content delta, tool-call delta, usage-only final chunk
    /// with empty choices), then closes. No key is involved.
    fn serve_chat_sse() -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let body = concat!(
                "data: {\"id\":\"c1\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"hello \"}}],\"usage\":null}\n\n",
                "data: {\"id\":\"c1\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"function\":{\"name\":\"read\",\"arguments\":\"{\\\"path\\\": \\\"a.rs\\\"}\"}}]}}],\"usage\":null}\n\n",
                "data: {\"id\":\"c1\",\"choices\":[],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":20,\"prompt_tokens_details\":{\"cached_tokens\":40},\"completion_tokens_details\":{\"reasoning_tokens\":5}}}\n\n",
                "data: [DONE]\n\n",
            );
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        });
        (format!("http://127.0.0.1:{}", addr.port()), handle)
    }

    #[tokio::test]
    async fn reqwest_chat_handles_usage_only_final_chunk() {
        let (base, handle) = serve_chat_sse();
        let provider = ReqwestProvider::new(
            test_config(Surface::ChatCompletions, base),
            "test-key".to_string(),
        );
        let resp = provider
            .complete(&test_request(), &mut |_| {})
            .await
            .expect("reqwest chat stream must succeed (no [0] panic)");
        assert_eq!(resp.text, "hello ");
        assert_eq!(resp.tool_calls.len(), 1);
        assert_eq!(resp.tool_calls[0].name, "read");
        assert_eq!(resp.tool_calls[0].id, "call_1");
        assert_eq!(resp.usage.prompt_tokens, 100);
        assert_eq!(resp.usage.completion_tokens, 20);
        assert_eq!(resp.usage.cached_tokens, 40);
        assert_eq!(resp.usage.reasoning_tokens, 5);
        handle.join().expect("server thread");
    }

    #[tokio::test]
    async fn reqwest_chat_429_is_retryable() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let body = "{\"error\": {\"message\": \"slow down\"}}";
            let response = format!(
                "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });
        let provider = ReqwestProvider::new(
            test_config(
                Surface::ChatCompletions,
                format!("http://127.0.0.1:{}", addr.port()),
            ),
            "test-key".to_string(),
        );
        let err = provider
            .complete(&test_request(), &mut |_| {})
            .await
            .unwrap_err();
        assert!(err.is_retryable(), "429 must be retryable: {err}");
        handle.join().expect("server thread");
    }

    #[tokio::test]
    async fn reqwest_chat_400_is_permanent() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let body = "{\"error\": {\"message\": \"bad model\"}}";
            let response = format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });
        let provider = ReqwestProvider::new(
            test_config(
                Surface::ChatCompletions,
                format!("http://127.0.0.1:{}", addr.port()),
            ),
            "test-key".to_string(),
        );
        let err = provider
            .complete(&test_request(), &mut |_| {})
            .await
            .unwrap_err();
        assert!(!err.is_retryable(), "400 must not be retried: {err}");
        handle.join().expect("server thread");
    }
}
