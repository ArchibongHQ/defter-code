//! Permission policy (plan §2.5; contract `05-permission-policy.md` v1.0).
//!
//! The policy language decides *whether* an action may run: allow / ask /
//! deny, last-match-wins, granular `bash`/`edit` patterns, per-agent
//! overrides, deny-by-default for destructive actions. The OS sandbox
//! ([`crate::safety::sandbox`]) decides what a running action can touch.
//! A policy `allow` never grants a capability the sandbox denies.
//!
//! # Evaluation order (contract §1.4, §2.5)
//!
//! 1. Built-in secrets-file rule (`builtin-secrets-file`): `read` /
//!    `write` / `edit` / `search` of a secrets file is `ask` —
//!    see [`is_secrets_path`].
//! 2. Global `[[rules]]`, in file order.
//! 3. The calling agent's `[[agents.<name>.rules]]`, in file order.
//!
//! The LAST matching rule decides. A rule with no `pattern` matches every
//! invocation of its tool; a rule with a `cwd` matches only when the call's
//! cwd is at or under that absolute path. An agent rule can narrow (or,
//! deliberately, widen) a global rule for that agent only — except it can
//! never turn a global `deny` on a destructive action into an `allow`
//! (validated at load; contract §2.5 validation rule 4).
//!
//! # Defaults (contract §3, no rule matched)
//!
//! `read` / `search` / `session_search` / `question` / `skill` → allow;
//! everything else (including `write`, `edit`, `bash`, mutating `git`,
//! `fetch`, `websearch`, `task`) → deny. `default_action` in the file may
//! only harden this: `"deny"` is allowed (it additionally denies unmatched
//! reads); `"allow"` and `"ask"` are config errors (`"ask"` would loosen
//! the destructive default — contract §3 governs over the looser §2.1
//! wording; see the §7 implementation notes in the contract doc).
//!
//! # Fail-closed
//!
//! A policy that failed to load is represented by
//! [`Policy::fail_closed`]: every decision is `Deny` until a valid policy
//! loads (driver-protocol error `-32010` in driver mode).
//!
//! # Logging
//!
//! Every decision is logged via `tracing::info!` with fields `tool`,
//! `args` (JSON, truncated to 512 chars — never file contents), `decision`,
//! `reason`, `rule_id`. Nothing is written to stdout (TUI mode).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::safety::glob::{glob_match, glob_match_path, segment_match};
use crate::safety::sandbox::SandboxConfig;

/// The shipped default policy, embedded from
/// `docs/contracts/examples/permissions.example.toml` at compile time.
/// The loader's unit tests assert this embedded copy is byte-identical to
/// the file on disk, so the two cannot drift silently.
pub const DEFAULT_POLICY_TOML: &str =
    include_str!("../../../../docs/contracts/examples/permissions.example.toml");

/// Tool names the policy language knows (contract §2.2 plus `mcp`, which
/// the cross-slice tool list in `COORDINATION.md` names but the frozen
/// contract's table omits — see the §7 implementation notes).
pub const KNOWN_TOOLS: &[&str] = &[
    "bash",
    "read",
    "write",
    "edit",
    "search",
    "fetch",
    "websearch",
    "git",
    "question",
    "task",
    "mcp",
    "skill",
    "session_search",
];

/// Tools whose unmatched actions default to `allow` (contract §3).
/// Everything else defaults to `deny`.
const DEFAULT_ALLOW_TOOLS: &[&str] = &["read", "search", "session_search", "question", "skill"];

/// Tools for which a global `deny` is a floor an agent override may never
/// widen into an `allow` (contract §2.5 validation rule 4: "a destructive
/// action").
const DESTRUCTIVE_TOOLS: &[&str] = &[
    "bash",
    "write",
    "edit",
    "git",
    "task",
    "fetch",
    "websearch",
    "mcp",
];

/// Secrets-file basenames (contract §2.4 "frozen list"), as segment globs.
const SECRETS_BASENAME_GLOBS: &[&str] = &["credentials*", "*secret*", "*.pem", "*.key", "id_rsa*"];

/// Secrets-file home subdirectories (contract §2.4).
const SECRETS_HOME_DIRS: &[&str] = &[".ssh", ".aws", ".gnupg"];

/// One of the three policy actions (contract §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Allow,
    Ask,
    Deny,
}

/// The outcome of a policy evaluation — the exact shape slice 1.3 builds
/// against (`safety::Policy::decide(tool_name, args, cwd) -> Decision`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Run without asking.
    Allow,
    /// Obtain approval before running; the string is the human-readable
    /// reason, prefixed with `[rule <id>]` when a rule fired.
    Ask(String),
    /// Never runs; no flag or per-call approval can overturn this.
    Deny(String),
}

impl Decision {
    /// True for [`Decision::Allow`].
    pub fn is_allow(&self) -> bool {
        matches!(self, Decision::Allow)
    }

    /// The reason string for `Ask`/`Deny`, `None` for `Allow`.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Decision::Allow => None,
            Decision::Ask(r) | Decision::Deny(r) => Some(r),
        }
    }

    /// Short label for the tracing log (`allow` / `ask` / `deny`).
    pub fn label(&self) -> &'static str {
        match self {
            Decision::Allow => "allow",
            Decision::Ask(_) => "ask",
            Decision::Deny(_) => "deny",
        }
    }
}

/// A decision plus the id of the rule that fired (`None` when the outcome
/// came from the built-in defaults rather than a rule).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionRecord {
    pub decision: Decision,
    pub rule_id: Option<String>,
}

/// Policy load/validation failure. `Parse` is a TOML or I/O failure;
/// `Invalid` is a contract validation failure naming the offending rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyError {
    Parse(String),
    Invalid(String),
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PolicyError::Parse(msg) => write!(f, "permission policy parse error: {msg}"),
            PolicyError::Invalid(msg) => write!(f, "permission policy invalid: {msg}"),
        }
    }
}

impl std::error::Error for PolicyError {}

impl From<std::io::Error> for PolicyError {
    fn from(err: std::io::Error) -> Self {
        PolicyError::Parse(err.to_string())
    }
}

// --- TOML schema (contract §2.1/§2.2; unknown keys are errors) --------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyFile {
    policy_version: u32,
    policy_name: String,
    default_action: Option<Action>,
    rules: Vec<RuleFile>,
    agents: Option<HashMap<String, AgentRulesFile>>,
    sandbox: Option<SandboxConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentRulesFile {
    rules: Vec<RuleFile>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    id: String,
    action: Action,
    tool: String,
    pattern: Option<String>,
    cwd: Option<String>,
    comment: Option<String>,
}

// --- Compiled (evaluated) rules ----------------------------------------

#[derive(Debug, Clone)]
enum Matcher {
    /// No pattern: matches every invocation of the tool.
    Any,
    /// Glob pattern. `negated` is the `!` prefix (contract §2.3).
    Glob { pattern: String, negated: bool },
    /// Built-in secrets-file rule (contract §2.4): matches only
    /// `read`/`write`/`edit`/`search` of a secrets path.
    SecretsFile,
}

#[derive(Debug, Clone)]
struct CompiledRule {
    id: String,
    action: Action,
    tool: String,
    cwd: Option<PathBuf>,
    comment: Option<String>,
    matcher: Matcher,
}

impl CompiledRule {
    fn matches(&self, tool: &str, match_str: &str, cwd: &Path) -> bool {
        if self.tool != "*" && self.tool != tool {
            return false;
        }
        if let Some(rule_cwd) = &self.cwd {
            // Component-wise prefix check: the call's cwd must be at or
            // under the rule's absolute path.
            if !cwd.starts_with(rule_cwd) {
                return false;
            }
        }
        match &self.matcher {
            Matcher::Any => true,
            Matcher::SecretsFile => {
                matches!(tool, "read" | "write" | "edit" | "search")
                    && is_secrets_path(Path::new(match_str))
            }
            Matcher::Glob { pattern, negated } => {
                let hit = if matches!(tool, "read" | "write" | "edit") {
                    glob_match_path(pattern, match_str)
                } else {
                    glob_match(pattern, match_str, true)
                };
                if *negated { !hit } else { hit }
            }
        }
    }
}

/// The compiled permission policy: data (TOML), not code.
#[derive(Debug)]
pub struct Policy {
    name: String,
    /// Built-in secrets rule first, then global rules in file order.
    rules: Vec<CompiledRule>,
    agent_rules: HashMap<String, Vec<CompiledRule>>,
    /// `default_action = "deny"` in the file: unmatched reads deny too.
    default_deny_read: bool,
    /// True when no valid policy is loaded: every decision is `Deny`.
    unloaded: bool,
    sandbox: SandboxConfig,
}

impl Policy {
    /// Parse a policy from TOML text, validating it against contract §4.
    pub fn from_toml_str(toml_text: &str) -> Result<Self, PolicyError> {
        let file: PolicyFile =
            toml::from_str(toml_text).map_err(|e| PolicyError::Parse(e.to_string()))?;
        Self::from_file_struct(file)
    }

    /// Load a policy from a file path.
    pub fn from_file(path: &Path) -> Result<Self, PolicyError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_toml_str(&text)
    }

    /// The shipped default policy (the example file, embedded). Panics only
    /// if the shipped file itself fails validation — that is a build bug,
    /// and the unit tests cover it.
    pub fn default_policy() -> Self {
        Self::from_toml_str(DEFAULT_POLICY_TOML)
            .expect("shipped default permission policy must parse and validate")
    }

    /// A fail-closed policy: no rules, no agent overrides, every decision
    /// is `Deny` until a valid policy loads.
    pub fn fail_closed() -> Self {
        Self {
            name: "fail-closed (unloaded)".to_string(),
            rules: Vec::new(),
            agent_rules: HashMap::new(),
            default_deny_read: false,
            unloaded: true,
            sandbox: SandboxConfig::default(),
        }
    }

    /// The policy's human name (`policy_name` in the file).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// False only for [`Policy::fail_closed`].
    pub fn is_loaded(&self) -> bool {
        !self.unloaded
    }

    /// The `[sandbox]` section of the policy file (defaults when absent).
    pub fn sandbox_config(&self) -> &SandboxConfig {
        &self.sandbox
    }

    /// Decide whether `tool_name` may run with `args` from `cwd`, under the
    /// global rules (no per-agent override). This is the signature slice
    /// 1.3 builds against. Every decision is logged to the tracing log
    /// (never stdout).
    pub fn decide(&self, tool_name: &str, args: &serde_json::Value, cwd: &Path) -> Decision {
        self.decide_as(None, tool_name, args, cwd).decision
    }

    /// Decide as a named agent (e.g. `"plan"`): global rules, then that
    /// agent's override rules, still last-match-wins. Unknown agent names
    /// behave like no override (the agent simply has no rules).
    pub fn decide_as(
        &self,
        agent: Option<&str>,
        tool_name: &str,
        args: &serde_json::Value,
        cwd: &Path,
    ) -> DecisionRecord {
        let match_str = match_string(tool_name, args);
        let record = self.evaluate(agent, tool_name, &match_str, cwd);
        let args_log = truncate(&args.to_string(), 512);
        tracing::info!(
            tool = tool_name,
            args = %args_log,
            decision = record.decision.label(),
            reason = ?record.decision.reason(),
            rule_id = ?record.rule_id,
            "policy decision"
        );
        record
    }

    fn evaluate(
        &self,
        agent: Option<&str>,
        tool: &str,
        match_str: &str,
        cwd: &Path,
    ) -> DecisionRecord {
        if self.unloaded {
            return DecisionRecord {
                decision: Decision::Deny(
                    "policy failed to load (fail-closed): denying until a valid policy loads"
                        .to_string(),
                ),
                rule_id: None,
            };
        }
        let mut last: Option<&CompiledRule> = None;
        for rule in &self.rules {
            if rule.matches(tool, match_str, cwd) {
                last = Some(rule);
            }
        }
        if let Some(rules) = agent.and_then(|name| self.agent_rules.get(name)) {
            for rule in rules {
                if rule.matches(tool, match_str, cwd) {
                    last = Some(rule);
                }
            }
        }
        match last {
            Some(rule) => DecisionRecord {
                decision: match rule.action {
                    Action::Allow => Decision::Allow,
                    Action::Ask => Decision::Ask(reason_for(rule, "approval required")),
                    Action::Deny => Decision::Deny(reason_for(rule, "denied")),
                },
                rule_id: Some(rule.id.clone()),
            },
            None => self.default_decision(tool, match_str),
        }
    }

    /// Contract §3 default resolution when no rule matched.
    fn default_decision(&self, tool: &str, match_str: &str) -> DecisionRecord {
        if matches!(tool, "read" | "write" | "edit" | "search")
            && is_secrets_path(Path::new(match_str))
        {
            // Reached only if the built-in rule is somehow absent — it
            // never is; kept as the §3 backstop.
            return DecisionRecord {
                decision: Decision::Ask(
                    "[builtin-secrets-file] secrets file: approval required".to_string(),
                ),
                rule_id: Some("builtin-secrets-file".to_string()),
            };
        }
        if DEFAULT_ALLOW_TOOLS.contains(&tool) && !self.default_deny_read {
            return DecisionRecord {
                decision: Decision::Allow,
                rule_id: None,
            };
        }
        DecisionRecord {
            decision: Decision::Deny(format!("no rule matched: {tool} is denied by default")),
            rule_id: None,
        }
    }

    fn from_file_struct(file: PolicyFile) -> Result<Self, PolicyError> {
        if file.policy_version != 1 {
            return Err(PolicyError::Invalid(format!(
                "policy_version must be 1, got {}",
                file.policy_version
            )));
        }
        // Contract §3: only "deny" has any (hardening) effect; "allow" is a
        // config error (§2.1) and "ask" would loosen the destructive
        // default, so it is an error too.
        let default_deny_read = match file.default_action {
            None => false,
            Some(Action::Deny) => true,
            Some(Action::Allow) => {
                return Err(PolicyError::Invalid(
                    "default_action may not be \"allow\": a global default-allow is forbidden"
                        .to_string(),
                ));
            }
            Some(Action::Ask) => {
                return Err(PolicyError::Invalid(
                    "default_action \"ask\" would loosen the destructive default (unmatched destructive actions must deny); only \"deny\" is permitted"
                        .to_string(),
                ));
            }
        };

        // Collect every rule id (global + all agents) for the duplicate check.
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut check_rule = |rule: &RuleFile| -> Result<(), PolicyError> {
            validate_rule_id(&rule.id)?;
            if !seen_ids.insert(rule.id.clone()) {
                return Err(PolicyError::Invalid(format!(
                    "duplicate rule id '{}'",
                    rule.id
                )));
            }
            if rule.tool != "*" && !KNOWN_TOOLS.contains(&rule.tool.as_str()) {
                return Err(PolicyError::Invalid(format!(
                    "unknown tool '{}' in rule '{}'",
                    rule.tool, rule.id
                )));
            }
            if let Some(pattern) = &rule.pattern {
                validate_glob(pattern, &rule.id)?;
            }
            if let Some(comment) = &rule.comment
                && comment.chars().count() > 200
            {
                return Err(PolicyError::Invalid(format!(
                    "comment on rule '{}' exceeds 200 chars",
                    rule.id
                )));
            }
            if let Some(cwd) = &rule.cwd
                && !Path::new(cwd).is_absolute()
            {
                return Err(PolicyError::Invalid(format!(
                    "cwd on rule '{}' must be an absolute path, got '{}'",
                    rule.id, cwd
                )));
            }
            Ok(())
        };
        for rule in &file.rules {
            check_rule(rule)?;
        }
        if let Some(agents) = &file.agents {
            for rules in agents.values() {
                for rule in &rules.rules {
                    check_rule(rule)?;
                }
            }
        }

        // Validation rule 4: an agent override may never turn a global
        // `deny` on a destructive action into an `allow`.
        if let Some(agents) = &file.agents {
            for (agent_name, agent_rules) in agents {
                for agent_rule in &agent_rules.rules {
                    if agent_rule.action != Action::Allow {
                        continue;
                    }
                    if !DESTRUCTIVE_TOOLS.contains(&agent_rule.tool.as_str())
                        && agent_rule.tool != "*"
                    {
                        continue;
                    }
                    for global_rule in &file.rules {
                        if global_rule.action != Action::Deny {
                            continue;
                        }
                        if !tools_overlap(&global_rule.tool, &agent_rule.tool) {
                            continue;
                        }
                        if patterns_overlap(
                            global_rule.pattern.as_deref(),
                            agent_rule.pattern.as_deref(),
                        ) {
                            return Err(PolicyError::Invalid(format!(
                                "agent '{agent_name}' rule '{}' would allow a destructive action denied by global rule '{}' (deny is a floor)",
                                agent_rule.id, global_rule.id
                            )));
                        }
                    }
                }
            }
        }

        let mut rules = vec![builtin_secrets_rule()];
        for rule in &file.rules {
            rules.push(compile_rule(rule));
        }
        let mut agent_rules: HashMap<String, Vec<CompiledRule>> = HashMap::new();
        if let Some(agents) = file.agents {
            for (name, agent_file) in agents {
                agent_rules.insert(name, agent_file.rules.iter().map(compile_rule).collect());
            }
        }
        Ok(Self {
            name: file.policy_name,
            rules,
            agent_rules,
            default_deny_read,
            unloaded: false,
            sandbox: file.sandbox.unwrap_or_default(),
        })
    }
}

/// The built-in secrets-file rule (contract §2.4): always present, always
/// evaluated first, still subject to last-match-wins.
fn builtin_secrets_rule() -> CompiledRule {
    CompiledRule {
        id: "builtin-secrets-file".to_string(),
        action: Action::Ask,
        tool: "*".to_string(),
        cwd: None,
        comment: Some("Secrets files always ask (contract §2.4)".to_string()),
        matcher: Matcher::SecretsFile,
    }
}

fn compile_rule(rule: &RuleFile) -> CompiledRule {
    let matcher = match &rule.pattern {
        None => Matcher::Any,
        Some(pattern) => {
            if let Some(rest) = pattern.strip_prefix('!') {
                Matcher::Glob {
                    pattern: rest.to_string(),
                    negated: true,
                }
            } else {
                Matcher::Glob {
                    pattern: pattern.clone(),
                    negated: false,
                }
            }
        }
    };
    CompiledRule {
        id: rule.id.clone(),
        action: rule.action,
        tool: rule.tool.clone(),
        cwd: rule.cwd.as_ref().map(PathBuf::from),
        comment: rule.comment.clone(),
        matcher,
    }
}

fn reason_for(rule: &CompiledRule, verb: &str) -> String {
    match &rule.comment {
        Some(comment) => format!("[rule {}] {verb}: {comment}", rule.id),
        None => format!("[rule {}] {verb}", rule.id),
    }
}

fn validate_rule_id(id: &str) -> Result<(), PolicyError> {
    // Contract §2.2: `[a-z0-9][a-z0-9_-]{0,63}`.
    let mut chars = id.chars();
    let ok = !id.is_empty()
        && id.len() <= 64
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if ok {
        Ok(())
    } else {
        Err(PolicyError::Invalid(format!(
            "rule id '{id}' must match [a-z0-9][a-z0-9_-]{{0,63}}"
        )))
    }
}

fn validate_glob(pattern: &str, rule_id: &str) -> Result<(), PolicyError> {
    if pattern.is_empty() {
        return Err(PolicyError::Invalid(format!(
            "empty pattern on rule '{rule_id}'"
        )));
    }
    // v1 globs only: reject regex/char-class/alternation syntax outright.
    if pattern.contains(['[', ']', '{', '}', '\\']) {
        return Err(PolicyError::Invalid(format!(
            "pattern '{pattern}' on rule '{rule_id}' uses unsupported syntax (v1 is globs only: *, ?, **, optional ! prefix)"
        )));
    }
    Ok(())
}

/// Do two tool selectors overlap? (`"*"` overlaps everything.)
fn tools_overlap(a: &str, b: &str) -> bool {
    a == "*" || b == "*" || a == b
}

/// Conservative pattern-overlap test for the widening check: two patterns
/// overlap when either is absent (matches everything), they are equal, or
/// one glob-matches the other treated as a literal candidate string.
fn patterns_overlap(global_pat: Option<&str>, agent_pat: Option<&str>) -> bool {
    match (global_pat, agent_pat) {
        (None, _) | (_, None) => true,
        (Some(g), Some(a)) => g == a || glob_match(g, a, true) || glob_match(a, g, true),
    }
}

// --- Match-string extraction --------------------------------------------

/// Extract the tool-specific match string from a tool call's arguments
/// (contract §2.3: bash → command line, read/write/edit → target path,
/// search → query, fetch/websearch → URL, git → subcommand + args).
/// Unknown tools get an empty match string, so only tool-only rules
/// (pattern omitted) can match them.
pub fn match_string(tool_name: &str, args: &serde_json::Value) -> String {
    let get_str = |keys: &[&str]| -> Option<String> {
        for key in keys {
            if let Some(text) = args.get(key).and_then(|value| value.as_str()) {
                return Some(text.to_string());
            }
        }
        None
    };
    let join_args = || -> Option<String> {
        args.get("args")
            .and_then(|value| value.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
    };
    let single_spaced =
        |text: String| -> String { text.split_whitespace().collect::<Vec<_>>().join(" ") };
    match tool_name {
        "bash" => get_str(&["command", "cmd"])
            .or_else(join_args)
            .map(single_spaced)
            .unwrap_or_default(),
        "git" => get_str(&["command", "cmd"])
            .map(|cmd| {
                if cmd.starts_with("git ") {
                    cmd
                } else {
                    format!("git {cmd}")
                }
            })
            .or_else(|| join_args().map(|joined| format!("git {joined}")))
            .map(single_spaced)
            .unwrap_or_else(|| "git".to_string()),
        "read" | "write" | "edit" => get_str(&["path", "file"]).unwrap_or_default(),
        "search" => get_str(&["query", "pattern", "path"]).unwrap_or_default(),
        "fetch" | "websearch" => get_str(&["url", "query"]).unwrap_or_default(),
        "task" => get_str(&["description", "prompt"]).unwrap_or_default(),
        _ => String::new(),
    }
}

// --- Secrets-file detection (contract §2.4) -----------------------------

/// Is `path` a secrets file? Basename matches `*.env*` (covers `.env`,
/// `.env.local`, `foo.env` — `.envrc` is NOT matched, per the contract's
/// explicit statement, so the env check is a literal prefix/suffix test
/// rather than the bare `*.env*` glob, which would also match `.envrc`),
/// or is in the frozen basename list (`credentials*`, `*secret*`, `*.pem`,
/// `*.key`, `id_rsa*`), or lies under `~/.ssh/`, `~/.aws/`, `~/.gnupg/`,
/// or is `~/.netrc`.
pub fn is_secrets_path(path: &Path) -> bool {
    let basename = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if is_env_basename(&basename) {
        return true;
    }
    if SECRETS_BASENAME_GLOBS
        .iter()
        .any(|pattern| segment_match(pattern, &basename))
    {
        return true;
    }
    if let Some(home) = home_dir() {
        for sub in SECRETS_HOME_DIRS {
            if path.starts_with(home.join(sub)) {
                return true;
            }
        }
        if path == home.join(".netrc") {
            return true;
        }
    }
    false
}

/// `.env`, `.env.local`, `foo.env`, `foo.env.local` — but NOT `.envrc`
/// (contract §2.4, explicit).
fn is_env_basename(name: &str) -> bool {
    name == ".env" || name.starts_with(".env.") || name.ends_with(".env") || name.contains(".env.")
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let head: String = text.chars().take(max_chars).collect();
        format!("{head}…(truncated)")
    }
}

// --- Session-scoped approvals (slice 1.1b, settled decision 2) ----

/// Error from storing a session approval: the pattern was a literal
/// command (approvals are stored as patterns, never literal commands)
/// or it still contains a secret-shaped value after scrubbing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalError {
    /// The pattern is a literal command, not a pattern (no glob
    /// wildcard, more than a bare tool word). Rejected, not saved.
    LiteralCommand(String),
    /// The pattern still contains a secret-shaped value after
    /// scrubbing (e.g. a bare high-entropy token the scrubber cannot
    /// attribute to a labelled field). Rejected, not saved.
    SecretShaped(String),
}

impl fmt::Display for ApprovalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApprovalError::LiteralCommand(p) => write!(
                f,
                "session approval rejected: pattern is a literal command, not a pattern: {p}"
            ),
            ApprovalError::SecretShaped(p) => write!(
                f,
                "session approval rejected: pattern still contains a secret-shaped value: {p}"
            ),
        }
    }
}

impl std::error::Error for ApprovalError {}

/// One stored session approval: a scrubbed glob pattern for one
/// tool, living for one session only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovedPattern {
    pub tool: String,
    /// Scrubbed glob pattern (secret-shaped values replaced).
    pub pattern: String,
    /// Seconds since the Unix epoch, when the approval was stored.
    pub created_at_secs: u64,
}

/// Session-scoped approval storage ("don't ask again", one session
/// in v1 — settled decision 2).
///
/// Approvals are stored as **scrubbed patterns, never literal
/// commands**: `approve` scrubs secret-shaped values before saving,
/// rejects a rule that still contains one, and rejects a literal
/// command (a pattern must contain a glob wildcard, be a bare tool
/// word, or end in `/`). Approvals live in memory, keyed by session
/// id, and expire at session end ([`SessionApprovals::expire_session`]).
/// The caller records each grant in the session store ledger (see
/// [`approval_ledger_detail`]) so the grant is auditable after the
/// session ends; the ledger is a record, never the enforcement
/// source — enforcement reads this in-memory map only.
#[derive(Debug, Default)]
pub struct SessionApprovals {
    by_session: HashMap<String, Vec<ApprovedPattern>>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Does `text` contain a secret-shaped value? Labelled secrets
/// (`password=…`, `api_key=…`, `token=…`, `secret=…`), bearer tokens,
/// key-shaped prefixes (`sk-`, `AKIA`, `ghp_`/`gho_`,
/// `github_pat_`, `xox?-`), a private-key block, or a bare
/// high-entropy token (≥ 32 chars of letters/digits/`-`/`_` with
/// both letters and digits). Values after `=`/`:` are inspected as
/// well as bare tokens, so `KEY=sk-…` is caught.
pub fn contains_secret_shaped_value(text: &str) -> bool {
    let lower = text.to_lowercase();
    // A label with a redacted (or empty) value is NOT a secret: the
    // scrubber writes `password=[redacted]`, and that must not be
    // flagged afterwards, or no scrubbed rule could ever be saved.
    if labelled_secret_present(&lower, "bearer ") || labelled_secret_present(&lower, "bearer:") {
        return true;
    }
    for label in [
        "password=",
        "passwd=",
        "api_key=",
        "apikey=",
        "secret=",
        "token=",
    ] {
        if labelled_secret_present(&lower, label) {
            return true;
        }
    }
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY-----") {
        return true;
    }
    text.split_whitespace()
        .any(|token| token.split(['=', ':', ',', ';']).any(part_is_secret_shaped))
}

/// Is there a `label` in `lower` followed by a real (non-redacted,
/// non-empty) value? `password=[redacted]` and a bare `password=`
/// are not secrets.
fn labelled_secret_present(lower: &str, label: &str) -> bool {
    let mut rest = lower;
    while let Some(idx) = rest.find(label) {
        let after = &rest[idx + label.len()..];
        let value: String = after
            .trim_start()
            .chars()
            .take_while(|c| !c.is_whitespace())
            .collect();
        if !value.is_empty() && value != "[redacted]" {
            return true;
        }
        rest = after;
    }
    false
}

/// Is one `=`/`:`-separated value part secret-shaped?
fn part_is_secret_shaped(part: &str) -> bool {
    let part = part.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
    part.starts_with("sk-")
        || part.starts_with("AKIA")
        || part.starts_with("ghp_")
        || part.starts_with("gho_")
        || part.starts_with("github_pat_")
        || part.starts_with("xoxb-")
        || part.starts_with("xoxp-")
        || part.starts_with("xoxa-")
        || part.starts_with("xoxr-")
        || part.starts_with("xoxs-")
        || (part.len() >= 32
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            && part.chars().any(|c| c.is_ascii_digit())
            && part.chars().any(|c| c.is_ascii_alphabetic()))
}

/// Scrub secret-shaped values from `text`, replacing each with
/// `[redacted]`. Only *labelled* secrets are scrubbed (a `key=value`
/// value, a `Bearer` token, a key-prefixed token): a bare
/// high-entropy token with no label is left in place, so
/// [`contains_secret_shaped_value`] still flags it afterwards and
/// the caller rejects the rule instead of saving a silently
/// weakened pattern.
pub fn scrub_secret_shaped(text: &str) -> String {
    let mut out = String::new();
    for token in text.split_whitespace() {
        let scrubbed = scrub_one_token(token);
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&scrubbed);
    }
    out
}

fn scrub_one_token(token: &str) -> String {
    // Labelled assignment: keep the label, redact the value.
    for label in [
        "password=",
        "passwd=",
        "api_key=",
        "apikey=",
        "secret=",
        "token=",
    ] {
        if let Some(idx) = token.to_lowercase().find(label) {
            let (head, _) = token.split_at(idx + label.len());
            return format!("{head}[redacted]");
        }
    }
    if token.to_lowercase().starts_with("bearer ") {
        return "Bearer [redacted]".to_string();
    }
    // Generic KEY=value: redact the value when it is secret-shaped.
    if let Some(eq) = token.find('=') {
        let (head, value) = token.split_at(eq + 1);
        if part_is_secret_shaped(value) {
            return format!("{head}[redacted]");
        }
    }
    // Key-prefixed bare token: redact the whole token. A bare
    // high-entropy token with no prefix is deliberately NOT scrubbed
    // here: it cannot be attributed to a labelled field, so the
    // detector still flags it afterwards and the caller rejects the
    // rule instead of saving a silently weakened pattern.
    let bare = token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
    if bare.starts_with("sk-")
        || bare.starts_with("AKIA")
        || bare.starts_with("ghp_")
        || bare.starts_with("gho_")
        || bare.starts_with("github_pat_")
        || bare.starts_with("xoxb-")
        || bare.starts_with("xoxp-")
        || bare.starts_with("xoxa-")
        || bare.starts_with("xoxr-")
        || bare.starts_with("xoxs-")
    {
        return token.replace(bare, "[redacted]");
    }
    token.to_string()
}

/// Is `pattern` a pattern (not a literal command)? A pattern
/// contains a glob wildcard (`*` or `?`), is a single bare word, or
/// ends in `/` (a directory prefix). Anything else — a multi-word
/// command with no wildcard — is a literal command and must be
/// rejected, not saved.
pub fn is_approval_pattern(pattern: &str) -> bool {
    let pattern = pattern.trim();
    if pattern.contains('*') || pattern.contains('?') {
        return true;
    }
    if pattern.ends_with('/') {
        return true;
    }
    !pattern.contains(char::is_whitespace)
}

/// Ledger detail (JSON) for recording one session-approval grant in
/// the session store. The pattern recorded here is the scrubbed one;
/// no secret ever reaches the ledger.
pub fn approval_ledger_detail(session_id: &str, tool: &str, pattern: &str) -> String {
    let scrubbed = scrub_secret_shaped(pattern);
    format!(
        "{{\"kind\":\"session_approval\",\"session_id\":\"{session_id}\",\"tool\":\"{tool}\",\"pattern\":\"{scrubbed}\"}}"
    )
}

impl SessionApprovals {
    pub fn new() -> Self {
        Self::default()
    }

    /// Store an approval for `session_id`: `tool` may run without
    /// asking again this session when its match string matches
    /// `pattern`. The pattern is scrubbed before saving; a pattern
    /// that still contains a secret-shaped value, or that is a
    /// literal command, is rejected (never saved).
    pub fn approve(
        &mut self,
        session_id: &str,
        tool: &str,
        pattern: &str,
    ) -> Result<(), ApprovalError> {
        if tool != "*" && !KNOWN_TOOLS.contains(&tool) {
            return Err(ApprovalError::LiteralCommand(format!(
                "unknown tool '{tool}'"
            )));
        }
        let scrubbed = scrub_secret_shaped(pattern);
        if contains_secret_shaped_value(&scrubbed) {
            return Err(ApprovalError::SecretShaped(scrubbed));
        }
        if !is_approval_pattern(&scrubbed) {
            return Err(ApprovalError::LiteralCommand(scrubbed));
        }
        let entry = ApprovedPattern {
            tool: tool.to_string(),
            pattern: scrubbed,
            created_at_secs: now_secs(),
        };
        self.by_session
            .entry(session_id.to_string())
            .or_default()
            .push(entry);
        Ok(())
    }

    /// Does a stored approval for `session_id` cover `tool` with
    /// this match string? The match string is the same one the
    /// policy matcher uses (see [`match_string`]).
    pub fn is_approved(&self, session_id: &str, tool: &str, match_str: &str) -> bool {
        let Some(patterns) = self.by_session.get(session_id) else {
            return false;
        };
        patterns
            .iter()
            .any(|p| (p.tool == "*" || p.tool == tool) && glob_match(&p.pattern, match_str, true))
    }

    /// How many approvals are stored for `session_id`.
    pub fn approval_count(&self, session_id: &str) -> usize {
        self.by_session
            .get(session_id)
            .map(|v| v.len())
            .unwrap_or(0)
    }

    /// Expire every approval for `session_id` (called at session
    /// end; approvals live one session only).
    pub fn expire_session(&mut self, session_id: &str) {
        self.by_session.remove(session_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cwd() -> PathBuf {
        PathBuf::from("/project")
    }

    fn policy(toml_text: &str) -> Policy {
        Policy::from_toml_str(toml_text).expect("test policy must parse")
    }

    const MINIMAL: &str = r#"
        policy_version = 1
        policy_name = "test"
        [[rules]]
        id = "allow-read"
        action = "allow"
        tool = "read"
    "#;

    #[test]
    fn default_policy_parses_and_matches_example_file() {
        // The embedded default must be byte-identical to the shipped file.
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let on_disk = std::fs::read_to_string(
            manifest_dir.join("../../docs/contracts/examples/permissions.example.toml"),
        )
        .expect("example policy file must exist");
        assert_eq!(DEFAULT_POLICY_TOML, on_disk);
        let policy = Policy::default_policy();
        assert_eq!(policy.name(), "default");
        assert!(policy.is_loaded());
        assert!(policy.sandbox_config().enabled);
    }

    #[test]
    fn destructive_bash_denied_by_default_no_rules() {
        let policy = policy(MINIMAL);
        let decision = policy.decide("bash", &json!({"command": "rm -rf /tmp/foo"}), &cwd());
        assert!(
            matches!(decision, Decision::Deny(_)),
            "unmatched destructive bash must deny, got {decision:?}"
        );
        // And a harmless-looking bash call with no matching rule denies too.
        let decision = policy.decide("bash", &json!({"command": "ls"}), &cwd());
        assert!(matches!(decision, Decision::Deny(_)));
    }

    #[test]
    fn destructive_bash_denied_by_explicit_rule_last_match_wins() {
        let policy = policy(
            r#"
            policy_version = 1
            policy_name = "test"
            [[rules]]
            id = "bash-allow-all"
            action = "allow"
            tool = "bash"
            [[rules]]
            id = "bash-deny-rm"
            action = "deny"
            tool = "bash"
            pattern = "rm -rf *"
            "#,
        );
        // Later deny wins over the earlier allow.
        let decision = policy.decide("bash", &json!({"command": "rm -rf /tmp/foo"}), &cwd());
        assert!(matches!(decision, Decision::Deny(_)));
        // A non-matching command still gets the earlier allow.
        let decision = policy.decide("bash", &json!({"command": "ls"}), &cwd());
        assert!(matches!(decision, Decision::Allow));
    }

    #[test]
    fn read_allowed_and_env_read_asks_under_default_policy() {
        let policy = Policy::default_policy();
        let decision = policy.decide("read", &json!({"path": "src/main.rs"}), &cwd());
        assert!(matches!(decision, Decision::Allow), "got {decision:?}");
        for env_path in [".env", "config/.env.local", "foo.env"] {
            let decision = policy.decide("read", &json!({"path": env_path}), &cwd());
            assert!(
                matches!(decision, Decision::Ask(_)),
                "read of {env_path} must ask, got {decision:?}"
            );
            if let Decision::Ask(reason) = &decision {
                assert!(
                    reason.contains("builtin-secrets-file"),
                    "ask reason must name the rule, got: {reason}"
                );
            }
        }
        // `.envrc` is explicitly NOT a secrets file (contract §2.4).
        let decision = policy.decide("read", &json!({"path": ".envrc"}), &cwd());
        assert!(matches!(decision, Decision::Allow), "got {decision:?}");
    }

    #[test]
    fn secrets_detection() {
        assert!(is_secrets_path(Path::new(".env")));
        assert!(is_secrets_path(Path::new("/x/.env.local")));
        assert!(is_secrets_path(Path::new("foo.env")));
        assert!(!is_secrets_path(Path::new(".envrc")));
        assert!(is_secrets_path(Path::new("server.pem")));
        assert!(is_secrets_path(Path::new("id_rsa")));
        assert!(is_secrets_path(Path::new("id_rsa.pub")));
        assert!(is_secrets_path(Path::new("my-secret-key.txt")));
        assert!(is_secrets_path(Path::new("credentials.json")));
        assert!(!is_secrets_path(Path::new("src/main.rs")));
        assert!(!is_secrets_path(Path::new("README.md")));
        if let Some(home) = home_dir() {
            assert!(is_secrets_path(&home.join(".ssh/config")));
            assert!(is_secrets_path(&home.join(".aws/credentials")));
            assert!(is_secrets_path(&home.join(".netrc")));
            assert!(!is_secrets_path(&home.join(".config/app.toml")));
        }
    }

    #[test]
    fn plan_agent_denies_edits_except_markdown() {
        let policy = Policy::default_policy();
        let code = policy.decide_as(
            Some("plan"),
            "edit",
            &json!({"path": "src/main.rs"}),
            &cwd(),
        );
        assert!(matches!(code.decision, Decision::Deny(_)), "got {code:?}");
        assert_eq!(code.rule_id.as_deref(), Some("plan-no-edits"));
        let plan_file = policy.decide_as(
            Some("plan"),
            "edit",
            &json!({"path": "docs/plan.md"}),
            &cwd(),
        );
        assert!(
            matches!(plan_file.decision, Decision::Allow),
            "plan agent may edit Markdown, got {plan_file:?}"
        );
        assert_eq!(plan_file.rule_id.as_deref(), Some("plan-md-edits"));
        // The foreground agent is not bound by the plan override: edits ask.
        let fg = policy.decide_as(
            Some("foreground"),
            "edit",
            &json!({"path": "src/main.rs"}),
            &cwd(),
        );
        assert!(matches!(fg.decision, Decision::Ask(_)), "got {fg:?}");
    }

    #[test]
    fn per_agent_override_narrows_a_global_allow() {
        let policy = policy(
            r#"
            policy_version = 1
            policy_name = "test"
            [[rules]]
            id = "bash-allow"
            action = "allow"
            tool = "bash"
            [[agents.learning_pass.rules]]
            id = "lp-no-bash"
            action = "deny"
            tool = "bash"
            "#,
        );
        let fg = policy.decide_as(
            Some("foreground"),
            "bash",
            &json!({"command": "ls"}),
            &cwd(),
        );
        assert!(matches!(fg.decision, Decision::Allow));
        let lp = policy.decide_as(
            Some("learning_pass"),
            "bash",
            &json!({"command": "ls"}),
            &cwd(),
        );
        assert!(matches!(lp.decision, Decision::Deny(_)));
        assert_eq!(lp.rule_id.as_deref(), Some("lp-no-bash"));
    }

    #[test]
    fn last_match_wins_across_global_and_agent_rules() {
        let policy = policy(
            r#"
            policy_version = 1
            policy_name = "test"
            [[rules]]
            id = "write-deny"
            action = "deny"
            tool = "write"
            [[agents.driver.rules]]
            id = "driver-write-ask"
            action = "ask"
            tool = "write"
            "#,
        );
        // Agent rule comes after the global list, so it wins.
        let record = policy.decide_as(Some("driver"), "write", &json!({"path": "a.txt"}), &cwd());
        assert!(matches!(record.decision, Decision::Ask(_)));
        assert_eq!(record.rule_id.as_deref(), Some("driver-write-ask"));
    }

    #[test]
    fn agent_override_may_not_widen_a_global_deny_on_destructive() {
        let err = Policy::from_toml_str(
            r#"
            policy_version = 1
            policy_name = "test"
            [[rules]]
            id = "bash-deny-rm"
            action = "deny"
            tool = "bash"
            pattern = "rm -rf *"
            [[agents.plan.rules]]
            id = "plan-allow-rm"
            action = "allow"
            tool = "bash"
            pattern = "rm -rf /tmp/*"
            "#,
        );
        assert!(
            err.is_err(),
            "widening a global deny must be a config error"
        );
        assert!(
            err.unwrap_err().to_string().contains("plan-allow-rm"),
            "error must name the offending rule"
        );
    }

    #[test]
    fn validation_rejects_bad_configs() {
        // Wrong version.
        assert!(Policy::from_toml_str(
            "policy_version = 2\npolicy_name = \"x\"\n[[rules]]\nid = \"r\"\naction = \"allow\"\ntool = \"read\"\n"
        )
        .is_err());
        // default_action = allow.
        assert!(Policy::from_toml_str(
            "policy_version = 1\npolicy_name = \"x\"\ndefault_action = \"allow\"\n[[rules]]\nid = \"r\"\naction = \"allow\"\ntool = \"read\"\n"
        )
        .is_err());
        // default_action = ask (loosens the destructive default, §3).
        assert!(Policy::from_toml_str(
            "policy_version = 1\npolicy_name = \"x\"\ndefault_action = \"ask\"\n[[rules]]\nid = \"r\"\naction = \"allow\"\ntool = \"read\"\n"
        )
        .is_err());
        // default_action = deny is the one permitted value: it hardens the
        // read default, so an unmatched read denies instead of allowing.
        let hardened = policy(
            "policy_version = 1\npolicy_name = \"x\"\ndefault_action = \"deny\"\n[[rules]]\nid = \"r\"\naction = \"allow\"\ntool = \"read\"\npattern = \"src/**\"\n",
        );
        assert!(matches!(
            hardened.decide("read", &json!({"path": "src/main.rs"}), &cwd()),
            Decision::Allow
        ));
        assert!(matches!(
            hardened.decide("read", &json!({"path": "other.txt"}), &cwd()),
            Decision::Deny(_)
        ));
        // Duplicate rule ids.
        assert!(Policy::from_toml_str(
            "policy_version = 1\npolicy_name = \"x\"\n[[rules]]\nid = \"dup\"\naction = \"allow\"\ntool = \"read\"\n[[rules]]\nid = \"dup\"\naction = \"deny\"\ntool = \"write\"\n"
        )
        .is_err());
        // Unknown tool.
        assert!(Policy::from_toml_str(
            "policy_version = 1\npolicy_name = \"x\"\n[[rules]]\nid = \"r\"\naction = \"allow\"\ntool = \"teleport\"\n"
        )
        .is_err());
        // Bad glob (char classes are not supported in v1).
        assert!(Policy::from_toml_str(
            "policy_version = 1\npolicy_name = \"x\"\n[[rules]]\nid = \"r\"\naction = \"allow\"\ntool = \"bash\"\npattern = \"rm [abc]*\"\n"
        )
        .is_err());
        // Unknown key.
        assert!(Policy::from_toml_str(
            "policy_version = 1\npolicy_name = \"x\"\ntypo_key = 1\n[[rules]]\nid = \"r\"\naction = \"allow\"\ntool = \"read\"\n"
        )
        .is_err());
        // Bad rule id.
        assert!(Policy::from_toml_str(
            "policy_version = 1\npolicy_name = \"x\"\n[[rules]]\nid = \"Bad_ID\"\naction = \"allow\"\ntool = \"read\"\n"
        )
        .is_err());
        // Relative rule cwd.
        assert!(Policy::from_toml_str(
            "policy_version = 1\npolicy_name = \"x\"\n[[rules]]\nid = \"r\"\naction = \"allow\"\ntool = \"read\"\ncwd = \"relative/path\"\n"
        )
        .is_err());
    }

    #[test]
    fn fail_closed_denies_everything() {
        let policy = Policy::fail_closed();
        assert!(!policy.is_loaded());
        for tool in ["read", "bash", "write", "question"] {
            let decision = policy.decide(tool, &json!({}), &cwd());
            assert!(
                matches!(decision, Decision::Deny(_)),
                "{tool}: {decision:?}"
            );
        }
    }

    #[test]
    fn negated_pattern_matches_when_inner_does_not() {
        let policy = policy(
            r#"
            policy_version = 1
            policy_name = "test"
            [[rules]]
            id = "read-not-env"
            action = "allow"
            tool = "read"
            pattern = "!*.env*"
            "#,
        );
        assert!(matches!(
            policy.decide("read", &json!({"path": "src/main.rs"}), &cwd()),
            Decision::Allow
        ));
        // `.env` does not match the negated rule, so the built-in ask stands.
        assert!(matches!(
            policy.decide("read", &json!({"path": ".env"}), &cwd()),
            Decision::Ask(_)
        ));
    }

    #[test]
    fn cwd_scoped_rule_only_matches_under_its_cwd() {
        let policy = policy(
            r#"
            policy_version = 1
            policy_name = "test"
            [[rules]]
            id = "write-here"
            action = "allow"
            tool = "write"
            cwd = "/project"
            "#,
        );
        assert!(matches!(
            policy.decide(
                "write",
                &json!({"path": "a.txt"}),
                &PathBuf::from("/project/sub")
            ),
            Decision::Allow
        ));
        assert!(matches!(
            policy.decide("write", &json!({"path": "a.txt"}), &PathBuf::from("/other")),
            Decision::Deny(_)
        ));
    }

    #[test]
    fn match_string_extraction() {
        assert_eq!(
            match_string("bash", &json!({"command": "git   status --short"})),
            "git status --short"
        );
        assert_eq!(
            match_string("bash", &json!({"args": ["rm", "-rf", "/tmp"]})),
            "rm -rf /tmp"
        );
        assert_eq!(
            match_string("git", &json!({"args": ["push", "origin"]})),
            "git push origin"
        );
        assert_eq!(match_string("read", &json!({"path": "a/b.rs"})), "a/b.rs");
        assert_eq!(
            match_string("fetch", &json!({"url": "https://x"})),
            "https://x"
        );
        assert_eq!(match_string("question", &json!({"text": "hi"})), "");
    }

    #[test]
    fn session_approval_pattern_covers_match_and_expires() {
        let mut approvals = SessionApprovals::new();
        approvals
            .approve("sess-1", "bash", "cargo test *")
            .expect("glob pattern approves");
        assert!(approvals.is_approved("sess-1", "bash", "cargo test --lib"));
        assert!(!approvals.is_approved("sess-1", "bash", "cargo build"));
        // Session-scoped: another session is not covered.
        assert!(!approvals.is_approved("sess-2", "bash", "cargo test --lib"));
        assert_eq!(approvals.approval_count("sess-1"), 1);
        // Expire at session end.
        approvals.expire_session("sess-1");
        assert_eq!(approvals.approval_count("sess-1"), 0);
        assert!(!approvals.is_approved("sess-1", "bash", "cargo test --lib"));
    }

    #[test]
    fn session_approval_rejects_literal_commands() {
        let mut approvals = SessionApprovals::new();
        let err = approvals
            .approve("sess-1", "bash", "rm -rf /tmp/foo")
            .expect_err("a literal command is not a pattern");
        assert!(matches!(err, ApprovalError::LiteralCommand(_)));
        assert_eq!(approvals.approval_count("sess-1"), 0);
        // A bare tool word is a pattern; a directory prefix is one.
        approvals
            .approve("sess-1", "bash", "ls")
            .expect("bare word");
        approvals
            .approve("sess-1", "read", "src/")
            .expect("directory prefix");
        assert_eq!(approvals.approval_count("sess-1"), 2);
    }

    #[test]
    fn session_approval_scrubs_labelled_secrets_and_rejects_bare_ones() {
        // Labelled secret: scrubbed before saving, pattern kept.
        let mut approvals = SessionApprovals::new();
        approvals
            .approve("sess-1", "bash", "curl * password=hunter2")
            .expect("labelled secret is scrubbed, then saved");
        let stored = &approvals.by_session["sess-1"][0];
        assert!(stored.pattern.contains("password=[redacted]"));
        assert!(!stored.pattern.contains("hunter2"));
        assert!(!contains_secret_shaped_value(&stored.pattern));
        // Bare high-entropy token with no label and no `=`: the
        // scrubber cannot attribute it, so the rule is rejected, not
        // saved (the pattern itself is a valid glob — the secret is
        // the only reason it fails).
        let mut approvals = SessionApprovals::new();
        let err = approvals
            .approve(
                "sess-1",
                "bash",
                "cargo test * abcdef0123456789abcdef0123456789",
            )
            .expect_err("bare secret-shaped value must be rejected");
        assert!(matches!(err, ApprovalError::SecretShaped(_)));
        assert_eq!(approvals.approval_count("sess-1"), 0);
        // A KEY=sk-… value IS scrubbable: the value is redacted and
        // the (valid glob) pattern is saved.
        approvals
            .approve("sess-1", "bash", "export KEY=sk-abc123def456 *")
            .expect("KEY= secret is scrubbed, then saved");
        let stored = &approvals.by_session["sess-1"][0];
        assert!(stored.pattern.contains("KEY=[redacted]"));
        assert!(!stored.pattern.contains("sk-abc123def456"));
        assert!(!contains_secret_shaped_value(&stored.pattern));
        // The ledger detail never carries the secret.
        let detail = approval_ledger_detail("sess-1", "bash", "curl * password=hunter2");
        assert!(detail.contains("password=[redacted]"));
        assert!(!detail.contains("hunter2"));
    }
}
