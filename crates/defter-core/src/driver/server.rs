//! agent-driver session: the stateful side of the stdio JSON-RPC
//! protocol (frozen v1.0, `docs/contracts/01-driver-protocol.md`).
//!
//! A [`DriverServer`] owns one driver connection: the tool registry
//! (wired to the landed skills index and session store), the SQLite
//! store, the skill index, the approval policy, and the session
//! budgets. It speaks JSON-RPC values — the stdio framing lives in
//! the `defter-driver` binary, so this module is testable without a
//! subprocess.
//!
//! Mode B guarantees, enforced here, not just documented:
//!
//! * **No LLM call inside.** There is no provider client in this
//!   module, in `defter-core`, or in the driver binary's dependency
//!   path — the only model call in the system is the coding agent's own. Every
//!   stderr event line carries `llm_tokens: 0` as the evidence.
//! * **Fail-closed no-key rule.** Startup refusal lives in
//!   [`super::fail_closed`]; this module never sees a key.
//! * **Isolation.** Driver tool calls are recorded in the `tool_calls`
//!   ledger and, on the first call, in a dedicated `kind = 'driver'`
//!   session row — never as messages in any live (foreground) session.
//!   The driver session id from `initialize` is an in-memory/log
//!   identifier; the persisted driver session is created lazily and
//!   listed by `session/list` like any other session.
//! * **Approval.** `tools/call` with `approved: true` satisfies an
//!   `Ask` verdict for that call only; a `Deny` is never overturned.
//!   Denials are returned as `isError: true` tool results (protocol
//!   §5.3), not as JSON-RPC errors, so the driver can reason about
//!   them — except timeouts (`-32004`) and budget hits (`-32006`),
//!   which are JSON-RPC errors per the contract.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};

use super::ledger::ToolCallLedger;
use super::protocol::*;
use crate::memory::{self, MemoryScope};
use crate::safety::Policy;
use crate::skills::{self, SkillIndex, frontmatter::parse_skill_file};
use crate::store::{Store, StoreError, now_rfc3339};
use crate::tools::bounding::cap_text;
use crate::tools::dispatchers::{SessionHit as DispatchHit, SessionSearcher, SkillLoader};
use crate::tools::{ToolCall, ToolConfig, ToolRegistry};

/// Default per-session tool-call cap (contract §6.4).
pub const DEFAULT_MAX_TOOL_CALLS_PER_SESSION: u64 = 1000;
/// Default per-session wall-clock cap in ms (contract §6.4: 1 h).
pub const DEFAULT_MAX_WALL_CLOCK_MS_PER_SESSION: u64 = 3_600_000;
/// Default per-call timeout in ms (plan §2.5).
pub const DEFAULT_TIMEOUT_MS: u64 = 120_000;
/// Per-message cap for `session/read` (contract §6.3: 10 KB).
pub const SESSION_MESSAGE_CAP_BYTES: usize = 10_240;
/// Per-call output cap for the driver (contract §6.3: ~200 KB).
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 204_800;

/// Default data directory: `$XDG_DATA_HOME/deftercode`, else
/// `~/.local/share/deftercode`.
pub fn default_data_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("deftercode");
    }
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() => PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("deftercode"),
        _ => PathBuf::from(".deftercode"),
    }
}

/// Default database path: `<data dir>/deftercode.db`.
pub fn default_db_path() -> PathBuf {
    default_data_dir().join("deftercode.db")
}

/// Configuration for one [`DriverServer`]. Built by the
/// `defter-driver` binary from CLI flags (or by tests directly).
#[derive(Debug)]
pub struct DriverConfig {
    /// Project root: every tool cwd is pinned inside it.
    pub project_root: PathBuf,
    /// SQLite database path (created with migrations on open).
    pub db_path: PathBuf,
    /// Skill library directory. `None` means "user library, else the
    /// bundled starter library, else no skills" — a missing library is
    /// a warning, not a startup failure.
    pub skills_dir: Option<PathBuf>,
    /// Approval policy. `None` means the shipped default policy.
    pub policy: Option<Policy>,
    /// Tool-call cap for the session (contract §6.4).
    pub max_tool_calls_per_session: u64,
    /// Wall-clock cap for the session in ms (contract §6.4).
    pub max_wall_clock_ms_per_session: u64,
    /// Per-call output cap in bytes (contract §6.3).
    pub max_output_bytes: usize,
    /// Emit structured JSONL event lines (tool calls, session end) on
    /// stderr. Never stdout — stdout is protocol only.
    pub log_events: bool,
}

impl Default for DriverConfig {
    fn default() -> Self {
        Self {
            project_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            db_path: default_db_path(),
            skills_dir: None,
            policy: None,
            max_tool_calls_per_session: DEFAULT_MAX_TOOL_CALLS_PER_SESSION,
            max_wall_clock_ms_per_session: DEFAULT_MAX_WALL_CLOCK_MS_PER_SESSION,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            log_events: true,
        }
    }
}

/// What the stdio loop should do after a response is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerExit {
    /// Keep serving requests.
    Continue,
    /// Exit the process with this code after the response is written.
    Exit(i32),
}

/// `SkillLoader` adapter over a loaded [`SkillIndex`] (slice 1.6).
struct IndexSkillLoader {
    index: Arc<SkillIndex>,
}

impl SkillLoader for IndexSkillLoader {
    fn list_skills(&self) -> Vec<String> {
        self.index.names()
    }

    fn load_body(&self, name: &str) -> Option<String> {
        self.index.load_body(name).ok()
    }

    fn load_reference(&self, name: &str, path: &str) -> Option<String> {
        self.index.load_reference(name, path).ok()
    }
}

/// `SessionSearcher` adapter over the [`Store`] (slice 1.4, FTS5).
struct StoreSessionSearcher {
    store: Arc<Store>,
}

impl SessionSearcher for StoreSessionSearcher {
    fn search(&self, query: &str) -> Vec<DispatchHit> {
        self.store
            .search_sessions(query)
            .unwrap_or_default()
            .into_iter()
            .map(|hit| DispatchHit {
                session_id: hit.session_id,
                role: hit.role,
                content: hit.snippet,
                score: hit.rank as f32,
            })
            .collect()
    }
}

/// One driver connection's state.
pub struct DriverServer {
    registry: ToolRegistry,
    store: Arc<Store>,
    skills: Option<Arc<SkillIndex>>,
    skills_dir: Option<PathBuf>,
    policy_name: String,
    session_id: String,
    initialized: bool,
    shutting_down: bool,
    project_root_canon: PathBuf,
    session_cwd: PathBuf,
    client_max_response_bytes: Option<usize>,
    initialized_at: Option<Instant>,
    tool_call_count: u64,
    approved_call_count: u64,
    approval_warning_logged: bool,
    total_tool_wall_ms: u64,
    total_bytes_out: u64,
    persisted_session_id: Option<String>,
    ledger: ToolCallLedger,
    log_events: bool,
    max_tool_calls: u64,
    max_wall_clock_ms: u64,
    max_output_bytes: usize,
}

/// One tool call's outcome, as recorded in the `tool_calls` ledger.
/// Grouped into a struct so `record_tool_call` stays under clippy's
/// argument-count limit.
struct RecordedToolCall<'a> {
    tool_call_id: &'a str,
    tool: &'a str,
    arguments: &'a Value,
    approved: bool,
    policy_rule_id: Option<String>,
    exit_code: Option<i64>,
    duration_ms: u64,
    truncated: bool,
    truncated_bytes: u64,
    status: &'a str,
    error_code: Option<&'a str>,
}

impl DriverServer {
    /// Open the store (migrations + orphan reconciliation), load the
    /// skill index, and build the wired tool registry.
    pub fn new(config: DriverConfig) -> anyhow::Result<Self> {
        let project_root_canon = std::fs::canonicalize(&config.project_root)
            .unwrap_or_else(|_| config.project_root.clone());
        let store = Arc::new(Store::open(&config.db_path)?);
        let (skills, skills_dir) = match &config.skills_dir {
            Some(dir) => {
                let index = SkillIndex::load(dir).map_err(|e| {
                    anyhow::anyhow!("cannot load skills from {}: {e}", dir.display())
                })?;
                (Some(Arc::new(index)), Some(dir.clone()))
            }
            None => match skills::load_user_or_bundled() {
                Ok(index) => {
                    let dir = index.dir().to_path_buf();
                    (Some(Arc::new(index)), Some(dir))
                }
                Err(e) => {
                    eprintln!(
                        "driver: no skill library available ({e}); skills/list will be empty"
                    );
                    (None, None)
                }
            },
        };
        let tool_config = ToolConfig {
            project_root: config.project_root.clone(),
            max_output_bytes: config.max_output_bytes,
            ..ToolConfig::default()
        };
        let mut registry = ToolRegistry::new(tool_config);
        if let Some(policy) = config.policy {
            registry = registry.with_policy(policy);
        }
        if let Some(index) = &skills {
            registry = registry.with_skill_loader(Arc::new(IndexSkillLoader {
                index: Arc::clone(index),
            }));
        }
        registry = registry.with_session_searcher(Arc::new(StoreSessionSearcher {
            store: Arc::clone(&store),
        }));
        let policy_name = registry.policy().name().to_string();
        Ok(Self {
            registry,
            store,
            skills,
            skills_dir,
            policy_name,
            session_id: uuid::Uuid::new_v4().to_string(),
            initialized: false,
            shutting_down: false,
            project_root_canon,
            session_cwd: config.project_root.clone(),
            client_max_response_bytes: None,
            initialized_at: None,
            tool_call_count: 0,
            approved_call_count: 0,
            approval_warning_logged: false,
            total_tool_wall_ms: 0,
            total_bytes_out: 0,
            persisted_session_id: None,
            ledger: ToolCallLedger::new(config.db_path.clone()),
            log_events: config.log_events,
            max_tool_calls: config.max_tool_calls_per_session,
            max_wall_clock_ms: config.max_wall_clock_ms_per_session,
            max_output_bytes: config.max_output_bytes,
        })
    }

    /// The driver-session identifier issued by `initialize`.
    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Tool-call descriptors, the same shape `initialize` and
    /// `tools/list` return.
    fn tool_descriptors(&self) -> Value {
        let tools: Vec<Value> = ToolRegistry::tool_definitions()
            .iter()
            .map(|def| {
                json!({
                    "name": def.name,
                    "description": def.description,
                    "input_schema": def.parameters,
                    "output_cap_bytes": self.max_output_bytes,
                })
            })
            .collect();
        Value::Array(tools)
    }

    /// Emit one structured JSONL event line on stderr (never stdout).
    /// Every line carries `llm_tokens: 0`: Mode B burns zero LLM
    /// tokens, and the log is the evidence.
    fn log_event(&self, mut event: serde_json::Map<String, Value>) {
        if !self.log_events {
            return;
        }
        event.insert("ts".to_string(), Value::String(now_rfc3339()));
        event.insert(
            "session_id".to_string(),
            Value::String(self.session_id.clone()),
        );
        event.insert("llm_tokens".to_string(), Value::Number(0.into()));
        eprintln!("{}", Value::Object(event));
    }

    /// Handle one raw NDJSON line. Returns the response value and
    /// what the stdio loop should do after writing it.
    pub async fn handle(&mut self, raw: &str) -> (Value, ServerExit) {
        let parsed: Result<Value, _> = serde_json::from_str(raw.trim_end());
        let value = match parsed {
            Ok(v) => v,
            Err(_) => {
                return (
                    error_response(&null_id(), ERR_PARSE, "Parse error: invalid JSON", None),
                    ServerExit::Continue,
                );
            }
        };
        self.handle_value(value).await
    }

    async fn handle_value(&mut self, value: Value) -> (Value, ServerExit) {
        let obj = match value.as_object() {
            Some(obj) => obj,
            None => {
                return (
                    error_response(
                        &null_id(),
                        ERR_INVALID_REQUEST,
                        "Invalid Request: not an object",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        // `id`: required, string or integer; a message without one is
        // never acted on (contract §4.1).
        let id = match obj.get("id") {
            Some(id @ Value::String(_)) | Some(id @ Value::Number(_)) => id.clone(),
            _ => {
                return (
                    error_response(
                        &null_id(),
                        ERR_INVALID_REQUEST,
                        "Invalid Request: missing or invalid id",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        if obj.get("jsonrpc").and_then(|v| v.as_str()) != Some("2.0") {
            return (
                error_response(
                    &id,
                    ERR_INVALID_REQUEST,
                    "Invalid Request: jsonrpc must be \"2.0\"",
                    None,
                ),
                ServerExit::Continue,
            );
        }
        let method = match obj.get("method").and_then(|v| v.as_str()) {
            Some(m) => m.to_string(),
            None => {
                return (
                    error_response(
                        &id,
                        ERR_INVALID_REQUEST,
                        "Invalid Request: missing method",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        // `params`: must be an object when present; missing params are
        // `{}` only for `shutdown` (contract §4.1).
        let params = match obj.get("params") {
            None if method == "shutdown" => Value::Object(Default::default()),
            None => {
                return (
                    error_response(
                        &id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: params must be an object",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
            Some(Value::Object(_)) => obj.get("params").unwrap().clone(),
            Some(_) => {
                return (
                    error_response(
                        &id,
                        ERR_INVALID_REQUEST,
                        "Invalid Request: params must be an object",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        if self.shutting_down {
            if method == "shutdown" {
                return (
                    success_response(&id, json!({ "ok": true, "session_id": self.session_id })),
                    ServerExit::Exit(0),
                );
            }
            return (
                error_response(
                    &id,
                    ERR_SHUTTING_DOWN,
                    "Shutting down: no further requests are accepted",
                    None,
                ),
                ServerExit::Continue,
            );
        }
        match method.as_str() {
            "initialize" => self.handle_initialize(&id, &params),
            "shutdown" => self.handle_shutdown(&id),
            "tools/list" | "tools/call" | "session/list" | "session/read" | "skills/list"
            | "skills/read" | "memory/read" => {
                if !self.initialized {
                    return (
                        error_response(
                            &id,
                            ERR_NOT_INITIALIZED,
                            "Not initialized: call initialize first",
                            None,
                        ),
                        ServerExit::Continue,
                    );
                }
                match method.as_str() {
                    "tools/list" => (self.handle_tools_list(&id), ServerExit::Continue),
                    "tools/call" => self.handle_tools_call(&id, &params).await,
                    "session/list" => {
                        (self.handle_session_list(&id, &params), ServerExit::Continue)
                    }
                    "session/read" => {
                        (self.handle_session_read(&id, &params), ServerExit::Continue)
                    }
                    "skills/list" => (self.handle_skills_list(&id, &params), ServerExit::Continue),
                    "skills/read" => (self.handle_skills_read(&id, &params), ServerExit::Continue),
                    "memory/read" => (self.handle_memory_read(&id, &params), ServerExit::Continue),
                    _ => unreachable!(),
                }
            }
            _ => (
                error_response(&id, ERR_METHOD_NOT_FOUND, "Method not found", None),
                ServerExit::Continue,
            ),
        }
    }

    fn handle_initialize(&mut self, id: &Value, params: &Value) -> (Value, ServerExit) {
        let version_text = match params.get("protocol_version").and_then(|v| v.as_str()) {
            Some(v) => v,
            None => {
                return (
                    error_response(
                        id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: protocol_version is required",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        let client_version = match parse_version(version_text) {
            Some(v) => v,
            None => {
                return (
                    error_response(
                        id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: protocol_version must be \"MAJOR.MINOR\"",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        if !versions_compatible(client_version, own_version()) {
            return (
                error_response(
                    id,
                    ERR_VERSION_UNSUPPORTED,
                    "Protocol version unsupported",
                    Some(json!({
                        "protocol_version": PROTOCOL_VERSION,
                        "client_protocol_version": version_text,
                    })),
                ),
                // Major mismatch (or minor difference > 1): reply, then
                // exit 2 (contract §3).
                ServerExit::Exit(2),
            );
        }
        let client_name = match params.get("client_name").and_then(|v| v.as_str()) {
            Some(n) if !n.is_empty() && n.chars().count() <= 128 => n.to_string(),
            _ => {
                return (
                    error_response(
                        id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: client_name is required (<=128 chars)",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        match params.get("client_version").and_then(|v| v.as_str()) {
            Some(v) if !v.is_empty() && v.chars().count() <= 64 => {}
            _ => {
                return (
                    error_response(
                        id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: client_version is required (<=64 chars)",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        }
        if let Some(caps) = params.get("capabilities").and_then(|v| v.as_object())
            && let Some(max) = caps.get("max_response_bytes").and_then(|v| v.as_u64())
            && max > 0
        {
            self.client_max_response_bytes = Some(max as usize);
        }
        if let Some(cwd_text) = params.get("cwd").and_then(|v| v.as_str()) {
            match self.resolve_session_cwd(cwd_text) {
                Ok(cwd) => self.session_cwd = cwd,
                Err((code, message)) => {
                    return (
                        error_response(id, code, &message, None),
                        ServerExit::Continue,
                    );
                }
            }
        }
        // Re-initialize is accepted (same session id, updated cwd /
        // capabilities); the contract does not forbid it.
        self.initialized = true;
        self.initialized_at = Some(Instant::now());
        let mut event = serde_json::Map::new();
        event.insert("event".to_string(), Value::String("initialize".to_string()));
        event.insert("client_name".to_string(), Value::String(client_name));
        event.insert(
            "protocol_version".to_string(),
            Value::String(version_text.to_string()),
        );
        self.log_event(event);
        (
            success_response(
                id,
                json!({
                    "protocol_version": PROTOCOL_VERSION,
                    "server_name": "deftercode",
                    "server_version": crate::VERSION,
                    "capabilities": {
                        "tools": self.tool_descriptors(),
                        "session_search": true,
                        "skills": true,
                        "memory": true,
                        "approval_policy": self.policy_name,
                        "max_output_bytes": self.max_output_bytes,
                        "default_timeout_ms": DEFAULT_TIMEOUT_MS,
                    },
                    "session_id": self.session_id,
                }),
            ),
            ServerExit::Continue,
        )
    }

    /// Validate an `initialize`/`tools/call` cwd: absolute, resolvable,
    /// and inside the project root (canonicalised, symlink-safe).
    fn resolve_session_cwd(&self, cwd_text: &str) -> Result<PathBuf, (i32, String)> {
        let path = Path::new(cwd_text);
        if !path.is_absolute() {
            return Err((
                ERR_INVALID_PARAMS,
                "Invalid params: cwd must be an absolute path".to_string(),
            ));
        }
        match std::fs::canonicalize(path) {
            Ok(canon) if canon.starts_with(&self.project_root_canon) => Ok(canon),
            Ok(_) => Err((
                ERR_CWD_NOT_ALLOWED,
                "cwd is outside the project root".to_string(),
            )),
            Err(_) => Err((ERR_CWD_NOT_ALLOWED, "cwd cannot be resolved".to_string())),
        }
    }

    fn handle_tools_list(&self, id: &Value) -> Value {
        success_response(id, json!({ "tools": self.tool_descriptors() }))
    }

    async fn handle_tools_call(&mut self, id: &Value, params: &Value) -> (Value, ServerExit) {
        let name = match params.get("name").and_then(|v| v.as_str()) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => {
                return (
                    error_response(
                        id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: name is required",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        if !ToolRegistry::tool_names().contains(&name.as_str()) {
            return (
                error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: unknown tool",
                    Some(json!({ "tool": name })),
                ),
                ServerExit::Continue,
            );
        }
        let arguments = match params.get("arguments") {
            Some(Value::Object(_)) => params.get("arguments").unwrap().clone(),
            _ => {
                return (
                    error_response(
                        id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: arguments must be an object",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        let (timeout_ms, timeout_clamped) = match params.get("timeout_ms") {
            None => (DEFAULT_TIMEOUT_MS, false),
            Some(Value::Number(n)) => match n.as_u64() {
                Some(t) => (t.clamp(1_000, 600_000), !(1_000..=600_000).contains(&t)),
                None => {
                    return (
                        error_response(
                            id,
                            ERR_INVALID_PARAMS,
                            "Invalid params: timeout_ms must be an integer",
                            None,
                        ),
                        ServerExit::Continue,
                    );
                }
            },
            Some(_) => {
                return (
                    error_response(
                        id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: timeout_ms must be an integer",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        let cwd = match params.get("cwd") {
            None => self.session_cwd.clone(),
            Some(Value::String(text)) => match self.resolve_session_cwd(text) {
                Ok(cwd) => cwd,
                Err((code, message)) => {
                    return (
                        error_response(id, code, &message, None),
                        ServerExit::Continue,
                    );
                }
            },
            Some(_) => {
                return (
                    error_response(
                        id,
                        ERR_INVALID_PARAMS,
                        "Invalid params: cwd must be a string",
                        None,
                    ),
                    ServerExit::Continue,
                );
            }
        };
        let approved = params
            .get("approved")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        // Budgets (contract §6.4): tool-call count and wall-clock caps
        // apply in driver mode; LLM-token caps do not (there is no LLM).
        if self.tool_call_count >= self.max_tool_calls {
            return (
                error_response(
                    id,
                    ERR_BUDGET_EXCEEDED,
                    "Budget exceeded: max tool calls per session reached",
                    Some(json!({ "reason": "max_tool_calls_per_session" })),
                ),
                ServerExit::Continue,
            );
        }
        if let Some(since) = self.initialized_at
            && since.elapsed().as_millis() as u64 > self.max_wall_clock_ms
        {
            return (
                error_response(
                    id,
                    ERR_BUDGET_EXCEEDED,
                    "Budget exceeded: max wall-clock per session reached",
                    Some(json!({ "reason": "max_wall_clock_ms_per_session" })),
                ),
                ServerExit::Continue,
            );
        }
        self.tool_call_count += 1;
        if approved {
            self.approved_call_count += 1;
            if !self.approval_warning_logged
                && self.approved_call_count * 2 > self.tool_call_count
                && self.tool_call_count >= 2
            {
                // >50% of calls carry approved=true: the driver is
                // misusing the flag (contract §5.3). Warn once.
                self.approval_warning_logged = true;
                let mut event = serde_json::Map::new();
                event.insert(
                    "event".to_string(),
                    Value::String("approval_flag_warning".to_string()),
                );
                event.insert(
                    "detail".to_string(),
                    Value::String(
                        "more than 50% of this session's tool calls carry approved=true; the flag must be set deliberately per call".to_string(),
                    ),
                );
                self.log_event(event);
            }
        }
        let tool_call_id = uuid::Uuid::new_v4().to_string();
        let call = ToolCall {
            name: name.clone(),
            arguments: arguments.clone(),
            timeout_ms,
            cwd: Some(cwd),
            approved,
        };
        let mut result = self.registry.dispatch(&call).await;
        self.total_tool_wall_ms += result.duration_ms;
        self.total_bytes_out += result.content.len() as u64;
        // Outcome for the ledger, the log, and the permission-denied
        // shape (contract §5.3).
        let outcome = if result.policy_rule.is_some() {
            "denied"
        } else if result.timed_out {
            "timed_out"
        } else if result.is_error {
            "failed"
        } else {
            "succeeded"
        };
        let error_code = if result.policy_rule.is_some() {
            Some("PERMISSION_DENIED")
        } else if result.timed_out {
            Some("TOOL_TIMEOUT")
        } else {
            None
        };
        self.record_tool_call(&RecordedToolCall {
            tool_call_id: &tool_call_id,
            tool: &name,
            arguments: &arguments,
            approved,
            policy_rule_id: result.policy_rule.clone(),
            exit_code: result.exit_code,
            duration_ms: result.duration_ms,
            truncated: result.truncated,
            truncated_bytes: result.truncated_bytes,
            status: outcome,
            error_code,
        });
        let mut event = serde_json::Map::new();
        event.insert("event".to_string(), Value::String("tool_call".to_string()));
        event.insert(
            "tool_call_id".to_string(),
            Value::String(tool_call_id.clone()),
        );
        event.insert("tool".to_string(), Value::String(name.clone()));
        event.insert("approved".to_string(), Value::Bool(approved));
        event.insert(
            "duration_ms".to_string(),
            Value::Number(result.duration_ms.into()),
        );
        event.insert(
            "bytes_out".to_string(),
            Value::Number((result.content.len() as u64).into()),
        );
        event.insert("truncated".to_string(), Value::Bool(result.truncated));
        event.insert("outcome".to_string(), Value::String(outcome.to_string()));
        self.log_event(event);
        if result.timed_out {
            // Timeout is a JSON-RPC error, not an isError result
            // (contract §5.3): the process group was killed.
            return (
                error_response(
                    id,
                    ERR_TOOL_TIMEOUT,
                    "Tool timed out; process group killed",
                    Some(json!({
                        "duration_ms": result.duration_ms,
                        "timed_out": true,
                        "tool": name,
                        "tool_call_id": tool_call_id,
                    })),
                ),
                ServerExit::Continue,
            );
        }
        // Respect the driver's advisory max_response_bytes (contract
        // §5.1): re-cap the text if it asked for less than our cap.
        if let Some(max) = self.client_max_response_bytes
            && result.content.len() > max
        {
            let capped = cap_text(&result.content, max);
            result.content = capped.text;
            result.truncated = true;
            result.truncated_bytes = capped.truncated_bytes;
        }
        let mut data = json!({ "approved": approved, "tool": name });
        if let Some(code) = result.exit_code {
            data["exit_code"] = Value::Number(code.into());
        }
        if timeout_clamped {
            data["timeout_clamped"] = Value::Bool(true);
        }
        if let Some(rule) = &result.policy_rule {
            data["error_code"] = Value::String("PERMISSION_DENIED".to_string());
            data["policy_rule"] = Value::String(rule.clone());
        }
        (
            success_response(
                id,
                json!({
                    "content": [{ "type": "text", "text": result.content }],
                    "isError": result.is_error,
                    "duration_ms": result.duration_ms,
                    "truncated": result.truncated,
                    "truncated_bytes": result.truncated_bytes,
                    "tool_call_id": tool_call_id,
                    "data": data,
                }),
            ),
            ServerExit::Continue,
        )
    }

    /// Ensure the persisted `kind = 'driver'` session row exists and
    /// record the call in `tool_calls`. Best-effort: a store/ledger
    /// failure is logged and never fails the call.
    fn record_tool_call(&mut self, call: &RecordedToolCall<'_>) {
        if self.persisted_session_id.is_none() {
            match self.store.create_session(
                "driver",
                "driver session",
                &self.session_cwd.to_string_lossy(),
            ) {
                Ok(id) => self.persisted_session_id = Some(id),
                Err(e) => {
                    eprintln!("driver: cannot create driver session row: {e}");
                    return;
                }
            }
        }
        let session_id = self.persisted_session_id.clone().expect("just created");
        self.ledger.record(
            &session_id,
            call.tool_call_id,
            call.tool,
            call.arguments,
            call.approved,
            call.policy_rule_id.as_deref(),
            call.exit_code,
            call.duration_ms,
            call.truncated,
            call.truncated_bytes,
            call.status,
            call.error_code,
        );
    }
}

impl DriverServer {
    fn handle_shutdown(&mut self, id: &Value) -> (Value, ServerExit) {
        self.shutting_down = true;
        let mut event = serde_json::Map::new();
        event.insert(
            "event".to_string(),
            Value::String("session_end".to_string()),
        );
        event.insert(
            "tool_calls".to_string(),
            Value::Number(self.tool_call_count.into()),
        );
        event.insert(
            "approved_calls".to_string(),
            Value::Number(self.approved_call_count.into()),
        );
        event.insert(
            "total_tool_wall_ms".to_string(),
            Value::Number(self.total_tool_wall_ms.into()),
        );
        event.insert(
            "total_bytes_out".to_string(),
            Value::Number(self.total_bytes_out.into()),
        );
        self.log_event(event);
        (
            success_response(id, json!({ "ok": true, "session_id": self.session_id })),
            ServerExit::Exit(0),
        )
    }

    fn handle_session_list(&self, id: &Value, params: &Value) -> Value {
        let limit = match opt_int(params, "limit") {
            Ok(v) => v.unwrap_or(20).clamp(1, 100),
            Err(()) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: limit must be an integer",
                    None,
                );
            }
        };
        let offset = match opt_int(params, "offset") {
            Ok(v) => v.unwrap_or(0),
            Err(()) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: offset must be an integer",
                    None,
                );
            }
        };
        if offset < 0 {
            return error_response(
                id,
                ERR_INVALID_PARAMS,
                "Invalid params: offset must be >= 0",
                None,
            );
        }
        let status = match params.get("status") {
            None => None,
            Some(Value::String(s)) if ["active", "archived", "ended"].contains(&s.as_str()) => {
                Some(s.clone())
            }
            Some(_) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: status must be active, archived, or ended",
                    None,
                );
            }
        };
        // Optional FTS5 filter: the store sanitises the query (contract
        // §5.4 asks for `-32602` on invalid FTS5 syntax; the store's
        // sanitiser strips operators instead, so an invalid query
        // yields a sanitised search — see the deviation note in
        // SLICE.md).
        let query_ids: Option<HashSet<String>> = match params.get("query") {
            None => None,
            Some(Value::String(q)) if q.is_empty() => None,
            Some(Value::String(q)) => match self.store.search_sessions(q) {
                Ok(hits) => Some(hits.into_iter().map(|h| h.session_id).collect()),
                Err(e) => {
                    return error_response(
                        id,
                        ERR_INTERNAL,
                        &format!("session search failed: {e}"),
                        None,
                    );
                }
            },
            Some(_) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: query must be a string",
                    None,
                );
            }
        };
        let sessions = match self.store.list_sessions(status.as_deref()) {
            Ok(s) => s,
            Err(e) => {
                return error_response(
                    id,
                    ERR_INTERNAL,
                    &format!("session list failed: {e}"),
                    None,
                );
            }
        };
        let filtered: Vec<_> = sessions
            .into_iter()
            .filter(|s| query_ids.as_ref().is_none_or(|set| set.contains(&s.id)))
            .collect();
        let total = filtered.len();
        let page: Vec<Value> = filtered
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .map(|s| session_json(&s))
            .collect();
        success_response(
            id,
            json!({ "sessions": page, "total": total, "limit": limit, "offset": offset }),
        )
    }

    fn handle_session_read(&mut self, id: &Value, params: &Value) -> Value {
        let session_id = match params.get("session_id").and_then(|v| v.as_str()) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: session_id is required",
                    None,
                );
            }
        };
        let session = match self.store.get_session(&session_id) {
            Ok(s) => s,
            Err(StoreError::SessionNotFound(_)) => {
                return error_response(id, ERR_SESSION_NOT_FOUND, "Session not found", None);
            }
            Err(e) => {
                return error_response(
                    id,
                    ERR_INTERNAL,
                    &format!("session read failed: {e}"),
                    None,
                );
            }
        };
        let limit = match opt_int(params, "limit") {
            Ok(v) => v.unwrap_or(100).clamp(1, 1000),
            Err(()) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: limit must be an integer",
                    None,
                );
            }
        };
        let offset = match opt_int(params, "offset") {
            Ok(v) => v.unwrap_or(0),
            Err(()) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: offset must be an integer",
                    None,
                );
            }
        };
        if offset < 0 {
            return error_response(
                id,
                ERR_INVALID_PARAMS,
                "Invalid params: offset must be >= 0",
                None,
            );
        }
        let include_tool_calls = params
            .get("include_tool_calls")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let messages = match self
            .store
            .read_session_messages(&session_id, Some((limit + offset) as usize))
        {
            Ok(m) => m,
            Err(e) => {
                return error_response(
                    id,
                    ERR_INTERNAL,
                    &format!("session read failed: {e}"),
                    None,
                );
            }
        };
        let total_messages = match self.store.message_count(&session_id) {
            Ok(n) => n,
            Err(e) => {
                return error_response(
                    id,
                    ERR_INTERNAL,
                    &format!("session read failed: {e}"),
                    None,
                );
            }
        };
        let page: Vec<Value> = messages
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .map(|m| {
                if !include_tool_calls && m.role == "tool" {
                    let outcome = m
                        .tool_call_id
                        .as_deref()
                        .and_then(|tc| self.ledger.tool_call_status(tc));
                    let text = match (m.tool_name.as_deref(), outcome.as_deref()) {
                        (Some(name), Some(status)) => {
                            format!("[tool call: {name} — {status}]")
                        }
                        (Some(name), None) => format!("[tool call: {name}]"),
                        (None, _) => "[tool call]".to_string(),
                    };
                    json!({
                        "id": m.id, "role": m.role, "content": text,
                        "created_at": m.created_at,
                        "tool_call_id": m.tool_call_id, "tool_name": m.tool_name,
                        "truncated": false,
                    })
                } else {
                    let capped = cap_text(&m.content, SESSION_MESSAGE_CAP_BYTES);
                    json!({
                        "id": m.id, "role": m.role, "content": capped.text,
                        "created_at": m.created_at,
                        "tool_call_id": m.tool_call_id, "tool_name": m.tool_name,
                        "truncated": capped.truncated,
                    })
                }
            })
            .collect();
        success_response(
            id,
            json!({
                "session": session_json(&session),
                "messages": page,
                "total_messages": total_messages,
                "limit": limit,
                "offset": offset,
            }),
        )
    }

    fn handle_skills_list(&self, id: &Value, params: &Value) -> Value {
        let status = match params.get("status") {
            None => None,
            Some(Value::String(s)) if ["trusted", "proposed", "archived"].contains(&s.as_str()) => {
                Some(s.clone())
            }
            Some(_) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: status must be trusted, proposed, or archived",
                    None,
                );
            }
        };
        let limit = match opt_int(params, "limit") {
            Ok(v) => v.unwrap_or(50).clamp(1, 200),
            Err(()) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: limit must be an integer",
                    None,
                );
            }
        };
        let offset = match opt_int(params, "offset") {
            Ok(v) => v.unwrap_or(0),
            Err(()) => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: offset must be an integer",
                    None,
                );
            }
        };
        if offset < 0 {
            return error_response(
                id,
                ERR_INVALID_PARAMS,
                "Invalid params: offset must be >= 0",
                None,
            );
        }
        let mut entries: Vec<Value> = Vec::new();
        if let Some(index) = &self.skills {
            for entry in index.entries() {
                if let Some(want) = &status
                    && want != entry.status.as_str()
                {
                    continue;
                }
                entries.push(skill_entry_json(entry));
            }
        }
        if status.is_none() || status.as_deref() == Some("archived") {
            entries.extend(self.archived_skill_entries());
        }
        let total = entries.len();
        let page: Vec<Value> = entries
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .collect();
        success_response(
            id,
            json!({ "skills": page, "total": total, "limit": limit, "offset": offset }),
        )
    }

    /// L0 entries for skills under `.archive/` (excluded from the
    /// live index). Parsed best-effort; an unparseable archived file
    /// is listed with empty metadata rather than hidden.
    fn archived_skill_entries(&self) -> Vec<Value> {
        let (Some(dir), Some(index)) = (&self.skills_dir, &self.skills) else {
            return Vec::new();
        };
        index
            .archived_names()
            .iter()
            .map(|name| {
                let path = dir.join(".archive").join(name).join("AGENT.md");
                match parse_skill_file(&path, name, None) {
                    Ok(file) => {
                        let fm = file.frontmatter;
                        json!({
                            "name": fm.name,
                            "description": fm.description,
                            "version": fm.version,
                            "status": fm.status.as_str(),
                            "category": fm.category,
                            "origin": fm.origin.as_str(),
                            "updated_at": fm.revised_at.unwrap_or_default(),
                        })
                    }
                    Err(_) => json!({
                        "name": name,
                        "description": "",
                        "version": "",
                        "status": "archived",
                        "category": "",
                        "origin": "",
                        "updated_at": "",
                    }),
                }
            })
            .collect()
    }

    fn handle_skills_read(&self, id: &Value, params: &Value) -> Value {
        let name = match params.get("name").and_then(|v| v.as_str()) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: name is required",
                    None,
                );
            }
        };
        // Live entry first, then the archive.
        let parsed = self
            .skills
            .as_ref()
            .and_then(|index| index.get(&name))
            .map(|entry| parse_skill_file(&entry.path, &entry.name, Some(&entry.category)));
        let parsed = match parsed {
            Some(p) => Some(p),
            None => match &self.skills_dir {
                Some(dir) => {
                    let path = dir.join(".archive").join(&name).join("AGENT.md");
                    if path.is_file() {
                        Some(parse_skill_file(&path, &name, None))
                    } else {
                        None
                    }
                }
                None => None,
            },
        };
        let parsed = match parsed {
            Some(p) => p,
            None => {
                return error_response(
                    id,
                    ERR_SKILL_NOT_FOUND,
                    "Skill not found",
                    Some(json!({ "skill": name })),
                );
            }
        };
        match parsed {
            Ok(file) => {
                let fm = file.frontmatter;
                success_response(
                    id,
                    json!({
                        "name": fm.name,
                        "description": fm.description,
                        "version": fm.version,
                        "status": fm.status.as_str(),
                        "origin": fm.origin.as_str(),
                        "provenance": {
                            "source": fm.source,
                            "revised_at": fm.revised_at,
                            "revision_note": fm.revision_note,
                        },
                        "body": file.body,
                    }),
                )
            }
            Err(e) => error_response(id, ERR_INTERNAL, &format!("skill read failed: {e}"), None),
        }
    }

    fn handle_memory_read(&self, id: &Value, params: &Value) -> Value {
        let scope = match params
            .get("scope")
            .and_then(|v| v.as_str())
            .unwrap_or("all")
        {
            s @ ("user" | "box" | "all") => s,
            _ => {
                return error_response(
                    id,
                    ERR_INVALID_PARAMS,
                    "Invalid params: scope must be user, box, or all",
                    None,
                );
            }
        };
        let (user_text, box_text) = match self.store.export_memory_projections() {
            Ok(p) => p,
            Err(e) => {
                return error_response(id, ERR_INTERNAL, &format!("memory read failed: {e}"), None);
            }
        };
        let user = if scope == "user" || scope == "all" {
            Some(self.memory_scope_json(MemoryScope::User, &user_text))
        } else {
            None
        };
        let boxed = if scope == "box" || scope == "all" {
            Some(self.memory_scope_json(MemoryScope::Box, &box_text))
        } else {
            None
        };
        success_response(id, json!({ "user": user, "box": boxed }))
    }

    fn memory_scope_json(&self, scope: MemoryScope, text: &str) -> Value {
        let updated_at = memory::list_memories(&self.store, scope)
            .ok()
            .and_then(|entries| entries.last().map(|e| e.updated_at.clone()));
        json!({
            "text": text,
            "char_count": text.chars().count(),
            "cap_chars": scope.cap_chars(),
            "updated_at": updated_at,
        })
    }
}

/// One session row in the `session/list` / `session/read` shape
/// (contract §5.4).
fn session_json(s: &crate::store::Session) -> Value {
    json!({
        "id": s.id,
        "title": s.title,
        "status": s.status,
        "created_at": s.created_at,
        "updated_at": s.updated_at,
        "message_count": s.message_count,
        "cwd": s.cwd,
    })
}

/// One L0 skill entry (contract §5.6).
fn skill_entry_json(entry: &crate::skills::SkillEntry) -> Value {
    json!({
        "name": entry.name,
        "description": entry.description,
        "version": entry.version,
        "status": entry.status.as_str(),
        "category": entry.category,
        "origin": entry.origin,
        "updated_at": entry.revised_at.clone().unwrap_or_default(),
    })
}

/// Optional integer param: `Ok(None)` when absent, `Err(())` when
/// present but not an integer.
fn opt_int(params: &Value, key: &str) -> Result<Option<i64>, ()> {
    match params.get(key) {
        None => Ok(None),
        Some(Value::Number(n)) => n.as_i64().map(Some).ok_or(()),
        Some(_) => Err(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{MEMORY_MD_CAP_CHARS, USER_MD_CAP_CHARS};
    use serde_json::json;

    const TEST_SKILL: &str = "---\nname: test-skill\ndescription: A skill for driver tests.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test skill\n\nDo the test thing.\n";

    struct Fixture {
        _tmp: tempfile::TempDir,
        server: DriverServer,
        db_path: PathBuf,
        project_root: PathBuf,
    }

    fn fixture() -> Fixture {
        fixture_with_config(DriverConfig {
            max_tool_calls_per_session: DEFAULT_MAX_TOOL_CALLS_PER_SESSION,
            max_wall_clock_ms_per_session: DEFAULT_MAX_WALL_CLOCK_MS_PER_SESSION,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            ..DriverConfig::default()
        })
    }

    fn fixture_with_config(mut config: DriverConfig) -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let project_root = tmp.path().join("proj");
        std::fs::create_dir(&project_root).unwrap();
        let db_path = tmp.path().join("deftercode.db");
        let skills_dir = tmp.path().join("skills");
        let skill_dir = skills_dir.join("general").join("test-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(skill_dir.join("AGENT.md"), TEST_SKILL).unwrap();
        config.project_root = project_root.clone();
        config.db_path = db_path.clone();
        config.skills_dir = Some(skills_dir);
        config.log_events = false;
        let server = DriverServer::new(config).expect("fixture server must build");
        Fixture {
            _tmp: tmp,
            server,
            db_path,
            project_root,
        }
    }

    /// Drive one request through the server, ignoring the exit signal.
    async fn call(server: &mut DriverServer, request: Value) -> Value {
        let raw = serde_json::to_string(&request).unwrap();
        let (response, _) = server.handle(&raw).await;
        response
    }

    async fn initialize(server: &mut DriverServer) -> Value {
        call(
            server,
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {
                    "protocol_version": "1.0",
                    "client_name": "agent-test",
                    "client_version": "0.1.0-test",
                },
            }),
        )
        .await
    }

    #[tokio::test]
    async fn initialize_list_call_shutdown_happy_path() {
        let mut fx = fixture();
        let init = initialize(&mut fx.server).await;
        assert!(init.get("error").is_none(), "{init}");
        assert_eq!(init["result"]["protocol_version"], "1.0");
        assert_eq!(init["result"]["server_name"], "deftercode");
        assert_eq!(init["result"]["server_version"], crate::VERSION);
        assert_eq!(init["result"]["capabilities"]["approval_policy"], "default");
        assert!(init["result"]["session_id"].is_string());
        assert!(
            init["result"]["capabilities"]["tools"]
                .as_array()
                .is_some_and(|t| !t.is_empty())
        );

        let list = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}),
        )
        .await;
        let tools = list["result"]["tools"].as_array().unwrap();
        assert!(tools.iter().any(|t| t["name"] == "bash"));
        assert!(tools.iter().any(|t| t["name"] == "read"));
        assert_eq!(tools.len(), 13);

        let out = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "echo hello-driver"}}}),
        )
        .await;
        assert!(out.get("error").is_none(), "{out}");
        assert_eq!(out["result"]["isError"], false);
        assert!(
            out["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("hello-driver")
        );
        assert_eq!(out["result"]["data"]["exit_code"], 0);
        assert!(out["result"]["tool_call_id"].is_string());

        let down = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 4, "method": "shutdown", "params": {}}),
        )
        .await;
        assert_eq!(down["result"]["ok"], true);
    }

    #[tokio::test]
    async fn version_tolerance_and_rejection() {
        let mut fx = fixture();
        // Driver at 1.1 vs server at 1.0 handshakes (contract §3).
        let init = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocol_version": "1.1", "client_name": "j", "client_version": "1"}}),
        )
        .await;
        assert!(init.get("error").is_none(), "{init}");
        assert_eq!(init["result"]["protocol_version"], "1.0");

        // Driver at 2.0 is refused with -32001, and at 1.2 too.
        for version in ["2.0", "1.2"] {
            let mut fx2 = fixture();
            let raw = serde_json::to_string(&json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocol_version": version, "client_name": "j", "client_version": "1"},
            }))
            .unwrap();
            let (response, exit) = fx2.server.handle(&raw).await;
            assert_eq!(
                response["error"]["code"], ERR_VERSION_UNSUPPORTED,
                "{response}"
            );
            assert_eq!(exit, ServerExit::Exit(2));
        }
    }

    #[tokio::test]
    async fn methods_before_initialize_are_rejected() {
        let mut fx = fixture();
        let out = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}),
        )
        .await;
        assert_eq!(out["error"]["code"], ERR_NOT_INITIALIZED);
        // shutdown is the exception: allowed before initialize.
        let down = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}),
        )
        .await;
        assert_eq!(down["result"]["ok"], true);
    }

    #[tokio::test]
    async fn malformed_requests_return_protocol_errors_and_survive() {
        let mut fx = fixture();
        let (bad_json, _) = fx.server.handle("{not json").await;
        assert_eq!(bad_json["error"]["code"], ERR_PARSE);
        let (no_id, _) = fx
            .server
            .handle(r#"{"jsonrpc":"2.0","method":"tools/list","params":{}}"#)
            .await;
        assert_eq!(no_id["error"]["code"], ERR_INVALID_REQUEST);
        let _ = initialize(&mut fx.server).await;
        let unknown = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 9, "method": "nope/do", "params": {}}),
        )
        .await;
        assert_eq!(unknown["error"]["code"], ERR_METHOD_NOT_FOUND);
        let bad_params = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": [1, 2]}),
        )
        .await;
        assert_eq!(bad_params["error"]["code"], ERR_INVALID_REQUEST);
        let missing_params = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 11, "method": "tools/call"}),
        )
        .await;
        assert_eq!(missing_params["error"]["code"], ERR_INVALID_PARAMS);
        // The connection survives all of it.
        let list = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 12, "method": "tools/list", "params": {}}),
        )
        .await;
        assert!(list.get("error").is_none(), "{list}");
    }

    #[tokio::test]
    async fn approval_flag_semantics() {
        let mut fx = fixture();
        let _ = initialize(&mut fx.server).await;
        std::fs::write(fx.project_root.join(".env"), "SECRET_X=1\n").unwrap();
        // Ask without approved -> denied as isError, with the rule.
        let denied = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "read", "arguments": {"path": ".env"}}}),
        )
        .await;
        assert_eq!(denied["result"]["isError"], true);
        assert_eq!(denied["result"]["data"]["error_code"], "PERMISSION_DENIED");
        assert_eq!(
            denied["result"]["data"]["policy_rule"],
            "builtin-secrets-file"
        );
        // Ask with approved=true -> runs.
        let ok = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": {"name": "read", "arguments": {"path": ".env"}, "approved": true}}),
        )
        .await;
        assert_eq!(ok["result"]["isError"], false, "{ok}");
        assert!(
            ok["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("SECRET_X=1")
        );
        // Deny is never overturned, even with approved=true.
        let still_denied = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "rm -rf /tmp/x"}, "approved": true}}),
        )
        .await;
        assert_eq!(still_denied["result"]["isError"], true);
        assert_eq!(
            still_denied["result"]["data"]["error_code"],
            "PERMISSION_DENIED"
        );
        assert_eq!(
            still_denied["result"]["data"]["policy_rule"],
            "bash-destructive-deny"
        );
    }

    #[tokio::test]
    async fn timeout_is_a_protocol_error() {
        let mut fx = fixture();
        let _ = initialize(&mut fx.server).await;
        let out = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "sleep 30"}, "timeout_ms": 1000}}),
        )
        .await;
        assert_eq!(out["error"]["code"], ERR_TOOL_TIMEOUT, "{out}");
        assert_eq!(out["error"]["data"]["timed_out"], true);
    }

    #[tokio::test]
    async fn session_tool_call_budget_is_enforced() {
        let mut fx = fixture_with_config(DriverConfig {
            max_tool_calls_per_session: 1,
            ..DriverConfig::default()
        });
        let _ = initialize(&mut fx.server).await;
        let first = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "echo one"}}}),
        )
        .await;
        assert!(first.get("error").is_none(), "{first}");
        let second = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "echo two"}}}),
        )
        .await;
        assert_eq!(second["error"]["code"], ERR_BUDGET_EXCEEDED, "{second}");
    }

    #[tokio::test]
    async fn driver_writes_never_touch_the_live_session() {
        let mut fx = fixture();
        // A live foreground session with two messages, made directly
        // against the same database file the driver will open.
        let live = {
            let store = Store::open(&fx.db_path).unwrap();
            let id = store
                .create_session("foreground", "live work", "/tmp")
                .unwrap();
            store.record_message(&id, "user", "live user turn").unwrap();
            store
                .record_message(&id, "assistant", "live answer")
                .unwrap();
            assert_eq!(store.message_count(&id).unwrap(), 2);
            id
        };
        let _ = initialize(&mut fx.server).await;
        // Driver tool calls: a write (approved) and a shell call.
        let wrote = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "write", "arguments": {"path": "driver.txt", "content": "driver wrote this"}, "approved": true}}),
        )
        .await;
        assert_eq!(wrote["result"]["isError"], false, "{wrote}");
        assert!(fx.project_root.join("driver.txt").exists());
        let ran = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "echo driver-ran"}}}),
        )
        .await;
        assert_eq!(ran["result"]["isError"], false, "{ran}");
        // The live session is untouched: same count, same contents.
        let store = Store::open(&fx.db_path).unwrap();
        assert_eq!(store.message_count(&live).unwrap(), 2);
        let messages = store.read_session_messages(&live, None).unwrap();
        assert_eq!(messages[0].content, "live user turn");
        assert_eq!(messages[1].content, "live answer");
        // The driver did get its own persisted session row instead.
        let sessions = store.list_sessions(None).unwrap();
        assert_eq!(
            sessions.iter().filter(|s| s.kind == "driver").count(),
            1,
            "expected exactly one driver session row, got: {sessions:?}"
        );
        assert_eq!(
            sessions.iter().filter(|s| s.kind == "foreground").count(),
            1
        );
    }

    #[tokio::test]
    async fn session_list_and_read_round_trip() {
        let mut fx = fixture();
        let store = Store::open(&fx.db_path).unwrap();
        let live = store.create_session("foreground", "live", "/tmp").unwrap();
        store.record_message(&live, "user", "hello past").unwrap();
        store
            .record_message_full(&live, "tool", "ran bash", Some("bash"), Some("tc-1"))
            .unwrap();
        drop(store);
        let _ = initialize(&mut fx.server).await;
        let list = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "session/list", "params": {}}),
        )
        .await;
        assert_eq!(list["result"]["total"], 1);
        assert_eq!(list["result"]["sessions"][0]["id"], live);
        // Unknown session -> -32007.
        let missing = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "session/read",
                "params": {"session_id": "00000000-0000-0000-0000-000000000000"}}),
        )
        .await;
        assert_eq!(missing["error"]["code"], ERR_SESSION_NOT_FOUND);
        let read = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 3, "method": "session/read",
                "params": {"session_id": live}}),
        )
        .await;
        assert_eq!(read["result"]["total_messages"], 2);
        assert_eq!(read["result"]["messages"][0]["content"], "hello past");
        assert_eq!(read["result"]["messages"][0]["truncated"], false);
        // Tool messages become one-line placeholders when asked.
        let skim = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 4, "method": "session/read",
                "params": {"session_id": live, "include_tool_calls": false}}),
        )
        .await;
        assert!(
            skim["result"]["messages"][1]["content"]
                .as_str()
                .unwrap()
                .starts_with("[tool call: bash")
        );
        // Bad status filter -> -32602.
        let bad = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 5, "method": "session/list",
                "params": {"status": "nope"}}),
        )
        .await;
        assert_eq!(bad["error"]["code"], ERR_INVALID_PARAMS);
    }

    #[tokio::test]
    async fn skills_list_and_read_round_trip() {
        let mut fx = fixture();
        let _ = initialize(&mut fx.server).await;
        let list = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "skills/list", "params": {}}),
        )
        .await;
        assert_eq!(list["result"]["total"], 1);
        assert_eq!(list["result"]["skills"][0]["name"], "test-skill");
        assert_eq!(list["result"]["skills"][0]["status"], "trusted");
        let read = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "skills/read",
                "params": {"name": "test-skill"}}),
        )
        .await;
        assert!(
            read["result"]["body"]
                .as_str()
                .unwrap()
                .contains("Do the test thing.")
        );
        assert_eq!(read["result"]["provenance"]["source"], "user");
        assert_eq!(read["result"]["provenance"]["revised_at"], Value::Null);
        let missing = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 3, "method": "skills/read",
                "params": {"name": "no-such-skill"}}),
        )
        .await;
        assert_eq!(missing["error"]["code"], ERR_SKILL_NOT_FOUND);
    }

    #[tokio::test]
    async fn memory_read_round_trip() {
        let mut fx = fixture();
        {
            let store = Store::open(&fx.db_path).unwrap();
            memory::add_memory(
                &store,
                MemoryScope::User,
                "Peter likes concise answers.",
                memory::origin::USER,
            )
            .unwrap();
            memory::add_memory(
                &store,
                MemoryScope::Box,
                "Box runs Linux.",
                memory::origin::SYSTEM,
            )
            .unwrap();
        }
        let _ = initialize(&mut fx.server).await;
        let all = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "memory/read", "params": {}}),
        )
        .await;
        assert!(
            all["result"]["user"]["text"]
                .as_str()
                .unwrap()
                .contains("concise answers")
        );
        assert_eq!(all["result"]["user"]["cap_chars"], USER_MD_CAP_CHARS);
        assert!(
            all["result"]["box"]["text"]
                .as_str()
                .unwrap()
                .contains("Linux")
        );
        assert_eq!(all["result"]["box"]["cap_chars"], MEMORY_MD_CAP_CHARS);
        let user_only = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "memory/read",
                "params": {"scope": "user"}}),
        )
        .await;
        assert!(user_only["result"]["user"].is_object());
        assert_eq!(user_only["result"]["box"], Value::Null);
        let bad = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 3, "method": "memory/read",
                "params": {"scope": "everywhere"}}),
        )
        .await;
        assert_eq!(bad["error"]["code"], ERR_INVALID_PARAMS);
    }

    #[tokio::test]
    async fn cwd_outside_root_is_rejected() {
        let mut fx = fixture();
        let _ = initialize(&mut fx.server).await;
        let outside = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "echo x"}, "cwd": "/tmp"}}),
        )
        .await;
        assert_eq!(outside["error"]["code"], ERR_CWD_NOT_ALLOWED, "{outside}");
        let relative = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "echo x"}, "cwd": "sub"}}),
        )
        .await;
        assert_eq!(relative["error"]["code"], ERR_INVALID_PARAMS);
    }

    #[tokio::test]
    async fn output_cap_truncates() {
        let mut fx = fixture_with_config(DriverConfig {
            max_output_bytes: 2000,
            ..DriverConfig::default()
        });
        let _ = initialize(&mut fx.server).await;
        let out = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "seq 1 50000"}}}),
        )
        .await;
        assert_eq!(out["result"]["truncated"], true);
        assert!(out["result"]["truncated_bytes"].as_u64().unwrap() > 0);
        assert!(
            out["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("omitted")
        );
    }

    #[tokio::test]
    async fn requests_after_shutdown_are_rejected() {
        let mut fx = fixture();
        let _ = initialize(&mut fx.server).await;
        let down = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "shutdown", "params": {}}),
        )
        .await;
        assert_eq!(down["result"]["ok"], true);
        // A repeated shutdown is answered the same way while alive.
        let again = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown", "params": {}}),
        )
        .await;
        assert_eq!(again["result"]["ok"], true);
        let late = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list", "params": {}}),
        )
        .await;
        assert_eq!(late["error"]["code"], ERR_SHUTTING_DOWN);
    }

    #[tokio::test]
    async fn tool_call_is_recorded_in_the_ledger() {
        let mut fx = fixture();
        let _ = initialize(&mut fx.server).await;
        let out = call(
            &mut fx.server,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": "bash", "arguments": {"command": "echo ledger-check"}}}),
        )
        .await;
        let tool_call_id = out["result"]["tool_call_id"].as_str().unwrap().to_string();
        let conn = rusqlite::Connection::open(&fx.db_path).unwrap();
        let row: (String, i64, i64, String) = conn
            .query_row(
                "SELECT tool, approved, duration_ms, status FROM tool_calls WHERE id = ?1",
                rusqlite::params![tool_call_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(row.0, "bash");
        assert_eq!(row.1, 0);
        assert_eq!(row.3, "succeeded");
        assert!(row.2 >= 0);
    }
}
