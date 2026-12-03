//! Mock provider — Phase 1 slice 1.1.
//!
//! An in-process [`LlmProvider`] that returns canned tool calls and a
//! final answer, for all loop tests without a key. The script is a
//! queue: each `complete` call pops the next step. A scripted failure
//! step exercises the retry path; a script that runs out returns a
//! plain final answer instead of panicking.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

use serde_json::json;

use crate::llm::types::{
    LlmError, LlmProvider, LlmRequest, LlmResponse, Surface, ToolCallRequest, Usage,
};

/// One scripted provider step.
#[derive(Debug, Clone)]
pub enum MockStep {
    /// Return this text, optionally with tool calls.
    Answer {
        text: String,
        tool_calls: Vec<ToolCallRequest>,
        usage: Usage,
    },
    /// Fail this call with this error.
    Fail(LlmErrorKind),
}

/// Which error a scripted failure step produces (a kind, not a
/// constructed error, so the step stays `Clone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LlmErrorKind {
    Retryable,
    UnknownDelivery,
    Permanent,
    Malformed,
}

impl LlmErrorKind {
    fn into_error(self) -> LlmError {
        match self {
            LlmErrorKind::Retryable => LlmError::Retryable("mock 429".into()),
            LlmErrorKind::UnknownDelivery => {
                LlmError::UnknownDelivery("mock transport failure".into())
            }
            LlmErrorKind::Permanent => LlmError::Permanent("mock 400".into()),
            LlmErrorKind::Malformed => LlmError::Malformed("mock bad JSON".into()),
        }
    }
}

/// In-process mock provider.
pub struct MockProvider {
    steps: Mutex<VecDeque<MockStep>>,
    surface: Surface,
    model: String,
    /// How many `complete` calls have been made (retry counting).
    calls: Mutex<u64>,
}

impl MockProvider {
    pub fn new(steps: Vec<MockStep>) -> Self {
        Self {
            steps: Mutex::new(steps.into_iter().collect()),
            surface: Surface::ChatCompletions,
            model: "mock-model".to_string(),
            calls: Mutex::new(0),
        }
    }

    /// One tool call, then a final answer. The common loop-test shape.
    pub fn tool_call_then_answer(tool: &str, arguments: serde_json::Value, answer: &str) -> Self {
        Self::new(vec![
            MockStep::Answer {
                text: String::new(),
                tool_calls: vec![ToolCallRequest {
                    id: "call_mock_1".to_string(),
                    name: tool.to_string(),
                    arguments,
                }],
                usage: Usage {
                    prompt_tokens: 100,
                    completion_tokens: 20,
                    cached_tokens: 50,
                    reasoning_tokens: 0,
                },
            },
            MockStep::Answer {
                text: answer.to_string(),
                tool_calls: vec![],
                usage: Usage {
                    prompt_tokens: 120,
                    completion_tokens: 30,
                    cached_tokens: 60,
                    reasoning_tokens: 0,
                },
            },
        ])
    }

    /// A plain final answer with no tool calls.
    pub fn answer_only(answer: &str) -> Self {
        Self::new(vec![MockStep::Answer {
            text: answer.to_string(),
            tool_calls: vec![],
            usage: Usage {
                prompt_tokens: 50,
                completion_tokens: 10,
                cached_tokens: 0,
                reasoning_tokens: 0,
            },
        }])
    }

    pub fn calls_made(&self) -> u64 {
        *self.calls.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Convenience for tests that need a `read` call (used by the
    /// `--print` smoke path in tests).
    pub fn read_then_answer(path: &str, answer: &str) -> Self {
        Self::tool_call_then_answer("read", json!({"path": path}), answer)
    }
}

impl LlmProvider for MockProvider {
    fn provider_name(&self) -> &str {
        "mock"
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn surface(&self) -> Surface {
        self.surface
    }

    fn complete<'a>(
        &'a self,
        _request: &'a LlmRequest,
        on_text: &'a mut (dyn FnMut(&str) + Send + 'a),
    ) -> Pin<Box<dyn Future<Output = Result<LlmResponse, LlmError>> + Send + 'a>> {
        Box::pin(async move {
            {
                let mut calls = self.calls.lock().unwrap_or_else(|e| e.into_inner());
                *calls += 1;
            }
            let step = {
                let mut steps = self.steps.lock().unwrap_or_else(|e| e.into_inner());
                steps.pop_front()
            };
            match step {
                Some(MockStep::Fail(kind)) => Err(kind.into_error()),
                Some(MockStep::Answer {
                    text,
                    tool_calls,
                    usage,
                }) => {
                    if !text.is_empty() {
                        on_text(&text);
                    }
                    Ok(LlmResponse {
                        text,
                        tool_calls,
                        usage,
                        surface: Some(self.surface),
                    })
                }
                None => Ok(LlmResponse {
                    text: "done (mock script exhausted)".to_string(),
                    tool_calls: vec![],
                    usage: Usage::default(),
                    surface: Some(self.surface),
                }),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_returns_canned_tool_call_then_answer() {
        let provider =
            MockProvider::tool_call_then_answer("read", json!({"path": "src/main.rs"}), "read it");
        let req = LlmRequest {
            messages: vec![],
            tools: vec![],
            system_split: Default::default(),
        };
        let mut deltas = Vec::new();
        let first = provider
            .complete(&req, &mut |t: &str| deltas.push(t.to_string()))
            .await
            .expect("first step");
        assert_eq!(first.tool_calls.len(), 1);
        assert_eq!(first.tool_calls[0].name, "read");
        let second = provider
            .complete(&req, &mut |_| {})
            .await
            .expect("second step");
        assert_eq!(second.text, "read it");
        assert!(second.tool_calls.is_empty());
        assert_eq!(provider.calls_made(), 2);
    }

    #[tokio::test]
    async fn mock_failure_step_errors() {
        let provider = MockProvider::new(vec![MockStep::Fail(LlmErrorKind::Permanent)]);
        let req = LlmRequest {
            messages: vec![],
            tools: vec![],
            system_split: Default::default(),
        };
        let err = provider.complete(&req, &mut |_| {}).await.unwrap_err();
        assert!(!err.is_retryable());
    }
}
