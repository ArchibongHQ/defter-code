//! Provider configuration — Phase 1 slice 1.1.
//!
//! Implements the frozen provider-config contract v1.0
//! (`docs/contracts/02-provider-config.md`): one `[providers.<name>]`
//! row per provider (base URL + model + surface + `api_key_env`),
//! `[caps]` and `[triggers]` tables, strict validation (unknown keys
//! fail loudly), and **no secrets in the file** — a key-like field
//! holding a value is `CONFIG_CONTAINS_SECRET` and the process refuses
//! to start. Keys are read from the environment at the moment of first
//! use, never at startup, and never logged.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;

use crate::llm::types::{Budgets, Surface};
use std::time::Duration;

/// Config errors. No variant ever carries a key value.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("config file not found: {0}")]
    NotFound(PathBuf),
    #[error("config parse error: {0}")]
    Parse(String),
    #[error("config error: {0}")]
    Invalid(String),
    #[error(
        "CONFIG_CONTAINS_SECRET: key-like field `{0}` holds a value; keys live only in environment variables"
    )]
    ContainsSecret(String),
    #[error("CONFIG_VERSION_UNSUPPORTED: config_version must be 1, got {0}")]
    VersionUnsupported(i64),
    #[error("PROVIDER_KEY_MISSING: provider `{0}` has no key (env {1} unset or empty)")]
    KeyMissing(String, String),
}

/// One provider row: base URL + bearer key (via env) + model ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderConfig {
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub surface: Surface,
    /// Env-var name holding the key, e.g. `DEFTER_API_KEY`.
    pub api_key_env: String,
    pub timeout_ms: u64,
    pub max_retries: u32,
    pub fast_model: Option<String>,
    pub notes: Option<String>,
}

impl ProviderConfig {
    /// Read the key from the environment at the moment of first use.
    /// Returns `None` (provider unavailable, not a startup failure)
    /// when the variable is unset or empty. The value is returned only
    /// to the provider constructor, never logged.
    pub fn api_key(&self) -> Option<String> {
        std::env::var(&self.api_key_env)
            .ok()
            .filter(|v| !v.trim().is_empty())
    }

    pub fn is_available(&self) -> bool {
        self.api_key().is_some()
    }
}

/// Spend / execution caps (contract §2.3), as [`Budgets`].
/// (`Default` is implemented manually below — the workspace default
/// for `max_tool_calls_per_session` / wall-clock is non-zero.)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caps {
    pub max_tokens_per_session: u64,
    pub max_tokens_per_day: u64,
    pub max_tool_calls_per_session: u32,
    pub max_wall_clock_ms_per_session: u64,
    pub max_tool_calls_per_day: u64,
    pub max_cost_usd_per_day: f64,
    pub max_output_bytes_per_tool_call: usize,
    pub max_context_tokens: u64,
}

impl Caps {
    pub fn to_budgets(&self) -> Budgets {
        Budgets {
            max_tokens_per_session: self.max_tokens_per_session,
            max_tokens_per_day: self.max_tokens_per_day,
            max_tool_calls_per_session: self.max_tool_calls_per_session.max(1),
            max_wall_clock: Duration::from_millis(self.max_wall_clock_ms_per_session.max(60_000)),
            max_steps_per_turn: 50,
            compact_threshold_tokens: if self.max_context_tokens == 0 {
                100_000
            } else {
                self.max_context_tokens * 3 / 4
            },
            max_task_depth: 3,
        }
    }
}

/// Whole `config.toml` document.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub default_provider: String,
    pub providers: HashMap<String, ProviderConfig>,
    pub caps: Caps,
    /// Learning-loop trigger thresholds (Phase 2 reads them; Phase 1
    /// records "review due" state only — never acts on them).
    pub memory_review_every_n_turns: u32,
    pub skill_review_min_iterations: u32,
    pub recovered_failure_review: bool,
    /// Learning-pass fork caps (Phase 2, DF-2.01): the fork's own
    /// iteration cap, input-budget fraction of context, requeue cap,
    /// and the fork on/off switch. They live in the existing
    /// `[triggers]` table (parsed since Phase 1); the spec's
    /// `[learning]` table was not added as a second source of truth.
    pub learning_pass_max_iterations: u32,
    pub learning_pass_input_budget_fraction: f64,
    pub learning_pass_requeue_max: u32,
    pub learning_fork_enabled: bool,
    /// Curator thresholds (Phase 2, DF-2.03): whole days of disuse
    /// before a skill is marked stale / archived, from `[curator]`.
    pub curator_stale_days: u32,
    pub curator_archive_days: u32,
    /// Curator cadence (Phase 2, DF-2.03): days between
    /// inactivity-triggered runs and hours of session inactivity
    /// before a run is due, from `[triggers]` (parsed since Phase 1;
    /// previously read but never plumbed into the config).
    pub curator_interval_days: u32,
    pub curator_idle_hours: u32,
    /// Skill names never offered for archival, from
    /// `[curator] disabled`.
    pub curator_disabled_skills: Vec<String>,
    /// Evolution knobs (Phase 2, DF-2.04): iterations, population
    /// cap, eval-set size cap, check-runner parallelism, and the
    /// provider row the reflection calls use (`None` = the default
    /// provider), from `[evolution]`.
    pub evolution_iterations: u32,
    pub evolution_population: u32,
    pub evolution_eval_set_size: usize,
    pub evolution_parallelism: usize,
    pub evolution_reflection_provider: Option<String>,
    pub data_dir: Option<PathBuf>,
    pub config_dir: Option<PathBuf>,
    pub skills_dir: Option<PathBuf>,
}

impl AppConfig {
    pub fn default_provider_config(&self) -> Result<&ProviderConfig, ConfigError> {
        self.providers.get(&self.default_provider).ok_or_else(|| {
            ConfigError::Invalid(format!(
                "default_provider `{}` has no [providers.<name>] table",
                self.default_provider
            ))
        })
    }

    /// The example Meta Model API row from the plan (§2.6) / contract
    /// example file, built in code (not read from disk) so `--print`
    /// can run with only an env key and no config file. Key still comes
    /// from the environment only.
    pub fn meta_default() -> Self {
        let mut providers = HashMap::new();
        providers.insert(
            "meta".to_string(),
            ProviderConfig {
                name: "meta".to_string(),
                base_url: "https://api.meta.ai/v1".to_string(),
                model: "muse-spark-1.3".to_string(),
                surface: Surface::Responses,
                api_key_env: "DEFTER_API_KEY".to_string(),
                timeout_ms: 120_000,
                max_retries: 4,
                fast_model: Some("muse-spark-1.3".to_string()),
                notes: Some(
                    "Default provider (plan §2.6). Billed separately by the provider, not by Muse."
                        .to_string(),
                ),
            },
        );
        Self {
            default_provider: "meta".to_string(),
            providers,
            caps: Caps::default(),
            memory_review_every_n_turns: 10,
            skill_review_min_iterations: 10,
            recovered_failure_review: true,
            learning_pass_max_iterations: 16,
            learning_pass_input_budget_fraction: 0.75,
            learning_pass_requeue_max: 3,
            learning_fork_enabled: true,
            curator_stale_days: 14,
            curator_archive_days: 30,
            curator_interval_days: 7,
            curator_idle_hours: 2,
            curator_disabled_skills: Vec::new(),
            evolution_iterations: 10,
            evolution_population: 5,
            evolution_eval_set_size: 20,
            evolution_parallelism: 4,
            evolution_reflection_provider: None,
            data_dir: None,
            config_dir: None,
            skills_dir: None,
        }
    }
}

impl Default for Caps {
    fn default() -> Self {
        Self {
            max_tokens_per_session: 0,
            max_tokens_per_day: 0,
            max_tool_calls_per_session: 1000,
            max_wall_clock_ms_per_session: 3_600_000,
            max_tool_calls_per_day: 0,
            max_cost_usd_per_day: 0.0,
            max_output_bytes_per_tool_call: 204_800,
            max_context_tokens: 0,
        }
    }
}

// -- TOML decoding (strict: unknown keys fail) ------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    config_version: i64,
    default_provider: String,
    #[serde(default)]
    providers: HashMap<String, RawProvider>,
    #[serde(default)]
    caps: RawCaps,
    #[serde(default)]
    triggers: RawTriggers,
    #[serde(default)]
    paths: RawPaths,
    #[serde(default)]
    curator: RawCurator,
    #[serde(default)]
    evolution: RawEvolution,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProvider {
    base_url: String,
    model: String,
    surface: String,
    api_key_env: String,
    #[serde(default = "default_timeout_ms")]
    timeout_ms: u64,
    #[serde(default = "default_max_retries")]
    max_retries: u32,
    #[serde(default)]
    fast_model: Option<String>,
    #[serde(default)]
    notes: Option<String>,
}

fn default_timeout_ms() -> u64 {
    120_000
}
fn default_max_retries() -> u32 {
    4
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct RawCaps {
    max_tokens_per_session: u64,
    max_tokens_per_day: u64,
    max_tool_calls_per_session: u32,
    max_wall_clock_ms_per_session: u64,
    max_tool_calls_per_day: u64,
    max_cost_usd_per_day: f64,
    max_output_bytes_per_tool_call: usize,
    max_context_tokens: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct RawTriggers {
    memory_review_every_n_turns: u32,
    skill_review_min_iterations: u32,
    recovered_failure_review: bool,
    learning_pass_max_iterations: u32,
    learning_pass_input_budget_fraction: f64,
    learning_pass_requeue_max: u32,
    learning_fork_enabled: bool,
    curator_interval_days: u32,
    curator_idle_hours: u32,
}

impl Default for RawTriggers {
    fn default() -> Self {
        Self {
            memory_review_every_n_turns: 10,
            skill_review_min_iterations: 10,
            recovered_failure_review: true,
            learning_pass_max_iterations: 16,
            learning_pass_input_budget_fraction: 0.75,
            learning_pass_requeue_max: 3,
            learning_fork_enabled: true,
            curator_interval_days: 7,
            curator_idle_hours: 2,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct RawPaths {
    data_dir: Option<String>,
    config_dir: Option<String>,
    skills_dir: Option<String>,
}

/// `[curator]` — DF-2.03 thresholds. Defaults match the spec:
/// stale at 14 days of disuse, archived at 30, no disabled names.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct RawCurator {
    stale_days: u32,
    archive_days: u32,
    disabled: Vec<String>,
}

impl Default for RawCurator {
    fn default() -> Self {
        Self {
            stale_days: 14,
            archive_days: 30,
            disabled: Vec::new(),
        }
    }
}

/// `[evolution]` — DF-2.04 knobs. Defaults match the spec: 10
/// iterations, population 5, eval sets of 20, check parallelism 4,
/// reflection on the default provider.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct RawEvolution {
    iterations: u32,
    population: u32,
    eval_set_size: usize,
    parallelism: usize,
    reflection_provider: Option<String>,
}

impl Default for RawEvolution {
    fn default() -> Self {
        Self {
            iterations: 10,
            population: 5,
            eval_set_size: 20,
            parallelism: 4,
            reflection_provider: None,
        }
    }
}

/// Key-like field names (contract §3.5). `api_key_env` holds a *name*,
/// not a value, and is excluded.
fn is_secret_field_name(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    if lower == "api_key_env" {
        return false;
    }
    ["api_key", "apikey", "token", "secret", "password", "bearer"]
        .iter()
        .any(|needle| lower.contains(needle))
}

/// Scan the raw TOML document for any key-like field holding a
/// non-empty value. Runs before any other validation so a secret is
/// never logged as part of a larger error dump.
fn check_no_secrets(text: &str) -> Result<(), ConfigError> {
    // NOTE: `toml::from_str`, not `str::parse` — `Value`'s `FromStr`
    // parses a single TOML value, which rejects a whole document.
    let value: toml::Value =
        toml::from_str(text).map_err(|e: toml::de::Error| ConfigError::Parse(e.to_string()))?;
    fn walk(v: &toml::Value) -> Result<(), ConfigError> {
        match v {
            toml::Value::Table(table) => {
                for (key, val) in table {
                    if is_secret_field_name(key)
                        && let toml::Value::String(s) = val
                        && !s.trim().is_empty()
                    {
                        return Err(ConfigError::ContainsSecret(key.clone()));
                    }
                    walk(val)?;
                }
                Ok(())
            }
            toml::Value::Array(items) => {
                for item in items {
                    walk(item)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    walk(&value)
}

fn expand_path(raw: &str) -> PathBuf {
    let mut s = raw.to_string();
    if let Some(rest) = s.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        s = format!("{}/{rest}", home.to_string_lossy());
    }
    PathBuf::from(s)
}

/// Parse and validate a `config.toml` document (already read from disk).
pub fn parse_config(text: &str) -> Result<AppConfig, ConfigError> {
    check_no_secrets(text)?;
    let raw: RawConfig = toml::from_str(text).map_err(|e| ConfigError::Parse(e.to_string()))?;
    if raw.config_version != 1 {
        return Err(ConfigError::VersionUnsupported(raw.config_version));
    }
    if raw.providers.is_empty() {
        return Err(ConfigError::Invalid(
            "at least one [providers.<name>] table is required".to_string(),
        ));
    }
    if !raw.providers.contains_key(&raw.default_provider) {
        return Err(ConfigError::Invalid(format!(
            "default_provider `{}` has no [providers.<name>] table",
            raw.default_provider
        )));
    }
    let mut providers = HashMap::new();
    for (name, p) in raw.providers {
        validate_provider_name(&name)?;
        validate_base_url(&p.base_url)?;
        if p.model.is_empty() || p.model.len() > 128 {
            return Err(ConfigError::Invalid(format!(
                "providers.{name}.model must be 1..=128 chars"
            )));
        }
        let surface = Surface::parse(&p.surface).ok_or_else(|| {
            ConfigError::Invalid(format!(
                "providers.{name}.surface must be \"responses\" or \"chat-completions\""
            ))
        })?;
        if !valid_api_key_env(&p.api_key_env) {
            return Err(ConfigError::Invalid(format!(
                "providers.{name}.api_key_env must match ^[A-Z][A-Z0-9_]*_API_KEY$"
            )));
        }
        if !(1_000..=600_000).contains(&p.timeout_ms) {
            return Err(ConfigError::Invalid(format!(
                "providers.{name}.timeout_ms must be 1000..=600000"
            )));
        }
        if p.max_retries > 4 {
            return Err(ConfigError::Invalid(format!(
                "providers.{name}.max_retries must be 0..=4 (plan §2.4)"
            )));
        }
        if let Some(notes) = &p.notes
            && notes.len() > 500
        {
            return Err(ConfigError::Invalid(format!(
                "providers.{name}.notes must be <= 500 chars"
            )));
        }
        providers.insert(
            name.clone(),
            ProviderConfig {
                name,
                base_url: p.base_url,
                model: p.model,
                surface,
                api_key_env: p.api_key_env,
                timeout_ms: p.timeout_ms,
                max_retries: p.max_retries,
                fast_model: p.fast_model,
                notes: p.notes,
            },
        );
    }
    let caps = Caps {
        max_tokens_per_session: raw.caps.max_tokens_per_session,
        max_tokens_per_day: raw.caps.max_tokens_per_day,
        max_tool_calls_per_session: if raw.caps.max_tool_calls_per_session == 0 {
            1000
        } else {
            raw.caps.max_tool_calls_per_session
        },
        max_wall_clock_ms_per_session: if raw.caps.max_wall_clock_ms_per_session == 0 {
            3_600_000
        } else {
            raw.caps.max_wall_clock_ms_per_session
        },
        max_tool_calls_per_day: raw.caps.max_tool_calls_per_day,
        max_cost_usd_per_day: raw.caps.max_cost_usd_per_day,
        max_output_bytes_per_tool_call: if raw.caps.max_output_bytes_per_tool_call == 0 {
            204_800
        } else {
            raw.caps.max_output_bytes_per_tool_call
        },
        max_context_tokens: raw.caps.max_context_tokens,
    };
    if caps.max_cost_usd_per_day != 0.0 {
        return Err(ConfigError::Invalid(
            "caps.max_cost_usd_per_day must stay 0 until a price table exists (contract §2.3)"
                .to_string(),
        ));
    }
    if !(1_024..=1_048_576).contains(&caps.max_output_bytes_per_tool_call) {
        return Err(ConfigError::Invalid(
            "caps.max_output_bytes_per_tool_call must be 1024..=1048576".to_string(),
        ));
    }
    for name in &raw.curator.disabled {
        crate::skills::frontmatter::validate_skill_name(name).map_err(|e| {
            ConfigError::Invalid(format!("curator.disabled name `{name}` is invalid: {e}"))
        })?;
    }
    if let Some(name) = &raw.evolution.reflection_provider
        && !providers.contains_key(name)
    {
        return Err(ConfigError::Invalid(format!(
            "evolution.reflection_provider `{name}` has no [providers.<name>] table"
        )));
    }
    Ok(AppConfig {
        default_provider: raw.default_provider,
        providers,
        caps,
        memory_review_every_n_turns: raw.triggers.memory_review_every_n_turns.max(1),
        skill_review_min_iterations: raw.triggers.skill_review_min_iterations.max(1),
        recovered_failure_review: raw.triggers.recovered_failure_review,
        learning_pass_max_iterations: raw.triggers.learning_pass_max_iterations.clamp(1, 64),
        learning_pass_input_budget_fraction: raw
            .triggers
            .learning_pass_input_budget_fraction
            .clamp(0.05, 1.0),
        learning_pass_requeue_max: raw.triggers.learning_pass_requeue_max.min(10),
        learning_fork_enabled: raw.triggers.learning_fork_enabled,
        curator_stale_days: raw.curator.stale_days.max(1),
        curator_archive_days: raw.curator.archive_days.max(1),
        curator_interval_days: raw.triggers.curator_interval_days.max(1),
        curator_idle_hours: raw.triggers.curator_idle_hours.max(1),
        curator_disabled_skills: raw.curator.disabled,
        evolution_iterations: raw.evolution.iterations.clamp(1, 50),
        evolution_population: raw.evolution.population.clamp(2, 20),
        evolution_eval_set_size: raw.evolution.eval_set_size.clamp(1, 100),
        evolution_parallelism: raw.evolution.parallelism.clamp(1, 16),
        evolution_reflection_provider: raw.evolution.reflection_provider,
        data_dir: raw.paths.data_dir.as_deref().map(expand_path),
        config_dir: raw.paths.config_dir.as_deref().map(expand_path),
        skills_dir: raw.paths.skills_dir.as_deref().map(expand_path),
    })
}

fn validate_provider_name(name: &str) -> Result<(), ConfigError> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if ok {
        Ok(())
    } else {
        Err(ConfigError::Invalid(format!(
            "provider name `{name}` must match [a-z0-9][a-z0-9_-]{{0,63}}"
        )))
    }
}

fn validate_base_url(url: &str) -> Result<(), ConfigError> {
    if url.contains('@') {
        return Err(ConfigError::Invalid(format!(
            "base_url `{url}` must not embed credentials"
        )));
    }
    if let Some(rest) = url.strip_prefix("https://") {
        if rest.is_empty() {
            return Err(ConfigError::Invalid(
                "base_url must have a host".to_string(),
            ));
        }
        Ok(())
    } else if let Some(rest) = url.strip_prefix("http://") {
        let host = rest.split(['/', ':']).next().unwrap_or("");
        if matches!(host, "localhost" | "127.0.0.1" | "::1") {
            Ok(())
        } else {
            Err(ConfigError::Invalid(format!(
                "http:// base_url allowed only for loopback hosts, got `{url}`"
            )))
        }
    } else {
        Err(ConfigError::Invalid(format!(
            "base_url `{url}` must be http(s)://"
        )))
    }
}

fn valid_api_key_env(name: &str) -> bool {
    !name.is_empty()
        && name.ends_with("_API_KEY")
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}

/// Load `config.toml` from `path`. Returns `NotFound` when absent
/// (callers fall back to [`AppConfig::meta_default`]).
pub fn load_config(path: &Path) -> Result<AppConfig, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ConfigError::NotFound(path.to_path_buf())
        } else {
            ConfigError::Parse(e.to_string())
        }
    })?;
    parse_config(&text)
}

/// Default config locations, in order: `$DEFTER_CONFIG`, then
/// `~/.deftercode/config.toml`, then XDG `~/.config/deftercode/config.toml`.
pub fn default_config_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(p) = std::env::var("DEFTER_CONFIG")
        && !p.is_empty()
    {
        paths.push(PathBuf::from(p));
    }
    if let Some(home) = std::env::var_os("HOME") {
        paths.push(PathBuf::from(home.clone()).join(".deftercode/config.toml"));
        paths.push(PathBuf::from(home).join(".config/deftercode/config.toml"));
    }
    paths
}

/// Load the first existing config file, or the built-in Meta default
/// when none exists.
pub fn load_config_or_default() -> Result<AppConfig, ConfigError> {
    for path in default_config_paths() {
        if path.is_file() {
            return load_config(&path);
        }
    }
    Ok(AppConfig::meta_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
config_version = 1
default_provider = "meta"

[providers.meta]
base_url = "https://api.meta.ai/v1"
model = "muse-spark-1.3"
surface = "responses"
api_key_env = "DEFTER_API_KEY"

[providers.local]
base_url = "http://127.0.0.1:11434/v1"
model = "example-local-model"
surface = "chat-completions"
api_key_env = "LOCAL_PROVIDER_API_KEY"

[caps]
max_tool_calls_per_session = 100
"#;

    #[test]
    fn parses_example_config() {
        let cfg = parse_config(EXAMPLE).expect("example must parse");
        assert_eq!(cfg.default_provider, "meta");
        assert_eq!(cfg.providers.len(), 2);
        let meta = cfg.default_provider_config().unwrap();
        assert_eq!(meta.base_url, "https://api.meta.ai/v1");
        assert_eq!(meta.model, "muse-spark-1.3");
        assert_eq!(meta.surface, Surface::Responses);
        assert_eq!(cfg.caps.max_tool_calls_per_session, 100);
    }

    #[test]
    fn secret_in_config_is_refused() {
        let text = "config_version = 1\ndefault_provider = \"meta\"\n\n[providers.meta]\nbase_url = \"https://api.meta.ai/v1\"\nmodel = \"muse-spark-1.3\"\nsurface = \"responses\"\napi_key_env = \"DEFTER_API_KEY\"\napi_key = \"sk-live-value\"\n";
        let err = parse_config(text).unwrap_err();
        assert!(matches!(err, ConfigError::ContainsSecret(_)));
    }

    #[test]
    fn unknown_key_is_refused() {
        let text = "config_version = 1\ndefault_provider = \"meta\"\ntypo_key = 1\n\n[providers.meta]\nbase_url = \"https://api.meta.ai/v1\"\nmodel = \"muse-spark-1.3\"\nsurface = \"responses\"\napi_key_env = \"DEFTER_API_KEY\"\n";
        assert!(parse_config(text).is_err());
    }

    #[test]
    fn http_non_loopback_is_refused() {
        let text = "config_version = 1\ndefault_provider = \"x\"\n\n[providers.x]\nbase_url = \"http://api.example.test/v1\"\nmodel = \"m\"\nsurface = \"chat-completions\"\napi_key_env = \"X_API_KEY\"\n";
        assert!(parse_config(text).is_err());
    }

    #[test]
    fn wrong_version_is_refused() {
        let text = "config_version = 2\ndefault_provider = \"meta\"\n\n[providers.meta]\nbase_url = \"https://api.meta.ai/v1\"\nmodel = \"muse-spark-1.3\"\nsurface = \"responses\"\napi_key_env = \"DEFTER_API_KEY\"\n";
        assert!(matches!(
            parse_config(text).unwrap_err(),
            ConfigError::VersionUnsupported(2)
        ));
    }

    #[test]
    fn retries_capped_at_four() {
        let text = EXAMPLE.replace(
            "surface = \"responses\"",
            "surface = \"responses\"\nmax_retries = 9",
        );
        assert!(parse_config(&text).is_err());
    }

    #[test]
    fn curator_defaults_when_the_table_is_absent() {
        let cfg = parse_config(EXAMPLE).expect("example must parse");
        assert_eq!(cfg.curator_stale_days, 14);
        assert_eq!(cfg.curator_archive_days, 30);
        assert_eq!(cfg.curator_interval_days, 7);
        assert_eq!(cfg.curator_idle_hours, 2);
        assert!(cfg.curator_disabled_skills.is_empty());
    }

    #[test]
    fn curator_table_overrides_the_defaults() {
        let text = format!(
            "{EXAMPLE}\n[triggers]\ncurator_interval_days = 3\ncurator_idle_hours = 5\n\n[curator]\nstale_days = 5\narchive_days = 12\ndisabled = [\"frozen-one\", \"old-helper\"]\n"
        );
        let cfg = parse_config(&text).expect("curator config must parse");
        assert_eq!(cfg.curator_stale_days, 5);
        assert_eq!(cfg.curator_archive_days, 12);
        assert_eq!(cfg.curator_interval_days, 3);
        assert_eq!(cfg.curator_idle_hours, 5);
        assert_eq!(
            cfg.curator_disabled_skills,
            vec!["frozen-one".to_string(), "old-helper".to_string()]
        );
    }

    #[test]
    fn curator_days_clamp_to_at_least_one() {
        let text = format!("{EXAMPLE}\n[curator]\nstale_days = 0\narchive_days = 0\n");
        let cfg = parse_config(&text).expect("zero days must clamp, not fail");
        assert_eq!(cfg.curator_stale_days, 1);
        assert_eq!(cfg.curator_archive_days, 1);
    }

    #[test]
    fn curator_disabled_name_must_be_a_valid_skill_name() {
        let text = format!("{EXAMPLE}\n[curator]\ndisabled = [\"Not A Skill Name\"]\n");
        let err = parse_config(&text).unwrap_err();
        assert!(
            matches!(err, ConfigError::Invalid(_)),
            "invalid disabled name must fail: {err}"
        );
    }

    #[test]
    fn curator_unknown_key_is_refused() {
        let text = format!("{EXAMPLE}\n[curator]\nstale_dayz = 5\n");
        assert!(parse_config(&text).is_err());
    }

    #[test]
    fn evolution_defaults_when_the_table_is_absent() {
        let cfg = parse_config(EXAMPLE).expect("example must parse");
        assert_eq!(cfg.evolution_iterations, 10);
        assert_eq!(cfg.evolution_population, 5);
        assert_eq!(cfg.evolution_eval_set_size, 20);
        assert_eq!(cfg.evolution_parallelism, 4);
        assert!(cfg.evolution_reflection_provider.is_none());
    }

    #[test]
    fn evolution_table_overrides_the_defaults() {
        let text = format!(
            "{EXAMPLE}\n[evolution]\niterations = 3\npopulation = 2\neval_set_size = 15\nparallelism = 2\nreflection_provider = \"meta\"\n"
        );
        let cfg = parse_config(&text).expect("evolution config must parse");
        assert_eq!(cfg.evolution_iterations, 3);
        assert_eq!(cfg.evolution_population, 2);
        assert_eq!(cfg.evolution_eval_set_size, 15);
        assert_eq!(cfg.evolution_parallelism, 2);
        assert_eq!(cfg.evolution_reflection_provider.as_deref(), Some("meta"));
    }

    #[test]
    fn evolution_unknown_reflection_provider_is_refused() {
        let text = format!("{EXAMPLE}\n[evolution]\nreflection_provider = \"no-such-provider\"\n");
        let err = parse_config(&text).unwrap_err();
        assert!(
            matches!(err, ConfigError::Invalid(_)),
            "unknown reflection provider must fail: {err}"
        );
    }

    #[test]
    fn evolution_unknown_key_is_refused() {
        let text = format!("{EXAMPLE}\n[evolution]\niterationz = 3\n");
        assert!(parse_config(&text).is_err());
    }
}
